#!/usr/bin/env node
// Third-party notices: THIRD_PARTY_NOTICES.md lists everything built into the app that someone else wrote, with
// their licence texts, which the app carries (specs/design/release.md, Build and delivery). That is the Rust crates
// linked into the macOS app (normal dependencies from Cargo.lock, not build tools, proc macros or dev dependencies)
// and the npm packages bundled into its interface, the fonts among them (package-lock.json, not dev dependencies).
//
//   npm run notices                 write THIRD_PARTY_NOTICES.md
//   npm run notices -- --check      fail when it isn't current (npm run check runs this)
//
// Licence files come from each package's own source (Cargo's registry, node_modules), so it runs after a build or
// `cargo fetch` and `npm install`. A package that names its licence but ships no file gets the standard text from
// scripts/licenses/ (Apache-2.0 from LICENSE).

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const ROOT = new URL("..", import.meta.url).pathname;
const OUT = "THIRD_PARTY_NOTICES.md";
const TARGET = "aarch64-apple-darwin"; // the release build's only target (ADR 0007)
const APP_CRATE = "sustau";

const read = (f) => readFileSync(join(ROOT, f), "utf8");
const fail = (msg) => {
  console.error(`notices: ${msg}`);
  process.exit(1);
};

// A package's licence and notice files: LICENSE, LICENSE-MIT, LICENCE.txt, COPYING, NOTICE…
const LICENCE_FILE = /^(licen[cs]e|copying|notice|copyright)([-_.].*)?$/i;
const NOT_TEXT = /\.(spdx|json|toml|rs|js|ts|html)$/i;
const licenceFiles = (dir) =>
  readdirSync(dir)
    .filter((f) => LICENCE_FILE.test(f) && !NOT_TEXT.test(f) && statSync(join(dir, f)).isFile())
    .sort()
    .map((f) => ({ file: f, text: readFileSync(join(dir, f), "utf8") }));

// Standard texts for a package without its own file. Apache-2.0 first: it names no copyright holder to fill in.
const TEMPLATES = {
  "Apache-2.0": () => read("LICENSE"),
  MIT: (holder) => read("scripts/licenses/MIT.txt").replace("{{copyright}}", holder),
  "MPL-2.0": () => read("scripts/licenses/MPL-2.0.txt"),
  "BSD-3-Clause": (holder) => read("scripts/licenses/BSD-3-Clause.txt").replace("{{copyright}}", holder),
};
const standardText = (name, expr, authors) => {
  // Simple SPDX expressions only: "A OR B OR C" (also the old "A/B"), or "A AND B" (all of them).
  const all = /\bAND\b/.test(expr);
  const ids = expr.replace(/[()]/g, "").split(all ? /\s+AND\s+/ : /\s+OR\s+|\//).map((s) => s.trim());
  const pick = all ? ids : [Object.keys(TEMPLATES).find((t) => ids.includes(t))].filter(Boolean);
  if (!pick.length || pick.some((id) => !TEMPLATES[id])) {
    fail(`${name} ships no licence file and has no standard text for "${expr}": add one to scripts/licenses/`);
  }
  const holder = authors.length ? authors.map((a) => a.replace(/\s*<[^>]*>/, "")).join(", ") : `the ${name} authors`;
  return pick.map((id) => ({ file: `standard ${id} text; no file in the package`, text: TEMPLATES[id](holder) }));
};

// ── Rust: the crates linked into the app ───────────────────────────────────────────────────────────────
const meta = JSON.parse(
  execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET], {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  }),
);
const pkgs = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const app = meta.packages.find((p) => p.name === APP_CRATE && p.source === null);
if (!app) fail(`no ${APP_CRATE} crate in the workspace`);
const isProcMacro = (p) => p.targets.some((t) => t.kind.includes("proc-macro"));
const linked = new Set();
const queue = [app.id];
while (queue.length) {
  const id = queue.shift();
  for (const dep of nodes.get(id).deps) {
    if (!dep.dep_kinds.some((k) => k.kind === null)) continue; // build and dev dependencies aren't linked
    const p = pkgs.get(dep.pkg);
    if (linked.has(p.id) || isProcMacro(p)) continue; // a proc macro runs at build time; its deps are host-only
    linked.add(p.id);
    queue.push(p.id);
  }
}
const crates = [...linked]
  .map((id) => pkgs.get(id))
  .filter((p) => p.source !== null) // the workspace's own crates
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version))
  .map((p) => {
    const files = licenceFiles(dirname(p.manifest_path));
    return {
      name: p.name,
      version: p.version,
      licence: p.license ?? fail(`${p.name} ${p.version} names no licence`),
      link: p.repository ?? p.homepage ?? `https://crates.io/crates/${p.name}`,
      files: files.length ? files : standardText(p.name, p.license, p.authors),
    };
  });

