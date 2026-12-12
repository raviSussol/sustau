---
name: release
description: A maintainer's checklist for cutting a sustau release (changelog section, versions, release build, verification record, tag). Only when the person asks for a release.
disable-model-invocation: true
argument-hint: <version>
---

# Release $ARGUMENTS

The rules: `specs/design/release.md`. The steps: `docs/DEVELOPMENT.md#cutting-a-release` (a fix release on a
`release/x.y` branch is described there too). Work through them with the person; stop before each step that
leaves this Mac.

1. **Ready?** `npm run trace -- --release` passes (no v1 criterion still `→ todo`), `main` is green, and the person
   agrees what's in this version.
2. **Branch** `release-$ARGUMENTS` from `main`, with its issue first.
3. **Changelog**: move `[Unreleased]` to `## [$ARGUMENTS] - <today>` with a one-line summary in the person's words,
   and leave an empty `[Unreleased]` above it.
4. **Versions**: `npm run versions -- --set $ARGUMENTS`, then `npm run check`.
5. **Build**: `npm run release:build`. Then `npm run trace -- --record v$ARGUMENTS` writes the verification record.
   The person checks each manual line on that build; you don't tick any. Any `[ ]` left needs a note saying why.
6. **Pull request** with the changelog, versions and record. Ask before pushing.
7. **After the merge**, only when the person says so: `git tag v$ARGUMENTS` on the merged `main`, then
   `git push origin v$ARGUMENTS`. The release workflow makes a draft; the person reads it and publishes it.
