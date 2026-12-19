# Menu bar and app shell

sustau lives in the menu bar. The menu-bar item, its panel and menu, the app window, shortcuts and launch at login.

## Requirements

### APP-1 · A menu-bar app
**Scope** v1

No Dock icon, except while the app window (Activity / Settings) is open: then it's in the Dock and ⌘Tab like any
app, so it's easy to get back to.

**Acceptance**

- **AC1** With the window closed sustau isn't in the Dock or ⌘Tab; with it open, it is in both; closing it takes it out again. → manual

### APP-2 · The menu-bar item
**Scope** v1 · **Default** icon and time

The mark and a compact countdown ("12m", "45s"), or the icon alone, or the time alone. The mark shows the state:
working (its ring filling), held, paused, off hours, on a break, away (APP-2a).

**Settings** `menuBar`

**Acceptance**

- **AC1** The countdown is compact: minutes, then seconds in the last minute. → test `src-tauri/src/tray.rs::titles_are_compact`
- **AC2** Each state has its mark. → test `src-tauri/src/tray.rs::icon_states`

### APP-2a · Away in the menu bar
**Scope** v1 · **Default** on

Once you're away (ADB-2) the mark rests: its canopy becomes 12 dots that light up clockwise as the time away comes
to a fresh start (*R*, ADB-3), with a small "z" beside it; all lit, the ring closes, so you can see you'll come back
to a fresh start. No countdown beside it while away (it would be frozen). The panel says *Away for* with the time
counting up, its ring filling the same way, and *Fresh start in 1:20* or *Fresh start when you're back*.

**Acceptance**

- **AC1** Away, the mark rests and its dots show how close a fresh start is; there's no countdown. → test `src-tauri/src/tray.rs::away_shows_rest_and_how_close_a_fresh_start_is`
- **AC2** The panel, opened while away, counts the time away up and says when the fresh start comes. → manual

### APP-3 · The panel
**Scope** v1

A left click opens a tinted glass panel under the menu-bar item, with keyboard focus:
- the next break and the chautari in a ticking clock (it ticks while the count runs, stops when it stops), the
  time rolling, the current hold's reason (SMP-9);
- chips for today's screen time and breaks taken (they open Today and This week) and Smart Pause (it opens its
  page);
- tiles: **Break now ▸** (your break types and *Custom…*, TYP-2), **Long break**, **Snooze ▸** 5 / 10 / 15,
  **Pause ▸** 30 m / 1 h / until tomorrow, or **Resume**;
- a *Lunch is ready · Start* row while a scheduled type waits (TYP-9);
- a footer with Settings (gear, bottom left), the सुस्ताउ wordmark, and Quit (bottom right), which asks first
  (APP-12).

Keys: the arrows move between tiles, Tab, Return selects, Esc closes, B / S / P, ⌘, for Settings, ⌘Q. It closes on
Esc, an action, a click outside or switching apps; clicking the item again toggles it. Focus goes back to your app
when it closes.

**Acceptance**

- **AC1** A click opens the panel with focus, the arrows and letters work, and Esc, a click outside or an action closes it, giving focus back to the app in front. → manual
- **AC2** Each tile and chip does what it says. → manual

### APP-4 · The right-click menu
**Scope** v1

A compact native menu: **Take a break ▸** (your types, *Custom…*), snooze, pause.

**Acceptance**

- **AC1** The menu lists your break types, turned-off ones left out. → test `src-tauri/src/tray.rs::menu_lists_your_break_types`
- **AC2** Each item works from a right click. → manual

### APP-5 · The app window
**Scope** v1

One window, the same look on every OS, with a sidebar in two groups: **Activity** (Today, This week) and
**Settings** (General, Breaks, Heads-up & alerts, Break screen, Sounds, Check-ins, Smart Pause, Discipline, Data &
privacy, About). Changes apply at once. Pop-ups have Preview buttons. A plain-English summary of the rhythm sits on
the Breaks page.

**Acceptance**

- **AC1** Settings files missing keys, with keys no longer known, or not JSON at all load with defaults for what's missing. → test `crates/sustau-core/src/settings.rs::json_uses_ui_keys_and_tolerates_old_files`
- **AC2** Settings files from before lengths were in seconds are converted. → test `crates/sustau-core/src/settings.rs::files_from_before_seconds_are_converted`
- **AC3** Every page opens from the sidebar, a change applies without restarting, and each Preview button shows its pop-up. → manual

