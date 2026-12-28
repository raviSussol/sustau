# 0011 · Strict has no snooze

**Status** Accepted · 2026-12-28 · **Applies to** DSC-1, DSC-2, DSC-3

## Context

Strict took Skip away but kept Snooze, within the limits (DSC-2). With the default limits each break could be put off
twice, by up to 15 minutes a time, and since a limit of 0 means *no limit*, Strict could be snoozed without end. No
setting meant "no snoozes". People who chose Strict expected the break to come and stay (issue #53).

## Decision

In Strict no rhythm break can be snoozed, during it or before it, from any surface. The engine refuses, as it does
Skip. The ways left are deliberate: *Pause* before a break, *End break* on a long one once its share has passed
(DSC-6, which can be set to never), or a different strictness.

## Alternatives

- **No snooze on the break screen, limited snoozes from the heads-up**: room to finish a thought before the break.
  But the heads-up comes before every break, so it would be the same way round a minute earlier; and Balanced
  already offers this.
- **A "no snoozes" value for the limits**: 0 already means no limit, and Strict would still surprise anyone who
  didn't find it.
- **Refusing Pause in Strict too**: nothing would be left for a day when breaks don't fit, short of quitting sustau.

## Consequences

- The three levels differ plainly: skip any time; skip after a hold and snooze within limits; neither.
- Anyone on Strict who relied on snoozing loses it, and has to choose Balanced; the changelog says so.
- The snooze limits do nothing in Strict, so Settings dims them there.
