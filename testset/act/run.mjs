// Real-work test: does Claude LOAD the right skill while doing the task?
//
// Each case runs `claude -p` in a fresh temp folder holding that task's files.
// Claude may read and edit files there (acceptEdits), but shell, web and
// sub-agents are blocked. Every Skill tool call is recorded.
//
// Arms:
//   native  your normal setup
//   remind  + a hook that says "check your skills first" (no names)
//   nudge   + the skill-nudge hook (same wording, plus the top 3 names)
//
// Usage: node testset/act/run.mjs --arm=native [--only=2,9] [--budget=0.50] [--append] [--plain]
// A run that ends with exit 1, $0 cost and no tools never started (for example
// a usage limit): re-run those cases with --only=... --append.
// Output: testset/act/results-<arm>.jsonl

import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, writeFileSync, appendFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const opt = (name, fallback) => args.find((a) => a.startsWith(`--${name}=`))?.split("=")[1] ?? fallback;
const arm = opt("arm", "native");
const budget = opt("budget", "0.50");
const only = opt("only", null)?.split(",").map(Number);
// --plain: "typical user" setup. superpowers' start message ("you MUST use
// skills") is switched off; its skills stay. The hook script switches to an
// output format Claude Code ignores when CURSOR_PLUGIN_ROOT is set
// (checked with probe-superpowers.mjs). No files are changed.
const plain = args.includes("--plain");
const outPath = join(here, `results-${arm}${plain ? "-plain" : ""}.jsonl`);

const exe = resolve(here, "../../target/release/skill-nudge.exe").replaceAll("\\", "/");
if (arm !== "native" && !existsSync(exe)) throw new Error(`build first: ${exe}`);
// Since v0.1 went reminder-first, the bare exe prints the reminder; names need --names.
const hookCommand = { remind: `"${exe}" hook`, nudge: `"${exe}" hook --names` }[arm];
const settings = hookCommand
  ? JSON.stringify({ hooks: { UserPromptSubmit: [{ hooks: [{ type: "command", command: hookCommand }] }] } })
  : null;

const cases = readFileSync(join(here, "cases.jsonl"), "utf8")
  .split("\n").filter((l) => l.trim()).map((l) => JSON.parse(l))
  .filter((c) => !only || only.includes(c.id));

const same = (got, want) => got === want || want.endsWith(":" + got);
// --append keeps earlier rows; compare-arms.mjs uses the last row per case,
// so a re-run replaces a broken result.
if (!args.includes("--append")) writeFileSync(outPath, "");
let hits = 0;
let totalCost = 0;

for (const c of cases) {
  const work = mkdtempSync(join(tmpdir(), `skill-nudge-act-${c.id}-`));
  if (c.fixture) cpSync(join(here, "fixtures", c.fixture), work, { recursive: true });

  const flags = [
    "-p", c.prompt,
    "--output-format", "stream-json", "--verbose",
    "--include-hook-events", // so hookSeen can confirm the hint was produced
    "--permission-mode", "acceptEdits",
    "--allowedTools", "Skill",
    "--disallowedTools", "Bash", "PowerShell", "WebFetch", "WebSearch", "Agent",
    "--max-budget-usd", budget,
    "--no-session-persistence",
    ...(settings ? ["--settings", settings] : []),
  ];
  const started = Date.now();
  const env = plain ? { ...process.env, CURSOR_PLUGIN_ROOT: "disabled-for-test" } : process.env;
  const run = spawnSync("claude", flags, { cwd: work, env, encoding: "utf8", timeout: 300_000, maxBuffer: 64 * 1024 * 1024 });

  const skills = [];
  const toolOrder = []; // every tool call in order, to see if the skill came before the work
  let cost = null;
  let hookSeen = false;
  for (const line of (run.stdout ?? "").split("\n")) {
    if (!line.trim()) continue;
    let ev;
    try { ev = JSON.parse(line); } catch { continue; }
    if (JSON.stringify(ev).includes("skill-nudge: before starting")) hookSeen = true;
    if (ev.type === "assistant") {
      for (const part of ev.message?.content ?? []) {
        if (part.type !== "tool_use") continue;
        toolOrder.push(part.name);
        if (part.name === "Skill") skills.push(part.input?.skill ?? JSON.stringify(part.input));
      }
    }
    if (ev.type === "result") cost = ev.total_cost_usd ?? null;
  }

  const pass = c.expect.length === 0 ? skills.length === 0 : skills.some((s) => c.expect.some((e) => same(s, e)));
  const firstSkill = toolOrder.indexOf("Skill");
  const firstEdit = toolOrder.findIndex((t) => t === "Edit" || t === "Write");
  const loadedBeforeWork = firstSkill >= 0 && (firstEdit < 0 || firstSkill < firstEdit);
  hits += pass ? 1 : 0;
  totalCost += cost ?? 0;

  const row = { id: c.id, arm, kind: c.kind, expect: c.expect, skills, pass, loadedBeforeWork, hookSeen, tools: toolOrder, cost, ms: Date.now() - started, exit: run.status, error: run.error ? String(run.error) : null };
  appendFileSync(outPath, JSON.stringify(row) + "\n");
  console.log(`${pass ? "PASS" : "FAIL"} #${c.id} ${c.kind.padEnd(10)} loaded: ${skills.join(", ") || "(none)"}  tools: ${toolOrder.length}  $${(cost ?? 0).toFixed(2)}`);
}
console.log(`\n${arm}: ${hits}/${cases.length}, cost $${totalCost.toFixed(2)}  (${outPath})`);
