#!/usr/bin/env node
// PostToolUse (Edit|Write): format a Rust file the agent just changed, with the project's rustfmt.toml.
// Quiet on success; a file rustfmt can't parse is left alone (the compiler will say why).
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

let file;
try {
  file = JSON.parse(readFileSync(0, "utf8"))?.tool_input?.file_path;
} catch {
  process.exit(0);
}
if (!file || !file.endsWith(".rs")) process.exit(0);

try {
  execFileSync("rustfmt", ["--edition", "2024", file], { stdio: "ignore" });
} catch {
  // Not installed or not parseable: nothing to do here.
}
