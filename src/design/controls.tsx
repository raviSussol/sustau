import { createContext, createSignal, createUniqueId, For, JSX, Show, useContext } from "solid-js";
import { spoken } from "../lib/format";
import { type Key, num, t } from "../lib/i18n";
import { limits, setSetting, settings } from "../lib/settings";

// Form controls (one design system for every OS), bound to a settings key `k`, or to any value with `bind`
// (the break-type sheet edits one field of one entry in `breakTypes`).

/** ACC-1: a control's spoken name. A control in a `Row` is named by the row's title; elsewhere (a list row, a
 *  sheet) it's given a `label`. */
const RowName = createContext<{ id: string; title: string }>();
type Named = { label?: string };
function named(p: Named): { "aria-label"?: string; "aria-labelledby"?: string } {
  const row = useContext(RowName);
  return p.label ? { "aria-label": p.label } : row ? { "aria-labelledby": row.id } : {};
}

/** Where a control reads and writes its value. `limits`: the `get_limits` key that bounds it. */
export type Bind = { get: () => any; set: (v: any) => void; limits?: string };
type Bound = { k?: string; bind?: Bind };
const bindOf = (p: Bound): Bind => p.bind ?? { get: () => settings()[p.k!], set: (v) => setSetting(p.k!, v), limits: p.k };

export function Toggle(p: Bound & Named & { disabled?: boolean }) {
  const b = () => bindOf(p);
  return (
    <button role="switch" aria-checked={!!b().get()} {...named(p)} class="toggle" classList={{ on: !!b().get() }} disabled={p.disabled}
            onClick={() => b().set(!b().get())}><span /></button>
  );
}
export function Seg(p: Bound & Named & { options: [string | number, string][]; disabled?: boolean }) {
  const b = () => bindOf(p);
  return (
    <div class="seg" role="group" {...named(p)} classList={{ disabled: p.disabled }}>
      <For each={p.options}>{([v, label]) => (
        <button classList={{ on: b().get() === v }} aria-pressed={b().get() === v} disabled={p.disabled} onClick={() => b().set(v)}>{label}</button>
      )}</For>
    </div>
  );
}
/** The range Rust accepts for a key (`get_limits`), unless the control narrows it. */
const range = (k: string | undefined, min?: number, max?: number): [number, number] =>
  [min ?? (k ? limits()[k]?.[0] : undefined) ?? 0, max ?? (k ? limits()[k]?.[1] : undefined) ?? Number.MAX_SAFE_INTEGER];

/** The editable number inside a stepper: focus selects it, Enter or leaving applies, Esc reverts, ↑/↓ step.
 *  `parse` turns the text into the new value (or `null` to put the current one back). */
function NumField(p: { shown: string; label: string; hint: string; disabled?: boolean; width: number;
                      parse: (text: string) => number | null; apply: (v: number) => void; bump: (d: number) => void }) {
  const commit = (el: HTMLInputElement) => {
    const n = p.parse(el.value.trim());
    if (n === null) el.value = p.shown;
    else { p.apply(n); el.value = p.shown; }
  };
  return (
    <input class="num" inputmode="numeric" value={p.shown} disabled={p.disabled} aria-label={p.label} title={p.hint}
           size={p.width}
           onFocus={(e) => e.currentTarget.select()}
           onBlur={(e) => commit(e.currentTarget)}
           onKeyDown={(e) => {
             if (e.key === "Enter") { commit(e.currentTarget); e.currentTarget.select(); }
             else if (e.key === "Escape") { e.currentTarget.value = p.shown; e.currentTarget.blur(); e.stopPropagation(); }
             else if (e.key === "ArrowUp" || e.key === "ArrowDown") { e.preventDefault(); p.bump(e.key === "ArrowUp" ? 1 : -1); }
           }} />
  );
}

