import { createEffect, createSignal, For, JSX, onCleanup, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { Icon } from "../design/icons";
import { Seg } from "../design/controls";
import { recordedName } from "../lib/builtin";
import { dateIn, timeOfDay } from "../lib/format";
import { type Key, num, t } from "../lib/i18n";
import type { HistoryProblem } from "../lib/intent";
import { setSetting, settings } from "../lib/settings";
import "./activity.css";

// Validated with the dataviz validator against the card surface (#1d2134):
// categorical (adjacent) — working, break, call/video; ordinal heat ramp (one hue, 5 steps).
const C = { work: "#4aa8d8", brk: "#d28e05", held: "#9887ef", skipped: "rgba(255,255,255,.28)", awayOwn: "rgba(255,255,255,.13)" };
const HEAT = ["#3a6688", "#3f7fa9", "#4aa8d8", "#7cc4e8", "#b5def3"];

const hm = (secs: number) => {
  const m = Math.round((secs ?? 0) / 60);
  return m >= 60 ? t("time.hm", { h: Math.floor(m / 60), m: num(String(m % 60).padStart(2, "0")) }) : t("time.min", { n: m });
};
const clock = (ms: number) => timeOfDay(new Date(ms));
const hourLabel = (h: number) =>
  h === 0 || h === 24 ? t("time.am", { h: 12 }) : h === 12 ? t("time.noon") : h < 12 ? t("time.am", { h }) : t("time.pm", { h: h - 12 });
/** A segment's length: seconds under a minute, else minutes (hover, focus and the table say the same). */
const span = (s: { s: number; e: number }) => (s.e - s.s < 60_000 ? t("time.s", { n: Math.round((s.e - s.s) / 1000) }) : hm((s.e - s.s) / 1000));
const KIND: Record<string, Key> = {
  work: "activity.kind.work", break: "activity.kind.break", held: "activity.kind.held", away: "activity.kind.away",
  paused: "activity.kind.paused",
};
const kindName = (k: string) => (KIND[k] ? t(KIND[k]) : k);
/** "{day} {date}" from the week's answer (Rust writes both parts). */
const dayDate = (x: { short: string; date: string }) => t("activity.week.dayDate", { day: x.short, date: x.date });
/** A catalogue sentence with an element in the middle: the text before and after `{name}`. */
const around = (key: Key, name: string) => {
  const [before, after = ""] = t(key, { [name]: "\u0000" }).split("\u0000");
  return [before, after] as const;
};

// ── shared bits
type Tip = { x: number; y: number; value: string; label: string } | null;
const [tip, setTip] = createSignal<Tip>(null);
const showTip = (e: MouseEvent | FocusEvent, value: string, label: string) => {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  setTip({ x: r.left + r.width / 2, y: r.top, value, label });
};
export function Tooltip() {
  return (
    <Show when={tip()}>
      {(tp) => <div class="tip" style={{ left: `${tp().x}px`, top: `${tp().y}px` }}><b>{tp().value}</b><span>{tp().label}</span></div>}
    </Show>
  );
}
function Stat(p: { label: string; value: string; sub?: string; meter?: number | null }) {
  return (
    <div class="stat">
      <p class="label">{p.label}</p>
      <p class="value">{p.value}</p>
      <Show when={p.meter !== undefined && p.meter !== null}>
        <div class="meter"><span style={{ width: `${p.meter}%` }} /></div>
      </Show>
      <Show when={p.sub}><p class="sub">{p.sub}</p></Show>
    </div>
  );
}
function ChartCard(p: { title: string; sub?: string; legend?: [string, string][]; table: () => JSX.Element; children: JSX.Element }) {
  const [asTable, setAsTable] = createSignal(false);
  return (
    <section class="chart">
      <div class="chead">
        <div><h3>{p.title}</h3><Show when={p.sub}><p class="csub">{p.sub}</p></Show></div>
        <div class="cright">
          <Show when={p.legend && !asTable()}>
            <div class="legend"><For each={p.legend}>{([c, l]) => <span><i style={{ background: c }} />{l}</span>}</For></div>
          </Show>
          <button class="link" onClick={() => setAsTable(!asTable())}>{asTable() ? t("activity.chart.toChart") : t("activity.chart.toTable")}</button>
        </div>
      </div>
      {asTable() ? <div class="ctable">{p.table()}</div> : p.children}
    </section>
  );
}
function Insights(p: { items: string[] }) {
  return (
    <Show when={p.items?.length}>
      <section class="insights">
        <For each={p.items}>{(s) => <p><Icon name="sparkle" />{s}</p>}</For>
      </section>
    </Show>
  );
}
function Nav(p: { label: string; sub?: string; canNext: boolean; onPrev: () => void; onNext: () => void }) {
  return (
    <header class="ahead">
      <div><h1>{p.label}</h1><Show when={p.sub}><p>{p.sub}</p></Show></div>
      <div class="arrows">
        <button class="round" onClick={p.onPrev} title={t("activity.nav.earlier")}><Icon name="chevron" class="flip" /></button>
        <button class="round" onClick={p.onNext} disabled={!p.canNext} title={t("activity.nav.later")}><Icon name="chevron" /></button>
      </div>
    </header>
  );
}

// ── Today (any single day)
export function Today() {
  const [off, setOff] = createSignal(0);
  const [d, setD] = createSignal<any>(null);
  const load = () => invoke("stats_day", { offset: off() }).then(setD);
  createEffect(load);
  const timer = setInterval(() => off() === 0 && load(), 30_000);
  window.addEventListener("focus", load); // the window is hidden, not destroyed, on close: refresh when it comes back
  onCleanup(() => { clearInterval(timer); window.removeEventListener("focus", load); });

  const range = () => {
    const x = d();
    const base = new Date(x?.first ?? Date.now());
    const h0 = Math.min(8, x?.first ? new Date(x.first).getHours() : 8);
    const lastH = x?.last ? new Date(x.last).getHours() + 1 : 18;
    const h1 = Math.max(18, lastH);
    const start = new Date(base); start.setHours(h0, 0, 0, 0);
    return { from: start.getTime(), to: start.getTime() + (h1 - h0) * 3600_000, h0, h1 };
  };
  const pct = (ms: number) => ((ms - range().from) / (range().to - range().from)) * 100;
  const ticks = () => { const r = range(); const out = []; for (let h = r.h0; h <= r.h1; h += 2) out.push(h); return out; };
  const segs = () => (d()?.timeline ?? []).filter((s: any) => s.kind !== "away" && s.kind !== "paused");
  // TYP-8: your breaks by name; one that doesn't count as a break (Stepping out) is away time with a name
  const awayOwn = (s: any) => s.kind === "break" && s.counts === false;
  const segColor = (s: any) =>
    s.kind === "work" ? C.work : s.kind === "held" ? C.held : awayOwn(s) ? C.awayOwn : s.outcome === "skipped" ? C.skipped : C.brk;
  const breakName = (bk: string, label: string | null) =>
    label ?? (bk === "long" ? t("activity.today.longBreak") : bk === "own" ? t("activity.today.yourBreak") : t("activity.today.shortBreak"));
  const segLabel = (s: any) =>
    awayOwn(s) ? t("activity.today.namedAway", { name: recordedName(s.typeId, s.label) ?? t("activity.kind.away") }) :
    s.kind === "break" ? (s.outcome === "skipped" ? t("activity.today.breakSkipped", { name: breakName(s.bk, recordedName(s.typeId, s.label)) }) : breakName(s.bk, recordedName(s.typeId, s.label))) :
    s.kind === "held" ? (s.reason === "video" ? t("activity.today.watchingVideo") : t("activity.today.inACall")) : kindName(s.kind);
  const segTip = (s: any) => t("activity.today.segmentTip", { what: segLabel(s), from: clock(s.s), to: clock(s.e) });

  return (
    <Show when={d()} fallback={<div class="page" />}>
      <Nav label={d().label} sub={d().first ? t("time.range", { from: clock(d().first), to: clock(d().last) }) : t("activity.today.nothingRecorded")} canNext={off() < 0}
           onPrev={() => setOff(off() - 1)} onNext={() => setOff(Math.min(0, off() + 1))} />
      <div class="page">
        <div class="stats">
          <Stat label={t("activity.screenTime")} value={hm(d().screen)} sub={d().held ? t("activity.today.inCalls", { dur: hm(d().held) }) : t("activity.today.noCalls")} />
          <Stat label={t("activity.today.breaksTaken")} value={num(d().taken)} sub={t("activity.today.skippedSnoozed", { skipped: d().skipped, snoozes: d().snoozes })} />
          <Stat label={t("activity.longestStretch")} value={hm(d().longest)} sub={d().avgStretch ? t("activity.today.typically", { dur: hm(d().avgStretch) }) : undefined} />
          <Stat label={t("activity.breaksKept")} value={d().kept === null ? "–" : t("activity.percent", { percent: d().kept })} meter={d().kept} />
        </div>

        <ChartCard title={t("activity.today.yourDay")} sub={t("activity.today.gapsAreAway")}
                   legend={[[C.work, t("activity.kind.work")], [C.held, t("activity.kind.held")], [C.brk, t("activity.kind.break")], [C.skipped, t("activity.skipped")],
                            ...(segs().some(awayOwn) ? [[C.awayOwn, t("activity.today.awayNamed")] as [string, string]] : [])]}
                   table={() => (
                     <table><thead><tr><th>{t("activity.today.from")}</th><th>{t("activity.today.to")}</th><th>{t("activity.today.what")}</th><th class="r">{t("activity.today.length")}</th></tr></thead>
                       <tbody><For each={d().timeline}>{(s: any) => (
                         <tr><td>{clock(s.s)}</td><td>{clock(s.e)}</td><td>{s.kind === "away" ? t("activity.kind.away") : segLabel(s)}</td><td class="r">{span(s)}</td></tr>
                       )}</For></tbody></table>
                   )}>
          <div class="strip">
            <div class="track">
              <For each={segs()}>{(s: any) => (
                <span class={`tl-seg k-${s.kind}`} classList={{ named: awayOwn(s) }} tabindex="0" role="img"
                      aria-label={t("activity.today.segmentAria", { what: segLabel(s), from: clock(s.s), to: clock(s.e), length: span(s) })}
                      style={{ left: `${pct(s.s)}%`, width: `max(3px, calc(${pct(s.e) - pct(s.s)}% - 2px))`, background: segColor(s) }}
                      onMouseEnter={(e) => showTip(e, span(s), segTip(s))}
                      onFocus={(e) => showTip(e, span(s), segTip(s))}
                      onMouseLeave={() => setTip(null)} onBlur={() => setTip(null)}>
                  <Show when={s.label && pct(s.e) - pct(s.s) > 4.5}><em>{recordedName(s.typeId, s.label)}</em></Show>
                </span>
              )}</For>
              <Show when={off() === 0 && pct(Date.now()) >= 0 && pct(Date.now()) <= 100}><i class="now" style={{ left: `${pct(Date.now())}%` }} /></Show>
            </div>
            <div class="axis"><For each={ticks()}>{(h) => <span style={{ left: `${((h - range().h0) / (range().h1 - range().h0)) * 100}%` }}>{hourLabel(h)}</span>}</For></div>
          </div>
        </ChartCard>

        <div class="cols">
          <section class="chart">
            <div class="chead"><div><h3>{t("activity.breaks")}</h3><p class="csub">{d().breaks.length ? t("activity.today.breaksToday", { n: d().breaks.length }) : t("activity.today.noneYet")}</p></div></div>
            <ul class="blist">
              <For each={[...d().breaks].reverse()}>{(b: any) => (
                <li classList={{ skipped: b.outcome === "skipped" }}>
                  <span class="t">{clock(b.at)}</span>
                  <span class="k">{breakName(b.kind, recordedName(b.typeId, b.label))}<small>{b.outcome === "skipped" ? "" : t("activity.today.breakLength", { dur: b.secs >= 60 ? hm(b.secs) : t("time.s", { n: b.secs }) })}</small></span>
                  <span class="o"><Icon name={b.outcome === "skipped" ? "stop" : "check"} />{b.outcome === "skipped" ? t("activity.skipped") : t("activity.taken")}</span>
                </li>
              )}</For>
            </ul>
          </section>
          <section class="chart">
            <div class="chead"><div><h3>{t("activity.today.notes")}</h3></div></div>
            <Insights items={d().insights} />
          </section>
        </div>
      </div>
      <Tooltip />
    </Show>
  );
}

// ── Week
export function Week() {
  const [off, setOff] = createSignal(0);
  const [w, setW] = createSignal<any>(null);
  const load = () => invoke("stats_week", { offset: off() }).then(setW);
  createEffect(load);
  window.addEventListener("focus", load);
  onCleanup(() => window.removeEventListener("focus", load));

  const maxScreen = () => Math.max(4 * 3600, ...(w()?.days ?? []).map((x: any) => x.screen));
  const yTicks = () => { const top = Math.ceil(maxScreen() / 7200) * 2; const out = []; for (let h = 0; h <= top; h += 2) out.push(h); return out; };
  const yTop = () => yTicks()[yTicks().length - 1] * 3600;
  const maxBreaks = () => Math.max(6, ...(w()?.days ?? []).map((x: any) => x.taken + x.skipped));
  const bTop = () => Math.ceil(maxBreaks() / 5) * 5;
  const peak = () => (w()?.days ?? []).reduce((a: any, b: any) => (b.screen > (a?.screen ?? -1) ? b : a), null);
  const bin = (m: number) => (m <= 0 ? -1 : Math.min(4, Math.floor((m - 1) / 12)));
  // HIS-5: each chart's own numbers as a table
  const dayCell = (x: any) => <td class="day">{dayDate(x)}</td>;
  const screenTable = () => (
    <table><thead><tr><th>{t("activity.week.day")}</th><th class="r">{t("activity.screenTime")}</th><th class="r">{t("activity.longestStretch")}</th></tr></thead>
      <tbody><For each={w().days}>{(x: any) => (
        <tr>{dayCell(x)}<td class="r">{hm(x.screen)}</td><td class="r">{hm(x.longest)}</td></tr>
      )}</For></tbody></table>
  );
  const breaksTable = () => (
    <table><thead><tr><th>{t("activity.week.day")}</th><th class="r">{t("activity.taken")}</th><th class="r">{t("activity.skipped")}</th></tr></thead>
      <tbody><For each={w().days}>{(x: any) => (
        <tr>{dayCell(x)}<td class="r">{num(x.taken)}</td><td class="r">{num(x.skipped)}</td></tr>
      )}</For></tbody></table>
  );
  const breaksTip = (e: MouseEvent | FocusEvent, x: any) =>
    showTip(e, t("activity.week.nTaken", { n: x.taken }), t("activity.week.nSkippedOn", { n: x.skipped, day: dayDate(x) }));
  const heatWhen = (x: any, j: number) => t("activity.week.dayHour", { day: x.short, hour: hourLabel(w().heatFrom + j) });

  return (
    <Show when={w()} fallback={<div class="page" />}>
      <Nav label={w().label} sub={t("time.range", { from: w().days[0].date, to: w().days[6].date })} canNext={off() < 0}
           onPrev={() => setOff(off() - 1)} onNext={() => setOff(Math.min(0, off() + 1))} />
      <div class="page">
        <div class="stats">
          <Stat label={t("activity.week.screenADay")} value={hm(w().avgScreen)} sub={t("activity.week.onDaysWorked")} />
          <Stat label={t("activity.breaksKept")} value={w().kept === null ? "–" : t("activity.percent", { percent: w().kept })} meter={w().kept}
                sub={t("activity.week.takenSkipped", { taken: w().taken, skipped: w().skipped })} />
          <Stat label={t("activity.longestStretch")} value={hm(w().longest)} sub={w().longestDay} />
          <Stat label={t("activity.week.inCalls")} value={hm(w().held)} sub={t("activity.week.breaksWaited")} />
        </div>

        <div class="cols">
          <ChartCard title={t("activity.screenTime")} sub={t("activity.week.hoursEachDay")} table={screenTable}>
            <div class="columns">
              <div class="grid"><For each={yTicks()}>{(h) => <div style={{ bottom: `${(h * 3600 / yTop()) * 100}%` }}><span>{h ? t("activity.week.hoursTick", { h }) : num(0)}</span></div>}</For></div>
              <div class="bars">
                <For each={w().days}>{(x: any, i) => (
                  <div class="slot" tabindex="0" role="img" aria-label={t("activity.week.screenAria", { day: dayDate(x), dur: hm(x.screen) })}
                       onMouseEnter={(e) => showTip(e, hm(x.screen), dayDate(x))}
                       onFocus={(e) => showTip(e, hm(x.screen), dayDate(x))} onMouseLeave={() => setTip(null)} onBlur={() => setTip(null)}>
                    <div class="col" style={{ height: `${(x.screen / yTop()) * 100}%`, background: C.work }}>
                      <Show when={x.screen > 0 && (x === peak() || i() === 6)}><em>{hm(x.screen)}</em></Show>
                    </div>
                    <span class="xl" classList={{ today: i() === 6 && off() === 0 }}>{x.short}</span>
                  </div>
                )}</For>
              </div>
            </div>
          </ChartCard>
          <ChartCard title={t("activity.breaks")} sub={t("activity.week.eachDay")} legend={[[C.brk, t("activity.taken")], [C.skipped, t("activity.skipped")]]} table={breaksTable}>
            <div class="columns">
              <div class="grid"><For each={[0, bTop() / 2, bTop()]}>{(v) => <div style={{ bottom: `${(v / bTop()) * 100}%` }}><span>{num(v)}</span></div>}</For></div>
              <div class="bars">
                <For each={w().days}>{(x: any, i) => (
                  <div class="slot" tabindex="0" role="img" aria-label={t("activity.week.breaksAria", { day: dayDate(x), taken: x.taken, skipped: x.skipped })}
                       onMouseEnter={(e) => breaksTip(e, x)}
                       onFocus={(e) => breaksTip(e, x)} onMouseLeave={() => setTip(null)} onBlur={() => setTip(null)}>
                    <div class="stack" style={{ height: `${((x.taken + x.skipped) / bTop()) * 100}%` }}>
                      <Show when={x.skipped}><div style={{ flex: x.skipped, background: C.skipped }} /></Show>
                      <Show when={x.taken}><div style={{ flex: x.taken, background: C.brk }} /></Show>
                    </div>
                    <span class="xl" classList={{ today: i() === 6 && off() === 0 }}>{x.short}</span>
                  </div>
                )}</For>
              </div>
            </div>
          </ChartCard>
        </div>

        <ChartCard title={t("activity.week.atTheScreen")} sub={t("activity.week.minutesEachHour")}
                   table={() => (
                     <table class="heat-t"><thead><tr><th />{w().heat[0].map((_: number, j: number) => <th class="r">{hourLabel(w().heatFrom + j)}</th>)}</tr></thead>
                       <tbody><For each={w().days}>{(x: any, i) => <tr><td>{x.short}</td>{w().heat[i()].map((m: number) => <td class="r">{m ? num(m) : ""}</td>)}</tr>}</For></tbody></table>
                   )}>
          <div class="heat">
            <For each={w().days}>{(x: any, i) => (
              <div class="hrow">
                <span class="hl">{x.short}</span>
                <For each={w().heat[i()]}>{(m: number, j) => (
                  <span class="cell" tabindex="0" role="img"
                        aria-label={t("activity.week.heatAria", { when: heatWhen(x, j()), value: m ? t("time.min", { n: m }) : t("activity.week.notAtScreenAria") })}
                        style={{ background: bin(m) < 0 ? undefined : HEAT[bin(m)] }}
                        onMouseEnter={(e) => showTip(e, m ? t("time.min", { n: m }) : t("activity.week.notAtScreen"), heatWhen(x, j()))}
                        onFocus={(e) => showTip(e, m ? t("time.min", { n: m }) : t("activity.week.notAtScreen"), heatWhen(x, j()))}
                        onMouseLeave={() => setTip(null)} onBlur={() => setTip(null)} />
                )}</For>
              </div>
            )}</For>
            <div class="hrow hx"><span class="hl" /><For each={w().heat[0]}>{(_: number, j) => <span class="cell lbl">{j() % 3 === 0 ? hourLabel(w().heatFrom + j()) : ""}</span>}</For></div>
            <div class="scale"><span>{t("activity.week.less")}</span>{HEAT.map((c) => <i style={{ background: c }} />)}<span>{t("activity.week.more")}</span></div>
          </div>
        </ChartCard>

        <section class="chart">
          <div class="chead"><div><h3>{t("activity.week.patterns")}</h3><p class="csub">{t("activity.week.patternsSub")}</p></div></div>
          <Insights items={w().insights} />
        </section>
      </div>
      <Tooltip />
    </Show>
  );
}

// ── Data & privacy
export function DataPage() {
  const [info, setInfo] = createSignal<any>(null);
  const [confirmDelete, setConfirmDelete] = createSignal(false);
  // HIS-6: a shorter *Keep history for* deletes days at once, so it asks first when it would
  const [pruning, setPruning] = createSignal<{ keep: string; days: number; from: string } | null>(null);
  const keep = async (v: string, sure: boolean) => {
    const ahead = sure ? null : await invoke<{ days: number; from: string }>("history_days_before", { keep: v }).catch(() => null);
    if (ahead && ahead.days > 0) return setPruning({ keep: v, ...ahead });
    setPruning(null);
    await setSetting("keepHistory", v); // Rust prunes before it answers
    invoke("data_info").then(setInfo);
  };
  invoke("data_info").then(setInfo);
  const longDate = (day: string) => dateIn(new Date(`${day}T12:00`), { day: "numeric", month: "long", year: "numeric" });
  const kb = (b: number) => (b > 1e6 ? t("activity.data.mb", { n: num((b / 1e6).toFixed(1)) }) : t("activity.data.kb", { n: Math.max(1, Math.round(b / 1024)) }));
  const days = (n: number) => t("activity.data.days", { n });
  // HIS-9: what was wrong with the file at launch; with no file at all there's nothing to count or delete
  const problem = (): HistoryProblem | null => info()?.problem ?? null;
  const broken = () => { const p = problem(); return p?.kind === "fresh-after-damage" ? p : null; };
  const unavailable = () => { const p = problem(); return p?.kind === "unavailable" ? p : null; };
  const reveal = (what?: string) => invoke("reveal_data", what ? { what } : {});
  return (
    <Show when={info()}>
      <section class="card">
        <h3>{t("activity.data.whereItLives")}</h3>
        <Show when={unavailable()} fallback={<>
          <Show when={broken()}>{(b) => (
            <div class="row problem"><div class="txt"><p class="t">{t("activity.data.damaged")}</p>
              <p class="s">{around("activity.data.setAside", "file")[0]}<span class="mono">{b().broken.split("/").pop()}</span>{around("activity.data.setAside", "file")[1]}</p></div>
              <div class="ctl"><button class="link" onClick={() => reveal("broken")}>{t("activity.data.showInFinder")}</button></div></div>
          )}</Show>
          <div class="row"><div class="txt"><p class="t">{t("activity.data.oneFile")}</p><p class="s mono">{info().path}</p></div>
            <div class="ctl"><button class="link" onClick={() => reveal()}>{t("activity.data.showInFinder")}</button></div></div>
          <div class="row"><div class="txt"><p class="t">{t("activity.data.history")}</p><p class="s">{t("activity.data.historySummary", {
            days: days(info().days),
            since: info().firstDay ? dateIn(new Date(`${info().firstDay}T12:00`), { day: "numeric", month: "long" }) : t("activity.data.today"),
            records: info().segments + info().events,
            size: kb(info().bytes),
          })}</p></div></div>
        </>}>{(u) => <>
          <div class="row problem"><div class="txt"><p class="t">{t("activity.data.notSaved")}</p>
            <p class="s">{u().diskFull ? t("activity.data.diskFull") : t("activity.data.cantWrite")}</p></div>
            <div class="ctl"><button class="link" onClick={() => reveal()}>{t("activity.data.showInFinder")}</button></div></div>
          <Show when={u().path}><div class="row"><div class="txt"><p class="t">{t("activity.data.whereItWouldBe")}</p><p class="s mono" title={u().error}>{u().path}</p></div></div></Show>
        </>}</Show>
        <div class="row"><div class="txt"><p class="t">{t("activity.data.neverLeaves")}</p><p class="s">{t("activity.data.neverLeavesSub")}</p></div></div>
      </section>
      <Show when={!unavailable()}>
        <section class="card">
          <h3>{t("activity.data.yourHistory")}</h3>
          <div class="row"><div class="txt"><p class="t">{t("activity.data.keepFor")}</p>
            <p class="s">{pruning()
              ? t("activity.data.pruneNow", { days: days(pruning()!.days), date: longDate(pruning()!.from) })
              : (settings().keepHistory ?? "forever") === "forever" ? t("activity.data.keepForever")
              : t("activity.data.deletedEachMorning")}</p></div>
            <div class="ctl">
              <Show when={!pruning()} fallback={<>
                <button class="ghost" onClick={() => setPruning(null)}>{t("activity.data.keep")}</button>
                <button class="danger" onClick={() => keep(pruning()!.keep, true)}>{t("activity.data.delete")}</button>
              </>}>
                <Seg label={t("activity.data.keepFor")} bind={{ get: () => settings().keepHistory ?? "forever", set: (v) => keep(v, false) }}
                     options={[["three-months", t("activity.data.months", { n: 3 })], ["year", t("activity.data.years", { n: 1 })], ["forever", t("activity.data.forever")]]} />
              </Show>
            </div></div>
          <div class="row"><div class="txt"><p class="t">{t("activity.data.deleteAll")}</p>
            <p class="s">{confirmDelete()
              ? t("activity.data.deleteAllNow", { days: days(info().days) })
              : t("activity.data.deleteAllSub")}</p></div>
            <div class="ctl">
              <Show when={!confirmDelete()} fallback={<>
                <button class="ghost" onClick={() => setConfirmDelete(false)}>{t("activity.data.keep")}</button>
                <button class="danger" onClick={() => invoke("delete_history").then((i) => { setInfo(i); setConfirmDelete(false); })}>{t("activity.data.delete")}</button>
              </>}>
                <button class="link" disabled={info().segments + info().events === 0} onClick={() => setConfirmDelete(true)}>{t("activity.data.deleteAllButton")}</button>
              </Show>
            </div></div>
        </section>
      </Show>
      <Show when={info().demo > 0}>
        <section class="card">
          <h3>{t("activity.data.demo")}</h3>
          <div class="row"><div class="txt"><p class="t">{t("activity.data.demoAdded")}</p>
            <p class="s">{t("activity.data.demoSub", { n: info().demo })}</p></div>
            <div class="ctl"><button class="link" onClick={() => invoke("clear_demo").then(setInfo)}>{t("activity.data.removeDemo")}</button></div></div>
        </section>
      </Show>
    </Show>
  );
}
