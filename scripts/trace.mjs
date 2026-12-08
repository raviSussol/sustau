#!/usr/bin/env node
// Requirement tracing (specs/README.md): every requirement in specs/product/ is well formed, every acceptance
// criterion names a test that exists and says which criterion it proves, is a manual check, or is still to build;
// every requirement ID mentioned in code or design is defined somewhere; verification records name real criteria.
//
//   npm run trace                       check (exit 1 on a problem)
//   npm run trace -- --manual           print the manual checks, a hands-on checklist
//   npm run trace -- --todo             print the criteria still to build
//   npm run trace -- --record <name>    write specs/verification/<name>.md, a record to fill in by hand
//   npm run trace -- --release          also fail while a v1 criterion is still to build

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const ROOT = new URL("..", import.meta.url).pathname;
const PRODUCT = join(ROOT, "specs/product");
const SCOPES = new Set(["v1", "v1.x", "later", "Dropped"]);
const ID = String.raw`[A-Z]{2,4}-\d+[a-z]?`;

const problems = [];
const read = (f) => readFileSync(join(ROOT, f), "utf8");

// ── requirements in specs/product ─────────────────────────────────────────────────────────────────────
const reqs = [];
for (const file of readdirSync(PRODUCT).filter((f) => f.endsWith(".md")).sort()) {
  const rel = `specs/product/${file}`;
  let cur = null;
  read(rel).split("\n").forEach((line, i) => {
    const head = line.match(new RegExp(`^### (${ID}) · (.+)$`));
    if (head) {
      cur = { id: head[1], title: head[2], file: rel, line: i + 1, scope: null, acs: [] };
      reqs.push(cur);
      return;
    }
    if (/^#{1,3} /.test(line)) {
      if (/^### /.test(line)) problems.push(`${rel}:${i + 1}: a requirement heading is "### ID · Title": ${line}`);
      cur = null;
      return;
    }
    if (!cur) return;
    const scope = line.match(/^\*\*Scope\*\* ([^\s·]+)/);
    if (scope) cur.scope = scope[1];
    const ac = line.match(/^- \*\*(AC\d+)\*\* (.+)$/);
    if (ac) {
      const test = ac[2].match(/→ test `([^`]+?)::([^`]+)`\s*$/);
      const manual = /→ manual\s*$/.test(ac[2]);
      const todo = /→ todo\s*$/.test(ac[2]);
      const text = ac[2].replace(/\s*→.*$/, "");
      cur.acs.push({ ac: ac[1], text, test: test && { file: test[1], fn: test[2] }, manual, todo, line: i + 1 });
      if (!test && !manual && !todo) {
        problems.push(`${rel}:${i + 1}: ${cur.id} ${ac[1]} ends with none of → test \`file::fn\`, → manual, → todo`);
      }
    }
  });
}

const defined = new Map();
for (const r of reqs) {
  if (defined.has(r.id)) problems.push(`${r.file}:${r.line}: ${r.id} is defined twice (also ${defined.get(r.id)})`);
  defined.set(r.id, `${r.file}:${r.line}`);
  if (!SCOPES.has(r.scope)) problems.push(`${r.file}:${r.line}: ${r.id} needs **Scope** one of ${[...SCOPES].join(", ")}`);
  if (r.scope === "v1" && r.acs.length === 0) problems.push(`${r.file}:${r.line}: ${r.id} is v1 but has no acceptance criteria`);
}

// ── tests named by acceptance criteria exist and say what they prove ─────────────────────────────────
// A test names the criteria it proves just above it or in its body (`/// Proves SMP-1 AC1, AC2; SMP-3 AC1.`), so reading
// a test tells you which requirement it's for, and renaming a criterion away from its test is caught.
// Rust: `file.rs::fn_name`, a `#[test] fn`. TypeScript (Vitest): `file.test.tsx::its title`, a `test("its title", …)`
// or `it("its title", …)` in that file, matched exactly.
const sources = new Map();
const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
function testFn(file, fn) {
  if (!sources.has(file)) sources.set(file, read(file).split("\n"));
  const lines = sources.get(file);
  const ts = /\.tsx?$/.test(file);
  const head = ts
    ? new RegExp(`^\\s*(?:test|it)(?:\\.\\w+)?\\(\\s*(["'\`])${escape(fn)}\\1\\s*,`)
    : new RegExp(`^\\s*(?:pub\\s+)?(?:async\\s+)?fn ${fn}\\s*\\(`);
  const at = lines.findIndex((l) => head.test(l));
  if (at < 0) return null;
  let start = at;
  while (start > 0 && /^\s*(#\[|\/\/)/.test(lines[start - 1])) start--;
  if (!ts && !lines.slice(start, at).some((l) => /#\[test\]/.test(l))) return null;
  let end = at;
  let depth = 0;
  for (let j = at; j < lines.length; j++) {
    depth += (lines[j].match(/\{/g) || []).length - (lines[j].match(/\}/g) || []).length;
    end = j;
    if (j > at && depth <= 0) break;
  }
  return lines.slice(start, end + 1).join("\n");
}
for (const r of reqs) {
  for (const a of r.acs.filter((a) => a.test)) {
    const { file, fn } = a.test;
    if (!existsSync(join(ROOT, file))) {
      problems.push(`${r.file}:${a.line}: ${r.id} ${a.ac}: no file ${file}`);
      continue;
    }
    const body = testFn(file, fn);
    if (body === null) {
      const what = /\.tsx?$/.test(file) ? `test("${fn}")` : `#[test] fn ${fn}`;
      problems.push(`${r.file}:${a.line}: ${r.id} ${a.ac}: no ${what} in ${file}`);
    } else if (!new RegExp(`\\b${r.id} (?:AC\\d+, )*${a.ac}\\b`).test(body)) {
      problems.push(`${file}: ${fn} proves ${r.id} ${a.ac} (${r.file}:${a.line}) but doesn't say so (\`/// Proves ${r.id} ${a.ac}.\`)`);
    }
  }
}

// ── every ID mentioned in code and design is defined ─────────────────────────────────────────────────
const prefixes = new Set([...defined.keys()].map((id) => id.split("-")[0]));
const mention = new RegExp(`\\b(${[...prefixes].join("|")})-\\d+[a-z]?\\b`, "g");
const files = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "crates", "src-tauri", "src", "specs/design", "specs/decisions"], { cwd: ROOT, encoding: "utf8" })
  .split("\n")
  .filter((f) => /\.(rs|swift|ts|tsx|css|md)$/.test(f) && existsSync(join(ROOT, f)));
const used = new Set();
for (const f of files) {
  read(f).split("\n").forEach((line, i) => {
    for (const m of line.matchAll(mention)) {
      if (!f.startsWith("specs/")) used.add(m[0]);
      if (!defined.has(m[0])) problems.push(`${f}:${i + 1}: ${m[0]} isn't a defined requirement`);
    }
  });
}

// ── verification records name real criteria ──────────────────────────────────────────────────────────
const VERIFY = join(ROOT, "specs/verification");
const acKey = new Set(reqs.flatMap((r) => r.acs.map((a) => `${r.id} ${a.ac}`)));
if (existsSync(VERIFY)) {
  for (const file of readdirSync(VERIFY).filter((f) => f.endsWith(".md") && f !== "README.md")) {
    read(`specs/verification/${file}`).split("\n").forEach((line, i) => {
      const m = line.match(new RegExp(`^- \\[[ xX~]\\] \\*\\*(${ID}) (AC\\d+)\\*\\*`));
      if (m && !acKey.has(`${m[1]} ${m[2]}`)) {
        problems.push(`specs/verification/${file}:${i + 1}: ${m[1]} ${m[2]} isn't an acceptance criterion (any more)`);
      }
    });
  }
}

// ── report ───────────────────────────────────────────────────────────────────────────────────────────
const arg = (name) => {
  const i = process.argv.indexOf(name);
  return i < 0 ? null : (process.argv[i + 1] ?? "");
};
const list = (pick, mark) => {
  for (const r of reqs) {
    const acs = r.acs.filter(pick);
    if (acs.length === 0) continue;
    console.log(`\n${r.id} · ${r.title}  (${r.file})`);
    for (const a of acs) console.log(`  ${mark} ${a.ac} ${a.text}`);
  }
};
if (process.argv.includes("--manual")) {
  list((a) => a.manual, "[ ]");
  process.exit(0);
}
if (process.argv.includes("--todo")) {
  list((a) => a.todo, "·");
  process.exit(0);
}
const record = arg("--record");
if (record !== null) {
  if (!/^[\w.-]+$/.test(record)) {
    console.error("trace: --record needs a name such as v1.0-dogfood");
    process.exit(1);
  }
  const out = join(VERIFY, `${record}.md`);
  if (existsSync(out)) {
    console.error(`trace: specs/verification/${record}.md already exists`);
    process.exit(1);
  }
  const sha = execFileSync("git", ["rev-parse", "--short", "HEAD"], { cwd: ROOT, encoding: "utf8" }).trim();
  const version = JSON.parse(read("package.json")).version;
  const body = [
    `# Verification: ${record}`,
    "",
    `**Build** ${version} (${sha}) · **macOS** · **Displays** · **Checked by** · **Date**`,
    "",
    "Every manual acceptance criterion, checked by hand on this build ([how](README.md)). Mark each `[x]` passed,",
    "`[~]` passed with a note, or leave it `[ ]`; a failure gets a note and an issue.",
  ];
  for (const r of reqs.filter((r) => r.scope === "v1")) {
    const acs = r.acs.filter((a) => a.manual);
    if (acs.length === 0) continue;
    body.push("", `## ${r.id} · ${r.title}`, "");
    for (const a of acs) body.push(`- [ ] **${r.id} ${a.ac}** ${a.text}`);
  }
  writeFileSync(out, `${body.join("\n")}\n`);
  console.log(`trace: wrote specs/verification/${record}.md`);
  process.exit(0);
}

const acs = reqs.flatMap((r) => r.acs);
const v1 = reqs.filter((r) => r.scope === "v1");
const todo = v1.flatMap((r) => r.acs.filter((a) => a.todo).map((a) => `${r.id} ${a.ac}`));
const unmentioned = v1.filter((r) => !used.has(r.id)).map((r) => r.id);
console.log(
  `trace: ${reqs.length} requirements in specs/product (${v1.length} v1), ${acs.length} acceptance criteria ` +
    `(${acs.filter((a) => a.test).length} tests, ${acs.filter((a) => a.manual).length} manual, ` +
    `${acs.filter((a) => a.todo).length} to build)`,
);
if (unmentioned.length) console.log(`trace: v1 requirements no code mentions (fine if a test proves them): ${unmentioned.join(", ")}`);
if (process.argv.includes("--release") && todo.length) {
  problems.push(`still to build before a release: ${todo.join(", ")} (npm run trace -- --todo)`);
}
if (problems.length) {
  for (const p of problems) console.error(`trace: ${p}`);
  process.exit(1);
}
