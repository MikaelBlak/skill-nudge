// Native baseline: which skill does Claude Code pick by itself for each test prompt?
//
// Runs `claude -p` once per prompt in an empty folder, with only the Skill tool
// allowed (no file edits, shell or web), and records every Skill tool call.
//
// Usage: node testset/baseline.mjs [cases.jsonl] [out.jsonl] [--only=1,2] [--mode=choice]
// Output: one JSON line per case with the skills called and the cost.
//
// Modes:
//   act    (default) send the prompt as is; count Skill tool calls. Realistic,
//          but Claude often asks for the missing file/site first and loads nothing.
//   choice ask Claude to NAME the skill it would load, without doing the task.
//          Like-for-like with skill-nudge; an upper bound, since asking helps.

import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, appendFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const args = process.argv.slice(2);
const positional = args.filter((a) => !a.startsWith("--"));
const casesPath = positional[0] ?? "testset/prompts.jsonl";
const outPath = positional[1] ?? "testset/baseline-results.jsonl";
const only = args.find((a) => a.startsWith("--only="))?.slice(7).split(",").map(Number);

const cases = readFileSync(casesPath, "utf8")
  .split("\n")
  .filter((l) => l.trim())
  .map((l) => JSON.parse(l))
  .filter((c) => !only || only.includes(c.id));

// Empty folder, so no project files or project skills get involved.
const workDir = mkdtempSync(join(tmpdir(), "skill-nudge-baseline-"));
writeFileSync(outPath, "");

const mode = args.find((a) => a.startsWith("--mode="))?.slice(7) ?? "act";
const BLOCKED = ["Bash", "PowerShell", "Edit", "Write", "NotebookEdit", "WebFetch", "WebSearch", "Agent"];
const FLAGS = [
  "--output-format", "stream-json", "--verbose",
  ...(mode === "choice"
    // Skill stays available: blocking it also hides the skill list from Claude.
    // If Claude calls it anyway, that call counts as its answer.
    ? ["--allowedTools", "Skill", "--disallowedTools", ...BLOCKED, "Read", "Glob", "Grep"]
    : ["--allowedTools", "Skill", "--disallowedTools", ...BLOCKED]),
  "--max-budget-usd", "0.50",
  "--no-session-persistence",
];

const choicePrompt = (p) =>
  `A user sent this request:\n"""\n${p}\n"""\n` +
  "Do not do the task and do not call any tools. Using only the skills listed as available to you, " +
  "reply with the single skill name you would load for this request (exact name as listed), " +
  "or NONE if no skill fits. Reply with the name only.";

let hits = 0;
for (const c of cases) {
  const started = Date.now();
  const text = mode === "choice" ? choicePrompt(c.prompt) : c.prompt;
  const run = spawnSync("claude", ["-p", text, ...FLAGS], {
    cwd: workDir,
    encoding: "utf8",
    timeout: 240_000,
    shell: false,
    maxBuffer: 64 * 1024 * 1024,
  });

  const skills = [];
  let cost = null;
  let error = run.error ? String(run.error) : null;
  for (const line of (run.stdout ?? "").split("\n")) {
    if (!line.trim()) continue;
    let ev;
    try { ev = JSON.parse(line); } catch { continue; }
    if (ev.type === "assistant") {
      for (const part of ev.message?.content ?? []) {
        if (part.type === "tool_use" && part.name === "Skill") {
          skills.push(part.input?.skill ?? part.input?.command ?? JSON.stringify(part.input));
        }
      }
    }
    if (ev.type === "result") {
      cost = ev.total_cost_usd ?? null;
      if (mode === "choice" && skills.length === 0) {
        const answer = String(ev.result ?? "").trim().replace(/^[`*"'/\s]+|[`*"'.\s]+$/g, "");
        if (answer && answer.toUpperCase() !== "NONE") skills.push(answer);
      }
    }
  }

  // Claude sometimes drops the plugin prefix ("frontend-design" for
  // "frontend-design:frontend-design"), so a bare name matches its full form too.
  const same = (got, want) => got === want || want.endsWith(":" + got);
  const pass = c.expect.length === 0 ? skills.length === 0 : skills.some((s) => c.expect.some((e) => same(s, e)));
  hits += pass ? 1 : 0;
  const row = { id: c.id, mode, kind: c.kind, source: c.source, expect: c.expect, skills, pass, cost, ms: Date.now() - started, exit: run.status, error };
  appendFileSync(outPath, JSON.stringify(row) + "\n");
  console.log(`${pass ? "PASS" : "FAIL"} #${c.id} ${c.kind.padEnd(10)} called: ${skills.join(", ") || "(none)"}  $${cost ?? "?"}`);
}
console.log(`\nnative baseline: ${hits}/${cases.length}  (results in ${outPath})`);
