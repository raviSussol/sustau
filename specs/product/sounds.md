# Sounds

Every sound sustau ships is made by sustau (synthesised, no recorded or third-party audio). Gentle: soft attacks,
no alarms, nothing louder than a break's start. You can make sound themes of your own from your files (SND-8);
sustau never ships, fetches, suggests or imports another app's sounds.

## Requirements

### SND-1 · Themes
**Scope** v1 · **Default** Chime

Gentle themes (Chime, Singing bowl, Kalimba), bold ones (Glass: a bright bell with a crisp strike; Pulse: a synth
pluck whose last step rises into the start and whose end falls away; brighter, with alerts nearer the break sounds'
loudness), or None (silent). A theme sets the timbre of every sound, so changing it keeps them a family.

**Settings** `sound`

**Acceptance**

- **AC1** Themes differ from each other, and each moment differs within a theme. → test `crates/sustau-core/src/sound.rs::themes_differ_and_cues_differ`
- **AC2** None is silent. → test `crates/sustau-core/src/sound.rs::none_is_silent`
- **AC3** A settings file from before sounds loads unchanged. → test `crates/sustau-core/src/settings.rs::files_from_before_sounds_load_unchanged`

### SND-2 · Sounds that belong together
**Scope** v1

One key per theme and a role per moment: the heads-up asks, the last seconds climb step by step to the break, the
break start arrives on the home chord, the end settles lower; back-from-away asks an open question and its two
answers share one chord (a single strike for *Fresh start*, a lift for *Keep going*). Each sound lets the previous
one ring out rather than cutting it.

**Acceptance**

- **AC1** The last seconds climb to the start. → test `crates/sustau-core/src/sound.rs::the_last_seconds_climb_to_the_start`
- **AC2** The two answers to the welcome back share one chord. → test `crates/sustau-core/src/sound.rs::the_two_answers_share_one_chord`
- **AC3** The start is the loudest and the steps the quietest. → test `crates/sustau-core/src/sound.rs::the_start_is_the_loudest_and_the_steps_the_quietest`
- **AC4** Every sound starts and ends softly and never clips. → test `crates/sustau-core/src/sound.rs::every_cue_is_soft_at_both_ends_and_never_clips`
- **AC5** A sequence lets each sound ring under the next. → test `crates/sustau-core/src/sound.rs::a_sequence_mixes_cues_at_their_times`

### SND-3 · Moments
**Scope** v1 · **Default** all on

Each with its own switch:
- *Heads-up*: the toast appears;
- *Last seconds*: one soft note per second of the countdown;
- *Break starts*: fuller for long breaks and your break types at least as long;
- *Break ends*;
- *Your break is ready* (NOT-8);
- *Welcome back* (ADB-5), and its answers *Fresh start*, *Keep going* and *Yes*;
- *Time's up*: Wait for Done reaches the end (BRK-6).

**Settings** `soundHeadsUp`, `soundCountdown`, `soundStart`, `soundEnd`, `soundReady`, `soundWelcome`, `soundOvertime`

**Acceptance**

- **AC1** Each moment of a break plays its sound. → test `crates/sustau-core/src/engine/tests.rs::each_break_moment_has_its_cue`
- **AC2** The welcome back and its answers play theirs. → test `crates/sustau-core/src/engine/tests.rs::the_answers_to_welcome_back_have_their_cues`
- **AC3** A moment switched off is silent. → test `crates/sustau-core/src/sound.rs::switches_and_buses_follow_settings`

### SND-4 · Two volumes
**Scope** v1 · **Default** 60 % and 60 %

