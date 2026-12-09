import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Dial } from "../design/Dial";
import { Icon, Mark } from "../design/icons";
import { Roll } from "../design/Roll";
import { fmt, words } from "../lib/format";
import { announce } from "../lib/announce";
import { useKeys } from "../lib/keys";
import { type Intent, send, type ToastModel } from "../lib/intent";
import "./toast.css";

// ── Toasts: one view, several variants (heads-up, welcome back, and previews of smart pause / keep-awake)
/** `reveal`: show this in Finder first (`reveal_data`'s `what`), then send the intent. `link`: open this link by its
 *  name first (`open_link`), then send the intent. */
type Action = { id: string; label: string; intent: Intent; primary?: boolean; reveal?: string; link?: string };
type ToastSpec = { variant: string; icon: string; eyebrow: string; title: string;
                   countdown?: boolean; animate?: boolean; undoSecs?: number; actions: Action[];
                   /** Snooze buttons, in minutes, as one group on the left; greyed out with the reason when out. */
                   snooze?: number[]; snoozeOut?: string;
                   /** What ×, Esc and a swipe mean (default: dismiss), and how the toast says so. */
                   close?: { intent: Intent; label: string } };

const DISMISS: Intent = { intent: "dismiss-toast" };
/** NOT-3's badge, by the kind of hold. */
const SMART_ICON: Record<string, string> = { microphone: "mic", camera: "eye", video: "play", fullscreen: "monitor", app: "sparkle" };
const away = (s: number) => (s >= 3600 ? `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min` : `${Math.max(1, Math.round(s / 60))} min`);

/** The words and buttons for a toast the stage sent (PRE-1, NOT-2/3/4, HIS-9, APP-14). */
export function toastSpec(m: ToastModel): ToastSpec {
  switch (m.kind) {
    case "heads-up": {
      const long = m.next === "long";
      return {
        variant: "heads-up", icon: "mark", eyebrow: long ? "Long break soon" : "Almost time", title: "Break in {t}",
        countdown: true, animate: true,
        actions: [{ id: "start", label: "Start now", primary: true, intent: { intent: "start-now" } }],
        // Out of snoozes (DSC-2/3): the snooze group's place says so, so the buttons don't just look broken
        snooze: [1, 5, 15], snoozeOut: m.canSnooze ? undefined : m.snoozeOut ?? "No snoozes left",
      };
    }
    case "welcome":
      // TYP-9a: back from an absence that covered a scheduled break: was that it?
      if (m.maybe) return {
        variant: "welcome", icon: m.maybe.icon, eyebrow: `Back after ${away(m.awaySecs)}`, title: `Was that ${m.maybe.name}?`,
        undoSecs: m.undoSecs,
        actions: [{ id: "no", label: "No", intent: DISMISS }, { id: "yes", label: "Yes", primary: true, intent: { intent: "label-absence", id: m.maybe.id } }],
      };
      // ADB-5: the session has already restarted. Fresh start (or no answer) keeps that; closing it (×, Esc, a
      // swipe) means Keep going, which takes it back
      return {
        variant: "welcome", icon: "mark", eyebrow: "Welcome back", title: `You were away ${away(m.awaySecs)}`,
        undoSecs: m.undoSecs,
        actions: [{ id: "fresh", label: "Fresh start", primary: true, intent: DISMISS }],
        close: { intent: { intent: "undo-natural-break" }, label: "keep going" },
      };
    case "ready": // NOT-8 / TYP-9
      return {
        variant: "ready", icon: m.icon, eyebrow: "Scheduled break", title: `${m.name} is ready when you are`,
        actions: [
          { id: "skip-today", label: "Skip today", intent: { intent: "skip-today", id: m.id } },
          { id: "later", label: "In 10 min", intent: { intent: "ready-later", id: m.id } },
          { id: "start", label: "Start", primary: true, intent: { intent: "start-type", id: m.id } },
        ],
      };
    case "smart": // NOT-3: "Take breaks anyway" (this time), "Don't show again" (for this kind of hold)
      return {
        variant: "smart", icon: SMART_ICON[m.hold] ?? "mic", eyebrow: m.eyebrow, title: m.title,
        actions: [
          { id: "never", label: "Don't show again", intent: { intent: "smart-notice-off", kind: m.hold } },
          { id: "anyway", label: "Take breaks anyway", primary: true, intent: { intent: "take-breaks-anyway" } },
        ],
      };
    case "keepawake": { // NOT-4
      const t = m.tools;
      const who = t.length === 1 ? t[0] : t.length === 2 ? `${t[0]} and ${t[1]}` : `${t[0]} and ${t.length - 1} others`;
      return {
        variant: "keepawake", icon: "cup", eyebrow: "Keeps your Mac awake", title: `${who} can hide your time away`,
        actions: [{ id: "ok", label: "Got it", primary: true, intent: DISMISS }],
      };
    }
    case "history": { // HIS-9: the file was set aside, or nothing can be kept
      const p = m.problem;
      const damaged = p.kind === "fresh-after-damage";
      return {
        variant: "history", icon: "info",
        eyebrow: damaged ? "History file damaged" : p.diskFull ? "Your disk is full" : "History can't be saved",
        title: damaged ? "Set aside; sustau started a fresh one" : "Breaks carry on with the defaults",
        actions: [
          { id: "reveal", label: "Show in Finder", intent: DISMISS, reveal: damaged ? "broken" : "folder" },
          { id: "ok", label: "Got it", primary: true, intent: DISMISS },
        ],
      };
    }
    case "update": // APP-14: told once; Later (or ×, Esc, a swipe) keeps it quiet until a newer one
      return {
        variant: "update", icon: "mark", eyebrow: "New version", title: `sustau ${m.version} is out`,
        actions: [
          { id: "later", label: "Later", intent: DISMISS },
          { id: "whats-new", label: "What's new", primary: true, intent: DISMISS, link: "latest" },
        ],
      };
  }
}

