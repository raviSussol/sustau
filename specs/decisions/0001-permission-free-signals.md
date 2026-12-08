# 0001 · Signals that need no permission

**Status** Accepted · 2026-12-06 · **Applies to** SMP-1…6, NOT-4, idle time

## Context

Smart Pause has to know about calls, video, full-screen apps and typing. macOS offers richer sources behind
permission prompts: Accessibility and Input Monitoring (key and mouse events), Screen Recording (window titles,
which would name the video or meeting), the microphone and camera permissions (which apps don't need just to see
whether a device is in use). Each prompt is friction at install, a reason not to trust a small utility, and on an
app without a stable code signature the grant can be lost at every update.

## Decision

Every signal comes from an API that needs no permission:

- microphone and camera in use: CoreAudio and CoreMediaIO "running somewhere" properties, and CoreAudio's
  process objects for which app records;
- video: display-awake power assertions (see [0003](0003-video-from-power-assertions.md));
- full screen: window bounds and owners from `CGWindowListCopyWindowInfo` (no titles);
- apps: `NSWorkspace`;
- idle time and typing: `CGEventSource` seconds since the last event, per event type.

A new signal that needs a permission is a new decision record first.

## Alternatives

- **Accessibility / Input Monitoring for typing**: exact key events. Not needed: "a key in the last 3 s" is all
  SMP-6 asks, and `CGEventSource` answers it per event type without a prompt (checked on macOS 26).
- **Screen Recording for window titles**: would name a meeting or a video page. Too much access for a break timer.
- **Private MediaRemote API for "now playing"**: knows playback state, but private, changing between releases,
  and blind to video in browsers that don't publish it.

## Consequences

- No prompts, so installing and updating stay simple, signed or not.
- Some things can't be told: which app uses the camera; what a display assertion is for beyond its name.
  Reasons are as precise as the sources allow ("Camera in use").
- Heuristics fill the gaps (media words in assertion names, Safari for WebKit processes) and are listed in the
  design's limits.