/** A count (snoozes, short breaks). Type any whole number in range, or use −/+. */
export function Stepper(p: Named & { k: string; min?: number; max?: number; step?: number; unit: string; disabled?: boolean }) {
  const lim = () => range(p.k, p.min, p.max);
  const v = () => Number(settings()[p.k] ?? lim()[0]);
  const clamp = (n: number) => Math.min(lim()[1], Math.max(lim()[0], n));
  const set = (n: number) => { if (clamp(n) !== v()) setSetting(p.k, clamp(n)); };
  const bump = (d: number) => set(v() + d * (p.step ?? 1));
  return (
    <div class="stepper" role="group" {...named(p)} classList={{ disabled: p.disabled }}>
      <button disabled={p.disabled || v() <= lim()[0]} onClick={() => bump(-1)} aria-label={t("controls.less")}>−</button>
      <span>
        <NumField shown={String(v())} label={p.unit} hint={t("controls.typeNumber", { min: lim()[0], max: lim()[1] })} disabled={p.disabled}
                  width={Math.max(2, String(v()).length + 1)} apply={set} bump={bump}
                  parse={(t) => { const n = Math.round(Number(t)); return t === "" || !Number.isFinite(n) ? null : n; }} /> {p.unit}
      </span>
      <button disabled={p.disabled || v() >= lim()[1]} onClick={() => bump(1)} aria-label={t("controls.more")}>+</button>
    </div>
  );
}

/** `name`: the unit as shown; `short`: what may be typed after the number (English, as the examples show). */
const UNITS: { secs: number; name: Key; short: string[] }[] = [
  { secs: 1, name: "controls.unit.sec", short: ["s", "sec", "secs", "second", "seconds"] },
  { secs: 60, name: "controls.unit.min", short: ["m", "min", "mins", "minute", "minutes"] },
  { secs: 3600, name: "controls.unit.hr", short: ["h", "hr", "hrs", "hour", "hours"] }];

/**
 * A duration stored in seconds, shown as a number and a unit (sec / min / hr) that are both editable.
 * Changing the unit keeps the number ("20 min" → "20 hr"); typing "90s", "1.5h" or "2 min" works too.
 * The unit shown is the one picked while the value is a whole number of it, else the largest that is.
 */
export function Duration(p: Bound & Named & { disabled?: boolean; units?: number[]; min?: number; max?: number }) {
  const b = () => bindOf(p);
  const lim = () => range(b().limits, p.min, p.max);
  const v = () => Number(b().get() ?? lim()[0]);
  const units = () => UNITS.filter((u) => (p.units ?? [1, 60, 3600]).includes(u.secs));
  const [picked, setPicked] = createSignal<number>();
  const unit = () => {
    const pk = picked();
    if (pk && v() % pk === 0) return pk;
    const fits = units().filter((u) => v() >= u.secs && v() % u.secs === 0);
    return (fits.at(-1) ?? units()[0]).secs;
  };
  const clamp = (n: number) => Math.min(lim()[1], Math.max(lim()[0], Math.round(n)));
  const set = (n: number) => { if (clamp(n) !== v()) b().set(clamp(n)); };
  /** One step up or down: a unit (5 s in seconds: one second is too small to see), landing on whole steps. */
  const step = (d: number) => {
    const s = unit() === 1 ? 5 : unit();
    set(d > 0 ? Math.floor(v() / s) * s + s : Math.ceil(v() / s) * s - s);
  };
  const parse = (t: string) => {
    const m = t.toLowerCase().match(/^(\d+(?:[.,]\d+)?)\s*([a-z]*)$/);
    if (!m) return null;
    const u = m[2] ? units().find((x) => x.short.includes(m[2])) : undefined;
    if (m[2] && !u) return null;
    if (u) setPicked(u.secs);
    return Number(m[1].replace(",", ".")) * (u?.secs ?? unit());
  };
  const unitName = () => { const u = units().find((x) => x.secs === unit()); return u ? t(u.name) : ""; };
  // a value from before the units it has now (65 s in min) shows to a tenth
  const shown = () => String(Math.round((v() / unit()) * 10) / 10);
  const hint = () => {
    const eg = [[1, "90s"], [60, "20m"], [3600, "1.5h"]].filter(([s]) => units().some((u) => u.secs === s)).map(([, e]) => e);
    return t("controls.typeTime", { examples: eg.join(", "), from: spoken(lim()[0]), to: spoken(lim()[1]) });
  };
  return (
    <div class="stepper" role="group" {...named(p)} classList={{ disabled: p.disabled }}>
      <button disabled={p.disabled || v() <= lim()[0]} onClick={() => step(-1)} aria-label={t("controls.less")}>−</button>
      <span>
        <NumField shown={shown()} label={unitName()} hint={hint()} disabled={p.disabled}
                  width={Math.max(2, shown().length + 1)} parse={parse} apply={set} bump={(d) => step(d)} />
        <select class="unit" disabled={p.disabled} value={unit()} aria-label={t("controls.unit")}
                onChange={(e) => { const u = Number(e.currentTarget.value); const n = v() / unit(); setPicked(u); set(n * u); }}>
          <For each={units()}>{(u) => <option value={u.secs} selected={u.secs === unit()}>{t(u.name)}</option>}</For>
        </select>
      </span>
      <button disabled={p.disabled || v() >= lim()[1]} onClick={() => step(1)} aria-label={t("controls.more")}>+</button>
    </div>
  );
}
/** A clock time stored as "HH:MM" (24 h). The system time field, so it follows the user's 12/24 h setting;
 *  applied when a complete time is entered. */
