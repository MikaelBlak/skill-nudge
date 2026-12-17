// Shows what Claude did on given cases in every arm (latest row per case).
// Usage: node testset/act/inspect.mjs 15 16

import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const ids = process.argv.slice(2).map(Number);
for (const id of ids) {
  for (const arm of ["native", "remind", "nudge"]) {
    const file = join(here, `results-${arm}.jsonl`);
    if (!existsSync(file)) continue;
    const rows = readFileSync(file, "utf8").trim().split("\n").map((l) => JSON.parse(l)).filter((r) => r.id === id);
    const r = rows.at(-1);
    if (!r) continue;
    const verdict = r.pass ? "PASS" : "FAIL";
    const skills = r.skills.join(",") || "none";
    const tools = r.tools.join(">") || "-";
    console.log(`#${id} ${arm.padEnd(6)} ${verdict} skills=${skills} tools=${tools} $${(r.cost ?? 0).toFixed(2)}`);
  }
}
