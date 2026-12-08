#!/usr/bin/env node
// One version everywhere (specs/design/release.md, Versions): every file that records sustau's version agrees, and a
// release tag names it. Also writes a new version into all of them, and prints a version's CHANGELOG section, which
// the release workflow uses as the GitHub Release's notes.
//
//   npm run versions                       check (exit 1 when the files disagree)
//   npm run versions -- --tag v1.2.0       also fail unless the tag is "v" + that version
//   npm run versions -- --set 1.2.0        write 1.2.0 into every file, then check
//   npm run versions -- --notes 1.2.0      print CHANGELOG.md's "## [1.2.0]" section (a pre-release such as
//                                          1.2.0-rc.1 without a section of its own gets [Unreleased])

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const ROOT = new URL("..", import.meta.url).pathname;
const SEMVER = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;
const CRATES = ["sustau", "sustau-core", "sustau-platform"];

const read = (f) => readFileSync(join(ROOT, f), "utf8");
const fail = (msg) => {
  console.error(`versions: ${msg}`);
  process.exit(1);
};
const arg = (name) => {
  const i = process.argv.indexOf(name);
  if (i === -1) return null;
  const v = process.argv[i + 1];
  if (!v || v.startsWith("--")) fail(`${name} needs a value`);
  return v;
};
const esc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

// Each place a version is written: the file, and a pattern whose groups 1 and 3 surround the version (group 2).
// The patterns are textual so --set keeps each file's formatting.
const PLACES = [
  { file: "package.json", re: /^(  "version": ")([^"]*)(")/m },
  { file: "package-lock.json", re: /^(  "version": ")([^"]*)(")/m },
  { file: "package-lock.json", what: 'packages[""]', re: /("packages": \{\s*"": \{[^}]*?"version": ")([^"]*)(")/ },
  { file: "src-tauri/tauri.conf.json", re: /^(  "version": ")([^"]*)(")/m },
  { file: "Cargo.toml", what: "[workspace.package]", re: /(\[workspace\.package\][^[]*?\nversion = ")([^"]*)(")/ },
  ...CRATES.map((c) => ({ file: "Cargo.lock", what: c, re: new RegExp(`(\\nname = "${esc(c)}"\\nversion = ")([^"]*)(")`) })),
];
const label = (p) => (p.what ? `${p.file} ${p.what}` : p.file);

const found = () =>
  PLACES.map((p) => {
    const m = read(p.file).match(p.re);
    if (!m) fail(`no version found in ${label(p)}`);
    return { ...p, version: m[2] };
  });

const set = arg("--set");
if (set !== null) {
  if (!SEMVER.test(set)) fail(`--set needs a version such as 1.2.0 or 1.2.0-rc.1, not ${set}`);
  for (const file of new Set(PLACES.map((p) => p.file))) {
    let text = read(file);
    for (const p of PLACES.filter((p) => p.file === file)) text = text.replace(p.re, `$1${set}$3`);
    writeFileSync(join(ROOT, file), text);
  }
}

const notes = arg("--notes");
if (notes !== null) {
  const lines = read("CHANGELOG.md").split("\n");
  const section = (name) => {
    const start = lines.findIndex((l) => new RegExp(`^## \\[${esc(name)}\\]`).test(l));
    if (start === -1) return null;
    let end = lines.findIndex((l, i) => i > start && (/^## /.test(l) || /^\[[^\]]+\]: /.test(l)));
    if (end === -1) end = lines.length;
    return lines.slice(start + 1, end).join("\n").trim();
  };
  const body = section(notes) ?? (notes.includes("-") ? section("Unreleased") : null);
  if (!body) fail(`CHANGELOG.md has no "## [${notes}]" section with something in it`);
  console.log(body);
  process.exit(0);
}

const all = found();
const versions = [...new Set(all.map((p) => p.version))];
if (versions.length > 1) {
  fail(`the version differs between files:\n${all.map((p) => `  ${p.version.padEnd(14)} ${label(p)}`).join("\n")}`);
}
const [version] = versions;
if (!SEMVER.test(version)) fail(`${version} is not a version such as 1.2.0 or 1.2.0-rc.1`);
const tag = arg("--tag");
if (tag !== null && tag !== `v${version}`) fail(`the tag ${tag} doesn't match the version ${version} (expected v${version})`);
console.log(`versions: ${version} in ${[...new Set(all.map((p) => p.file))].join(", ")}${tag ? `; tag ${tag}` : ""}`);
