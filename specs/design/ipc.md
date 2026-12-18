# Commands: UI to Rust

What the web views can ask of Rust, through Tauri's `invoke`. Events going the other way are in
[stage.md](stage.md#events-to-the-ui). Code: `src-tauri/src/commands.rs`, `login.rs`, `shortcuts.rs`, `sounds.rs`;
registered in `main.rs`.

Rules: a command never decides break logic, it passes an intent or a setting on; settings are validated in Rust
(`set_setting` refuses a bad value with the reason); a command that needs the history file answers `null` or an
error when there is none (HIS-9).

## Engine and surfaces

| Command | Arguments | Answers | For |
|---|---|---|---|
| `engine_intent` | `intent` (`{"intent": "kebab-case", …}`, [engine.md](engine.md#types)), `preview?` | — | every button on a toast, the break screen or the panel; with `preview` it goes to the stage, never the engine |
| `panel_action` | `action`: `break`, `long`, `snooze5`/`10`/`15`, `pause30`, `pause60`, `pauseday`, `resume`, `custom` (opens the panel's field), `custom:<secs>`, `type:<id>`, `ready-start:<id>`, `ready-later:<id>`, `ready-skip:<id>`, `settings`, `today`, `week`, `smart`, `discipline`, `debug`, `demo`, `gallery:<what>`, `close`, `quit` (asks first in the panel unless `askBeforeQuit` is off; the app menu's `app-quit` asks in the window), `quit-now` | — | the panel, the menu and previews; hides the panel first |
| `check_in_action` | `what`: `done` \| `dismiss` | — | the check-in surface |
| `get_status` | — | the runner's `Status` | the panel and window as they open |
| `get_break` | — | `{view, progress, battery}` or `null` (`battery` as the `battery` event, BRK-13) | a break screen made mid-break |
| `get_smart` | — | the live Smart Pause signals | Smart Pause and Debug pages |
| `debug_state` | — | engine phase, inputs, last log lines | Debug page |
| `choose_app` | — | `{id, name}` (bundle ID and name) or `null` | *Choose…* on Smart Pause lists (an open panel) |
| `get_display` | — | `{reduceTransparency, increaseContrast, reduceMotion}` | every surface as it loads (ACC-3/4/5) |
| `get_language` | — | `{lang: en \| ne, digits: latin \| deva}`, the language in use ([languages](languages.md)) | every surface as it loads (APP-11) |
| `announce` | `text` | — | VoiceOver says it (ACC-1): a toast as it appears, a break as it starts; the same words twice within 2 s are said once |

## Settings

| Command | Arguments | Answers | For |
|---|---|---|---|
| `get_settings` | — | the settings, camelCase ([settings.md](settings.md)) | every page |
| `get_limits` | — | `{key: [min, max]}` from `settings::LIMITS` | controls clamp exactly as Rust validates |
| `set_setting` | `key`, `value` | ok, or the reason it was refused | every control; applies live and emits `settings` |
| `login_item` | — | `{status: enabled \| off \| needs-approval \| not-found \| unavailable, bundle}` | General page (APP-6) |
| `open_login_items` | — | — | *Open Login Items* |
| `shortcut_status` | — | per action: registered, or the clash | General page (APP-7) |
| `shortcut_defaults` | — | `{action: keys}` | *Use ⌃⌥B* |
| `record_shortcut` | `on` | — | lets go of the shortcuts while a row records |

## Help and About (APP-13)

| Command | Arguments | Answers | For |
|---|---|---|---|
| `about` | — | `{version, copyright, links: [{name, label}]}`: the running app's version, `bundle.copyright` from `tauri.conf.json` (compiled in by `build.rs`: Tauri leaves `bundle` out of its runtime config), and the Help menu's links in its order | the About page |
| `open_link` | `name`: `guide` \| `notes` \| `issue` \| `repo` \| `latest` (the newer release a check found, APP-14) | — (an unknown name, or `latest` with no newer version known, opens nothing) | the About page's links and the new-version toast's *What's new*; the Help menu's items are the same names, as `link:<name>` menu IDs |
| `get_update` | — | `{state: idle \| checking \| current \| newer \| failed \| downloading \| ready \| restarting \| install-failed \| by-hand, version?, installable?}` (`version`: the newer one; `installable`: its release has an update archive; `ready`: downloaded and checked, waiting for a break to end; APP-10) | About, as it opens (APP-14) |
| `check_updates` | — | — (the result comes as the `update` event, with the same shape as `get_update`) | About's *Check for updates*; the Help menu's *Check for Updates…* is `check-updates`, which opens About first |
| `install_update` | — | — (progress comes as the `update` event) | the toast's and About's *Install and restart* (APP-10). It installs the newer version Rust already knows, at addresses Rust builds; with nothing installable, or an install already under way, it does nothing. *Download* after a failed install opens `latest` |

The web side never sees or builds a URL (`latest` too: Rust builds it from the version the check read, never from
an address in GitHub's answer): Rust builds each one from the repository's address and the app's version
(`sustau_core::links`) and opens it in the default browser through the platform layer (`Platform::open_url`).

## Your sounds (SND-8)

| Command | Arguments | Answers |
|---|---|---|
| `choose_sound` | `theme`, `slot` | the imported sound, `null` if cancelled, or the reason it was refused |
| `import_sound` | `theme`, `slot`, `path` (a drop) | the imported sound or the reason |
| `remove_sound` | `theme`, `slot` | ok |
| `match_sound` | `theme`, `slot`, `on` | ok |

## History (HIS)

| Command | Arguments | Answers |
|---|---|---|
| `stats_day` | `offset` (0 today, −1 yesterday) | Today's numbers, timeline and insights, or `null` |
| `stats_week` | `offset` | This week's, or `null` |
| `data_info` | — | location, days, rows, size, and `problem` (HIS-9): `null`, `{kind: "fresh-after-damage", broken, error}` or `{kind: "unavailable", path, diskFull, error}`. With no history file it's only `{path, problem}` |
| `history_days_before` | `keep` (a `keepHistory` value) | `{days, from}`: what shortening would delete |
| `delete_history` | — | the new `data_info` |
| `clear_demo` | — | the new `data_info` |
| `reveal_data` | `what?`: `"broken"` for the file set aside at launch | — (*Show in Finder*: the history file; with none, the nearest of it and the folders above it that's there) |