### APP-6 · Launch at login
**Scope** v1 · **Default** on

As the app's own login item. sustau turns it on by itself once, on its first launch; after that the switch
(General) and System Settings › Login Items change it, and the switch shows what macOS has. If macOS waits for
your OK, the row says so, with *Open Login Items*.

**Acceptance**

- **AC1** Installed in Applications, the first launch adds sustau to Login Items; turning the switch off removes it, and turning it off in System Settings shows as off. → manual

### APP-7 · Global shortcuts
**Scope** v1 · **Default** ⌃⌥B break now, ⌃⌥P pause / resume, ⌃⌥S snooze 5 min, ⌃⌥M panel; break types unassigned

Take a break now, pause / resume, snooze 5 min, open the panel, and one per break type. Recorded on the General
page (click, type the keys, Esc cancels, × removes). They need ⌘, ⌃ or ⌥ (or are a function key), and each keys is
used once; a row says when macOS refused its keys. *Pause / resume* pauses until pressed again. A break type's
shortcut goes when the type is deleted and sleeps while it's turned off. They work while a toast is up. The four
fixed actions have defaults that can be re-recorded or removed (*Use ⌃⌥B* puts one back), and a removed one stays
removed.

**Settings** `shortcuts`

**Acceptance**

- **AC1** Shortcuts read like macOS writes them and map to the right key codes. → test `crates/sustau-core/src/shortcut.rs::shortcuts_parse_to_carbon_codes_and_read_like_macos`
- **AC2** A shortcut needs a real modifier and a known key. → test `crates/sustau-core/src/shortcut.rs::a_shortcut_needs_a_real_modifier_and_a_known_key`
- **AC3** Each shortcut is used once, for an action that exists. → test `crates/sustau-core/src/shortcut.rs::each_shortcut_is_used_once_for_an_action_that_exists`
- **AC4** The fixed actions have defaults you can change or remove, and a removed one stays removed. → test `crates/sustau-core/src/shortcut.rs::the_fixed_actions_have_defaults_you_can_change_or_remove`
- **AC5** A break type's shortcut follows the type. → test `crates/sustau-core/src/settings.rs::shortcuts_have_defaults_and_follow_your_break_types`
- **AC6** Each default works from another app, also while a toast is up; a newly recorded one works at once. → manual

### APP-8 · Debug page
**Scope** v1

