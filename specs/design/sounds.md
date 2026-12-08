# Sounds

Implements [sounds](../product/sounds.md). Code: `crates/sustau-core/src/sound.rs` (synthesis, cues, loudness),
`src-tauri/src/stage.rs` (when to play), `src-tauri/src/sounds.rs` and `Sounds.swift` (your own files),
`src/surfaces/…/SoundThemes.tsx`. No recorded or third-party audio ships: every built-in sound is synthesised.

## Synthesis

- **Cues.** One phrase per `Cue` (HeadsUp, Step(1–5), Start, StartLong, End, Ready, Welcome, Fresh, KeepGoing,
  TimesUp), all in D major, played by the theme's voice (Chime, Singing bowl, Kalimba: a set of partials with their
  own attack and decay). Steps climb F♯4 G4 A4 B4 C♯5, so the last leads into the start's D; StartLong comes from G
  first; End falls lower; Fresh and KeepGoing share one chord.
- **Mix.** Equal-power pan, a small Freeverb-style room, a 0.35 s tail fade, the peak normalised to the cue's rung on
  a fixed loudness ladder (start −1.5 dB … steps −14 dB). Alerts are wider, with more room, than break sounds.
- **Bold themes** (Glass, Pulse) add to the same phrases: a 25 ms band-passed noise strike at each note, tanh
  saturation, and for Pulse *air*: band-passed noise sweeping up through `Step(1)` into the start, landing with
  Start or StartLong and falling after End, each side its own noise. Their alerts and steps sit 3–3.5 dB higher on
  the ladder, never above the end. The gentle themes' heads-up is about −20 dB short-term loudness with a centroid
  of 0.35–0.85 kHz; the bold ones about −15 dB at 1.3–1.6 kHz.
- **Output.** A stereo 16-bit WAV in memory, played by `sm_play_sound`.
- **Clock ticking** (SND-7). `sound::tick(tock)`: an analog tick (two escapement impacts, a noise click, four metal
  modes, a case knock, a little room; about 20 ms of energy, 0.22 s long). The tock is lower, softer and on the
  other side of centre. The same for every theme.

## Who decides

- **The engine** emits `PlaySound(Cue)` for break moments only (start, start long, end, time's up, Fresh start,
  Keep going) and never looks at sound settings.
- **The stage** adds the surface moments (heads-up when its toast shows, a step per countdown digit, ready, welcome
  back) and filters everything through `Cue::wanted` (sounds on and that moment's switch) at `Cue::volume`
  (`volume` for steps, start and end; `alertVolume` for the rest). Skips, snoozes and refusals are silent (SND-6).
- **Countdown.** `finalSecs` (3, 5 or 10, PRE-2) is both the engine's and the stage's countdown lead; steps play on
  the last five seconds only. *Run demo* gives the heads-up at least 5 s of its own before the countdown.
- **Ticking.** `Clock::ticks` gates it (sounds on and the place's switch). The stage ticks when a count on screen
  changes: the heads-up's and the countdown's seconds, the break's `elapsed`, and the panel's count while it's open
  (Swift sends `quick-open` and `quick-close`). Ticks closer than 700 ms are one tick, so clocks showing together,
  or a break on several displays, sound once; tick and tock alternate.
- **Cache.** WAVs are kept by (theme, cue); the theme in use is synthesised on a background thread when first seen
  (about 12 ms a cue in a release build).

## Your own sound themes (SND-8)

- **Model.** `soundThemes: Vec<SoundTheme { id, name, base: Sound, sounds: { moment → CustomSound { file, name, ms,
  loudDb, peakDb, matched } } }>` (≤ 10) and `myTheme: Option<id>`, the one in use; one that no longer exists counts
  as none, so deleting a theme can't strand the setting. `Settings::own_theme()`, `base_sound()` (the gap filler, or
  the built-in `sound`) and `sounds_on()` are what `Cue::wanted`, `Clock::ticks` and the stage ask.
- **Moments.** `SOUND_SLOTS`: `heads-up`, `step`, `start`, `start-long`, `end`, `ready`, `welcome`, `fresh`,
  `keep-going`, `times-up`, `blink`, `posture`, `nudge` (every check-in of your own), `ticked`.
- **Validation.** Slug ids, unique; names 1–40; known moments; `file` is `<16 hex>.<ext>` with an allowed extension,
  so a settings file can't point outside the folder; 1–10 000 ms; finite levels.
- **Import.** `choose_sound {theme, slot}` (an open panel for audio) or `import_sound {theme, slot, path}` (a drop):
  extension, size ≤ 5 MB, then `sm_probe_sound` (`AVAudioFile`: length, the loudest 400 ms of 100 ms RMS blocks and
  the peak, the same measure as `sound::loudness`), ≤ 10 s, then a copy named by its FNV-1a hash into
  `<app data>/sounds/`. `remove_sound`, `match_sound`; names, gap fillers, the list and `myTheme` go through
  `set_setting`. Files no theme uses are deleted after every change to `soundThemes` and at start-up.
- **Playback.** `stage.resolve(theme, base, cue)`: the first of `Cue::slots` (with its fallbacks) that the theme has
  a readable file for, at the bus volume × `gain_to(target_db(base, cue))` (the gap filler's loudness for the cue,
  Chime's when the filler is silent, minus the file's; the peak kept under −1 dBFS; −30…+6 dB; `NSSound` tops out at
  1). Otherwise the gap filler's synthesised cue.
- **Migration.** A settings file with the older `customSounds` map gets a theme `my-sounds` "My sounds" with
  base = its `sound`, in use; `check-in:<id>` keys become `nudge`.

## Settings

camelCase, all `#[serde(default)]` so older files load unchanged: `sound` (theme), `volume` (break sounds),
`alertVolume` 0–100 (60), `soundHeadsUp`, `soundCountdown`, `soundStart`, `soundEnd`, `soundReady`, `soundWelcome`,
`soundOvertime` (all on), `tickVolume` 0–100 (35), `tickHeadsUp` and `tickCountdown` (on), `tickBreak` and
`tickPanel` (off), `soundThemes`, `myTheme`.

## Previews

`gallery:sound:<cue>` plays one cue of the theme in use even if its switch is off; `gallery:sound:tick` four seconds
of ticking at `tickVolume`; `gallery:sounds:<theme>` plays `sound::tour` (heads-up, three steps, start, end at their
real spacing). For your own themes: `gallery:sound:mine:<theme>:<moment>` and `gallery:sounds:mine:<theme>` (played
from a thread, since files aren't mixed). Surface previews and *Run demo* play their cues as the real thing would.
