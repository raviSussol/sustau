import { createEffect, createSignal, For, JSX, onCleanup, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { Icon } from "../design/icons";
import { Seg } from "../design/controls";
import type { HistoryProblem } from "../lib/intent";
import { setSetting, settings } from "../lib/settings";
import "./activity.css";

// Validated with the dataviz validator against the card surface (#1d2134):
// categorical (adjacent) — working, break, call/video; ordinal heat ramp (one hue, 5 steps).
const C = { work: "#4aa8d8", brk: "#d28e05", held: "#9887ef", skipped: "rgba(255,255,255,.28)", awayOwn: "rgba(255,255,255,.13)" };
const HEAT = ["#3a6688", "#3f7fa9", "#4aa8d8", "#7cc4e8", "#b5def3"];

const hm = (secs: number) => {
  const m = Math.round((secs ?? 0) / 60);
  return m >= 60 ? `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m` : `${m} min`;
};
const clock = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
const hourLabel = (h: number) => (h === 0 || h === 24 ? "12 am" : h === 12 ? "noon" : h < 12 ? `${h} am` : `${h - 12} pm`);
/** A segment's length: seconds under a minute, else minutes (hover, focus and the table say the same). */
const span = (s: { s: number; e: number }) => (s.e - s.s < 60_000 ? `${Math.round((s.e - s.s) / 1000)} s` : hm((s.e - s.s) / 1000));
const KIND: Record<string, string> = { work: "Working", break: "Break", held: "Call or video", away: "Away", paused: "Paused" };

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
      {(t) => <div class="tip" style={{ left: `${t().x}px`, top: `${t().y}px` }}><b>{t().value}</b><span>{t().label}</span></div>}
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
          <button class="link" onClick={() => setAsTable(!asTable())}>{asTable() ? "Chart" : "Table"}</button>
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
        <For each={p.items}>{(t) => <p><Icon name="sparkle" />{t}</p>}</For>
      </section>
    </Show>
  );
}
function Nav(p: { label: string; sub?: string; canNext: boolean; onPrev: () => void; onNext: () => void }) {
  return (
    <header class="ahead">
      <div><h1>{p.label}</h1><Show when={p.sub}><p>{p.sub}</p></Show></div>
      <div class="arrows">
        <button class="round" onClick={p.onPrev} title="Earlier"><Icon name="chevron" class="flip" /></button>
        <button class="round" onClick={p.onNext} disabled={!p.canNext} title="Later"><Icon name="chevron" /></button>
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
  const breakName = (bk: string, label: string | null) => label ?? (bk === "long" ? "Long break" : bk === "own" ? "Your break" : "Short break");
  const segLabel = (s: any) =>
    awayOwn(s) ? `${s.label ?? "Away"} · away` :
    s.kind === "break" ? `${breakName(s.bk, s.label)}${s.outcome === "skipped" ? " · skipped" : ""}` :
    s.kind === "held" ? (s.reason === "video" ? "Watching video" : "In a call") : KIND[s.kind];

  return (
    <Show when={d()} fallback={<div class="page" />}>
      <Nav label={d().label} sub={d().first ? `${clock(d().first)} – ${clock(d().last)}` : "Nothing recorded"} canNext={off() < 0}
           onPrev={() => setOff(off() - 1)} onNext={() => setOff(Math.min(0, off() + 1))} />
      <div class="page">
        <div class="stats">
          <Stat label="Screen time" value={hm(d().screen)} sub={d().held ? `${hm(d().held)} in calls` : "no calls today"} />
          <Stat label="Breaks taken" value={String(d().taken)} sub={`${d().skipped} skipped · ${d().snoozes} snoozed`} />
          <Stat label="Longest stretch" value={hm(d().longest)} sub={d().avgStretch ? `typically ${hm(d().avgStretch)}` : undefined} />
          <Stat label="Breaks kept" value={d().kept === null ? "–" : `${d().kept}%`} meter={d().kept} />
        </div>

        <ChartCard title="Your day" sub="Gaps are time away"
                   legend={[[C.work, "Working"], [C.held, "Call or video"], [C.brk, "Break"], [C.skipped, "Skipped"],
                            ...(segs().some(awayOwn) ? [[C.awayOwn, "Away, named"] as [string, string]] : [])]}
                   table={() => (
                     <table><thead><tr><th>From</th><th>To</th><th>What</th><th class="r">Length</th></tr></thead>
                       <tbody><For each={d().timeline}>{(s: any) => (
                         <tr><td>{clock(s.s)}</td><td>{clock(s.e)}</td><td>{s.kind === "away" ? "Away" : segLabel(s)}</td><td class="r">{span(s)}</td></tr>
                       )}</For></tbody></table>
                   )}>
          <div class="strip">
            <div class="track">
              <For each={segs()}>{(s: any) => (
                <span class={`tl-seg k-${s.kind}`} classList={{ named: awayOwn(s) }} tabindex="0" role="img"
                      aria-label={`${segLabel(s)}, ${clock(s.s)} to ${clock(s.e)}, ${span(s)}`}
                      style={{ left: `${pct(s.s)}%`, width: `max(3px, calc(${pct(s.e) - pct(s.s)}% - 2px))`, background: segColor(s) }}
                      onMouseEnter={(e) => showTip(e, span(s), `${segLabel(s)} · ${clock(s.s)}–${clock(s.e)}`)}
                      onFocus={(e) => showTip(e, span(s), `${segLabel(s)} · ${clock(s.s)}–${clock(s.e)}`)}
                      onMouseLeave={() => setTip(null)} onBlur={() => setTip(null)}>
                  <Show when={s.label && pct(s.e) - pct(s.s) > 4.5}><em>{s.label}</em></Show>
                </span>
              )}</For>
              <Show when={off() === 0 && pct(Date.now()) >= 0 && pct(Date.now()) <= 100}><i class="now" style={{ left: `${pct(Date.now())}%` }} /></Show>
            </div>
            <div class="axis"><For each={ticks()}>{(h) => <span style={{ left: `${((h - range().h0) / (range().h1 - range().h0)) * 100}%` }}>{hourLabel(h)}</span>}</For></div>
          </div>
        </ChartCard>

        <div class="cols">
          <section class="chart">
            <div class="chead"><div><h3>Breaks</h3><p class="csub">{d().breaks.length ? `${d().breaks.length} today` : "None yet"}</p></div></div>
            <ul class="blist">
              <For each={[...d().breaks].reverse()}>{(b: any) => (
                <li classList={{ skipped: b.outcome === "skipped" }}>
                  <span class="t">{clock(b.at)}</span>
                  <span class="k">{breakName(b.kind, b.label)}<small>{b.outcome === "skipped" ? "" : b.secs >= 60 ? ` · ${hm(b.secs)}` : ` · ${b.secs} s`}</small></span>
                  <span class="o"><Icon name={b.outcome === "skipped" ? "stop" : "check"} />{b.outcome === "skipped" ? "Skipped" : "Taken"}</span>
                </li>
              )}</For>
            </ul>
          </section>
          <section class="chart">
            <div class="chead"><div><h3>Notes on this day</h3></div></div>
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
  const yTicks = () => { const top = Math.ceil(maxScreen() / 7200) * 2; const t = []; for (let h = 0; h <= top; h += 2) t.push(h); return t; };
  const yTop = () => yTicks()[yTicks().length - 1] * 3600;
  const maxBreaks = () => Math.max(6, ...(w()?.days ?? []).map((x: any) => x.taken + x.skipped));
  const bTop = () => Math.ceil(maxBreaks() / 5) * 5;
  const peak = () => (w()?.days ?? []).reduce((a: any, b: any) => (b.screen > (a?.screen ?? -1) ? b : a), null);
  const bin = (m: number) => (m <= 0 ? -1 : Math.min(4, Math.floor((m - 1) / 12)));
  // HIS-5: each chart's own numbers as a table
  const dayCell = (x: any) => <td class="day">{x.short} {x.date}</td>;
  const screenTable = () => (
    <table><thead><tr><th>Day</th><th class="r">Screen time</th><th class="r">Longest stretch</th></tr></thead>
      <tbody><For each={w().days}>{(x: any) => (
        <tr>{dayCell(x)}<td class="r">{hm(x.screen)}</td><td class="r">{hm(x.longest)}</td></tr>
      )}</For></tbody></table>
  );
  const breaksTable = () => (
    <table><thead><tr><th>Day</th><th class="r">Taken</th><th class="r">Skipped</th></tr></thead>
      <tbody><For each={w().days}>{(x: any) => (
        <tr>{dayCell(x)}<td class="r">{x.taken}</td><td class="r">{x.skipped}</td></tr>
      )}</For></tbody></table>
  );

  return (
    <Show when={w()} fallback={<div class="page" />}>
      <Nav label={w().label} sub={`${w().days[0].date} – ${w().days[6].date}`} canNext={off() < 0}
           onPrev={() => setOff(off() - 1)} onNext={() => setOff(Math.min(0, off() + 1))} />
      <div class="page">
        <div class="stats">
          <Stat label="Screen time a day" value={hm(w().avgScreen)} sub="on days you worked" />
          <Stat label="Breaks kept" value={w().kept === null ? "–" : `${w().kept}%`} meter={w().kept} sub={`${w().taken} taken · ${w().skipped} skipped`} />
          <Stat label="Longest stretch" value={hm(w().longest)} sub={w().longestDay} />
          <Stat label="In calls" value={hm(w().held)} sub="breaks waited" />
        </div>

        <div class="cols">
          <ChartCard title="Screen time" sub="Hours each day" table={screenTable}>
            <div class="columns">
              <div class="grid"><For each={yTicks()}>{(h) => <div style={{ bottom: `${(h * 3600 / yTop()) * 100}%` }}><span>{h ? `${h}h` : "0"}</span></div>}</For></div>
              <div class="bars">
                <For each={w().days}>{(x: any, i) => (
                  <div class="slot" tabindex="0" role="img" aria-label={`${x.short} ${x.date}: ${hm(x.screen)} of screen time`}
                       onMouseEnter={(e) => showTip(e, hm(x.screen), `${x.short} ${x.date}`)}
                       onFocus={(e) => showTip(e, hm(x.screen), `${x.short} ${x.date}`)} onMouseLeave={() => setTip(null)} onBlur={() => setTip(null)}>
                    <div class="col" style={{ height: `${(x.screen / yTop()) * 100}%`, background: C.work }}>
                      <Show when={x.screen > 0 && (x === peak() || i() === 6)}><em>{hm(x.screen)}</em></Show>
                    </div>
                    <span class="xl" classList={{ today: i() === 6 && off() === 0 }}>{x.short}</span>
                  </div>
                )}</For>
              </div>
            </div>
          </ChartCard>
          <ChartCard title="Breaks" sub="Each day" legend={[[C.brk, "Taken"], [C.skipped, "Skipped"]]} table={breaksTable}>
            <div class="columns">
              <div class="grid"><For each={[0, bTop() / 2, bTop()]}>{(v) => <div style={{ bottom: `${(v / bTop()) * 100}%` }}><span>{v}</span></div>}</For></div>
              <div class="bars">
                <For each={w().days}>{(x: any, i) => (
                  <div class="slot" tabindex="0" role="img" aria-label={`${x.short} ${x.date}: ${x.taken} taken, ${x.skipped} skipped`}
                       onMouseEnter={(e) => showTip(e, `${x.taken} taken`, `${x.skipped} skipped · ${x.short} ${x.date}`)}
                       onFocus={(e) => showTip(e, `${x.taken} taken`, `${x.skipped} skipped · ${x.short} ${x.date}`)} onMouseLeave={() => setTip(null)} onBlur={() => setTip(null)}>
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

        <ChartCard title="When you're at the screen" sub="Minutes of screen time in each hour"
                   table={() => (
                     <table class="heat-t"><thead><tr><th />{w().heat[0].map((_: number, j: number) => <th class="r">{hourLabel(w().heatFrom + j)}</th>)}</tr></thead>
                       <tbody><For each={w().days}>{(x: any, i) => <tr><td>{x.short}</td>{w().heat[i()].map((m: number) => <td class="r">{m || ""}</td>)}</tr>}</For></tbody></table>
                   )}>
          <div class="heat">
            <For each={w().days}>{(x: any, i) => (
              <div class="hrow">
                <span class="hl">{x.short}</span>
                <For each={w().heat[i()]}>{(m: number, j) => (
                  <span class="cell" tabindex="0" role="img"
                        aria-label={`${x.short} ${hourLabel(w().heatFrom + j())}: ${m ? `${m} min` : "not at the screen"}`} style={{ background: bin(m) < 0 ? undefined : HEAT[bin(m)] }}
                        onMouseEnter={(e) => showTip(e, m ? `${m} min` : "Not at the screen", `${x.short} ${hourLabel(w().heatFrom + j())}`)}
                        onFocus={(e) => showTip(e, m ? `${m} min` : "Not at the screen", `${x.short} ${hourLabel(w().heatFrom + j())}`)}
                        onMouseLeave={() => setTip(null)} onBlur={() => setTip(null)} />
                )}</For>
              </div>
            )}</For>
            <div class="hrow hx"><span class="hl" /><For each={w().heat[0]}>{(_: number, j) => <span class="cell lbl">{j() % 3 === 0 ? hourLabel(w().heatFrom + j()) : ""}</span>}</For></div>
            <div class="scale"><span>Less</span>{HEAT.map((c) => <i style={{ background: c }} />)}<span>More</span></div>
          </div>
        </ChartCard>

        <section class="chart">
          <div class="chead"><div><h3>Patterns</h3><p class="csub">What the week says about your habits</p></div></div>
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
  const longDate = (day: string) => new Date(`${day}T12:00`).toLocaleDateString([], { day: "numeric", month: "long", year: "numeric" });
  const kb = (b: number) => (b > 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);
  // HIS-9: what was wrong with the file at launch; with no file at all there's nothing to count or delete
  const problem = (): HistoryProblem | null => info()?.problem ?? null;
  const broken = () => { const p = problem(); return p?.kind === "fresh-after-damage" ? p : null; };
  const unavailable = () => { const p = problem(); return p?.kind === "unavailable" ? p : null; };
  const reveal = (what?: string) => invoke("reveal_data", what ? { what } : {});
  return (
    <Show when={info()}>
      <section class="card">
        <h3>Where your data lives</h3>
        <Show when={unavailable()} fallback={<>
          <Show when={broken()}>{(b) => (
            <div class="row problem"><div class="txt"><p class="t">The old file was damaged</p>
              <p class="s">Set aside as <span class="mono">{b().broken.split("/").pop()}</span> and a fresh one started. Nothing was deleted.</p></div>
              <div class="ctl"><button class="link" onClick={() => reveal("broken")}>Show in Finder</button></div></div>
          )}</Show>
          <div class="row"><div class="txt"><p class="t">One file on this Mac</p><p class="s mono">{info().path}</p></div>
            <div class="ctl"><button class="link" onClick={() => reveal()}>Show in Finder</button></div></div>
          <div class="row"><div class="txt"><p class="t">History</p><p class="s">{info().days} {info().days === 1 ? "day" : "days"} since {info().firstDay ? new Date(`${info().firstDay}T12:00`).toLocaleDateString([], { day: "numeric", month: "long" }) : "today"} · {info().segments + info().events} records · {kb(info().bytes)}</p></div></div>
        </>}>{(u) => <>
          <div class="row problem"><div class="txt"><p class="t">History isn't being saved</p>
            <p class="s">{u().diskFull ? "The disk is full" : "sustau can't write to this folder"}, so it runs on the default settings and keeps nothing until it's next opened.</p></div>
            <div class="ctl"><button class="link" onClick={() => reveal()}>Show in Finder</button></div></div>
          <Show when={u().path}><div class="row"><div class="txt"><p class="t">Where it would be</p><p class="s mono" title={u().error}>{u().path}</p></div></div></Show>
        </>}</Show>
        <div class="row"><div class="txt"><p class="t">Never leaves your computer</p><p class="s">No account, no cloud, no analytics. Delete the file and sustau starts fresh.</p></div></div>
      </section>
      <Show when={!unavailable()}>
        <section class="card">
          <h3>Your history</h3>
          <div class="row"><div class="txt"><p class="t">Keep history for</p>
            <p class="s">{pruning()
              ? `${pruning()!.days} ${pruning()!.days === 1 ? "day" : "days"} from before ${longDate(pruning()!.from)} will be deleted now.`
              : (settings().keepHistory ?? "forever") === "forever" ? "Every day stays until you delete it"
              : "Older days are deleted each morning"}</p></div>
            <div class="ctl">
              <Show when={!pruning()} fallback={<>
                <button class="ghost" onClick={() => setPruning(null)}>Keep</button>
                <button class="danger" onClick={() => keep(pruning()!.keep, true)}>Delete</button>
              </>}>
                <Seg label="Keep history for" bind={{ get: () => settings().keepHistory ?? "forever", set: (v) => keep(v, false) }}
                     options={[["three-months", "3 months"], ["year", "1 year"], ["forever", "Forever"]]} />
              </Show>
            </div></div>
          <div class="row"><div class="txt"><p class="t">Delete all history</p>
            <p class="s">{confirmDelete()
              ? `All ${info().days} ${info().days === 1 ? "day" : "days"} will be gone for good. Your settings stay as they are.`
              : "Every day and break recorded so far. Your settings stay as they are."}</p></div>
            <div class="ctl">
              <Show when={!confirmDelete()} fallback={<>
                <button class="ghost" onClick={() => setConfirmDelete(false)}>Keep</button>
                <button class="danger" onClick={() => invoke("delete_history").then((i) => { setInfo(i); setConfirmDelete(false); })}>Delete</button>
              </>}>
                <button class="link" disabled={info().segments + info().events === 0} onClick={() => setConfirmDelete(true)}>Delete all…</button>
              </Show>
            </div></div>
        </section>
      </Show>
      <Show when={info().demo > 0}>
        <section class="card">
          <h3>Demo history</h3>
          <div class="row"><div class="txt"><p class="t">This preview build added sample data</p>
            <p class="s">{info().demo} sample records so Today and Week have something to show. Your real breaks are recorded alongside.</p></div>
            <div class="ctl"><button class="link" onClick={() => invoke("clear_demo").then(setInfo)}>Remove sample data</button></div></div>
        </section>
      </Show>
    </Show>
  );
}
