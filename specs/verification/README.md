# Verification records

Evidence that a build does what the specs say, for the parts a test can't reach. One file per build checked: a
release, or a dogfooding pass.

- `npm run trace -- --record <name>` writes `<name>.md` here: every manual acceptance criterion of a v1
  requirement, as a checklist, with the build's version and commit.
- Fill in the header (macOS version, displays, who, when) and check each line on that build: `[x]` passed, `[~]`
  passed with a note, `[ ]` not checked (with a note saying why) or failed. A failure gets a note and an issue.
- A record is never edited for a later build; make a new one. `npm run trace` warns when a record names a criterion
  that no longer exists.
- A release needs a record for its build with no unexplained `[ ]`: a line not checked says why in a note
  ([release](../design/release.md#before-a-release)).
