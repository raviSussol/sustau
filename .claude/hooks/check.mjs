#!/usr/bin/env node
// Stop: when the working tree has changes in the project, run the quick checks before the agent finishes: the
// requirement trace, rustfmt if Rust changed, tsc if TypeScript changed (each well under a second). On a failure
// exit 2, which hands the output back to the agent to fix. The full `npm run check` stays the agent's job.
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";

let input = {};
try {
  input = JSON.parse(readFileSync(0, "utf8"));
} catch {}
if (input.stop_hook_active) process.exit(0); // already sent back once: don't loop

const root = process.env.CLAUDE_PROJECT_DIR || process.cwd();
let changed;
try {
  changed = execFileSync("git", ["status", "--porcelain", "--untracked-files=all"], { cwd: root, encoding: "utf8" })
    .split("\n")
    .filter(Boolean)
    .map((line) => line.slice(3).split(" -> ").pop());
} catch {
  process.exit(0); // not a git checkout
}

const project = /^(specs|crates|src|src-tauri|locales|scripts)\//;
const relevant = changed.filter((f) => project.test(f));
if (relevant.length === 0) process.exit(0);

const checks = [["requirement trace", "node", ["scripts/trace.mjs"]]];
if (relevant.some((f) => f.endsWith(".rs"))) checks.push(["rustfmt", "cargo", ["fmt", "--all", "--check"]]);
if (relevant.some((f) => /\.tsx?$/.test(f))) checks.push(["TypeScript", "npx", ["--no-install", "tsc", "--noEmit", "-p", "."]]);

const failed = [];
for (const [name, cmd, args] of checks) {
  const r = spawnSync(cmd, args, { cwd: root, encoding: "utf8" });
  if (r.error) continue; // tool missing: leave it to npm run check
  if (r.status !== 0) failed.push(`── ${name} failed ──\n${(r.stdout + r.stderr).trim()}`);
}
if (failed.length) {
  process.stderr.write(`Quick checks failed on the changed files; fix these before finishing:\n\n${failed.join("\n\n")}\n`);
  process.exit(2);
}
