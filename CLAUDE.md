@AGENTS.md

## Claude Code

What's set up in `.claude/` for this repository:

- **Skills**: `spec-change` (a change, spec first), `try-it` (sim, previews, the app driven on a test profile),
  `/release` (a maintainer's release checklist; only when asked).
- **Subagent**: `spec-reviewer`, which reviews a diff against CONTRIBUTING and the specs. Use it before opening a
  pull request.
- **Hooks**: Rust files are formatted after each edit; when a turn ends with changes in the project, the trace (and
  rustfmt and tsc for what changed) must pass. The full `npm run check` is still yours to run before you say a
  change is done.
- **Permissions**: the project's read-only and check commands are allowed in `.claude/settings.json`; put your own
  in `.claude/settings.local.json` (not committed).
