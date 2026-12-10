import { createEffect, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { Dial } from "../design/Dial";
import { Icon, Mark } from "../design/icons";
import { Roll } from "../design/Roll";
import { fmt, words } from "../lib/format";
import { num, t } from "../lib/i18n";
import { typeName } from "../lib/builtin";
import { announce } from "../lib/announce";
import { useKeys } from "../lib/keys";
import { messagesFor } from "../lib/messages";
import { shownBackground } from "../lib/display";
import { type BatteryShown, type BreakProgress, type BreakView, type Intent, send } from "../lib/intent";
import "./overlay.css";

const HOLD_R = 6;
const HOLD_C = 2 * Math.PI * HOLD_R;
const now = () => num(new Date().toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }));
/** BRK-13: the battery as VoiceOver reads it ("Battery 64%, charging"). */
const batteryWords = (b: NonNullable<BatteryShown>) =>
  t(b.charging ? "break.batteryCharging" : b.low ? "break.batteryLow" : "break.battery", { percent: b.percent });
type BreakNow = { view: BreakView; progress: BreakProgress; battery?: BatteryShown };

/** The break screen, one per display (BRK-1…11). Everything it shows comes from the engine (`break`,
 *  `break-tick`); every button is an intent the engine may refuse (`reject` → the button shakes). */