*Break sounds* (last seconds, start, end) and *Alerts and nudges* (heads-up, ready, welcome back, time's up).
Alerts are mixed softer and wider than break sounds.

**Settings** `volume`, `alertVolume`

**Acceptance**

- **AC1** Each sound plays at its group's volume. → test `crates/sustau-core/src/sound.rs::switches_and_buses_follow_settings`
- **AC2** Alerts are wider than break sounds. → test `crates/sustau-core/src/sound.rs::alerts_are_wider_than_break_sounds`

### SND-5 · The Sounds page
**Scope** v1

Theme cards that each play the whole sequence; per moment a ▶ and its switch; both volumes.

**Acceptance**

- **AC1** Each theme card plays its sequence; each moment's ▶ plays it; switches and volumes apply at once. → manual

### SND-6 · Quiet where it should be
**Scope** v1

No sound for refusals, a snooze or a skip. The Smart Pause notice plays the heads-up sound, on its switch and at
the alert volume.

**Acceptance**

- **AC1** Snoozing, skipping and a refused skip make no sound; the Smart Pause notice plays the heads-up sound. → manual

### SND-7 · The clock ticking
**Scope** v1 · **Default** 35 %; on for the heads-up and last seconds, off for the break screen and panel

An analog clock's tick and tock (made by sustau), once a second wherever the ticking clock is on screen: the
heads-up, the last seconds, the break screen, the menu-bar panel while open. Its own volume and a switch per place
(with a ▶ on the Sounds page). Clocks on screen together tick once. The theme None silences it.

**Settings** `tickVolume`, `tickHeadsUp`, `tickCountdown`, `tickBreak`, `tickPanel`

**Acceptance**

- **AC1** The clock ticks only where its switches say. → test `crates/sustau-core/src/sound.rs::the_clock_ticks_where_its_switches_say`
- **AC2** A tick is short and crisp, and the tock answers it. → test `crates/sustau-core/src/sound.rs::a_tick_is_short_and_crisp_and_the_tock_answers_it`
- **AC3** With the heads-up and the panel open together, one tick a second is heard. → manual

### SND-8 · Your own sound themes
**Scope** v1 · **Default** none; matched on

On the Sounds page, *Your themes* sit under the built-in ones. **Add your own theme** makes one (in use straight
away) and opens its sheet:
- a name;
- **Fills the gaps**: the built-in theme that plays every moment without a file (Chime by default, any built-in,
  or Silent);
- a row per moment of SND-3 plus the check-ins (Blink, Sit up tall, your own check-ins sharing one, the tick when
  one is done): choose or drop a file, ▶ plays it as it will play, × gives the moment back to the gap filler,
  *Matched* / *As is*;
- **Play** (the theme's sequence), *Use this theme*, *Delete…* (its files go too).

Up to 10 themes. A file is up to 10 s and 5 MB, in any format macOS plays (WAV, AIFF, CAF, MP3, M4A, AAC), and
refused with a clear reason otherwise. sustau copies it into its data folder (the original can move or go) and
measures it once. It plays on its moment's switch and volume, matched to the gap filler's loudness for that moment
(Chime's when Silent; never clipping) unless *As is*. *Long break starts* falls back to *Break starts*; *Fresh
start* and *Keep going* to *Welcome back*. A missing file plays the gap filler's sound.

A theme of yours is chosen like any theme (its card shows a dot per moment, lit where it has a file). None still
means no sounds, and a theme of yours is on even if None was the last built-in choice. One set of your own sounds
from before themes becomes your first theme, *My sounds*, in use, filled in by the theme you had.

**Settings** `soundThemes`, `myTheme`

**Acceptance**

- **AC1** Themes are checked: at most 10, unique IDs, named, only moments that have a sound, files only from sustau's folder and up to 10 s; a theme of yours is on even after None. → test `crates/sustau-core/src/settings.rs::your_sound_themes_have_guard_rails`
- **AC2** Your own sounds from before themes become your first theme, in use. → test `crates/sustau-core/src/settings.rs::your_own_sounds_from_before_themes_become_your_first_theme`
- **AC3** A file plays for its moment and its fallbacks; the rest come from the gap filler. → test `crates/sustau-core/src/sound.rs::your_own_sounds_fill_their_moment_and_its_fallbacks`
- **AC4** An m4a and an aiff import and play matched; a 12 s file, a fake mp3 and a text file are refused with their reasons; deleting the theme deletes its files. → manual
