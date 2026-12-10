# 0009 · Plain catalogues, rendered where the text is built

**Status** Accepted · 2026-12-10 · **Applies to** APP-11

## Context

v1.1 adds नेपाली beside English (APP-11). sustau's words are built in three places: the web pages (most of them),
Rust (the menu-bar menu and tooltip, the engine's refusals, Smart Pause reasons, Activity's insights) and, for three
strings, Swift. Both languages need two plural forms (CLDR `one`, `other`), placeholders, and Devanagari digits as
an option. The catalogues must be easy for a native speaker to review and for the next language to copy.

## Decision

- **One JSON catalogue per language** in `locales/` (`en.json`, `ne.json`): dotted keys, `{name}` placeholders,
  plurals as `{one, other}`. Read by small helpers in TypeScript and Rust; no localisation library.
- **Text is rendered where it's built.** Pages render theirs; Rust renders what it builds. The engine builds no words:
  it emits a key and its arguments (`Text`), which the shell puts into words in the language in use, since that
  depends on macOS and the engine stays pure. Swift shows no words of its own: Rust passes them in.
- **Rust resolves the language** (the setting, or macOS's preferred language) and tells every web view, as it does
  the display options.

## Alternatives

- **Fluent** (`fluent-bundle`, `@fluent/bundle`): a richer grammar for languages with more plural forms and cases.
  Two new dependencies and their notices, and a format new to the repo, for two languages that need neither.
- **Rust sends keys and arguments; only the UI renders**: one renderer, but the menu-bar menu is native and needs
  words in Rust anyway, and every effect and event that carries text would change shape.
- **macOS's own localisation** (`.strings` files and `NSLocalizedString`): reaches only Swift, which shows almost
  nothing, and doesn't follow an in-app language choice.

## Consequences

- Two small helpers to keep alike (`src/lib/i18n.ts`, `sustau_core::i18n`), each with tests over the same files.
- Keys are literal at call sites, so a check can prove every key exists and none is unused.
- A language with more plural forms would need the plural rule for it added to both helpers, or a move to Fluent.
