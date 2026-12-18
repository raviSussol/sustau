# 0006 · No updater in v1.0

**Status** Accepted · 2026-12-07, partly superseded by [0008](0008-new-version-check-in-v1.md) (a check that only
tells, in v1.0; still no updater) and [0010](0010-in-app-updates.md) (the updater) · **Applies to** NFR-3, APP-10

## Context

Once colleagues run sustau, new versions have to reach them. An in-app updater does that by itself, but it means
network use in an app that has promised none, an update signing key that must never be lost, a signed feed
published with every release, and an update path that has to be tested and can strand people on a bad version.
v1.0 goes to a few people who can be told about a release directly.

## Decision

- **No updater in v1.0.** sustau makes no network connections (NFR-3).
- New versions are published on the project's GitHub Releases page as a `.dmg`. People get them from there; GitHub's
  *Watch → Releases* tells them when one is out. The user guide says how.
- Updates in the app (APP-10) stay specified, scoped v1.x.

## Alternatives

- **A daily check, on by default, with a switch**: fixes reach people by themselves, but brings all the costs above
  into the first release, when releases are most frequent.
- **A check only, linking to the Releases page**: still network use and a feed to publish, for little less work.

## Consequences

- The privacy promise stays simple: nothing on the network, which anyone can check with a network monitor.
- Each version downloaded by hand has to be opened past macOS's warning for downloaded apps again.
- **Revisit** when sustau has users who can't be told about a release directly, when releases come often enough that
  people fall behind, or when reopening each new download proves annoying. An updater can arrive in any release;
  from then on updates install themselves, and only that one version is downloaded by hand.
