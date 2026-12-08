# 0003 · Video from display-awake power assertions

**Status** Accepted · 2026-12-06 · **Applies to** SMP-3, NOT-4

## Context

SMP-3 holds breaks while video plays. macOS has no public "video is playing" signal. Players and browsers keep
the display awake while they play, through power assertions that any process can list without a permission.

## Decision

An app is playing video when it, or a process it owns, holds a display-awake assertion
(`PreventUserIdleDisplaySleep`, or its old name `NoDisplaySleepAssertion`) whose name contains a media word:
video, media, tv, player, playback or playing. sustau's own assertion and `caffeinate` don't count. The assertion
is attributed to the process it was made on behalf of, else its holder, named by its outermost app. Polled every
5 s. By default only the app in front counts (*In front*); *Any app* is a setting.

Seen on macOS 26: Safari "com.apple.WebCore: HTMLMediaElement playback" (made for Safari's WebContent process),
Chrome "Video Wake Lock", Firefox "video-playing".

## Alternatives

- **Private MediaRemote "now playing"**: private and unstable; browsers don't always publish to it.
- **Window titles** (YouTube, Netflix…): need Screen Recording ([0001](0001-permission-free-signals.md)).
- **Any display-awake assertion**: would also hold for presentation tools, `caffeinate` and keep-awake apps that
  aren't video.
- **Audio output in use**: music would hold breaks too.

## Consequences

- Works in Safari, Chrome and Firefox and most players without a prompt.
- A player that names its assertion without a media word doesn't hold (full screen still does). New words are a
  core change with a test.
- Keep-awake tools show up in the same list, which is how NOT-4 finds `caffeinate`.
