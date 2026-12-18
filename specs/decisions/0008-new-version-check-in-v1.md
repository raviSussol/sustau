# 0008 · A new-version check in v1.0

**Status** Accepted · 2026-12-09 · **Applies to** NFR-3, APP-14, APP-10 · **Partly supersedes**
[0006](0006-no-updater-in-v1.md): there's still no updater in v1.0 · The updater: [0010](0010-in-app-updates.md)

## Context

v1.0.0 is what people will run until they update by hand. Someone who doesn't watch the repository never hears
about 1.1, including the release that brings the updater (APP-10), so they'd stay on 1.0 without knowing better.
[ADR 0006](0006-no-updater-in-v1.md) turned down a check-only option as "still network use and a feed to publish".
The feed isn't needed: GitHub's API already says which published release is the latest
(`/repos/<owner>/<repo>/releases/latest`, which leaves out drafts and pre-releases). A release is published by hand
after it's checked ([release](../design/release.md)), so a check sees only what has been published.

## Decision

- **v1.0 checks for a new version, and only tells.** Once a day sustau asks `api.github.com` for the latest release
  of `raviSussol/sustau`. If it's newer than the running version, a toast says so once, and *What's new* opens the
  release's page in the browser. Nothing is downloaded or installed (APP-14).
- **On by default, with a switch** (Settings › General › *Check for updates*), and *Check for Updates…* by hand,
  which works with the switch off.
- **The request carries nothing but sustau's version**, in its `User-Agent`: no IDs, cookies, account or settings.
  It's made by macOS's own networking (`URLSession`) in the native layer; the rules (when it's due, what's newer,
  what's been told) are decided in `sustau-core`.
- **The updater stays v1.x** (APP-10), built on this check and its setting. ADR 0006 still holds for it.

## Alternatives

- **Watch → Releases only** (ADR 0006): no network use at all, but only people with a GitHub account who think of
  it hear about new versions. It stays as an option in the README and the user guide.
- **The full updater now** (APP-10): updates would install themselves, but it brings an update signing key, a signed
  feed and an update path to test into the first release. Unchanged from ADR 0006.
- **A check that's off by default**: the people who most need it, those who never open Settings, would never hear.

## Consequences

- The privacy promise narrows, and says so (NFR-3): one disclosed request a day to `api.github.com`, carrying only
  the version, that can be turned off. A network monitor shows exactly that, and nothing with the switch off.
- GitHub sees the request: the IP address and the version, like any download from the Releases page.
- No new dependency or permission: outgoing HTTPS needs none for an app that isn't sandboxed.
- Each new version is still downloaded and opened by hand, past macOS's warning for downloaded apps, until the updater.
