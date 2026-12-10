import { intl, type Key, num, t } from "./i18n";

// Numbers and durations as sustau writes them, in the language in use (APP-11): the words come from the catalogue,
// the digits from `num`.

const pad = (n: number) => String(n).padStart(2, "0");

/** A time of day as the language writes it: "1:51 PM" (or 13:51, as macOS has it) in English, "अपराह्न १:५१" in
 *  नेपाली (APP-11). */
export const timeOfDay = (d: Date) => {
  const { locales, numberingSystem } = intl();
  return d.toLocaleTimeString(locales, { hour: "numeric", minute: "2-digit", numberingSystem });
};
/** A date as the language writes it (Gregorian): `{ day: "numeric", month: "long" }` → "3 December", "३ डिसेम्बर". */
export const dateIn = (d: Date, parts: Intl.DateTimeFormatOptions) => {
  const { locales, numberingSystem } = intl();
  return d.toLocaleDateString(locales, { ...parts, numberingSystem });
};
/** 754 → "12:34" (countdowns). */
export const fmt = (s: number) => num(`${Math.floor(Math.max(0, s) / 60)}:${pad(Math.max(0, s) % 60)}`);
/** 278 → "04:38" (the panel clock, zero-padded). */
export const clock = (s: number) => {
  const v = Math.max(0, s);
  const h = Math.floor(v / 3600), m = Math.floor((v % 3600) / 60), sec = v % 60;
  return num(h ? `${h}:${pad(m)}:${pad(sec)}` : `${pad(m)}:${pad(sec)}`);
};
/** 2820 → "47m", 4000 → "1h 6m" (durations in chips). */
export const dur = (s: number) =>
  s >= 3600 ? t("time.chipHm", { h: Math.floor(s / 3600), m: Math.floor((s % 3600) / 60) }) : t("time.chipMin", { n: Math.floor(s / 60) });
/** 45 → "45 s", 90 → "1 min 30 s", 5400 → "1 h 30 min" (sentences). */
export const spoken = (s: number) => {
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60;
  if (!h && !m) return t("time.s", { n: sec });
  if (!h && sec) {
    if (m < 10) return `${t("time.min", { n: m })} ${t("time.s", { n: sec })}`;
    return t("time.min", { n: num((s / 60).toFixed(1).replace(/\.0$/, "")) });
  }
  return [h && t("time.h", { n: h }), m && t("time.min", { n: m }), h && sec && t("time.s", { n: sec })].filter(Boolean).join(" ");
};
/** For VoiceOver: 42 → "42 seconds", 60 → "1 minute", 125 → "2 minutes 5 seconds", 3700 → "1 hour 1 minute". */
export const words = (s: number) => {
  const v = Math.max(0, Math.round(s));
  const h = Math.floor(v / 3600), m = Math.floor((v % 3600) / 60), sec = v % 60;
  const parts = [h && t("time.hours", { n: h }), m && t("time.minutes", { n: m }), !h && sec && t("time.seconds", { n: sec })].filter(Boolean);
  return parts.length ? parts.join(" ") : t("time.seconds", { n: 0 });
};
/** ACC-1: day buttons show one letter ("T"); VoiceOver says the day. Keys are the settings' day names. */
const DAY_KEYS: Record<string, Key> = {
  Mon: "day.mon", Tue: "day.tue", Wed: "day.wed", Thu: "day.thu", Fri: "day.fri", Sat: "day.sat", Sun: "day.sun",
};
const DAY_SHORT_KEYS: Record<string, Key> = {
  Mon: "day.short.mon", Tue: "day.short.tue", Wed: "day.short.wed", Thu: "day.short.thu", Fri: "day.short.fri",
  Sat: "day.short.sat", Sun: "day.short.sun",
};
/** "Mon" (as settings store it) → "Monday", in the language in use. */
export const dayName = (d: string) => (DAY_KEYS[d] ? t(DAY_KEYS[d]) : d);
/** "Mon" → "Mon", in the language in use. */
export const dayShort = (d: string) => (DAY_SHORT_KEYS[d] ? t(DAY_SHORT_KEYS[d]) : d);
