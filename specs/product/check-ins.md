# Check-ins

Small nudges between breaks: no words, just the chautari acting the nudge out. They never move, start or stop a
break.

## Requirements

### CHK-1 · Built-in check-ins
**Scope** v1 · **Default** Blink every 20 min, Sit up tall every 30 min, 4 s each, on

*Blink* (an eye opens in the canopy and blinks twice) and *Sit up tall* (the slouched tree straightens up with a
spring and an arrow rises). Each can be renamed, retimed or turned off, not deleted. One switch turns all
check-ins off. Names are for the list and VoiceOver.

**Settings** `checkInsOn`, `checkIns`

**Acceptance**

- **AC1** Blink comes after 20 min of screen time, with its sound. → test `crates/sustau-core/src/checkin.rs::blink_comes_after_twenty_minutes_of_screen_time_with_its_sound`
- **AC2** A settings file from before check-ins loads with Blink and Sit up tall. → test `crates/sustau-core/src/settings.rs::files_from_before_check_ins_load_with_blink_and_posture`
- **AC3** Files with the earlier names of these settings still load. → test `crates/sustau-core/src/settings.rs::files_with_the_old_wellness_keys_still_load`

### CHK-2 · Your own check-ins
**Scope** v1 · **Default** 4 s on screen

Up to 5: a name (up to 40 characters), an icon (drop, eye, walk, leaf, sun, cup, book, bell, moon; it pops into the
canopy and wiggles), every 1 min–4 h, 3–60 s on screen, sound on or off. A message (up to 80 characters) can be
stored for VoiceOver.

**Acceptance**

- **AC1** Check-ins are checked: at most 5 of your own, unique IDs, one Blink, a name, a known icon, timings and message length within limits. → test `crates/sustau-core/src/settings.rs::check_ins_have_guard_rails`

### CHK-3 · When they come
**Scope** v1

After their time of **screen time**: working only, not away, paused, outside work hours or on a break, nor during
Smart Pause unless *During Smart Pause* is on. Each break and each time away starts every count again (*Start over
after each break*, on). A check-in waits for a quiet moment: nothing of a break on screen, no break within a
minute, 30 s since the last check-in; a break that comes first takes its place. *Show several together* (on):
check-ins due within a minute of each other share one capsule, a chautari each, acting a beat apart; it stays as
long as the longest plus a second for each other one.

**Settings** `checkInRestart`, `checkInSmartPause`, `checkInCombine`

**Acceptance**

- **AC1** Only screen time counts. → test `crates/sustau-core/src/checkin.rs::only_screen_time_counts`
- **AC2** A break or time away starts every count again. → test `crates/sustau-core/src/checkin.rs::a_break_or_time_away_starts_every_count_again`
- **AC3** It waits for a quiet moment and gives way to a break. → test `crates/sustau-core/src/checkin.rs::it_waits_for_a_quiet_moment_and_gives_way_to_a_break`
- **AC4** A break coming on screen takes it away. → test `crates/sustau-core/src/checkin.rs::the_break_coming_on_screen_takes_it_away`
- **AC5** Check-ins due together come together, or one at a time when that's off. → test `crates/sustau-core/src/checkin.rs::together_or_one_at_a_time`
- **AC6** Smart Pause holds check-ins unless *During Smart Pause* is on. → test `crates/sustau-core/src/checkin.rs::smart_pause_holds_check_ins_unless_asked`

### CHK-4 · Wait for Done
**Scope** v1 · **Default** off, per check-in

It stays, up to 2 min, wearing a small check, until you click it (the canopy fills, a tick draws in, the tree
hops, a little sound).

**Acceptance**

- **AC1** A check-in set to wait stays until Done, up to 2 min. → test `crates/sustau-core/src/checkin.rs::a_held_check_in_waits_for_done`
- **AC2** Clicking it plays the Done animation and sound. → manual

### CHK-5 · Look
**Scope** v1 · **Default** glass, top centre, dim off, ripple off, hidden from sharing on

*Glass*: a small glass orb (a short capsule when several come together) that springs out of a point with a soft
halo, the chautari acting for about 1.5 s, gone in a quarter of a second; at the top centre, centre, top right or
bottom right of the screen with the pointer; the canopy ring runs down while it's up. *Skeleton*: no glass, the
chautari alone at the cursor countdown's size with a dark halo round its strokes and a soft glow behind the
canopy; it builds itself, acts, and flies apart piece by piece as it goes.

Optional *Dim the screen* and *Ripple* (rings spread out from it). *Hide from screen sharing*: not in recordings,
screenshots or shared screens. Clicks pass through unless it waits for Done; it never takes the keyboard.

**Settings** `checkInLook`, `checkInPos`, `checkInDim`, `checkInRipple`, `checkInHidden`

**Acceptance**

- **AC1** Each look and place shows as described; dim and ripple work; clicks pass through; a screenshot doesn't show it when hidden. → manual

### CHK-6 · Sound
**Scope** v1 · **Default** 50 %

Each kind its own short phrase in the theme's voice (Blink: two soft notes; Sit up tall: rising; your own: two
notes; Done: a small lift), its own *Check-in volume*, a switch per check-in. The theme None silences them.

**Settings** `checkInVolume`

**Acceptance**

- **AC1** A check-in switched off is silent, and its sound follows its own switch. → test `crates/sustau-core/src/checkin.rs::switched_off_is_silent_and_sound_follows_its_switch`
- **AC2** Check-ins have their own volume and follow their switch. → test `crates/sustau-core/src/sound.rs::check_ins_have_their_own_bus_and_follow_their_switch`

### CHK-7 · The Check-ins page
**Scope** v1

The switch, the list (▶ Preview, a switch, an edit sheet per check-in), *Add your own*, place and effects, the
*When they come* switches, the volume.

**Acceptance**

- **AC1** A preview comes at once and counts nothing. → test `crates/sustau-core/src/checkin.rs::a_preview_comes_now_and_counts_nothing`
- **AC2** Adding, editing and previewing a check-in on the page works as described. → manual
