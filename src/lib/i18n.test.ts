import { expect, test } from "vitest";
import { answers, emit } from "../test/tauri";
import { CATALOGUES, followLanguage, language, t, tl } from "./i18n";

const flush = () => new Promise((r) => setTimeout(r, 0));

/** Every source file that may use a key: the UI, the engine and the shell. Tests are left out, so a key only a
 *  test names counts as unused. */
const SOURCES = import.meta.glob(
  [
    "/src/**/*.{ts,tsx}",
    "/crates/sustau-core/src/**/*.rs",
    "/src-tauri/src/**/*.rs",
    "!**/*.test.{ts,tsx}",
    "!**/tests.rs",
  ],
  { query: "?raw", import: "default", eager: true },
) as Record<string, string>;
const sources = () => Object.values(SOURCES).join("\n");

/** The placeholders a catalogue string names, sorted. */
const holes = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

/** Every string of an entry: itself, its plural forms or its list. */
function strings(v: unknown): string[] {
  if (typeof v === "string") return [v];
  if (Array.isArray(v)) return v as string[];
  return Object.values(v as Record<string, string>);
}

/// Proves APP-11 AC1.
test("every key the code uses is in the catalogue, and none is unused", () => {
  const en = CATALOGUES.en;
  const keys = Object.keys(en);
  const firsts = new Set(keys.map((k) => k.split(".")[0]));
  const code = sources();
  expect(Object.keys(SOURCES).some((f) => f.endsWith("stage.rs"))).toBe(true); // the Rust is read too
  // every literal that reads as a key (dotted, starting with one of the catalogue's first parts)
  const used = new Set(
    [...code.matchAll(/["'`]([a-zA-Z][\w-]*(?:\.[\w-]+)+)["'`]/g)]
      .map((m) => m[1])
      .filter((k) => firsts.has(k.split(".")[0])),
  );
  const missing = [...used].filter((k) => !(k in en) && !/\.(json|db|tsx?|rs|md|wav|aiff|plist|app)$/.test(k));
  expect(missing).toEqual([]);
  expect(keys.filter((k) => !used.has(k))).toEqual([]);
});

/// Proves APP-11 AC1.
test("the catalogues have the same keys, placeholders and plural forms", () => {
  const en = CATALOGUES.en as Record<string, unknown>;
  for (const [k, v] of Object.entries(en)) {
    // a plural's forms take the same placeholders, `n` among them
    if (v && typeof v === "object" && !Array.isArray(v)) {
      const p = v as Record<string, string>;
      expect(Object.keys(p).sort(), k).toEqual(["one", "other"]);
      expect(holes(p.one), k).toEqual(holes(p.other));
      expect(holes(p.other), k).toContain("n");
    }
    for (const s of strings(v)) expect(s.trim(), k).not.toBe(""); // nothing left blank
  }
  for (const [lang, cat] of Object.entries(CATALOGUES as Record<string, Record<string, unknown>>)) {
    if (lang === "en") continue;
    expect(Object.keys(cat).sort(), lang).toEqual(Object.keys(en).sort());
    for (const [k, v] of Object.entries(en)) {
      const w = cat[k];
      expect(typeof w, `${lang} ${k}`).toBe(typeof v);
      if (typeof v === "string") expect(holes(w as string), `${lang} ${k}`).toEqual(holes(v));
      else if (!Array.isArray(v)) expect(holes((w as Record<string, string>).other), `${lang} ${k}`).toEqual(
          holes((v as Record<string, string>).other),
        );
    }
  }
});

/// Proves APP-11 AC8 (the marks themselves; previews show where nothing was left out).
test("the test language marks and lengthens every string, placeholders filled first", async () => {
  answers.get_language = { lang: "en", digits: "latin" };
  const un = await followLanguage("?lang=qps");
  await flush();
  expect(language().lang).toBe("qps");
  expect(t("reason.skipUnlocksIn", { secs: 3 })).toBe(`⟦Skip unlocks in 3s${"~".repeat(6)}⟧`);
  expect(t("time.minutes", { n: 1 })).toBe("⟦1 minute~~~⟧");
  expect(tl("builtin.messages.short").every((s) => s.startsWith("⟦") && s.endsWith("⟧"))).toBe(true);
  un();
});

/// Proves APP-11 AC3 (the UI's side: the language Rust says is in use reaches every page at once).
test("the language in use reaches the page now and on every change", async () => {
  answers.get_language = { lang: "qps", digits: "latin" };
  const un = await followLanguage("");
  await flush();
  expect(language().lang).toBe("qps");
  emit("language", { lang: "en", digits: "latin" });
  expect(language().lang).toBe("en");
  expect(t("time.minutes", { n: 5 })).toBe("5 minutes");
  expect(document.documentElement.lang).toBe("en");
  un();
});
