// Compares the real-work arms (native / remind / nudge) case by case.
// Usage: node testset/act/compare-arms.mjs

import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
// "-plain" arms ran without superpowers' start message (typical-user setup).
const arms = ["native", "remind", "nudge", "native-plain", "remind-plain", "nudge-plain"].filter((a) =>
  existsSync(join(here, `results-${a}.jsonl`)),
);
const data = Object.fromEntries(
  arms.map((a) => [
    a,
    Object.fromEntries(
      readFileSync(join(here, `results-${a}.jsonl`), "utf8").trim().split("\n").map((l) => {
        const r = JSON.parse(l);
        return [r.id, r];
      }),
    ),
  ]),
);
const ids = [...new Set(arms.flatMap((a) => Object.keys(data[a]).map(Number)))].sort((x, y) => x - y);

// Per case: show every case where the arms disagree or any arm failed.
console.log(`case  kind        ${arms.map((a) => a.padEnd(26)).join("")}want`);
for (const id of ids) {
  const rows = arms.map((a) => data[a][id]);
  if (rows.every((r) => r?.pass)) continue;
  const cells = rows.map((r) => {
    if (!r) return "(missing)".padEnd(26);
    const got = r.skills.join(",") || "none";
    return `${r.pass ? "PASS" : "FAIL"} ${got}`.slice(0, 25).padEnd(26);
  });
  const kind = rows.find(Boolean)?.kind ?? "";
  const want = rows.find(Boolean)?.expect.join("|") || "none";
  console.log(`#${String(id).padEnd(4)} ${kind.padEnd(11)} ${cells.join("")}${want}`);
}

// Totals per arm and per kind.
console.log("\narm           total   direct  paraphr none    before-work  hook-seen  errors  cost");
for (const a of arms) {
  const rs = Object.values(data[a]);
  const by = (k) => {
    const set = rs.filter((r) => r.kind === k);
    return `${set.filter((r) => r.pass).length}/${set.length}`.padEnd(8);
  };
  const loaded = rs.filter((r) => r.skills.length > 0);
  const before = `${loaded.filter((r) => r.loadedBeforeWork).length}/${loaded.length}`;
  const hook = `${rs.filter((r) => r.hookSeen).length}/${rs.length}`;
  const errors = rs.filter((r) => r.exit !== 0 || r.error).length;
  const cost = rs.reduce((s, r) => s + (r.cost ?? 0), 0);
  console.log(
    `${a.padEnd(13)} ${`${rs.filter((r) => r.pass).length}/${rs.length}`.padEnd(7)} ${by("direct")}${by("paraphrase")}${by("none")}${before.padEnd(13)}${hook.padEnd(11)}${String(errors).padEnd(8)}$${cost.toFixed(2)}`,
  );
}
