import { batch, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { Dial } from "../design/Dial";
import { Icon, Mark } from "../design/icons";
import { Roll } from "../design/Roll";
import { clock, dur, fmt, spoken, words } from "../lib/format";
import { t } from "../lib/i18n";
import { typeName } from "../lib/builtin";
import { mic } from "../lib/mic";
import type { OwnView, ReadyView } from "../lib/intent";
import { limits, loadSettings, settings } from "../lib/settings";
import "./panel.css";

/** Published by the engine thread (`src-tauri/src/runner.rs`, `Status`). */
type Status = {
  phase: "working" | "held" | "away" | "paused" | "off-hours" | "break";
  next: number; nextLong: boolean; held: string | null;
  /** SMP-9: what Smart Pause is holding breaks for, due or not. */
  holding?: string | null;
  /** Seconds left; -1 = until resumed; 0 = not paused. */
  paused: number;
  breakLeft: number | null; snoozesLeft: number | null;
  /** Why a snooze would be refused now (DSC-2/3), e.g. "No snoozes left today". */
  snoozeOut?: string | null;
  /** APP-2a: away this many seconds (null when not away); away this long makes a fresh start. */
  awayFor?: number | null; freshAt?: number;
  worked: number; breaks: number; interval: number; breakFor: number; longFor: number;
  /** One of your breaks running (TYP-5); a scheduled one waiting (TYP-9). */
  own?: OwnView | null; ready?: ReadyView | null;
};
type Menu = "break" | "snooze" | "pause";
type Tile = { id: string; icon: string; label: string; hint: string; key: string; tone: string; opens?: Menu; off?: boolean };
type Sub = { id: string; label: string; icon?: string };
type BreakType = { id: string; name: string; icon: string; secs: number | null; on: boolean };

/** Arrow keys move to the nearest [data-nav] element in that direction (works for grids and rows alike). */
function nearest(dir: string, from: Element | null): HTMLElement | null {
  const all = [...document.querySelectorAll<HTMLElement>("[data-nav]")];
  if (!from) return all[0] ?? null;
  const c = from.getBoundingClientRect();
  const [cx, cy] = [c.left + c.width / 2, c.top + c.height / 2];
  let best: HTMLElement | null = null;
  let bestD = Infinity;
  for (const el of all) {
    if (el === from) continue;
    const r = el.getBoundingClientRect();
    const [dx, dy] = [r.left + r.width / 2 - cx, r.top + r.height / 2 - cy];
    const horiz = dir === "ArrowLeft" || dir === "ArrowRight";
    const ok = { ArrowRight: dx > 4, ArrowLeft: dx < -4, ArrowDown: dy > 4, ArrowUp: dy < -4 }[dir];
    if (!ok) continue;
    const d = horiz ? Math.abs(dx) + 2 * Math.abs(dy) : Math.abs(dy) + 2 * Math.abs(dx);
    if (d < bestD) { bestD = d; best = el; }
  }
  return best;
}

/** The menu-bar panel: next break, today at a glance, action tiles (APP-3). */

/** SMP-9: the chip's icon for what's holding ("Video playing · Safari" → play), the mic when nothing is. */
const holdIcon = (reason: string | null | undefined): string => {
  const what = reason?.split(" · ")[0];
  return what === t("hold.camera") ? "eye" : what === t("hold.video") ? "play" : what === t("hold.fullscreen") ? "monitor" : what === t("hold.app") ? "sparkle" : "mic";
};

export function Panel() {
  const [st, setSt] = createSignal<Status>({
    phase: "working", next: 1200, nextLong: false, held: null, paused: 0, breakLeft: null, snoozesLeft: null,
    worked: 0, breaks: 0, interval: 1200, breakFor: 20, longFor: 300,
  });
  const [sel, setSel] = createSignal("break");
  const [open, setOpen] = createSignal<Menu | null>(null);
  const [custom, setCustom] = createSignal(false);
  const [customN, setCustomN] = createSignal(20);
  const [customUnit, setCustomUnit] = createSignal<60 | 3600>(60);
  const [pressed, setPressed] = createSignal("");
  /** APP-12: *Quit sustau?* in place of the tiles. */
  const [quitting, setQuitting] = createSignal(false);
  /** ACC-1/2: the keyboard's selection is also the page's focus, so VoiceOver follows it. Hover only selects. */
  const select = (id: string) => {
    setSel(id);
    const el = document.querySelector<HTMLElement>(`[data-nav="${id}"]`);
    if (el && document.activeElement !== el) el.focus({ preventScroll: true });
  };
  // Sent only while the panel is open (runner `show`): a status after a gap is a catch-up, not a tick.
  let lastAt = 0;
  const [jump, setJump] = createSignal(false);
  listen<Status>("status", (e) => {
    const now = Date.now();
    batch(() => { setJump(now - lastAt > 1500); setSt(e.payload); });
    lastAt = now;
  });
  invoke<Status | null>("get_status").then((s) => s?.phase && setSt(s));
  loadSettings();
  // the right-click menu's Custom… opens the panel with the length field showing (TYP-3), its Quit on the question
  listen<{ custom?: boolean; quit?: boolean }>("panel-open", (e) => {
    setQuitting(false);
    if (e.payload?.quit) openQuit();
    else if (e.payload?.custom) openCustom();
    else { setOpen(null); setCustom(false); queueMicrotask(() => select("break")); }
  });

  const paused = () => st().phase === "paused";
  /** Out of snoozes: the tile still opens its row, which says why (and where to change the limit). */
  const snoozeOut = () => (st().snoozesLeft === 0 ? st().snoozeOut ?? t("break.hintNoSnoozes") : null);
  /** DSC-3: in Strict it's the strictness, not a limit, that rules snoozing out. */
  const strict = () => settings().strictness === "strict";
  const types = (): BreakType[] => ((settings().breakTypes ?? []) as BreakType[]).filter((b) => b.on);
  const tiles = (): Tile[] => [
    { id: "break", icon: "cup", label: t("panel.tile.breakNow"), hint: types().length ? t("panel.hint.yourBreaks") : t("panel.hint.custom"), key: "B", tone: "marigold", opens: "break" },
    { id: "long", icon: "mark", label: t("panel.tile.longBreak"), hint: t("panel.hint.long", { length: spoken(st().longFor) }), key: "L", tone: "teal" },
    { id: "snooze", icon: "alarm", label: t("menu.snooze"), hint: snoozeOut() ? (strict() ? t("panel.hint.notInStrict") : t("panel.hint.noneLeft")) : t("panel.hint.snooze", { a: 5, b: 10, c: 15 }), key: "S", tone: "violet", opens: "snooze", off: !!snoozeOut() },
    paused()
      ? { id: "resume", icon: "play", label: t("menu.resume"), hint: st().paused > 0 ? t("panel.hint.pausedFor", { time: fmt(st().paused) }) : t("panel.hint.paused"), key: "P", tone: "rose" }
      : { id: "pause", icon: "pause", label: t("menu.pause"), hint: t("panel.hint.pause", { m: 30, h: 1 }), key: "P", tone: "rose", opens: "pause" },
  ];
  /** Break now ▸ (TYP-2): the rhythm's next break, your types, Custom… */
  const breakSubs = (): Sub[] => [
    { id: "break-now", label: st().nextLong ? t("panel.sub.long", { length: spoken(st().longFor) }) : t("panel.sub.eye", { length: t("time.s", { n: st().breakFor }) }), icon: "mark" },
    ...types().map((b) => ({ id: `type:${b.id}`, label: typeName(b), icon: b.icon })),
    { id: "custom-open", label: t("menu.custom"), icon: "clock" },
  ];
  const subs = (): Sub[] =>
    open() === "break"
      ? (custom() ? [] : breakSubs())
      : open() === "snooze"
      ? (snoozeOut() ? [{ id: "discipline", label: strict() ? t("panel.changeStrictness") : t("panel.changeLimit") }]
                     : [{ id: "snooze5", label: t("time.min", { n: 5 }) }, { id: "snooze10", label: t("time.min", { n: 10 }) }, { id: "snooze15", label: t("time.min", { n: 15 }) }])
      : open() === "pause"
        ? [{ id: "pause30", label: t("time.min", { n: 30 }) }, { id: "pause60", label: t("time.hours", { n: 1 }) }, { id: "pauseday", label: t("menu.untilTomorrow") }]
        : [];

  const customSecs = () => {
    const [lo, hi] = limits().breakTypeSecs ?? [60, 4 * 3600];
    return Math.min(hi, Math.max(lo, Math.round(customN() * customUnit())));
  };
  function openCustom() {
    setOpen("break");
    setCustom(true);
    setSel("custom-start");
    queueMicrotask(() => { const el = document.querySelector<HTMLInputElement>(".custom input"); el?.focus(); el?.select(); });
  }
  /** APP-12: Cancel has the focus, so a stray Return keeps sustau running. */
  function openQuit() {
    batch(() => { setOpen(null); setCustom(false); setQuitting(true); });
    queueMicrotask(() => select("quit-cancel"));
  }
  const cancelQuit = () => { setQuitting(false); queueMicrotask(() => select("quit")); };
  const go = (id: string): void => {
    if (id === "quit") return settings().askBeforeQuit === false ? go("quit-now") : openQuit();
    if (id === "quit-cancel") return cancelQuit();
    const tile = tiles().find((x) => x.id === id);
    if (tile?.opens) {
      const next = open() === tile.opens ? null : tile.opens;
      setOpen(next);
      setCustom(false);
      if (next) queueMicrotask(() => select(subs()[0]?.id ?? id));
      return;
    }
    if (id === "custom-open") return openCustom();
    if (id.startsWith("unit:")) { setCustomUnit(Number(id.slice(5)) as 60 | 3600); return; }
    if (id === "custom-length") return document.querySelector<HTMLInputElement>(".custom input")?.select();
    if (id === "break-now") id = "break";
    if (id === "custom-start") id = `custom:${customSecs()}`;
    setPressed(id);
    setTimeout(() => setPressed(""), 160);
    invoke("panel_action", { action: id });
  };

  const onKey = (e: KeyboardEvent) => {
    const typing = e.target instanceof HTMLInputElement;
    if (typing && e.key === "Enter") { e.preventDefault(); return go("custom-start"); }
    if (typing && !["Escape", "Tab", "ArrowUp", "ArrowDown"].includes(e.key)) return; // letters and ←→ edit the field
    if (e.key.startsWith("Arrow") || e.key === "Tab") {
      e.preventDefault();
      // typing the length: Start stays selected (Return starts), but Tab moves on from the field
      const cur = typing ? (e.target as Element) : document.querySelector(`[data-nav="${sel()}"]`);
      const all = [...document.querySelectorAll<HTMLElement>("[data-nav]")];
      const next = e.key === "Tab"
        ? all[(all.findIndex((x) => x === cur) + (e.shiftKey ? -1 : 1) + all.length) % all.length]
        : nearest(e.key, cur);
      if (next) select(next.dataset.nav!);
    } else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); go(sel()); }
    else if (e.metaKey && e.key === "q") go(quitting() ? "quit-now" : "quit");
    else if (quitting()) { if (e.key === "Escape") cancelQuit(); } // the question takes no other keys
    else if (e.key === "Escape") {
      const was = open();
      if (custom()) { setCustom(false); queueMicrotask(() => select("custom-open")); }
      else if (was) { setOpen(null); select(was === "break" ? "break" : was); } else invoke("panel_action", { action: "close" });
    }
    else if (e.metaKey && e.key === ",") go("settings");
    else {
      const tile = tiles().find((x) => x.key.toLowerCase() === e.key.toLowerCase());
      if (tile && tile.id === open() && tile.id === "break") return go(breakSubs()[0].id); // B B: the rhythm break now
      if (tile) { select(tile.id); go(tile.id); }
    }
  };
  onMount(() => { window.addEventListener("keydown", onKey); onCleanup(() => window.removeEventListener("keydown", onKey)); });

  const progress = () => {
    const s = st();
    if (s.phase === "break" || s.phase === "held") return 1;
    if (s.phase === "paused" || s.phase === "off-hours") return 0;
    // away: the ring fills toward a fresh start, as the menu-bar mark's dots do (APP-2a)
    if (s.phase === "away") return s.awayFor == null ? 1 : Math.min(1, s.awayFor / Math.max(1, s.freshAt ?? 180));
    return Math.max(0, 1 - s.next / Math.max(1, s.interval)); // a long snooze can push it past one interval
  };
  /** What the dial ticks with: the count on show, so it stops when the count does (paused, waiting, away). */
  const ticking = () => {
    const s = st();
    switch (s.phase) {
      case "working": return s.next;
      case "break": return Math.abs(s.breakLeft ?? 0);
      case "paused": return s.paused;
      case "away": return s.awayFor ?? 0;
      default: return 0;
    }
  };
  const lead = () => {
    const s = st();
    switch (s.phase) {
      case "paused": return s.paused > 0 ? t("panel.lead.pausedResumesIn") : t("panel.lead.pausedUntilResume");
      case "break":
        if (s.own) return s.own.open ? t("panel.lead.ownAwayFor", { name: typeName(s.own) }) : t("panel.lead.ownLeft", { name: typeName(s.own) });
        return (s.breakLeft ?? 0) < 0 ? t("panel.lead.onBreakOvertime") : t("panel.lead.onBreak");
      case "held": return s.held ? t("panel.lead.waitingFor", { reason: s.held }) : t("panel.lead.waiting");
      case "off-hours": return t("panel.lead.offHours");
      case "away": return s.awayFor == null ? t("panel.lead.awayDone") : t("panel.lead.awayFor");
      default: return s.nextLong ? t("panel.lead.longIn") : t("panel.lead.nextIn");
    }
  };
  const time = () => {
    const s = st();
    switch (s.phase) {
      case "paused": return s.paused > 0 ? clock(s.paused) : "—";
      case "break": return clock(Math.abs(s.breakLeft ?? 0));
      case "held": return t("panel.soon");
      case "off-hours": return "—";
      case "away": return s.awayFor == null ? "—" : clock(s.awayFor);
      default: return clock(s.next);
    }
  };
  /** Away: how far off a fresh start is (ADB-3). */
  const fresh = () => {
    const s = st();
    if (s.phase !== "away" || s.awayFor == null) return null;
    const left = (s.freshAt ?? 180) - s.awayFor;
    return left > 0 ? { text: t("panel.freshIn", { time: clock(left) }), done: false } : { text: t("panel.freshBack"), done: true };
  };
  /** SMP-9: a hold before the break is due ("Microphone in use · Zoom"; the chip says Holding). */
  const holding = () => (st().phase === "working" && st().holding ? st().holding! : null);
  return (
    <main class="panel" onFocusIn={(e) => { const id = (e.target as HTMLElement).dataset?.nav; if (id && !(e.target instanceof HTMLInputElement)) setSel(id); }}>
      <header>
        <div class="ringwrap" title={t("panel.debugTitle")} onClick={(e) => e.altKey && go("debug")}>
          <Dial secs={ticking()} centre={
            <Show when={st().phase === "break" && st().own && st().own!.icon !== "mark"} fallback={<Mark class="pmark" progress={progress()} />}>
              <Icon name={st().own!.icon} class="pmark own" />
            </Show>} />
        </div>
        <div class="when">
          <p class="lead">{lead()}</p>
          <p class="time"><Roll text={time()} jump={jump()} /></p>
          <Show when={fresh()}>{(f) => <p class="fresh" classList={{ done: f().done }}>{f().text}</p>}</Show>
          <Show when={holding()}><p class="fresh hold" title={holding()!}>{holding()}</p></Show>
        </div>
      </header>

      {/* APP-12: the question takes the place of everything below the clock */}
      <Show when={!quitting()} fallback={
        <section class="quitask" role="alertdialog" aria-labelledby="quit-q" aria-describedby="quit-why">
          <span class="qic"><Icon name="power" /></span>
          <h2 id="quit-q">{t("panel.quit.question")}</h2>
          <p id="quit-why">{t("panel.quit.why")}</p>
          <div class="qbtns">
            <button data-nav="quit-cancel" class="ghost" classList={{ sel: sel() === "quit-cancel" }}
                    onMouseEnter={() => setSel("quit-cancel")} onClick={() => go("quit-cancel")} aria-keyshortcuts="Escape">{t("panel.quit.cancel")}</button>
            <button data-nav="quit-now" class="primary" classList={{ sel: sel() === "quit-now" }} title={t("panel.quit.quitTitle")}
                    onMouseEnter={() => setSel("quit-now")} onClick={() => go("quit-now")} aria-keyshortcuts="Meta+Q">{t("panel.quit.quit")}</button>
          </div>
          <p class="qoff">{t("panel.quit.off")}</p>
        </section>
      }>
      {/* a scheduled break waiting (TYP-9) takes the chips' place: "Lunch is ready · Start" */}
      <Show when={st().ready} fallback={<>
      <div class="chips">
        <button data-nav="today" classList={{ sel: sel() === "today" }} title={t("panel.chip.todayTitle")} onMouseEnter={() => setSel("today")} onClick={() => go("today")}><Icon name="clock" />{t("panel.chip.working", { time: dur(st().worked) })}</button>
        <button data-nav="week" classList={{ sel: sel() === "week" }} title={t("panel.chip.weekTitle")} onMouseEnter={() => setSel("week")} onClick={() => go("week")}><Icon name="check" />{t("panel.chip.breaks", { n: st().breaks })}</button>
        <button data-nav="smart" classList={{ sel: sel() === "smart", on: mic().active || st().phase === "held" || !!st().holding }} title={st().held ?? st().holding ?? t("panel.chip.smartTitle")} onMouseEnter={() => setSel("smart")} onClick={() => go("smart")}><Icon name={holdIcon(st().held ?? st().holding)} />{st().phase === "held" || st().holding ? t("panel.chip.holding") : mic().active ? t("panel.chip.inCall") : t("panel.chip.micIdle")}</button>
      </div>
      </>}>
        {(r) => (
          <div class="ready">
            <span class="ric"><Icon name={r().icon} /></span>
            <p class="rname" title={t("panel.ready.title", { name: typeName(r()) })}><small>{t("panel.ready.now")}</small>{typeName(r())}</p>
            <button data-nav="ready-later" class="ghost" classList={{ sel: sel() === "ready-later" }} title={t("panel.ready.laterTitle", { time: words(600) })}
                    onMouseEnter={() => setSel("ready-later")} onClick={() => go(`ready-later:${r().id}`)}>{t("panel.ready.later", { n: 10 })}</button>
            <button data-nav="ready-skip" class="ghost" classList={{ sel: sel() === "ready-skip" }} title={t("panel.ready.skipTitle")}
                    onMouseEnter={() => setSel("ready-skip")} onClick={() => go(`ready-skip:${r().id}`)}>{t("panel.ready.skip")}</button>
            <button data-nav="ready-start" class="primary" classList={{ sel: sel() === "ready-start" }}
                    onMouseEnter={() => setSel("ready-start")} onClick={() => go(`ready-start:${r().id}`)}>{t("panel.start")}</button>
          </div>
        )}
      </Show>

      <div class="tilewrap">
        <div class="tiles" classList={{ covered: open() === "break" }}>
          <For each={tiles()}>
            {(tile, i) => (
              <button data-nav={open() === "break" && i() >= 2 ? undefined : tile.id} class={`tile tone-${tile.tone}`}
                      classList={{ sel: sel() === tile.id, open: !!tile.opens && open() === tile.opens, pressed: pressed() === tile.id, off: !!tile.off }}
                      aria-keyshortcuts={tile.key} aria-expanded={tile.opens ? open() === tile.opens : undefined}
                      onMouseEnter={() => setSel(tile.id)} onClick={() => go(tile.id)}>
                <span class="ic"><Icon name={tile.icon} /></span>
                <span class="lbl">{tile.label}{tile.opens && <Icon name="chevron" class="chev" />}</span>
                <span class="hint">{tile.hint}</span>
                <kbd aria-hidden="true">{tile.key}</kbd>
              </button>
            )}
          </For>
        </div>
        {/* Break now ▸ (TYP-2/3): floats over the lower tiles, so the panel keeps its size however many types you have */}
        <Show when={open() === "break"}>
          <div class="bmenu">
            <Show when={!custom()} fallback={
              <div class="custom">
                <span class="clbl">{t("builtin.custom")}</span>
                <input type="number" min="1" value={customN()} aria-label={t("panel.custom.length")} data-nav="custom-length"
                       onInput={(e) => { const n = Number(e.currentTarget.value); if (n > 0) setCustomN(n); }} />
                <div class="units">
                  <button data-nav="unit:60" classList={{ on: customUnit() === 60, sel: sel() === "unit:60" }} aria-pressed={customUnit() === 60}
                          aria-label={t("panel.custom.minutes")} onClick={() => setCustomUnit(60)}>{t("panel.custom.min")}</button>
                  <button data-nav="unit:3600" classList={{ on: customUnit() === 3600, sel: sel() === "unit:3600" }} aria-pressed={customUnit() === 3600}
                          aria-label={t("panel.custom.hours")} onClick={() => setCustomUnit(3600)}>{t("panel.custom.h")}</button>
                </div>
                <button data-nav="custom-start" class="primary" classList={{ sel: sel() === "custom-start" }}
                        onMouseEnter={() => setSel("custom-start")} onClick={() => go("custom-start")}>{t("panel.start")}</button>
              </div>
            }>
              <For each={subs()}>
                {(s) => (
                  <button data-nav={s.id} classList={{ sel: sel() === s.id }} onMouseEnter={() => setSel(s.id)} onClick={() => go(s.id)}>
                    <Icon name={s.icon ?? "mark"} /><span>{s.label}</span>
                  </button>
                )}
              </For>
            </Show>
          </div>
        </Show>
      </div>

      <div class="subs" classList={{ show: open() === "snooze" || open() === "pause", out: open() === "snooze" && !!snoozeOut() }}>
        <Show when={open() === "snooze" && snoozeOut()}>{(why) => <p class="why"><Icon name="alarm" />{why()}</p>}</Show>
        <Show when={open() !== "break"}>
          <For each={subs()}>
            {(s) => (
              <button data-nav={s.id} classList={{ sel: sel() === s.id }} onMouseEnter={() => setSel(s.id)} onClick={() => go(s.id)}>{s.label}</button>
            )}
          </For>
        </Show>
      </div>

      <footer>
        <button data-nav="settings" class="round" classList={{ sel: sel() === "settings" }} title={t("panel.settingsTitle")}
                onMouseEnter={() => setSel("settings")} onClick={() => go("settings")} aria-label={t("panel.settings")} aria-keyshortcuts="Meta+,"><Icon name="gear" /></button>
        <p class="wordmark" title={t("panel.keysTitle")} aria-hidden="true"><span class="deva">सुस्ताउ</span></p>
        <button data-nav="quit" class="round" classList={{ sel: sel() === "quit" }} title={t("panel.quitTitle")}
                onMouseEnter={() => setSel("quit")} onClick={() => go("quit")} aria-label={t("menu.quit")} aria-keyshortcuts="Meta+Q"><Icon name="power" /></button>
      </footer>
      </Show>
    </main>
  );
}