export function Overlay() {
  const [view, setView] = createSignal<BreakView | null>(null);
  const [p, setP] = createSignal<BreakProgress>({ elapsed: 0, secs: 1, skipIn: null, canEnd: false, overtime: false });
  const [message, setMessage] = createSignal("");
  const [snoozeOpen, setSnoozeOpen] = createSignal(false);
  const [hint, setHint] = createSignal("");
  const [shake, setShake] = createSignal(false);
  const [clock, setClock] = createSignal(now());
  const [battery, setBattery] = createSignal<BatteryShown>(null);
  let hintTimer = 0;
  // BRK-2, ACC-4: the background the page paints (dusk under Reduce Transparency), following a change mid-break
  createEffect(() => { const v = view(); if (v) document.documentElement.dataset.bg = shownBackground(v.background); });

  const start = async (v: BreakView, progress: BreakProgress | null, b?: BatteryShown) => {
    setView(v);
    if (progress) setP(progress);
    if (b !== undefined) setBattery(b);
    const st = await invoke<Record<string, any>>("get_settings").catch(() => null);
    const list = messagesFor(v, st);
    setMessage(list.length ? list[v.message % list.length] : ""); // same index on every display
    // ACC-1 AC3: a break that's just starting says its title and the time left (once, whatever the displays:
    // Rust says the same words only once)
    if (p().elapsed <= 2) announce(t("break.announce", { title: title(), time: timeWords() }));
  };
  const nudge = (msg: string) => {
    setHint(msg);
    setShake(true);
    setTimeout(() => setShake(false), 420);
    clearTimeout(hintTimer);
    hintTimer = setTimeout(() => setHint(""), 2200) as unknown as number;
  };
  const act = (intent: Intent) => {
    setSnoozeOpen(false);
    send(intent, view()?.preview ?? false);
  };

  onMount(() => {
    // made for this break: ask what's on, then follow the engine
    invoke<BreakNow | null>("get_break").then((b) => b && start(b.view, b.progress, b.battery));
    const unBreak = listen<BreakNow | null>("break", (e) => e.payload && start(e.payload.view, e.payload.progress, e.payload.battery));
    const unTick = listen<BreakProgress>("break-tick", (e) => setP(e.payload));
    const unBattery = listen<BatteryShown>("battery", (e) => setBattery(e.payload));
    const unReject = listen<{ reason: string; intent?: { intent: string } }>("reject", (e) => {
      if (["skip", "end-early", "done", "snooze", "cancel"].includes(e.payload.intent?.intent ?? "")) nudge(e.payload.reason);
    });
    const t = setInterval(() => setClock(now()), 5000);
    onCleanup(() => {
      [unBreak, unTick, unBattery, unReject].forEach((u) => u.then((f) => f()));
      clearInterval(t);
    });
  });

  // BRK-10: Esc Esc skips (or snoozes); never in Strict, and in Balanced not until the hold has passed.
  // Once End break shows on a long break it replaces Skip, so Esc Esc ends the break. Your own breaks: nothing
  // (End break is a click away, and a stray Esc Esc shouldn't end Lunch).
  let lastEsc = 0;
  useKeys((e) => {
    const v = view();
    if (!v) return;
    if (e.key === "Enter" && p().overtime) return act({ intent: "done" });
    if (e.key !== "Escape") return;
    if (snoozeOpen()) { setSnoozeOpen(false); lastEsc = 0; return; }
    const at = Date.now();
    const twice = at - lastEsc < 600;
    lastEsc = twice ? 0 : at;
    if (!twice || v.escEsc === "nothing" || v.own) return;
    if (v.kind === "long" && p().canEnd) return act({ intent: "end-early" });
    if (p().skipIn === null) return nudge(t("break.hintStrict"));
    if ((p().skipIn ?? 0) > 0) return nudge(t("break.hintEscEsc", { secs: p().skipIn ?? 0 }));
    if (v.escEsc === "snooze") return v.canSnooze ? act({ intent: "snooze", minutes: 5 }) : nudge(t("break.hintNoSnoozes"));
    act({ intent: "skip" });
  });

  const left = () => Math.max(0, p().secs - p().elapsed);
  const over = () => Math.max(0, p().elapsed - p().secs);
  const holdTotal = () => Math.max(1, view()?.skipIn ?? 1);
  const holdFill = () => 1 - Math.min(1, (p().skipIn ?? 0) / holdTotal());
  const own = () => view()?.own ?? null;
  const open = () => !!own()?.open;
  const title = () => {
    const o = own();
    if (o) return o.id === null ? t("break.title.long") : typeName(o); // a custom break has no name of its own
    return view()?.kind === "long" ? t("break.title.long") : t("break.title.short");
  };
  // BRK-5: on a long break End break replaces Skip once it shows; your own breaks never have Skip
  const showSkip = () => p().skipIn !== null && !p().overtime && !own() && !(view()?.kind === "long" && p().canEnd);
  /** ACC-1 AC3: the time as VoiceOver reads it ("18 seconds left"). */
  const timeWords = () =>
    p().overtime ? t("break.timeOver", { time: words(over()) }) : open() ? t("break.awayFor", { time: words(p().elapsed) }) : t("break.timeLeft", { time: words(left()) });
  const sub = () => {
    if (p().overtime) return t("break.subOvertime");
    if (open()) return t("break.subAway");
    return " ";
  };
  return (
    <main class="overlay" classList={{ ready: !!view() }}>
      <p class="clock">
        {clock()}
        {/* BRK-13: the menu bar is hidden, so the battery sits beside the clock; read, never announced */}
        <Show when={battery()}>
          {(b) => (
            <span class="battery" classList={{ low: b().low }} role="img" aria-label={batteryWords(b())}>
              <Icon name={b().charging ? "battery-charging" : "battery"} />{t("break.percent", { percent: b().percent })}
            </span>
          )}
        </Show>
        <Show when={view()?.preview}><span class="tag">{t("break.preview")}</span></Show>
      </p>
      <Show when={view()}>
        {(v) => (
          <div class="card">
            <Dial class="hero" secs={p().elapsed} centre={
              <Show when={own() && own()!.icon !== "mark"}
                    fallback={<Mark intro progress={open() ? undefined : Math.min(1, p().elapsed / Math.max(1, p().secs))} />}>
                <Icon name={own()!.icon} />
              </Show>} />
            <h1>{title()}</h1>
            <p class="msg">{message()}</p>
            <div class="big" classList={{ over: p().overtime, up: open() }} role="timer" aria-label={timeWords()}>
              <span aria-hidden="true"><Roll text={p().overtime ? `+${fmt(over())}` : open() ? fmt(p().elapsed) : fmt(left())} /></span>
            </div>
            <p class="sub">{sub()}</p>
            <div class="actions">
              <Show when={p().overtime}>
                <button class="primary" onClick={() => act({ intent: "done" })}>{t("break.done")} <kbd>↩</kbd></button>
              </Show>
              <Show when={p().canEnd && !p().overtime}>
                <button class="primary end" onClick={() => act({ intent: open() ? "done" : "end-early" })}>{open() ? t("break.back") : t("break.end")}</button>
              </Show>
              <Show when={own() && p().canCancel && !p().overtime}>
                <button class="ghost cancel" classList={{ shake: shake() }} title={t("break.cancelTitle")}
                        onClick={() => act({ intent: "cancel" })}>{t("break.cancel")}</button>
              </Show>
              <Show when={showSkip()}>
                <button class="skip" classList={{ held: (p().skipIn ?? 0) > 0, shake: shake() }} aria-disabled={(p().skipIn ?? 0) > 0}
                        onClick={() => act({ intent: "skip" })}>
                  <svg class="ring" viewBox="0 0 16 16" aria-hidden="true">
                    <circle cx="8" cy="8" r={HOLD_R} class="track" />
                    <circle cx="8" cy="8" r={HOLD_R} class="fill" stroke-dasharray={String(HOLD_C)} stroke-dashoffset={String(HOLD_C * (1 - holdFill()))} />
                  </svg>
                  {(p().skipIn ?? 0) > 0 ? t("break.skipIn", { secs: p().skipIn ?? 0 }) : <>{t("break.skip")} <Show when={v().escEsc === "skip"}><kbd>{t("break.escEsc")}</kbd></Show></>}
                </button>
              </Show>
              <Show when={v().canSnooze && !p().overtime}>
                <div class="snooze">
                  <button class="ghost" classList={{ open: snoozeOpen() }} aria-expanded={snoozeOpen()} onClick={() => setSnoozeOpen(!snoozeOpen())}>
                    <Icon name="alarm" />{t("break.snooze")}<Icon name="chevron" class="chev" />
                  </button>
                  <div class="menu" classList={{ show: snoozeOpen() }}>
                    <For each={[1, 5]}>{(m) => <button class="ghost" onClick={() => act({ intent: "snooze", minutes: m })}>{t("break.snoozeFor", { n: m })}</button>}</For>
                  </div>
                </div>
              </Show>
              <Show when={v().lockButton}>
                <button class="ghost" title={t("break.lockTitle")} onClick={() => act({ intent: "lock-screen" })}>
                  <Icon name="lock" />{t("break.lock")}
                </button>
              </Show>
            </div>
            <p class="hint" classList={{ show: !!hint() }}>{hint() || " "}</p>
          </div>
        )}
      </Show>
      <div class="wordmark" aria-hidden="true"><span class="deva">सुस्ताउ</span></div>
    </main>
  );
}
