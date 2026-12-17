//! The UserPromptSubmit hook: JSON in on stdin, a short hint out on stdout.
//! Any problem means "say nothing": the hook must never get in the user's way.
//!
//! Default: the plain reminder (`remind`). Real-work tests showed it lifts a
//! typical user from 15/30 to 24/30 tasks with the right skill loaded, while
//! naming skills (`respond`) scored 23/30: wrong names made Claude load nothing.
//! Names stay available behind `--names` for when the matcher gets better.

use crate::matcher::{Cutoff, Matcher};

/// The user's prompt, if the hook should speak at all. `None` for bad JSON,
/// an empty prompt, or a slash command (it already names what the user wants).
fn prompt_of(input: &serde_json::Value) -> Option<&str> {
    let prompt = input.get("prompt")?.as_str()?.trim();
    (!prompt.is_empty() && !prompt.starts_with('/')).then_some(prompt)
}

/// Default hook: the plain reminder for every normal prompt, `None` otherwise.
/// Needs no skill scan, so it stays fast.
pub fn remind(stdin_json: &str) -> Option<String> {
    let input: serde_json::Value = serde_json::from_str(stdin_json).ok()?;
    prompt_of(&input)?;
    Some(reminder().to_string())
}

/// Opt-in hook (`--names`): the reminder plus the skills BM25 ranks highest,
/// or `None` to stay quiet when nothing scores high enough.
pub fn respond(stdin_json: &str, matcher: &Matcher, cut: Cutoff) -> Option<String> {
    let input: serde_json::Value = serde_json::from_str(stdin_json).ok()?;
    let prompt = prompt_of(&input)?;
    let picks = matcher.suggest(prompt, true, cut);
    if picks.is_empty() {
        return None;
    }
    let names: Vec<&str> = picks.iter().map(|s| s.id.as_str()).collect();
    Some(format!(
        "skill-nudge: before starting, check whether one of your available skills fits this task. \
         Likely matches: {}. If one fits, load it with the Skill tool first; otherwise ignore this.",
        names.join(", ")
    ))
}

/// The reminder text: the same wording as the named hint, without names.
pub fn reminder() -> &'static str {
    "skill-nudge: before starting, check whether one of your available skills fits this task. \
     If one fits, load it with the Skill tool first; otherwise ignore this."
}

/// Wraps hint text in the documented hook JSON, so Claude Code adds it to
/// Claude's context as `additionalContext` (plain stdout proved unreliable).
pub fn to_hook_json(text: &str) -> String {
    serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "UserPromptSubmit",
            "additionalContext": text
        }
    })
    .to_string()
}

/// The `cwd` field of the hook input, if any (used to find project skills).
pub fn cwd_of(stdin_json: &str) -> Option<std::path::PathBuf> {
    let input: serde_json::Value = serde_json::from_str(stdin_json).ok()?;
    input.get("cwd")?.as_str().map(std::path::PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Skill;
    use std::path::PathBuf;

    /// Tiny test indexes score lower than the real ~500-skill one.
    fn cut() -> Cutoff {
        Cutoff { top_n: 3, min_score: 1.0, min_ratio: 0.5 }
    }

    fn matcher() -> Matcher {
        Matcher::new(vec![Skill {
            id: "ecc:docker-patterns".into(),
            name: "docker-patterns".into(),
            description: "Docker container image size and security patterns.".into(),
            when_to_use: String::new(),
            path: PathBuf::new(),
        }])
    }

    fn input(prompt: &str) -> String {
        serde_json::json!({
            "session_id": "s", "transcript_path": "t", "cwd": "C:\\work",
            "hook_event_name": "UserPromptSubmit", "prompt": prompt
        })
        .to_string()
    }

    #[test]
    fn names_matching_skills() {
        let out = respond(&input("shrink my docker container image"), &matcher(), cut()).unwrap();
        assert!(out.contains("ecc:docker-patterns"), "{out}");
    }

    #[test]
    fn quiet_when_nothing_fits() {
        assert_eq!(respond(&input("thanks!"), &matcher(), cut()), None);
    }

    #[test]
    fn quiet_for_slash_commands() {
        assert_eq!(respond(&input("/docker shrink image"), &matcher(), cut()), None);
    }

    #[test]
    fn quiet_on_bad_input() {
        assert_eq!(respond("not json", &matcher(), cut()), None);
        assert_eq!(respond("{}", &matcher(), cut()), None);
    }

    #[test]
    fn reminds_on_every_normal_prompt() {
        assert_eq!(remind(&input("shrink my docker container image")).as_deref(), Some(reminder()));
        assert_eq!(remind(&input("thanks!")).as_deref(), Some(reminder()));
    }

    #[test]
    fn remind_quiet_for_slash_empty_and_bad_input() {
        assert_eq!(remind(&input("/docker shrink image")), None);
        assert_eq!(remind(&input("   ")), None);
        assert_eq!(remind("not json"), None);
        assert_eq!(remind("{}"), None);
    }

    #[test]
    fn reminder_matches_hint_wording_without_names() {
        let hint = respond(&input("shrink my docker container image"), &matcher(), cut()).unwrap();
        let start = "skill-nudge: before starting, check whether one of your available skills fits this task.";
        assert!(hint.starts_with(start) && reminder().starts_with(start));
        assert!(!reminder().contains("docker"));
    }

    #[test]
    fn wraps_text_as_additional_context_json() {
        let out = to_hook_json("hello \"world\"");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit");
        assert_eq!(v["hookSpecificOutput"]["additionalContext"], "hello \"world\"");
    }

    #[test]
    fn reads_cwd() {
        assert_eq!(cwd_of(&input("x")), Some(PathBuf::from("C:\\work")));
        assert_eq!(cwd_of("{}"), None);
    }
}
