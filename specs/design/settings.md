# Settings reference

Every setting in one place: its key, type, default, range and the requirement that owns it. Code:
`crates/sustau-core/src/settings.rs` (`Settings`, `Default`, `LIMITS`, `validate`, `from_json`). The UI reads them
with `get_settings` and changes one with `set_setting` ([ipc.md](ipc.md)).

## Rules

- Stored as JSON in `kv.settings` ([persistence.md](persistence.md)), keys in camelCase, enum values in kebab-case.
- **Old files always load.** Every field has a default (`#[serde(default)]`), so a key that's missing takes it; a
  renamed key keeps its old name as an alias; a changed meaning gets a conversion in `Settings::from_json` and a
  test. Nothing that was saved is lost.
- **Rust validates.** `set_setting` refuses a value outside `LIMITS` or the type's rules with a reason; the UI clamps
  to the same limits from `get_limits`.
- Durations are in **seconds**; the UI shows them in the unit you pick.
- Changes apply at once, without a restart.

## General and rhythm

| Key | Type | Default | Range | Owner |
|---|---|---|---|---|
| `launchAtLogin` | bool | true | | APP-6 |
| `askBeforeQuit` | bool | true | | APP-12 |
| `checkUpdates` | bool | true | | APP-14 (and APP-10's offer to install) |
| `menuBar` | `icon-time` \| `icon` \| `time` | `icon-time` | | APP-2 |
| `language` | `system` \| `en` \| `ne` | `system` (a file from before languages: `en`) | | APP-11 |
| `devanagariDigits` | bool | true (applies in `ne` only) | | APP-11 |
| `shortEverySecs` | seconds | 1200 | 1 min–24 h | SCH-1 |
| `shortForSecs` | seconds | 20 | 5 s–1 h | SCH-1 |
| `longOn` | bool | true | | SCH-2 |
| `longEvery` | count | 3 | 2–100 | SCH-2 |
| `longForSecs` | seconds | 300 | 5 s–4 h | SCH-2 |
| `workHours` | bool | false | | SCH-3 |
| `workDays` | `Mon`…`Sun` list | Mon–Fri | | SCH-3 |
| `workStart`, `workEnd` | `HH:MM` | `09:00`, `18:00` | | SCH-3: the shared hours |
| `workSameHours` | bool | true (also in a file from before it) | | SCH-3 |
| `workByDay` | `{Mon…Sun: {start, end}}`, each `HH:MM` | `{}`: a missing day uses `workStart`–`workEnd` | | SCH-3: each day's own hours, used when `workSameHours` is off; a day is set as a whole |
| `freshAfterSecs` | seconds | 180 | 2 min–1 h | ADB-3 |

## Before a break and notifications

| Key | Type | Default | Range | Owner |
|---|---|---|---|---|
| `headsUp` | bool | true | | PRE-1 |
| `headsUpLead` | seconds | 60 | 5 s–1 h | PRE-1 |
| `toastPos` | `center` \| `right` | `center` | | PRE-3 |
| `finalStyle` | `orb` \| `cursor` \| `off` | `orb` | | PRE-2 |
| `finalSecs` | 3 \| 5 \| 10 | 3 | | PRE-2 |
| `notWelcome` | bool | true | | NOT-2, ADB-5 |
| `notSmart` | bool | true | | NOT-3 |
| `notKeepAwake` | bool | true | | NOT-4 |
| `notSnoozeLimit` | bool | true | | NOT-5 |
| `notOvertime` | bool | false | | PRE-4 (v1.x) |

## Break screen

| Key | Type | Default | Range | Owner |
|---|---|---|---|---|
| `background` | `frosted` \| `wallpaper` \| `dusk` | `frosted` | | BRK-2 |
| `lockButton` | bool | true | | BRK-11 |
| `keepAwake` | `never` \| `long` \| `always` | `long` | | BRK-8 |
| `waitForDone` | bool | false | | BRK-6 |
| `showBattery` | bool | true | | BRK-13 |
| `messagesShort`, `messagesLong` | string list, or absent for the built-in ones | absent | | BRK-3 |

## Sounds

| Key | Type | Default | Range | Owner |
|---|---|---|---|---|
| `sound` | `none` \| `chime` \| `bowl` \| `kalimba` \| `glass` \| `pulse` | `chime` | | SND-1 |
| `volume` | percent | 60 | 0–100 | SND-4 |
| `alertVolume` | percent | 60 | 0–100 | SND-4 |
| `soundHeadsUp`, `soundCountdown`, `soundStart`, `soundEnd`, `soundReady`, `soundWelcome`, `soundOvertime` | bool | true | | SND-3 |
| `tickVolume` | percent | 35 | 0–100 | SND-7 |
| `tickHeadsUp`, `tickCountdown` | bool | true | | SND-7 |
| `tickBreak`, `tickPanel` | bool | false | | SND-7 |
| `soundThemes` | list of themes ([sounds.md](sounds.md#your-own-sound-themes-snd-8)) | empty | ≤ 10 | SND-8 |
| `myTheme` | theme id or absent | absent | | SND-8 |

## Check-ins

| Key | Type | Default | Range | Owner |
|---|---|---|---|---|
| `checkInsOn` | bool | true | | CHK-1 |
| `checkIns` | list ([check-ins.md](check-ins.md#settings)) | Blink, Sit up tall | built-ins + ≤ 5; every 1 min–4 h, shown 3–60 s | CHK-1, CHK-2 |
| `checkInPos` | `top-center` \| `center` \| `top-right` \| `bottom-right` | `top-center` | | CHK-5 |
| `checkInLook` | `glass` \| `skeleton` | `glass` | | CHK-5 |
| `checkInDim`, `checkInRipple` | bool | false | | CHK-5 |
| `checkInHidden` | bool | true | | CHK-5 |
| `checkInVolume` | percent | 50 | 0–100 | CHK-6 |
| `checkInRestart` | bool | true | | CHK-3 |
| `checkInSmartPause` | bool | false | | CHK-3 |
| `checkInCombine` | bool | true | | CHK-3 |

## Smart Pause

| Key | Type | Default | Range | Owner |
|---|---|---|---|---|
| `smartMic` | bool | true | | SMP-1 |
| `smartMicExclude` | bundle IDs | empty | | SMP-1 |
| `smartIgnoreVirtual` | bool | true | | SMP-1 |
| `smartCamera` | bool | false | | SMP-2 |
| `smartVideo` | bool | true | | SMP-3 |
| `smartVideoMode` | `frontmost` \| `any` | `frontmost` | | SMP-3 |
| `smartVideoExclude` | bundle IDs | empty | | SMP-3 |
| `smartFullscreen` | bool | true | | SMP-4 |
| `smartApps` | list of `{id, name, when}` | empty | | SMP-5 |
| `typingDelay` | bool | true | | SMP-6 |
| `smartCooldownSecs` | seconds | 60 | 0–5 min | SMP-7 |
| `maxHoldSecs` | seconds, 0 = never | 0 | 0–24 h | SMP-8 |
| `smartNoticeOff` | hold kinds | empty | | NOT-3 |

## Discipline, break types, shortcuts, data

| Key | Type | Default | Range | Owner |
|---|---|---|---|---|
| `strictness` | `relaxed` \| `balanced` \| `strict` | `balanced` | | DSC-1 |
| `skipHold` | seconds | 5 | 0–10 | DSC-1 |
| `snoozePerDay`, `snoozePerSession` | count, 0 = no limit | 6, 2 | 0–100 | DSC-2 |
| `escEsc` | `skip` \| `snooze` \| `nothing` | `skip` | | BRK-10 |
| `endLongAfter` | percent, 0 = never | 80 | 0, 50, 80 | DSC-6 |
| `breakTypes` | list of types | Lunch, Walk, Coffee, Stepping out | length 1 min–4 h | TYP-1 |
| `shortcuts` | `{action: keys}`, only changes; `""` = removed | empty (the defaults apply) | | APP-7 |
| `keepHistory` | `three-months` \| `year` \| `forever` | `forever` | | HIS-6 |

## Conversions kept for old files

- Durations once stored in minutes (`shortEvery`, `longFor`, `maxHold`) become seconds.
- Check-in keys from their earlier names (`wellness`, `reminders`, `reminder…`) load as `checkIns…`.
- An older `customSounds` map becomes a theme *My sounds*, in use.
- A file without `finalSecs` gets 5 if its countdown is the cursor (it ran 5 s then), else 3.
- A `smartCamera` saved before the camera signal existed resets to off once.
- A file without `language` keeps English (`en`); only new settings follow macOS (APP-11).
