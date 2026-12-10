# Languages

How sustau shows its words in English and नेपाली (APP-11). Why plain catalogues, rendered where the text is built:
[ADR 0009](../decisions/0009-catalogues-rendered-where-built.md).

## Catalogues

One JSON file per language in `locales/`: `en.json` (the source) and `ne.json`. The UI imports them (Vite) and
`sustau-core` compiles them in (`include_str!`), so both sides read the same files and nothing is loaded at run time.

```json
{
  "break.title.short": "Rest your eyes",
  "break.skipIn": "Skip in {secs}s",
  "time.minutes": { "one": "{n} minute", "other": "{n} minutes" }
}
```

- **Keys** are dotted, by where the text shows (`break.`, `toast.`, `panel.`, `menu.`, `settings.general.`,
  `activity.`, `reason.`, `hold.`, `builtin.`), and always literal at the call site, so a check can find them.
- **Placeholders** are `{name}`. Numbers go in through placeholders and are written by the formatting helpers
  (below), never typed into a catalogue string.
- **Plurals** are an object with the language's plural forms (CLDR): English and Nepali both have `one` and `other`.
  `{n}` is the count.
- **Built-in content** (break types, check-ins, sound themes, the break messages) has keys too: `builtin.type.lunch`,
  `builtin.messages.short` (a list), and so on.
- English is the source. A new string goes into `en.json` and `ne.json` in the same change; a missing `ne` string is
  a failed check, not a silent fallback.

## Who renders

Text is put into words where it's built, in the language the settings say:

- **The UI** (`src/lib/i18n.ts`): `t(key, args)` and the formatting helpers, reactive on the language, so a page
  redraws when it changes.
- **Rust** (`sustau_core::i18n`): `t(lang, key, args)` and the same helpers, for what Rust builds: the menu-bar menu
  and tooltip (`tray.rs`), Activity's insights and labels, panel titles handed to Swift.
- **The engine** builds no words. Its refusals, snooze-out reasons, Smart Pause hold reasons and the custom break's
  name are a `Text` (a key and its arguments), which the shell (runner, stage, tray) puts into words in the language
  in use before anything leaves Rust: the pages still get plain text. The language in use depends on macOS, which
  the engine can't see, and the engine's tests check keys, not wording.
- **Swift** shows no words of its own: the file choosers' titles come from Rust (`sm_choose_app(title)`,
  `sm_choose_sound(title)`), and a sound that can't be read answers an error code that Rust puts into words.

The **language in use** is resolved in Rust: `language` (`system`, `en`, `ne`) and, for `system`, macOS's first
preferred language as the native layer reads it at launch (`Locale.preferredLanguages`; `ne…` means नेपाली).
Rust sends every web view `language {lang, digits}` (`en` | `ne`, `latin` | `deva`) when it changes, and each asks
`get_language` as it loads, like `display`. The page sets `html[lang]`, which picks the type.

## Numbers, dates and times

- **Digits**: one function each side turns 0–9 into ०–९ when `digits` is `deva` (`num` in `src/lib/i18n.ts`,
  `digits` in `sustau_core::i18n`). Every helper that writes a number uses it (`fmt`, `clock`, `dur`, `spoken`,
  `words` in `src/lib/format.ts`; `hm`, `hour_name`, `day_label` in `sustau_core::time`), and so does the clock beside
  the break screen. A catalogue string's own figures are written 0–9 in every catalogue and turned when it's put
  into words; text put into a placeholder as text keeps its digits, so what you typed shows as typed, and a figure
  that's a name (*Tauri 2*, a version, a key in a shortcut) goes in as text. In `Lang` (Rust) the digits travel with
  the language: `Lang::Ne(Digits::Deva)`.
- **Times of day and long dates**: `Intl` with `ne-NP` and `numberingSystem` from `digits` (`timeOfDay`, `dateIn` in
  `src/lib/format.ts`), which writes नेपाली's own clock (CLDR's: 24-hour); in English, the system's own locale, so
  English reads as macOS writes it. Rust formats its few times itself from the catalogue.
