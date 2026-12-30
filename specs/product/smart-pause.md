# Smart Pause

Breaks wait politely while you're in a call, watching something or working full screen, and come once you're
done. Design: [design/smart-pause.md](../design/smart-pause.md).

## Concepts

- **Hold**: something going on that a break shouldn't interrupt (a call, a video, a full-screen app…). Each hold
  has a kind (microphone, camera, video, full screen, your app) and, when it can be told, the app it's for.
- **Held break**: a break that's due while a hold is on. It waits; the heads-up and the last-seconds countdown
  don't show while it waits.
- **Cooldown**: once the last hold clears, the break waits a little longer, and that wait doubles as the heads-up.
- **Reason**: what's holding, in words: "Microphone in use · Zoom". Apps are named as macOS names them, never by
  bundle ID.
- Time during a hold is screen time: it counts toward the next break like any other work.
- Every signal works without a macOS permission prompt ([ADR 0001](../decisions/0001-permission-free-signals.md)).

## Requirements

### SMP-1 · Microphone in use
**Scope** v1 · **Default** on; virtual microphones ignored

A call holds breaks: any microphone in use, named after the app using it ("Microphone in use · Zoom"); several apps
are each a hold of their own. A helper process counts as its app (Google Chrome Helper is Google Chrome). macOS's
own helpers that listen along with any recording (speech recognition) are named only when no app is recording, so
they can still be excluded. When the app can't be told, the reason is just "Microphone in use". On macOS 14.0 and
14.1 it never can: a call still holds, and *Never for these apps* has no effect.

Playing sound isn't using the microphone, even on a device that has a microphone and a speaker in one (a USB
headset, a speakerphone): with nobody recording there's no hold, and sustau's own sounds never cause one. macOS 14.0
and 14.1 can't tell the two apart on such a device, so there it holds.

The hold starts after the microphone has been in use for 5 s and ends 3 s after it stops, so a short blip
doesn't hold and a short gap doesn't let go. A second app joining a call already holding shows after the same 3 s.

