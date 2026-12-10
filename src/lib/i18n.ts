import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import en from "../../locales/en.json";
import ne from "../../locales/ne.json";

/** APP-11: sustau's words, from one catalogue per language (`locales/*.json`, specs/design/languages.md). Rust reads
 *  the same files (`sustau_core::i18n`) for what it builds. Every key is a literal at its call site, so the types
 *  and `i18n.test.ts` can prove it exists and none is unused.
 *
 *  `t()` reads the language signal, so call it where Solid tracks it (in JSX or a function a component calls), never
 *  once at module level: the words must change when the language does. */

export type Lang = "en" | "ne" | "qps";
export type Digits = "latin" | "deva";
export type Language = { lang: Lang; digits: Digits };

type Catalogue = typeof en;
type Plural = { one: string; other: string };
/** A key whose value is a string or plural forms. */
export type Key = { [K in keyof Catalogue]: Catalogue[K] extends string | Plural ? K : never }[keyof Catalogue];
/** A key whose value is a list (the built-in break messages). */
export type ListKey = { [K in keyof Catalogue]: Catalogue[K] extends string[] ? K : never }[keyof Catalogue];
export type Args = Record<string, string | number>;

/** Every catalogue, by language. The test language reads English and marks it. */
export const CATALOGUES: Record<"en" | "ne", Record<string, unknown>> = { en, ne };

export const [language, setLanguage] = createSignal<Language>({ lang: "en", digits: "latin" });

const catalogue = (lang: Lang) => (lang === "ne" ? CATALOGUES.ne : CATALOGUES.en);

/** `key` in the language in use: `{name}` placeholders filled (numbers in the language's digits), and for plural
 *  forms the one `n` asks for (CLDR: `one` for 1, `other` otherwise, in English and Nepali). */
export function t(key: Key, args: Args = {}): string {
  const { lang } = language();
  const v = catalogue(lang)[key] as string | Plural | undefined;
  const pattern = typeof v === "string" ? v : v ? (args.n === 1 ? v.one : v.other) : key;
  // the catalogue's own figures in the language's digits; text arguments as given (what you typed, as typed)
  return mark(fill(num(pattern), args), lang);
}

/** A list from the catalogue, each item in the language in use. */
export function tl(key: ListKey): string[] {
  const { lang } = language();
  return ((catalogue(lang)[key] as string[] | undefined) ?? []).map((s) => mark(num(s), lang));
}

/** A number, or any text with digits in it, in the language's digits (०–९ in नेपाली with Devanagari digits). A digit
 *  touching a Latin letter is part of a name or a typed example (MP3, F5, `20m`) and stays as it is. */
export function num(n: number | string): string {
  const s = String(n);
  if (language().digits !== "deva") return s;
  // a figure (digits, and `.` or `:` between digits) touching a Latin letter keeps its digits
  return s.replace(/(?<![A-Za-z0-9])[0-9]+(?:[.:][0-9]+)*(?![A-Za-z0-9])/g, (f) =>
    f.replace(/[0-9]/g, (d) => String.fromCharCode(0x0966 + Number(d))));
}

/** For `Intl` (times of day, long dates): नेपाली's locale and digits, or the system's own for English, so English
 *  reads as macOS writes it (12- or 24-hour). */
export function intl(): { locales: string[]; numberingSystem?: string } {
  const { lang, digits } = language();
  if (lang !== "ne") return { locales: [] };
  return { locales: ["ne-NP"], numberingSystem: digits === "deva" ? "deva" : "latn" };
}

function fill(pattern: string, args: Args): string {
  return pattern.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const v = args[name];
    if (v === undefined) return whole;
    return typeof v === "number" ? num(v) : v;
  });
}

/** The test language's mark: `⟦text~~~⟧`, a third longer (the same as `sustau_core::i18n`). */
export function mark(s: string, lang: Lang = language().lang): string {
  if (lang !== "qps") return s;
  return `⟦${s}${"~".repeat(Math.ceil([...s].length / 3))}⟧`;
}

/** `?lang=ne` or `?lang=qps` forces a language, for previews (scripts/preview/); `&digits=latin` turns नेपाली's
 *  Devanagari digits off. */
export function forcedLang(search: string): Language | null {
  const q = new URLSearchParams(search);
  const l = q.get("lang");
  if (l !== "en" && l !== "ne" && l !== "qps") return null;
  return { lang: l, digits: l === "ne" && q.get("digits") !== "latin" ? "deva" : "latin" };
}

/** Follow the language in use for this page's lifetime: now (`get_language`), and whenever Rust says it changed
 *  (`language`). Sets `html[lang]`, which picks the type. */
export function followLanguage(search = location.search) {
  const force = forcedLang(search);
  const set = (l: Partial<Language> | null | undefined) => {
    const v: Language = force ?? { lang: "en", digits: "latin", ...(l ?? {}) };
    setLanguage(v);
    document.documentElement.lang = v.lang === "qps" ? "en" : v.lang;
  };
  set(null);
  invoke<Language>("get_language").then(set, () => {});
  return listen<Language>("language", (e) => set(e.payload));
}
