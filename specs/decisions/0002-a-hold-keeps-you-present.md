# 0002 · A hold keeps you present

**Status** Accepted · 2026-12-06 · **Applies to** SMP-13, ADB-2…5

## Context

sustau decides you're away after 60 s without keyboard or mouse input, and counts a natural break after a few
minutes away. In a call where you only listen, or while watching a film, there's no input for a long time, yet
you're at the screen. Before this decision, a silent call turned into "away" after 60 s and a "natural break"
after 3 min: the next break came early, and a welcome back greeted you after a meeting.

## Decision

While any enabled hold is on (ignored by *Take breaks anyway* or not), no input doesn't mean away. Once the last
hold ends, time away counts from that moment, not from the last input. A locked screen, sleep and the screensaver
still mean away at once.

In the engine: `present_at` is the last moment a hold was on; working turns away only when
`min(idle, now − present_at) ≥ 60 s`.

## Alternatives

- **Holds only delay breaks; idle rules unchanged**: the original behaviour, with the problems above.
- **Pause time counting during holds**: a meeting would stop counting as screen time, so the break after an
  hour-long call would come late. Screen time is what breaks are for.
- **Only the microphone keeps you present**: simpler, but a film or a full-screen presentation has the same
  problem.

## Consequences

- A call or a film never ends in a welcome back or a natural break.
- Leaving a video playing and walking away counts as screen time until it ends (or the screen locks or sleeps).
  The video setting's *In front* default limits this to the app you were looking at.
