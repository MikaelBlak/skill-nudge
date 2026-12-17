// Compares the native baseline with skill-nudge, case by case.
// Usage: node testset/compare.mjs <baseline.jsonl> <skill-nudge eval --verbose output>

import { readFileSync } from "node:fs";

const [nativePath, nudgePath] = process.argv.slice(2);
const native = readFileSync(nativePath, "utf8").trim().split("\n").map((l) => JSON.parse(l));
const nudge = {};
// Strip a BOM: PowerShell's Out-File adds one, and it would hide case #1.
for (const line of readFileSync(nudgePath, "utf8").replace(/^﻿/, "").split("\n")) {
  const m = line.match(/^(PASS|FAIL) #(\d+)/);
  if (m) nudge[Number(m[2])] = m[1] === "PASS";
}

const byKind = {};
const overlap = { both: 0, onlyNative: 0, onlyNudge: 0, neither: 0 };
let cost = 0;
for (const n of native) {
  const s = nudge[n.id] ?? false;
  cost += n.cost ?? 0;
  const k = (byKind[n.kind] ??= { native: 0, nudge: 0, total: 0 });
  k.total += 1;
  k.native += n.pass ? 1 : 0;
  k.nudge += s ? 1 : 0;
  if (n.pass && s) overlap.both += 1;
  else if (n.pass) overlap.onlyNative += 1;
  else if (s) overlap.onlyNudge += 1;
  else overlap.neither += 1;
  if (!n.pass || !s) {
    const called = n.skills.join(",") || "none";
    console.log(`#${String(n.id).padEnd(3)} ${n.kind.padEnd(10)} native ${n.pass ? "PASS" : "FAIL"} (${called})  nudge ${s ? "PASS" : "FAIL"}  want ${n.expect.join("|") || "none"}`);
  }
}

console.log("\nkind         native  nudge");
for (const [kind, v] of Object.entries(byKind)) {
  console.log(`${kind.padEnd(12)} ${v.native}/${v.total}    ${v.nudge}/${v.total}`);
}
const nTotal = native.filter((n) => n.pass).length;
const sTotal = native.filter((n) => nudge[n.id]).length;
console.log(`total        ${nTotal}/${native.length}   ${sTotal}/${native.length}`);
console.log(`both ${overlap.both}, only native ${overlap.onlyNative}, only nudge ${overlap.onlyNudge}, neither ${overlap.neither}`);
console.log(`native cost $${cost.toFixed(2)}`);