// ── npm: the packages bundled into the interface ───────────────────────────────────────────────────────
const lock = JSON.parse(read("package-lock.json")).packages;
const npm = Object.entries(lock)
  .filter(([path, p]) => path.startsWith("node_modules/") && !p.dev && !p.devOptional)
  .map(([path, p]) => {
    const name = path.replace(/^.*node_modules\//, "");
    const dir = join(ROOT, path);
    if (!existsSync(dir)) fail(`${name} isn't installed: run npm install`);
    const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
    const repo = typeof pkg.repository === "string" ? pkg.repository : pkg.repository?.url;
    const files = licenceFiles(dir);
    if (!files.length) fail(`${name} ships no licence file`);
    return {
      name,
      version: p.version,
      licence: p.license ?? fail(`${name} names no licence`),
      link: (repo ?? pkg.homepage ?? `https://www.npmjs.com/package/${name}`)
        .replace(/^git\+/, "")
        .replace(/\.git$/, ""),
      files,
    };
  })
  .sort((a, b) => a.name.localeCompare(b.name));

// ── THIRD_PARTY_NOTICES.md ─────────────────────────────────────────────────────────────────────────────
// Each distinct text once, with who it's for. Texts that differ only in spacing or line wrapping count as one.
const tidy = (t) => `${t.replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").replace(/^\n+|\n+$/g, "")}\n`;
// A file that is the Apache License 2.0 (from its header to the end of its terms) counts as the official text in
// LICENSE: for the app that's what the licence asks for, a copy of it (and any NOTICE file, kept as its own text).
// A file holding another licence as well keeps its own text.
const APACHE = /^\s*Apache License\s+Version 2\.0, January 2004\b[\s\S]*END OF TERMS AND CONDITIONS/;
const canonical = (t) => (APACHE.test(t) ? read("LICENSE") : t);
const keyOf = (t) => createHash("sha256").update(canonical(t).replace(/\s+/g, " ").trim()).digest("hex");
const texts = new Map();
for (const p of [...npm, ...crates]) {
  for (const f of p.files) {
    const key = keyOf(f.text);
    if (!texts.has(key)) texts.set(key, { text: tidy(canonical(f.text)), users: [] });
    texts.get(key).users.push(`${p.name} ${p.version} (${f.file})`);
  }
}
const numbered = [...texts.values()];
const number = new Map([...texts.keys()].map((k, i) => [k, i + 1]));
const refs = (p) => [...new Set(p.files.map((f) => number.get(keyOf(f.text))))].map((n) => `[${n}](#text-${n})`);
const table = (list, what) => [
  `| ${what} | Version | Licence | Texts |`,
  "|---|---|---|---|",
  ...list.map((p) => `| [${p.name}](${p.link}) | ${p.version} | ${p.licence} | ${refs(p).join(" ")} |`),
];
const fence = "````";
for (const t of numbered) if (t.text.includes(fence)) fail("a licence text contains ````: change the fence");

const sqlite = crates.some((c) => c.name === "libsqlite3-sys");
const out = [
  "# Third-party notices",
  "",
  "sustau is licensed under the Apache License 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). It's built with the",
  "software and fonts below, each under its own licence. Their licence texts follow the lists, each once.",
  "",
  "Generated by `npm run notices` ([scripts/notices.mjs](scripts/notices.mjs)) from `Cargo.lock` and",
  "`package-lock.json`; don't edit it by hand. The app carries a copy in `sustau.app/Contents/Resources/`.",
  "",
  `## Interface and fonts (npm, ${npm.length})`,
  "",
  ...table(npm, "Package"),
  "",
  `## Rust crates linked into the app (${crates.length})`,
  "",
  ...table(crates, "Crate"),
  ...(sqlite
    ? [
        "",
        "`libsqlite3-sys` builds SQLite into the app; SQLite itself is in the public domain",
        "(https://sqlite.org/copyright.html).",
      ]
    : []),
  "",
  "## Licence texts",
  ...numbered.flatMap((t, i) => [
    "",
    `### <a id="text-${i + 1}"></a>Text ${i + 1}`,
    "",
    `For: ${t.users.join(", ")}.`,
    "",
    `${fence}text`,
    t.text.trimEnd(),
    fence,
  ]),
  "",
].join("\n");

const counts = `${npm.length} npm packages, ${crates.length} crates, ${numbered.length} texts`;
if (process.argv.includes("--check")) {
  const current = existsSync(join(ROOT, OUT)) ? read(OUT) : "";
  if (current !== out) fail(`${OUT} isn't current: run npm run notices and commit it`);
  console.log(`notices: ${OUT} is current (${counts})`);
} else {
  writeFileSync(join(ROOT, OUT), out);
  console.log(`notices: wrote ${OUT} (${counts})`);
}