A hidden page (⌥-click the panel's ring) with a live view of idle time, the engine's state, holds, and every Smart
Pause signal.

**Acceptance**

- **AC1** ⌥-click on the panel's ring opens the Debug page, and its values change live. → manual

### APP-9 · First-run onboarding
**Scope** v1.x

Interval, length, launch at login, on the first run.

### APP-10 · Updates
**Scope** v1.x · **Default** on

sustau installs a new version itself when you choose to, built on APP-14's check
([ADR 0010](../decisions/0010-in-app-updates.md)). No dragging, no Finder dialog, and no *Open Anyway*.

- **Offered:** when a check finds a newer published release that carries an update archive (`sustau-<version>.zip`
  and its signature, `sustau-<version>.zip.sig`), the new-version toast offers **Install and restart** beside
  *Later* and *What's new*, and About offers it beside *What's new*. The toast tells each version once, as APP-14
  says; About offers it for as long as that version is newer, also after a restart. A release without an archive is
  told as before, with nothing to install.
- **Only when you choose:** nothing downloads until you choose *Install and restart*; choosing it again while it
  downloads does nothing. Both files come from the release on `github.com`, at addresses sustau builds itself from
  the version, with nothing but sustau's version in the `User-Agent` (NFR-3). About says *Downloading…*.
- **Signed and checked:** the archive must carry a valid signature by the key built into sustau. Once unpacked, the
  app inside must be sustau, at the version offered, and its code signature must check. If anything doesn't, nothing
  is replaced, the running version carries on, and About says *Couldn't update* with **Download**, which opens the
  release's page.
- **Never during a break:** while anything of a break is on screen (the heads-up, the break, a check-in) or another
  pop-up is, the restart waits, and About says *Restarts after this break*. Then sustau quits without asking (APP-12).
- **The restart:** sustau saves its state as on any quit, the new version takes the old one's place, and it opens
  again by itself. Settings, history and *Launch at login* stay. If the swap itself fails, sustau doesn't quit: About
  says *Couldn't update* with **Download**.
- **When it can't:** if sustau can't replace itself (a standard account, an app installed by another user, or one
  running from the disk image or from where it was downloaded), it asks for no password: About says *Update by hand*
  with **Download**.

**Settings** `checkUpdates` (APP-14)

**Acceptance**

- **AC1** A release is installable only when GitHub's answer lists both `sustau-<version>.zip` and `sustau-<version>.zip.sig`; the addresses are built from the repository and the version, never taken from the answer. → test `crates/sustau-core/src/update.rs::an_update_is_installable_only_with_both_files_at_addresses_built_here`
- **AC2** Once the update is ready, the restart waits while anything of a break is on screen, and comes when nothing is. → test `crates/sustau-core/src/update.rs::the_restart_waits_until_nothing_of_a_break_is_on_screen`
- **AC3** Whether the newer version is installable is kept across a restart, so About offers *Install and restart* before the next check. → test `crates/sustau-core/src/update.rs::whether_it_is_installable_is_kept_across_a_restart`
- **AC4** The new-version toast offers *Install and restart* with *Later* and *What's new* when the version is installable, and only *Later* and *What's new* when it isn't; *Install and restart* sends `install_update`. → test `src/surfaces/Toast.test.tsx::the new-version toast offers Install and restart only when the version can be installed`
- **AC5** When the version is installable, About offers *Install and restart* beside *What's new*, and says *Downloading…*, *Restarts after this break*, *Restarting…*, *Couldn't update* with *Download*, or *Update by hand* with *Download*. → test `src/surfaces/SettingsPages.test.tsx::About offers Install and restart for an installable version and says how the install goes`
- **AC6** On a build: a copy of the previous version outside Applications (moved there by Finder), on the test profile with a faked newer release, updates with *Install and restart*: it opens again as the new version without macOS's warning for downloaded apps, with its settings and history. → manual
- **AC7** On a build: an archive with one byte changed, or signed by another key, is refused: nothing is replaced and the running version carries on. → manual
- **AC8** On a build: a copy that can't be replaced says *Update by hand* and asks for no password. → manual
- **AC9** Choosing *Install and restart* shows, in the network monitor, only the downloads of that release's archive and signature from `github.com` (and the GitHub host it redirects to); without that choice, none. → manual
- **AC10** On the maintainer's Mac, after updating the copy in Applications from a published release, *Launch at login* is still on and opens the new version. → manual

### APP-11 · Languages
**Scope** v1 · **Default** follow macOS

Everything sustau shows, in English or नेपाली. *Language* (Settings › General) is *Follow macOS*, *English* or
*नेपाली*, applied at once like any setting: the window, the menu-bar panel and menu, toasts and the break screen
redraw in the new language without a restart. *Follow macOS* means नेपाली when Nepali is first in macOS's preferred
languages, English otherwise. A settings file from before languages existed keeps English.

- **Words**: every word sustau shows, whether the page or Rust builds it (the menu, a refusal, a Smart Pause reason,
  an Activity insight), and what VoiceOver says. Plurals follow the language.
- **Numbers**: in नेपाली, Devanagari digits (१२:४५, ६४%) everywhere a number shows, the rolling countdown included;
  *Devanagari digits* off shows 0–9. English always shows 0–9.
- **Dates and times**: day and month names, times and durations in the chosen language. Dates are Gregorian.
- **Built-in content**: the built-in break types, check-ins, sound themes and break messages show in the chosen
  language until you change them; what you typed shows as you typed it.
- **Type**: नेपाली text in macOS's Devanagari face, headlines in the bundled Tiro Devanagari.
- **Fit**: nothing is cut off or overlaps in either language.

What macOS draws itself (the buttons of a file chooser) is in macOS's language.

**Settings** `language`, `devanagariDigits`

**Acceptance**

- **AC1** Every string sustau shows is in one catalogue per language; the catalogues have the same keys, placeholders and plural forms, every key the code uses is in them and none is unused. → test `src/lib/i18n.test.ts::every key the code uses is in the catalogue, and none is unused`
- **AC2** *Follow macOS* picks नेपाली when Nepali is macOS's first preferred language and English otherwise; new settings follow macOS and files from before keep English. → test `crates/sustau-core/src/i18n.rs::follow_macos_picks_nepali_only_when_it_comes_first`
- **AC3** Changing the language redraws what's on screen at once (the window, the panel, the menu-bar menu and its tooltip, a break screen), without a restart. → manual
- **AC4** Text built in Rust (the menu, refusals, Smart Pause reasons, Activity insights) is in the chosen language. → test `crates/sustau-core/src/history/tests.rs::activity_words_come_in_the_language_asked_for`
- **AC5** In नेपाली numbers show in Devanagari digits by default, the rolling digits and the battery included; with *Devanagari digits* off they show 0–9; English always shows 0–9. → test `src/lib/i18n.test.ts::नेपाली writes Devanagari digits unless they're turned off; English always writes 0–9`
- **AC6** Plurals, times, durations and day and month names follow the language; dates are Gregorian. → test `src/lib/i18n.test.ts::plurals, durations, times of day and day names follow the language; dates are Gregorian`
- **AC7** Built-in break types, check-ins, sound themes and messages show in the chosen language until changed; your own text shows as typed. → test `src/lib/i18n.test.ts::built-in names and messages show in the language until changed; your own text shows as typed`
- **AC8** In the test language (every catalogue string marked and lengthened), every preview scenario shows only marked text: nothing was left out of the catalogues. → manual
- **AC9** Every preview scenario, and the real surfaces, show nothing cut off or overlapping in English and in नेपाली. → manual
- **AC10** नेपाली UI text is in macOS's Devanagari face and headlines in Tiro Devanagari, with the glyph forms Nepali uses. → manual
- **AC11** VoiceOver gets नेपाली labels and announcements. → manual
- **AC12** A native speaker has reviewed every नेपाली string in context. → manual

### APP-12 · Asking before quitting
**Scope** v1 · **Default** on

Quitting stops everything: breaks, Smart Pause and the record of your day, until sustau is opened again. So Quit
first asks *Quit sustau?*, with what stops, **Cancel** and **Quit**. Cancel has the focus, so a stray Return keeps
sustau running. ⌘Q again or Quit quits; Esc, Cancel or clicking away doesn't. It asks where you quit from:
- the panel (its button or ⌘Q): in the panel, in place of the tiles;
- the right-click menu: it opens the panel on the question;
- the app window (⌘Q, or *sustau › Quit sustau*): in a sheet over the window.

*Ask before quitting* (Settings › General) turns the question off. Logging out or shutting down never asks, nor
does the restart after you choose *Install and restart* (APP-10).

**Settings** `askBeforeQuit`

**Acceptance**

- **AC1** Quit in the panel asks first, with Cancel focused; Esc or Cancel goes back and nothing quits; ⌘Q again quits. → test `src/surfaces/Panel.test.tsx::Quit asks first, with Cancel focused; Esc and Cancel keep sustau running, ⌘Q again quits`
- **AC2** The panel opened by the menu's Quit shows the question. → test `src/surfaces/Panel.test.tsx::the menu's Quit opens the panel on the question`
- **AC3** With *Ask before quitting* off, the panel's Quit quits at once. → test `src/surfaces/Panel.test.tsx::with Ask before quitting off, Quit quits at once`
- **AC4** The question is on by default, also for settings saved before it existed, and turning it off is kept. → test `crates/sustau-core/src/settings.rs::quitting_asks_first_unless_turned_off`
- **AC5** From the right-click menu, Quit opens the panel on the question, and in the window ⌘Q and *sustau › Quit sustau* ask in a sheet; with the setting off both quit at once. → manual
- **AC6** In the window, the question has Cancel focused; Esc or Cancel keeps sustau running, and ⌘Q again quits. → test `src/surfaces/Window.test.tsx::⌘Q in the window asks in a sheet with Cancel focused; Esc keeps sustau running, ⌘Q again quits`

### APP-13 · Help and About
**Scope** v1

One About, the Settings page, and a Help menu with the project's links.

- **About** (Settings › About): the mark, सुस्ताउ, the tagline, the version of the running app, the copyright and
  licence, the font credits, and the Help menu's links. The app menu's *About sustau* opens the window on this page;
  there's no second About dialog.
- **The Help menu** (in the app menu, while the window is open):
  - **sustau User Guide**: the user guide on GitHub at this version's tag, so it describes the app you have;
  - **Release Notes**: this version's release on GitHub;
  - **Report an Issue…**: a new GitHub issue with the body filled in with a short template and the sustau version,
    the macOS version and "Apple silicon". You see it and can change it before you submit it; sustau sends nothing;
  - a separator, then **sustau on GitHub**: the repository.

A link opens in your browser. sustau only opens these fixed links, each built from the one repository address and
the app's version; a page can ask for a link only by its name.

**Acceptance**

- **AC1** The links are the repository's, at the running version's tag; the issue's body names the version, the macOS version and "Apple silicon", and is URL-encoded. → test `crates/sustau-core/src/links.rs::links_point_at_this_version_and_the_issue_body_is_encoded`
- **AC2** Only a link's name opens anything: an unknown name opens nothing. → test `crates/sustau-core/src/links.rs::only_known_names_have_a_link`
- **AC3** The About page shows the running version, the copyright and licence and the Help menu's links, and a link asks for itself by name. → test `src/surfaces/SettingsPages.test.tsx::About shows the version, the copyright and the links, and opens a link by name`
- **AC4** Each Help menu item opens its page in the browser, and *About sustau* opens Settings › About. → manual

### APP-14 · Hearing about new versions
**Scope** v1 · **Default** on

Once a day sustau asks GitHub which version is the latest published release, and if it's newer than the one running,
a toast says so: *sustau 1.1.0 is out*, with **Later** and **What's new**, which opens that release's page in your
browser. When the release can be installed, the toast and About also offer *Install and restart* (APP-10).

- **When:** about a minute after launch, unless the last check was less than 24 h ago, then every 24 h; a restart
  doesn't check again sooner. Nothing polls in between (NFR-1).
- **What it sends:** one HTTPS request for the repository's latest release, with sustau's version in its
  `User-Agent`; no IDs, cookies or account (NFR-3). Drafts and pre-releases never count; with no published release
  yet, you're up to date.
- **Told once:** each newer version is told once. *Later* (or ×, Esc, a swipe, or letting it go) keeps it quiet
  until a newer one comes out. The toast waits while a break or another toast is on screen, and a heads-up that
  comes while it's up takes its place, to show again after.
- **Quiet on failure:** offline, an error or GitHub's rate limit shows nothing, and it tries again at the next due
  time.
- **By hand:** *Check for Updates…* in the Help menu opens Settings › About and checks; About's **Check for
  updates** says the result in place: *You're up to date*, *sustau 1.1.0 is out* with *What's new*, or *Couldn't
  check*. It works with the daily check off, and never shows the toast.
- **Off:** *Check for updates* (Settings › General) turns the daily check off; then sustau makes no request unless
  you check by hand.

**Settings** `checkUpdates`

**Acceptance**

- **AC1** Versions compare by semantic versioning (1.0.0 is newer than 1.0.0-rc.2, 1.10.0 than 1.9.0), and a tag that isn't `v` and a version is ignored. → test `crates/sustau-core/src/update.rs::versions_compare_by_semver`
- **AC2** A check is due a minute after launch, then 24 h after the last one, also across a restart; turned off, never on its own. → test `crates/sustau-core/src/update.rs::a_check_is_due_a_minute_after_launch_then_daily`
- **AC3** GitHub's answer: a release gives its version; no published release (404) is up to date; another status, a rate limit or an answer that isn't a release is a failed check, which tells nothing. → test `crates/sustau-core/src/update.rs::reads_githubs_answer_and_is_quiet_on_failure`
- **AC4** A newer version is told once; after that, only a newer one is told, also across a restart. → test `crates/sustau-core/src/update.rs::each_new_version_is_told_once`
- **AC5** The toast waits while a break or another toast is on screen. → test `crates/sustau-core/src/update.rs::the_notice_waits_until_nothing_is_on_screen`
- **AC6** The toast says *sustau 1.1.0 is out* with *Later* and *What's new*; *What's new* opens the release by name. → test `src/surfaces/Toast.test.tsx::the new-version toast names the version and opens What's new by name`
- **AC7** About checks by hand and says *Checking…*, *You're up to date*, *sustau 1.1.0 is out* with *What's new*, or *Couldn't check*. → test `src/surfaces/SettingsPages.test.tsx::About checks for updates by hand and says the result in place`
- **AC8** In a release build, a network monitor shows one request to `api.github.com` about a minute after launch and none after that within the day; with *Check for updates* off, none. → manual
- **AC9** A faked newer release (`SUSTAU_UPDATE_URL`) shows the toast once; *Later* keeps it quiet until a newer one; *What's new* opens its release; *Check for Updates…* opens About and says the result. → manual
