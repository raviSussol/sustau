/** 754 → "12:34" (countdowns). */
export const fmt = (s: number) => `${Math.floor(Math.max(0, s) / 60)}:${String(Math.max(0, s) % 60).padStart(2, "0")}`;
/** 278 → "04:38" (the panel clock, zero-padded). */
export const clock = (s: number) => {
  const v = Math.max(0, s);
  const h = Math.floor(v / 3600), m = Math.floor((v % 3600) / 60), sec = v % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${pad(m)}:${pad(sec)}` : `${pad(m)}:${pad(sec)}`;
};
/** 2820 → "47m", 4000 → "1h 6m" (durations in chips). */
export const dur = (s: number) => (s >= 3600 ? `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m` : `${Math.floor(s / 60)}m`);
/** 45 → "45 s", 90 → "1 min 30 s", 5400 → "1 h 30 min" (sentences). */
export const spoken = (s: number) => {
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60;
  if (!h && !m) return `${sec} s`;
  if (!h && sec) return m < 10 ? `${m} min ${sec} s` : `${(s / 60).toFixed(1).replace(/\.0$/, "")} min`;
  return [h && `${h} h`, m && `${m} min`, h && sec && `${sec} s`].filter(Boolean).join(" ");
};
/** For VoiceOver: 42 → "42 seconds", 60 → "1 minute", 125 → "2 minutes 5 seconds", 3700 → "1 hour 1 minute". */
export const words = (s: number) => {
  const v = Math.max(0, Math.round(s));
  const h = Math.floor(v / 3600), m = Math.floor((v % 3600) / 60), sec = v % 60;
  const n = (k: number, unit: string) => `${k} ${unit}${k === 1 ? "" : "s"}`;
  const parts = [h && n(h, "hour"), m && n(m, "minute"), !h && sec && n(sec, "second")].filter(Boolean);
  return parts.length ? parts.join(" ") : "0 seconds";
};
/** ACC-1: day buttons show one letter ("T"); VoiceOver says the day. */
export const DAY_NAMES: Record<string, string> = {
  Mon: "Monday", Tue: "Tuesday", Wed: "Wednesday", Thu: "Thursday", Fri: "Friday", Sat: "Saturday", Sun: "Sunday",
};
