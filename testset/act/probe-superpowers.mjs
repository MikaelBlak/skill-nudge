// Checks that CURSOR_PLUGIN_ROOT turns off superpowers' start message while
// keeping its skills. Runs one headless probe with the switch and one without.
// Usage: node testset/act/probe-superpowers.mjs

import { spawnSync } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const question =
  'Does your context contain the exact phrase "You have superpowers"? Answer YES or NO only.';

for (const off of [false, true]) {
  const env = { ...process.env };
  if (off) env.CURSOR_PLUGIN_ROOT = "disabled-for-test";
  const run = spawnSync(
    "claude",
    ["-p", question, "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--max-budget-usd", "0.3"],
    { cwd: mkdtempSync(join(tmpdir(), "sn-probe-")), env, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  );
  const events = run.stdout.split("\n").filter((l) => l.trim()).map((l) => { try { return JSON.parse(l); } catch { return {}; } });
  const init = events.find((e) => e.type === "system" && e.subtype === "init") ?? {};
  const result = events.find((e) => e.type === "result") ?? {};
  const skills = init.skills ?? [];
  console.log(
    `switch ${off ? "ON " : "OFF"} | answer: ${String(result.result).trim()} | skills: ${skills.length}` +
      ` | has superpowers:brainstorming: ${skills.includes("superpowers:brainstorming")}`,
  );
}