/** ACC-1 AC2: what VoiceOver says as a toast appears: its heading, then its title ("Almost time. Break in 1 minute."). */
export function toastWords(m: ToastModel): string {
  const s = toastSpec(m);
  const secs = m.kind === "heads-up" ? m.secs : 0;
  return `${s.eyebrow}. ${s.title.replace("{t}", words(secs))}.`;
}

export function Toast() {
  const [model, setModel] = createSignal<ToastModel | null>(null);
  const [shown, setShown] = createSignal(0);
  const [secs, setSecs] = createSignal(0);
  const [total, setTotal] = createSignal(1);
  const [hover, setHover] = createSignal(false);
  const [focused, setFocused] = createSignal(false);
  const spec = () => { const m = model(); return m ? toastSpec(m) : null; };
  listen<ToastModel>("toast", (e) => {
    setModel(e.payload);
    setShown(shown() + 1);
    announce(toastWords(e.payload)); // ACC-1 AC2: said as it appears; focus stays where it is
  });
  listen<{ secs: number; total: number }>("toast-tick", (e) => { setSecs(e.payload.secs); setTotal(Math.max(1, e.payload.total)); });
  listen<{ inside: boolean }>("toast-hover", (e) => setHover(e.payload.inside));
  listen<{ key: boolean }>("toast-key", (e) => setFocused(e.payload.key));
  // PRE-1a: Esc while the toast is up, wherever the keyboard is (caught natively: EscKey.swift)
  listen("toast-esc", () => { if (model()) close(); });
  const act = (a: Action) => {
    const preview = model()?.preview ?? false;
    if (a.reveal && !preview) invoke("reveal_data", { what: a.reveal });
    if (a.link && !preview) invoke("open_link", { name: a.link });
    send(a.intent, preview);
  };
  const close = () => send(spec()?.close?.intent ?? DISMISS, model()?.preview ?? false);
  onMount(() => {
    const onFocus = () => setFocused(true);
    const onBlur = () => setFocused(false);
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    onCleanup(() => { window.removeEventListener("focus", onFocus); window.removeEventListener("blur", onBlur); });
  });
  // PRE-1a: while focused, Return = the primary action, Esc = dismiss, Tab moves between buttons
  useKeys((e) => {
    const s = spec();
    if (!s) return;
    if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) act(s.actions.find((a) => a.primary) ?? s.actions[0]);
    if (e.key === "Escape") close();
  });
  /** "Break in {t}" with the countdown rolling, in tabular figures so it doesn't jitter. */
  const title = () => {
    const [a, b] = (spec()?.title ?? "").split("{t}");
    return b === undefined ? <>{a}</> : <>{a}<Roll class="num" text={fmt(secs())} />{b}</>;
  };
  return (
    <Show when={spec()}>
      {(s) => (
        <main class={`toast v-${s().variant}`} classList={{ hover: hover(), focused: focused(), keep: !!s().close }}>
          <button class="close" aria-label={s().close ? `Close and ${s().close!.label}` : "Dismiss"}
                  title={s().close ? `Close and ${s().close!.label} (esc)` : undefined} onClick={close}><Icon name="x" /></button>
          <div class="head">
            <Show when={shown()} keyed>{(_n: number) => (
              <span class="badge" classList={{ alive: !!s().animate && !s().countdown, dialled: !!s().countdown }}>
                <Show when={s().countdown} fallback={<Icon name={s().icon} intro={!!s().animate} />}>
                  <Dial secs={secs()} centre={<Mark progress={1 - secs() / total()} />} />
                </Show>
              </span>
            )}</Show>
            <div class="text">
              <p class="eyebrow">{s().eyebrow}</p>
              <p class="title">{title()}</p>
            </div>
          </div>
          <div class="foot">
            <Show when={s().snoozeOut}>
              <p class="snooze-out" title="Change the limit in Settings → Discipline"><Icon name="alarm" />{s().snoozeOut}</p>
            </Show>
            <Show when={s().snooze?.length && !s().snoozeOut}>
              <div class="snooze" role="group" aria-label="Snooze">
                <For each={s().snooze}>{(m, i) => (
                  <button title={`Snooze ${m} min`} aria-label={`Snooze ${m} ${m === 1 ? "minute" : "minutes"}`}
                          onClick={() => act({ id: `snooze${m}`, label: "", intent: { intent: "snooze", minutes: m } })}>
                    +{m}<Show when={i() === s().snooze!.length - 1}><span class="unit"> min</span></Show>
                  </button>
                )}</For>
              </div>
            </Show>
            <div class="actions">
              <For each={s().actions}>{(a) => <button classList={{ ghost: !a.primary, primary: !!a.primary }} onClick={() => act(a)}>{a.label}</button>}</For>
            </div>
          </div>
          <Show when={s().undoSecs}>
            <Show when={shown()} keyed>{(_n: number) => <span class="undo-bar" style={{ "animation-duration": `${s().undoSecs}s` }} />}</Show>
          </Show>
        </main>
      )}
    </Show>
  );
}