*Never for these apps* lists apps whose microphone use doesn't hold (dictation, always-listening apps); a change
applies at once, even to a call already holding. *Ignore virtual microphones* leaves out virtual and combined
devices (BlackHole, Loopback, a meeting app's own device) that can stay on without a call.

**Settings** `smartMic`, `smartMicExclude` (bundle IDs), `smartIgnoreVirtual`

**Acceptance**

- **AC1** A microphone in use holds after 5 s, named per app; several apps hold separately; with no app known the hold has no name. → test `crates/sustau-core/src/smart/tests.rs::the_mic_holds_per_app_or_for_the_mic_when_unknown`
- **AC2** The hold ends 3 s after the microphone stops; a blip off and on doesn't end it; a second app joining shows after 3 s. → test `crates/sustau-core/src/smart/tests.rs::the_mic_waits_5s_to_hold_and_3s_to_let_go`
- **AC3** macOS's own helpers are named only when no app is recording. → test `crates/sustau-core/src/smart/tests.rs::macos_helpers_are_named_only_when_no_app_records`
- **AC4** An excluded app doesn't hold; other apps recording still do, and so does a call whose app can't be told. → test `crates/sustau-core/src/smart/tests.rs::excluded_apps_dont_hold`
- **AC5** Excluding an app applies to a call already holding. → test `crates/sustau-core/src/smart/tests.rs::an_exclusion_applies_to_a_call_already_holding`
- **AC6** Virtual devices don't hold by default and do when the setting is off. → test `crates/sustau-core/src/smart/tests.rs::virtual_devices_can_be_ignored`
- **AC7** With the microphone signal off, a call doesn't hold. → test `crates/sustau-core/src/engine/tests.rs::a_disabled_signal_doesnt_hold`
- **AC8** A Zoom, Meet and FaceTime call each hold with the app's name; AirPods count like the built-in microphone. → manual
- **AC9** With a virtual microphone in use, there's no hold while *Ignore virtual microphones* is on, and a hold within 5 s of turning it off. → manual
- **AC10** A device that's running with nobody recording doesn't hold; an app or a macOS helper recording on it does, and so does one where macOS can't tell. → test `crates/sustau-core/src/smart/tests.rs::a_device_only_playing_sound_doesnt_hold`
- **AC11** On macOS 14.2 or later, with a USB speakerphone or headset as the sound output, neither music nor sustau's own sounds hold a break; a call on it does. → manual

### SMP-2 · Camera in use
**Scope** v1 · **Default** off

An extra signal: any camera in use holds at once. Which app is using it can't be told, so the reason is
"Camera in use". Off by default because the microphone already covers calls.

**Settings** `smartCamera`

**Acceptance**

- **AC1** A camera in use holds at once. → test `crates/sustau-core/src/smart/tests.rs::the_camera_holds_at_once`
- **AC2** The camera is off by default, and a settings file from before the camera worked starts with it off once. → test `crates/sustau-core/src/settings.rs::smart_pause_settings_load_from_old_files_and_round_trip`
- **AC3** A video call with the camera on holds as "Camera in use" when the setting is on. → manual

### SMP-3 · Watching video
**Scope** v1 · **Default** on, in front

Video playing holds breaks: an app keeping the display awake to play media ("Video playing · Safari"). Keeping
the display awake for other reasons (`caffeinate`, a presentation tool, sustau's own break) doesn't count. Media
played by a browser counts as the browser.

*Which video*: *In front* (default) holds only while the app playing is the app in front; *Any app* holds for video
behind other windows too. *Never for these apps* lists apps whose video doesn't hold.

**Settings** `smartVideo`, `smartVideoMode` (`frontmost` | `any`), `smartVideoExclude` (bundle IDs)

**Acceptance**

- **AC1** Only keeping the display awake under a media name counts as video; `caffeinate`, sustau's own and keeping only the system awake don't. → test `crates/sustau-core/src/smart/tests.rs::only_media_assertions_count_as_video`
- **AC2** *In front* holds only for the app in front, *Any app* for any; an excluded app never holds. → test `crates/sustau-core/src/smart/tests.rs::video_holds_in_front_or_anywhere`
- **AC3** Video from a process outside any app is named by its process. → test `crates/sustau-core/src/smart/tests.rs::video_without_an_app_is_named_by_its_process`
- **AC4** YouTube in Safari and in Chrome holds while in front and lets go behind another app (*In front*). → manual
- **AC5** A film in QuickTime Player holds while in front. → manual

### SMP-4 · Full-screen apps
**Scope** v1 · **Default** on

The app in front holds breaks while one of its windows covers its whole display (a game, a presentation, a
full-screen video): "Full screen · Keynote". Noticed within about 2 s of going full screen or switching to it.

**Settings** `smartFullscreen`

**Acceptance**

- **AC1** The app in front holds when full screen and not otherwise. → test `crates/sustau-core/src/smart/tests.rs::the_app_in_front_holds_when_full_screen`
- **AC2** A full-screen game holds within 2 s and lets go when it quits. → manual

### SMP-5 · Your apps
**Scope** v1 · **Default** none

A list of apps that hold breaks, each with a mode: *Open* (while it runs), *In front*, or *Full screen* (in front
and full screen). Added from the apps open now or with *Choose…*; a new one starts *In front*. The reason uses the
name macOS gives the app now, or the saved one when it isn't running: "Focus app · Keynote".

**Settings** `smartApps` (`{id, name, mode: running | frontmost | fullscreen}`)

**Acceptance**

- **AC1** Each mode holds when it says and not otherwise; the reason uses the app's current name, else the saved one. → test `crates/sustau-core/src/smart/tests.rs::chosen_apps_hold_in_their_mode`
- **AC2** Settings refuse an app without an ID, the same app twice and an unknown mode. → test `crates/sustau-core/src/settings.rs::smart_pause_settings_are_checked`
- **AC3** An app added from the list and one from *Choose…* each hold in all three modes. → manual

### SMP-6 · Typing or dragging
**Scope** v1 · **Default** on

A break that's ready waits while you're typing (a key in the last 3 s) or using the mouse (a button held, or let
go in the last 2 s), for at most 30 s, so it never lands mid-sentence or mid-drag.

**Settings** `typingDelay`

**Acceptance**

- **AC1** Typing means a key in the last 3 s, a button held, or one let go in the last 2 s. → test `crates/sustau-core/src/smart/tests.rs::typing_is_a_key_in_the_last_3s_or_the_mouse_in_use`
- **AC2** Typing delays a ready break until it stops, by at most 30 s. → test `crates/sustau-core/src/engine/tests.rs::typing_delays_the_break_up_to_30s`
- **AC3** Typing steadily through a due break: it waits until a pause of about 3 s. → manual

### SMP-7 · Then wait (cooldown)
**Scope** v1 · **Default** 60 s

Once the last hold clears, a held break waits this long before it shows (0–5 min). The wait is also the heads-up:
the heads-up shows at its start.

**Settings** `smartCooldownSecs`

**Acceptance**

- **AC1** A held break comes the cooldown after the last hold clears, with the heads-up before it. → test `crates/sustau-core/src/engine/tests.rs::a_call_holds_the_break_then_cooldown`
- **AC2** The cooldown follows the setting. → test `crates/sustau-core/src/engine/tests.rs::the_cooldown_is_a_setting`

### SMP-8 · Longest hold
**Scope** v1 · **Default** off

An optional cap: a break held this long shows anyway.

**Settings** `maxHoldSecs` (0 = never)

**Acceptance**

- **AC1** A break held past the cap shows. → test `crates/sustau-core/src/engine/tests.rs::max_hold_shows_the_break_anyway`

### SMP-9 · Show why
**Scope** v1 · **Default** on

Whenever a hold is on, sustau says so: the menu-bar item's tooltip and a greyed first row of its menu ("Holding
breaks · Microphone in use · Zoom"), a line under the panel's countdown with a *Holding* chip, and the Smart Pause
page. Once the break is due it reads "Break waiting · …" and the menu-bar icon shows the held state.

**Acceptance**

- **AC1** The reason is there as soon as a hold is on, before the break is due. → test `crates/sustau-core/src/engine/tests.rs::the_hold_shows_before_the_break_is_due`
- **AC2** The tooltip and the menu's first row say "Holding breaks · …", then "Break waiting · …" when due. → test `src-tauri/src/tray.rs::the_hold_shows_in_the_tooltip_and_menu`
- **AC3** In the real app the panel line, its chip icon and the Smart Pause page show the current reason. → manual

### SMP-10 · macOS Focus filter
**Scope** v1.x

Pause breaks, or keep them running, in a Focus (App Intents Focus Filter).

### SMP-11 · Calendar events
**Scope** later

Accepted, timed calendar events hold breaks.

### SMP-12 · Screen recording or sharing
**Scope** later

Recording or sharing the screen holds breaks (known apps).

### SMP-13 · A hold keeps you present
**Scope** v1

No keyboard or mouse input during a hold (a silent call, a film) isn't time away: no "away", no natural break.
Once the hold ends, time away counts from its end, not from the last input. A locked screen, sleep or the
screensaver still mean away. ([ADR 0002](../decisions/0002-a-hold-keeps-you-present.md))

**Acceptance**

- **AC1** A long call without input stays screen time; away starts counting when it ends. → test `crates/sustau-core/src/engine/tests.rs::a_silent_call_is_screen_time_not_absence`
- **AC2** Watching a film for 10 min without touching the Mac doesn't bring a welcome back afterwards. → manual

### NOT-3 · Smart Pause notice
**Scope** v1 · **Default** on

When a hold first holds back a due break (not when a call merely starts), a notice says so, once per hold:
heading "Microphone in use · Zoom", title "Breaks paused during your call" (video: "… while you watch"; full
screen and your apps: "… for this app"). It plays the heads-up sound and goes when the hold clears, the break
starts, or after 15 s unread.

- **Take breaks anyway**: the holds on now stop holding until they clear; the break comes after the heads-up. A
  new hold starting afterwards holds as usual.
- **Don't show again**: for this kind of hold (calls, camera, video, full screen, your apps). The Smart Pause page
  can bring it back.

One notice at a time: a heads-up, welcome back or reminder already showing keeps its place.

**Settings** `notSmart`, `smartNoticeOff` (hold kinds)

**Acceptance**

- **AC1** The notice comes once, when a due break is first held, and goes when the hold clears. → test `crates/sustau-core/src/engine/tests.rs::the_notice_comes_once_when_a_due_break_is_held`
- **AC2** *Don't show again* turns it off for that kind only; `notSmart` turns it off altogether. → test `crates/sustau-core/src/engine/tests.rs::the_notice_can_be_turned_off_per_kind_or_altogether`
- **AC3** *Take breaks anyway* brings the heads-up and then the break, the call or not. → test `crates/sustau-core/src/engine/tests.rs::take_breaks_anyway_lets_the_break_come_this_time`
- **AC4** After *Take breaks anyway*, an app joining the call holds again. → test `crates/sustau-core/src/engine/tests.rs::a_second_app_joining_still_holds_after_take_breaks_anyway`
- **AC5** In the real app: the wording fits on one line, the sound plays, the notice goes after 15 s unread. → manual

### NOT-4 · Keep-awake warning
**Scope** v1 · **Default** on

Apps that keep the Mac awake or move the mouse for you (Caffeine, Amphetamine, KeepingYouAwake, Lungo, Theine, a
mouse jiggler or mover) or `caffeinate` keeping the display on can make time away look like screen time. When one
is found: "Amphetamine can hide your time away" · **Got it**. Once per tool per day (the day starts at 04:00,
remembered across restarts), only when nothing else is on screen.

**Settings** `notKeepAwake`

**Acceptance**

- **AC1** Known tools are found by name, and `caffeinate` only when it keeps the display awake. → test `crates/sustau-core/src/smart/tests.rs::keep_awake_tools_are_found_by_name_and_caffeinate_by_its_assertion`
- **AC2** `caffeinate -d` brings the warning once; again the same day, it doesn't, even after a restart. → manual
