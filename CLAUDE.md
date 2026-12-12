@AGENTS.md

## Claude Code

Every rule is in `AGENTS.md` and the skills in `.agents/skills/`; what's here only automates them.

- **Skills**: `.claude/skills` is a link to `.agents/skills` (`spec-change`, `try-it`, `review`, `release`), so
  every assistant uses the same ones.
- **Subagent**: `spec-reviewer` runs the `review` skill in its own context. Use it before opening a pull request.
- **Hooks**: Rust files are formatted after each edit; when a turn ends with changes in the project, the trace (and
  rustfmt and tsc for what changed) must pass. The full `npm run check` is still yours to run before you say a
  change is done.
- **Permissions**: the project's read-only and check commands are allowed in `.claude/settings.json`; put your own
  in `.claude/settings.local.json` (not committed). A `CLAUDE.local.md` of your own needs `@AGENTS.md` too.