export function TimeField(p: Bound & { label: string; disabled?: boolean }) {
  const b = () => bindOf(p);
  return (
    <input type="time" class="time" step={60} required value={b().get() ?? ""} disabled={p.disabled} aria-label={p.label}
           onChange={(e) => { const v = e.currentTarget.value.slice(0, 5); if (/^\d\d:\d\d$/.test(v) && v !== b().get()) b().set(v); }} />
  );
}

export function Slider(p: Named & { k: string; min: number; max: number; unit: string; disabled?: boolean }) {
  return (
    <div class="slider" classList={{ disabled: p.disabled }}>
      <input type="range" min={p.min} max={p.max} value={settings()[p.k] ?? p.min} disabled={p.disabled} {...named(p)}
             aria-valuetext={`${num(settings()[p.k] ?? p.min)}${p.unit}`}
             style={{ "--v": `${((Number(settings()[p.k] ?? p.min) - p.min) / (p.max - p.min)) * 100}%` }}
             onInput={(e) => setSetting(p.k, Number(e.currentTarget.value))} />
      <span>{num(settings()[p.k] ?? "")}{p.unit}</span>
    </div>
  );
}
export function Row(p: { title: string; sub?: string; children: JSX.Element; dim?: boolean }) {
  const id = createUniqueId();
  return (
    <div class="row" classList={{ dim: p.dim }}>
      <div class="txt"><p class="t" id={id}>{p.title}</p><Show when={p.sub}><p class="s">{p.sub}</p></Show></div>
      <div class="ctl"><RowName.Provider value={{ id, title: p.title }}>{p.children}</RowName.Provider></div>
    </div>
  );
}
export function Card(p: { title?: string; children: JSX.Element }) {
  return <section class="card"><Show when={p.title}><h3>{p.title}</h3></Show>{p.children}</section>;
}
export function Choice(p: { k: string; v: string; title: string; sub: string; art: JSX.Element }) {
  return (
    <button class="choice" classList={{ on: settings()[p.k] === p.v }} aria-pressed={settings()[p.k] === p.v} onClick={() => setSetting(p.k, p.v)}>
      <div class="art">{p.art}</div><p class="t">{p.title}</p><p class="s">{p.sub}</p>
    </button>
  );
}

