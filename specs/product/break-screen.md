# Break screen

What a break looks like and what you can do during it.

## Requirements

### BRK-1 · Every display, above everything
**Scope** v1

The break covers every display, above full-screen apps and on all Spaces, and adapts when a display is plugged in
or out during the break.

**Acceptance**

- **AC1** With two displays and a full-screen app, both displays are covered, also on another Space. → manual
- **AC2** Unplugging or plugging a display during a break re-covers the displays there are. → manual

### BRK-2 · Background
**Scope** v1 · **Default** frosted

Frosted glass over what's on screen, each display's own wallpaper blurred, or a dark dusk.

**Settings** `background`

**Acceptance**

- **AC1** Each background shows as chosen, on each display. → manual

### BRK-3 · What it shows
**Scope** v1

The sustau mark, its ring the progress, in the ticking clock (or your break type's icon); a title; a message from
the break's list (see *Built-in messages*); the time left in large rolling digits; the current
time, with the battery beside it (BRK-13), at the top: below the camera housing on a display that has one.

**Settings** `messagesShort`, `messagesLong`

**Acceptance**

- **AC1** A short and a long break each show their title, a message from their list, the time left counting down and the clock. → manual
- **AC2** Each list (short breaks, long breaks, each break type, custom breaks) keeps its own place: a break takes the next turn of its own list, whatever the breaks in between. → test `crates/sustau-core/src/messages.rs::each_list_keeps_its_own_place`
- **AC3** A list shows in a shuffled order, a new one each round: every message once before any repeats, and never the same one twice in a row, also where one round meets the next; every display shows the same. → test `src/lib/messages.test.ts::a list shows in a shuffled order, every message once per round, never twice in a row`

### BRK-4 · Fade
**Scope** v1 · **Default** 0.5 s

The break screen fades in and out.

**Acceptance**

- **AC1** The break screen fades in and out over about half a second. → manual

### BRK-5 · Buttons
**Scope** v1

**Skip**, **Snooze ▾** (+1 / +5 min) and **End break**, which depends on the break:
- **short breaks** never show it (ending a 20 s break early saves nothing; Skip and Snooze remain, under DSC-1:
  neither in Strict);
- **long breaks** show it once the share set in DSC-6 has passed, and then it **replaces Skip** (one way out at a
  time) and counts as taken;
- **your break types** always show it (TYP-5).

**Acceptance**

- **AC1** A short break can't be ended early. → test `crates/sustau-core/src/engine/tests.rs::short_breaks_never_end_early`
- **AC2** A long break can be ended once the set share has passed, not before, and counts as taken. → test `crates/sustau-core/src/engine/tests.rs::long_breaks_end_after_the_set_share`
- **AC3** On the break screen of a long break, *End break* takes Skip's place once allowed. → manual

### BRK-6 · Wait for Done
**Scope** v1 · **Default** off

When the time is up the break waits for **Done**, counting overtime, instead of ending by itself.

**Settings** `waitForDone`

**Acceptance**

- **AC1** With the setting on, the break counts overtime until *Done*. → test `crates/sustau-core/src/engine/tests.rs::wait_for_done_counts_overtime`

### BRK-7 · Sounds
**Scope** v1

Sounds before, at the start and end of, and after a break: see [sounds.md](sounds.md) (SND).

**Acceptance**

- **AC1** Every moment of a break has its sound. → test `crates/sustau-core/src/engine/tests.rs::each_break_moment_has_its_cue`

### BRK-8 · Keep the Mac awake
**Scope** v1 · **Default** for long breaks

The display doesn't sleep during a break: never, for long breaks, or always.

**Settings** `keepAwake` (`never` | `long` | `always`)

**Acceptance**

- **AC1** A long break keeps the Mac awake while it runs and lets go when it ends. → test `crates/sustau-core/src/engine/tests.rs::breaks_can_start_any_time`

### BRK-9 · Back to your app
**Scope** v1

After the break, the app that was in front before it is in front again, with keyboard focus.

**Acceptance**

- **AC1** Typing in a text editor, after the break the editor has focus and typing goes on there. → manual

### BRK-10 · Esc Esc
**Scope** v1 · **Default** skip

Pressing Esc twice skips the break, snoozes it, or does nothing, as set. In Strict it does nothing; in Balanced
nothing until Skip has unlocked.

**Settings** `escEsc` (`skip` | `snooze` | `nothing`)

**Acceptance**

- **AC1** In Balanced, Esc Esc does nothing before Skip unlocks and skips after; in Strict it never does. → manual

### BRK-11 · Lock screen
**Scope** v1 · **Default** on

A **Lock screen** button on the break screen. Locking doesn't end the break; the time locked counts toward it.

**Settings** `lockButton`

**Acceptance**

- **AC1** Locking during a break locks the Mac, and the break ends on time. → test `crates/sustau-core/src/engine/tests.rs::locked_time_counts_toward_the_break`
- **AC2** The button locks the Mac at once. → manual

### BRK-12 · More looks
**Scope** later

Animated backgrounds, themes, split-screen styles.

### BRK-13 · Battery
**Scope** v1 · **Default** on

The break screen hides the menu bar, so beside the clock it shows the battery, in the clock's quiet style:

| State | Shows |
|---|---|
| On battery | a battery mark and the level, e.g. 64% |
| On battery, at 20% or less | the same, in the warning colour |
| Charging | a charging mark and the level |
| Plugged in and not charging (full, or held there by macOS), or a Mac without a battery | nothing |

It's on every display's break screen, in Preview and *Run demo* too, and follows a change (plugging in, unplugging,
the level) within a couple of seconds. Reduce Transparency, Increase Contrast and Reduce Motion apply to it as to the
rest of the screen (ACC-3/4/5). VoiceOver reads it ("Battery 64%, charging") but doesn't announce it: a break says
only its title and time left (ACC-1). macOS tells sustau when the power source changes, and sustau listens only
while a break screen is up; no permission, no network (NFR-1, NFR-3).

**Settings** `showBattery`

**Acceptance**

- **AC1** What shows follows the table: on battery, low at 20% and not at 21%, charging, plugged in and not charging, no battery; with the setting off, nothing. → test `crates/sustau-core/src/battery.rs::what_the_break_screen_shows`
- **AC2** *Show battery* is on by default, also in a settings file from before it existed. → test `crates/sustau-core/src/settings.rs::show_battery_is_on_by_default_and_in_old_files`
- **AC3** The break screen shows the level and the battery mark, the charging mark, the warning colour when low, or nothing, as Rust says, and follows a change mid-break. → test `src/surfaces/Overlay.test.tsx::the break screen shows the battery as told and follows a change`
- **AC4** VoiceOver reads the battery as "Battery 64%", "Battery 64%, charging" or "Battery 18%, low", and the break's announcement doesn't mention it. → test `src/surfaces/Overlay.test.tsx::the battery has a spoken label and isn't announced`
- **AC5** On a MacBook during a break, on every display: unplugging shows the level, plugging in shows the charging mark, both within a couple of seconds; turning *Show battery* off hides it at once. → manual
- **AC6** A Mac without a battery shows nothing. → manual
- **AC7** With no break screen up, nothing watches the power source and no battery event is sent. → manual

## Built-in messages
Shown one per break. Each list (short breaks, long breaks, each break type, custom breaks) keeps its own place and shows in a shuffled order, a new one each round: every message once before any repeats, never the same one twice in a row. Per break type you can edit, add, disable or replace them. English for now; the Nepali lines are drafts for the Nepali release, to be checked by a native speaker.

**Short break — title "Rest your eyes" / आँखालाई आराम**
| English | नेपाली |
|---|---|
| Look at something far away | टाढा केही हेर्नुहोस् |
| Find the farthest thing you can see | देखिने सबैभन्दा टाढाको कुरा खोज्नुहोस् |
| Look out of the window | झ्यालबाहिर हेर्नुहोस् |
| Blink slowly a few times | बिस्तारै केही पटक आँखा झिम्क्याउनुहोस् |
| Close your eyes and breathe out | आँखा चिम्लेर लामो सास छोड्नुहोस् |
| Take one slow, deep breath | एक पटक बिस्तारै लामो सास लिनुहोस् |
| Relax your jaw and shoulders | बङ्गारा र काँध खुकुलो छोड्नुहोस् |
| Soften your gaze; let the screen blur | नजर नरम पार्नुहोस्, स्क्रिन धमिलो हुन दिनुहोस् |

**Long break — title "Time to sustau" / सुस्ताउने बेला**
| English | नेपाली |
|---|---|
| Stand up and stretch | उठेर शरीर तन्काउनुहोस् |
| Have a glass of water | एक गिलास पानी पिउनुहोस् |
| Walk around for a few minutes | केही मिनेट हिँडडुल गर्नुहोस् |
| Roll your shoulders and neck slowly | काँध र घाँटी बिस्तारै घुमाउनुहोस् |
| Step outside for some fresh air | बाहिर निस्केर ताजा हावा लिनुहोस् |
| Make yourself a cup of tea | आफ्नो लागि एक कप चिया बनाउनुहोस् |
| Shake out your hands and wrists | हात र नाडी खुकुलो गरी हल्लाउनुहोस् |
| Sustau a while — the work will wait | अलिकति सुस्ताउनुहोस्, काम पर्खिन्छ |

**Your break types** (titles are the type's name)
| Type | Messages |
|---|---|
| Lunch | Enjoy your meal, away from the screen · Eat slowly; the work will wait · Take a few steps after you eat |
| Walk | Get some daylight if you can · Let your eyes rest on things far away · Walk at an easy pace and breathe |
| Coffee | Enjoy it away from the screen · Have a glass of water too · Look out of the window while it brews |
| Stepping out | See you when you're back · sustau will pick up where you left off |
| Custom | The long-break list |