- **Durations, day and month names**: from the catalogue (`time.*`, `day.*`, `month.*`); chrono's English names
  aren't used for anything shown. Dates are Gregorian.

## Built-in content

Built-in break types, check-ins and sound themes keep their English name in the settings file, as now. A built-in
(known `id`) whose stored name is still its English name shows the catalogue's name; once you rename it, it shows
what you typed. Break messages left as built in (`messagesShort` absent, a type's `messages` absent) come from the
catalogue; a list you edited shows as you wrote it. Activity shows a recorded break's name the same way: a built-in's
(or *Custom break*) while it's the English one, what you typed as typed.

## Type

`html[lang=ne]`: `--ui` puts macOS's Devanagari face (Kohinoor Devanagari) first for Devanagari text, and `--display`
uses the bundled Tiro Devanagari Hindi, upright (Devanagari has no italic). The clock face keeps SF Pro Rounded for
Latin digits; Devanagari digits come from the Devanagari face. Headlines get the line height Devanagari's marks
need, and nothing in नेपाली is letter-spaced (it would pull a word's letters apart). The glyph forms Nepali uses are
checked by the native speaker (APP-11 AC10).

## Checks

- **Catalogues** (`src/lib/i18n.test.ts`, `crates/sustau-core/src/i18n.rs`): the same keys in every language, the
  same placeholders per key, the plural forms each language needs, every key the code uses present and none unused
  (call sites are found by their literal keys).
- **The test language** `qps`: every string marked `⟦…⟧` and padded about a third longer. Previews take
  `?lang=qps`, the app `SUSTAU_LANG=qps` (debug builds and `SUSTAU_FAST` only). Text without the marks wasn't moved
  into the catalogues; text that's cut off won't fit a longer translation. `PREVIEW_LANG=qps
  scripts/preview/scenarios.sh <dir>` renders every scenario so and lists, per view, the text it shows unmarked
  (APP-11 AC8). Expect only what the previews feed in as data: names and apps you'd have typed or picked, file
  names, and the text the mocks send in Rust's place (the fixtures are rendered in English).
- **Rust in the test language** (`tray.rs`, `history/tests.rs`): the menu, its tooltip, the hold's reason and every
  word of Activity's stats come out marked.
- **Previews in both languages**: `?lang=ne` for every scenario (`PREVIEW_LANG=ne scripts/preview/scenarios.sh
  <dir>`, `&digits=latin` for 0–9); each view also lists the text it shows with English words or 0–9 in it. The
  stats fixtures are rendered by Rust in each language (`make-fixtures.sh`), so Activity previews in नेपाली too.
- **Fit** (APP-11 AC9): `PREVIEW_FIT=1` (with or without `PREVIEW_LANG`) has each view list the text cut off by its
  box (or by a box around it), out past the surface's sides, or drawn over other text. Hidden text doesn't count:
  faded out, behind `aria-hidden`, inside a closed drawer, or under a popover. Read the list, then look at the
  picture: two lines that touch by a descender can be fine, a word cut in half never is.

## Limits

- What macOS draws (a file chooser's buttons, the system's own menu items) follows macOS's language.
- The time fields (work hours, a break's set time) are macOS's own, so they write a time as macOS does: its 12/24-hour
  setting and its digits. A number you type into a field stays as typed (0–9); the text around it follows the language.
- Some text stays English on purpose: the Debug page (for developers), the refusals of settings the pages never
  send (the guards in `Settings::validate`), the issue template behind *Report an Issue…*, the copyright notice in About, the console and log, and
  errors from SQLite or macOS shown as they come. A language's own name in the Language list is written in that
  language, and *sustau* / *सुस्ताउ* are names.
- VoiceOver reads Devanagari with the voices macOS has.
