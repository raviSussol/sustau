# Glossary

The words the specs and the code use, with one meaning each. In the UI some have plainer names, given in brackets.

| Term | Meaning |
|---|---|
| **Active time** | Screen time counted toward the next rhythm break: you're present, not paused, not off hours. Ticks further apart than 2 s don't count. |
| **Away** | No input for *P* (60 s), the Mac asleep or locked. Time away isn't screen time. |
| **Break type** | A kind of break of your own (Lunch, Walk, Coffee, Stepping out, or one you make), started by hand or at a set time. |
| **Break screen** | The window covering every display during a break (the code says *overlay*). |
| **Check-in** | A small wordless nudge between breaks (Blink, Sit up tall, or your own). Not a break. |
| **Cooldown** | The wait after the last hold clears before a held break comes; it doubles as the heads-up. |
| **Countdown** | The last seconds before a break, on the orb or at the cursor. |
| **Custom break** | A break of a length you type, started from *Custom…*; a break type with no saved type. |
| **Cycle** | The count of rhythm breaks toward the next long one. |
| **Day** | From 04:00 to 04:00 local time, so a late evening counts toward the day it began. |
| **Fresh start** | After an absence of at least *R*, the stretch starts over and the time away is recorded as a natural break. |
| **Heads-up** | The toast before a rhythm break, with *Start now* and, except in Strict, Snooze. |
| **Hold** | Something Smart Pause sees that keeps breaks back: the microphone, the camera, video, a full-screen app, an app you chose. While a hold is on you count as present. |
| **Intent** | What the person asked for (Skip, Snooze, Start now…), sent from the UI to the engine, which decides. |
| **Long break** | Every *n*-th rhythm break, longer (5 min by default). |
| **Natural break** | Time away long enough to count as a break (*R*); recorded once *Fresh start* is pressed or the welcome back's 20 s pass. |
| **Own run** | A break of a break type or a custom break, in the engine: no skip hold, snooze or strictness. |
| ***P*** | How long without input counts as away: 60 s. |
| **Pause** | sustau told to stop breaks for a while (30 min, 1 h, until tomorrow, until resumed). |
| ***R*** | How long away makes a fresh start: `max(freshAfterSecs, 3 × short break)`. |
| **Ready** | A scheduled break type whose time has come; its toast and the panel's row. |
| **Rhythm break** | A short or long break from the interval, as opposed to a break type. |
| **Session** | From one completed break to the next; per-session snooze limits count in it. |
| **Skip hold** | The seconds at the start of a break before Skip works (Balanced). |
| **Snooze** | Put a break off by some minutes; limited per day and per session, and never in Strict. |
| **Stage** | The part of the app that turns the engine's effects into surfaces and sounds. |
| **Stretch** | Continuous screen time between breaks or absences. |
| **Strictness** | How easy a break is to skip or snooze: Relaxed, Balanced, Strict. |
| **Surface** | Anything sustau puts on screen: a toast, the countdown, the break screen, the panel, a check-in, a cursor pill, the window. |
| **Toast** | sustau's own small pop-up at the top of the screen, never a macOS notification. |
| **Welcome back** | The toast after a fresh start: *Fresh start* or *Keep going*, 20 s. |
