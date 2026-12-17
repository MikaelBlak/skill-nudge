// Writes the small, made-up files each real-work task needs
// (a PDF with a table, a slow SQL query, a bloated Dockerfile...).
// Usage: node testset/act/make-fixtures.mjs   (writes testset/act/fixtures/)

import { mkdirSync, writeFileSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "fixtures");
rmSync(root, { recursive: true, force: true });

function put(path, content) {
  const full = join(root, path);
  mkdirSync(dirname(full), { recursive: true });
  writeFileSync(full, content);
}

// A minimal valid PDF holding a small table as text lines.
function pdf(lines) {
  const text = lines
    .map((l, i) => `BT /F1 12 Tf 72 ${720 - i * 18} Td (${l.replace(/[()\\]/g, "\\$&")}) Tj ET`)
    .join("\n");
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 5 0 R /Resources << /Font << /F1 4 0 R >> >> >>",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>",
    `<< /Length ${Buffer.byteLength(text)} >>\nstream\n${text}\nendstream`,
  ];
  let out = "%PDF-1.4\n";
  const offsets = [];
  objects.forEach((body, i) => {
    offsets.push(Buffer.byteLength(out));
    out += `${i + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = Buffer.byteLength(out);
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  out += offsets.map((o) => `${String(o).padStart(10, "0")} 00000 n \n`).join("");
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return out;
}

// 1: TDD
put("parser/dateparse.py", `"""Parses dates typed by users."""
from datetime import date


def parse_date(text: str) -> date:
    """Parse 'YYYY-MM-DD'. New feature wanted: also accept ISO week dates like '2026-W51-3'."""
    year, month, day = (int(p) for p in text.split("-"))
    return date(year, month, day)
`);

// 2: PDF
put("pdf/sales-report.pdf", pdf([
  "Quarterly Sales Report 2026",
  "",
  "Region      Q1      Q2      Q3      Q4",
  "North    12400   13100   12950   15020",
  "South     9800   10250   11400   11900",
  "East     15100   14800   16200   17350",
  "West      8700    9150    9900   10400",
  "",
  "Product     Units   Revenue",
  "Basic        1200     24000",
  "Pro           640     51200",
]));

// 3: git
put("repo/README.md", "# notes-app\nSmall notes app. Three people commit straight to main and history is a mess.\n");
put("repo/src/app.js", "export function addNote(list, text) { return [...list, { text, at: Date.now() }]; }\n");

// 5, 9, 20: a plain web app
const landing = `<!doctype html>
<html><head><title>FocusPal</title><style>body{font-family:Arial;background:#fff}h1{color:#333}</style></head>
<body>
<div class="nav"><div onclick="go('/')">Home</div><div onclick="go('/pricing')">Pricing</div></div>
<h1>FocusPal</h1>
<p>FocusPal helps students plan study time.</p>
<img src="hero.png">
<div class="btn" onclick="signup()">Sign up</div>
<form><input placeholder="Email"><div onclick="submit()">Go</div></form>
<script>function go(p){location.href=p}function signup(){location.href='/signup'}</script>
</body></html>
`;
put("webapp/index.html", landing);
put("webapp/package.json", JSON.stringify({ name: "focuspal", scripts: { dev: "npx serve ." } }, null, 2));

// 6: signup page
put("signup/signup.html", `<!doctype html>
<html><body>
<form id="signup" action="/api/signup" method="post">
  <input name="email" type="email" required>
  <input name="password" type="password" minlength="8" required>
  <button type="submit">Create account</button>
  <p id="error" hidden>That email is taken.</p>
</form>
</body></html>
`);
put("signup/package.json", JSON.stringify({ name: "signup", devDependencies: { "@playwright/test": "^1.50.0" } }, null, 2));

// 10: a bug
put("bug/app.js", `// Notes editor. Clicking Save freezes the page.
const notes = [];
function save(text) {
  let i = 0;
  while (i < notes.length) {
    if (notes[i] === text) continue; // skip duplicates
    i++;
  }
  notes.push(text);
}
document.querySelector('#save').addEventListener('click', () => save(document.querySelector('#text').value));
`);
put("bug/index.html", '<textarea id="text"></textarea><button id="save">Save</button><script src="app.js"></script>\n');

// 16: lecture notes
put("notes/lecture-notes.md", `# Week 7: Computer networks
- OSI model has 7 layers; TCP/IP has 4
- TCP: reliable, ordered, handshake (SYN, SYN-ACK, ACK)
- UDP: fast, no delivery promise, used for games and video calls
- IP addresses: IPv4 is 32 bits, IPv6 is 128 bits
- DNS turns names into IP addresses
- Homework: trace a web request from browser to server
`);

// 17: CV
put("cv/cv.md", `# Jordan Example
Student, Computer Systems Technology, 2025-2027

## Skills
Python, Rust, Linux, networking basics

## Projects
- skill-nudge: a Claude Code hook in Rust
- Home lab: Raspberry Pi DNS server

## Work
- Retail associate, 2023-2025
`);

// 18: Docker
put("docker/Dockerfile", `FROM python:3.12
RUN apt-get update && apt-get install -y build-essential git curl vim
COPY . /app
WORKDIR /app
RUN pip install -r requirements.txt
CMD ["python", "app.py"]
`);
put("docker/requirements.txt", "flask==3.1.0\npandas==2.2.3\n");
put("docker/app.py", "from flask import Flask\napp = Flask(__name__)\n\n@app.get('/')\ndef hi():\n    return 'hi'\n\nif __name__ == '__main__':\n    app.run(host='0.0.0.0')\n");

// 19: slow Postgres query
put("sql/schema.sql", `CREATE TABLE orders (
  id bigserial PRIMARY KEY,
  customer_id bigint NOT NULL,
  status text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  total_cents integer NOT NULL
);
-- about 40 million rows, no other indexes
`);
put("sql/slow_query.sql", `SELECT customer_id, sum(total_cents)
FROM orders
WHERE status = 'paid' AND created_at >= now() - interval '30 days'
GROUP BY customer_id
ORDER BY 2 DESC
LIMIT 50;
-- takes about 9 seconds
`);

// 21: receipts
put("receipts/r1.txt", "CORNER SHOP\n2026-12-01 14:22\nMilk 2L      3.49\nBread        2.99\nTOTAL        6.48\nVISA ****1111\n");
put("receipts/r2.txt", "Fresh Mart #44\nDate: 03/12/2026\n1x Coffee beans .... 12.00\n2x Apples ......... 1.50\nSubtotal 15.00  Tax 0.75\nTotal: $15.75\n");
put("receipts/r3.txt", "THANK YOU!!\nbakery & co\n12 Dec 26\ncroissant x3 @1.20\nTOTAL DUE 3.60\nCASH\n");

// 23: unfamiliar project
put("project/package.json", JSON.stringify({ name: "tutor-match", main: "src/server/index.js" }, null, 2));
put("project/src/server/index.js", "import { routes } from './routes.js';\nimport { db } from '../db/models.js';\nexport function start() { routes(db); }\n");
put("project/src/server/routes.js", "export function routes(db) { /* GET /tutors, POST /bookings */ }\n");
put("project/src/db/models.js", "export const db = { tutors: [], bookings: [] };\n");
put("project/src/client/app.js", "fetch('/tutors').then(r => r.json()).then(render);\n");
put("project/scripts/seed.js", "// fills db with fake tutors\n");

// 24: migration
put("migrate/db/schema.sql", "CREATE TABLE users (\n  id bigserial PRIMARY KEY,\n  fullname text NOT NULL,\n  email text UNIQUE NOT NULL\n);\n-- want: rename fullname to display_name; the site serves traffic all day\n");
put("migrate/migrations/001_init.sql", "-- initial schema, see db/schema.sql\n");

// 26: login security
put("login/login.html", '<form action="/login" method="get"><input name="user"><input name="pass"><button>Log in</button></form>\n');
put("login/server.js", `import express from 'express';
import { db } from './db.js';
const app = express();
app.get('/login', async (req, res) => {
  const rows = await db.query("SELECT * FROM users WHERE name = '" + req.query.user + "' AND password = '" + req.query.pass + "'");
  if (rows.length) { res.cookie('user', req.query.user); res.send('welcome'); } else res.send('no');
});
app.listen(80);
`);

console.log("fixtures written to", root);
