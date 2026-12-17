//! skill-nudge command line.
//!
//!   skill-nudge [hook]          hook mode: prompt JSON on stdin, reminder on stdout
//!   skill-nudge hook --names    hook mode, also naming the top-ranked skills (opt-in)
//!   skill-nudge remind          old name for the default hook (kept for test scripts)
//!   skill-nudge query <prompt>  show the ranking for one prompt
//!   skill-nudge list            list the skills found
//!   skill-nudge eval [file]     score the test set (default testset/prompts.jsonl)
//!
//! Flags: --names (hook: add skill names), --no-clean (skip prompt cleanup),
//!        --verbose (eval: show every case), --sweep (eval: score a range of cutoffs)

use skill_nudge::eval::{self, Case};
use skill_nudge::hook;
use skill_nudge::matcher::{Cutoff, Matcher, pick};
use skill_nudge::scan::{Roots, scan};
use std::collections::BTreeMap;
use std::io::Read;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flags: Vec<&str> = args.iter().map(String::as_str).filter(|a| a.starts_with("--")).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with("--")).collect();
    let clean = !flags.contains(&"--no-clean");
    let names = flags.contains(&"--names");

    let code = match words.first().copied() {
        None | Some("hook") | Some("remind") => {
            run_hook(names);
            0
        }
        Some("query") => cmd_query(&words[1..].join(" "), clean),
        Some("list") => cmd_list(),
        Some("eval") => cmd_eval(
            words.get(1).copied().unwrap_or("testset/prompts.jsonl"),
            clean,
            flags.contains(&"--verbose"),
            flags.contains(&"--sweep"),
        ),
        _ => {
            eprintln!("{}", HELP);
            2
        }
    };
    std::process::exit(code);
}

const HELP: &str = "usage: skill-nudge [hook [--names] | query <prompt> | list | eval [file]] [--no-clean] [--verbose] [--sweep]";

/// Hook mode. Whatever happens, exit 0 and print either a hint or nothing:
/// a failing hint must never block or delay the user's prompt.
fn run_hook(names: bool) {
    std::panic::set_hook(Box::new(|_| {}));
    let result = std::panic::catch_unwind(|| {
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input).ok()?;
        if !names {
            return hook::remind(&input);
        }
        let roots = Roots::from_env(hook::cwd_of(&input))?;
        let matcher = Matcher::new(scan(&roots));
        hook::respond(&input, &matcher, Cutoff::default())
    });
    if let Ok(Some(text)) = result {
        println!("{}", hook::to_hook_json(&text));
    }
}

fn load_here() -> Option<(Matcher, u128)> {
    let start = Instant::now();
    let roots = Roots::from_env(std::env::current_dir().ok())?;
    let matcher = Matcher::new(scan(&roots));
    Some((matcher, start.elapsed().as_millis()))
}

fn cmd_list() -> i32 {
    let Some((m, ms)) = load_here() else { return no_home() };
    let mut ids: Vec<&str> = m.skills.iter().map(|s| s.id.as_str()).collect();
    ids.sort();
    for id in &ids {
        println!("{id}");
    }
    println!("\n{} skills, scanned and indexed in {ms} ms", ids.len());
    0
}

fn cmd_query(prompt: &str, clean: bool) -> i32 {
    let Some((m, ms)) = load_here() else { return no_home() };
    let ranked = m.rank(prompt, clean);
    for &(i, score) in ranked.iter().take(10) {
        println!("{score:7.2}  {}", m.skills[i].id);
    }
    let picked: Vec<&str> = pick(&ranked, Cutoff::default())
        .into_iter()
        .map(|i| m.skills[i].id.as_str())
        .collect();
    println!("\nwould suggest: {}", if picked.is_empty() { "(nothing)".to_string() } else { picked.join(", ") });
    println!("cleanup {}, {} skills, scan+index {ms} ms", if clean { "on" } else { "off" }, m.skills.len());
    0
}

fn cmd_eval(path: &str, clean: bool, verbose: bool, sweep: bool) -> i32 {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return 1;
        }
    };
    let cases = match eval::load_cases(&text) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{path}: {e}");
            return 1;
        }
    };
    let Some((m, ms)) = load_here() else { return no_home() };

    // Expected skills that the scanner cannot see can never be hit: say so.
    for c in &cases {
        for e in &c.expect {
            if !m.skills.iter().any(|s| &s.id == e) {
                println!("warning: case {} expects {e}, which was not found on this PC", c.id);
            }
        }
    }

    let ranks: Vec<Vec<(usize, f64)>> = cases.iter().map(|c| m.rank(&c.prompt, clean)).collect();
    let cut = Cutoff::default();

    if verbose {
        for (c, r) in cases.iter().zip(&ranks) {
            let got = ids(&m, &pick(r, cut));
            let mark = if eval::passes(c, &got) { "PASS" } else { "FAIL" };
            let top: Vec<String> = r.iter().take(3).map(|&(i, s)| format!("{} {s:.1}", m.skills[i].id)).collect();
            println!("{mark} #{:<3} {:<10} want {:?}\n           top: {}", c.id, c.kind, c.expect, top.join(" | "));
        }
        println!();
    }

    report(&cases, &ranks, &m, cut);
    if sweep {
        println!("\nmin_score sweep (top 3, ratio {}):", cut.min_ratio);
        for step in 0..=16 {
            let min_score = step as f64;
            let c = Cutoff { min_score, ..cut };
            let hits = cases.iter().zip(&ranks).filter(|(k, r)| eval::passes(k, &ids(&m, &pick(r, c)))).count();
            println!("  min_score {min_score:>4.1}: {hits}/{}", cases.len());
        }
    }
    println!(
        "\ncleanup {}, cutoff min_score {} ratio {}, {} skills, scan+index {ms} ms",
        if clean { "on" } else { "off" },
        cut.min_score,
        cut.min_ratio,
        m.skills.len()
    );
    0
}

fn report(cases: &[Case], ranks: &[Vec<(usize, f64)>], m: &Matcher, cut: Cutoff) {
    let mut by_kind: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut by_source: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut total = 0;
    for (c, r) in cases.iter().zip(ranks) {
        let ok = eval::passes(c, &ids(m, &pick(r, cut))) as usize;
        total += ok;
        for (map, key) in [(&mut by_kind, &c.kind), (&mut by_source, &c.source)] {
            let e = map.entry(key.clone()).or_default();
            e.0 += ok;
            e.1 += 1;
        }
    }
    println!("total: {total}/{}", cases.len());
    let line = |m: &BTreeMap<String, (usize, usize)>| {
        m.iter().map(|(k, (a, b))| format!("{k} {a}/{b}")).collect::<Vec<_>>().join(", ")
    };
    println!("by kind:   {}", line(&by_kind));
    println!("by source: {}", line(&by_source));
}

fn ids(m: &Matcher, picks: &[usize]) -> Vec<String> {
    picks.iter().map(|&i| m.skills[i].id.clone()).collect()
}

fn no_home() -> i32 {
    eprintln!("could not find the Claude folder (set CLAUDE_CONFIG_DIR or USERPROFILE)");
    1
}
