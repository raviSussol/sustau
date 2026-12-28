import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Dial } from "../design/Dial";
import { Icon, Mark } from "../design/icons";
import { Roll } from "../design/Roll";
import { fmt, words } from "../lib/format";
import { t } from "../lib/i18n";
import { typeName } from "../lib/builtin";
import { announce } from "../lib/announce";
import { useKeys } from "../lib/keys";
import { type Intent, send, type ToastModel } from "../lib/intent";
import "./toast.css";

// ── Toasts: one view, several variants (heads-up, welcome back, and previews of smart pause / keep-awake)
/** `reveal`: show this in Finder first (`reveal_data`'s `what`), then send the intent. `link`: open this link by its
 *  name first (`open_link`), then send the intent. `command`: invoke this command (no arguments) first. */
type Action = { id: string; label: string; intent: Intent; primary?: boolean; reveal?: string; link?: string; command?: string };
type ToastSpec = { variant: string; icon: string; eyebrow: string; title: string;
                   countdown?: boolean; animate?: boolean; undoSecs?: number; actions: Action[];
                   /** Snooze buttons, in minutes, as one group on the left; when out, the reason in its place. */
                   snooze?: number[]; snoozeOut?: string;
                   /** What ×, Esc and a swipe mean (default: dismiss), and how the toast says so. */
                   close?: { intent: Intent; label: string } };

const DISMISS: Intent = { intent: "dismiss-toast" };
/** NOT-3's badge, by the kind of hold. */
const SMART_ICON: Record<string, string> = { microphone: "mic", camera: "eye", video: "play", fullscreen: "monitor", app: "sparkle" };
const away = (s: number) =>
  s >= 3600 ? `${t("time.h", { n: Math.floor(s / 3600) })} ${t("time.min", { n: Math.round((s % 3600) / 60) })}` : t("time.min", { n: Math.max(1, Math.round(s / 60)) });

/** The words and buttons for a toast the stage sent (PRE-1, NOT-2/3/4, HIS-9, APP-14). */
export function toastSpec(m: ToastModel): ToastSpec {
  switch (m.kind) {
    case "heads-up": {
      const long = m.next === "long";
      return {
        variant: "heads-up", icon: "mark", eyebrow: long ? t("toast.headsUp.longSoon") : t("toast.headsUp.almost"), title: t("toast.headsUp.title"),
        countdown: true, animate: true,
        actions: [{ id: "start", label: t("toast.headsUp.startNow"), primary: true, intent: { intent: "start-now" } }],
        // Out of snoozes (DSC-2/3): the snooze group's place says so, so the buttons don't just look broken. No reason
        // means there's no snoozing at all (Strict, DSC-1): only Start now
        snooze: m.canSnooze ? [1, 5, 15] : undefined, snoozeOut: m.canSnooze ? undefined : m.snoozeOut ?? undefined,
      };
    }
    case "welcome":
      // TYP-9a: back from an absence that covered a scheduled break: was that it?
      if (m.maybe) return {
        variant: "welcome", icon: m.maybe.icon, eyebrow: t("toast.welcome.backAfter", { time: away(m.awaySecs) }), title: t("toast.welcome.wasThat", { name: typeName(m.maybe) }),
        undoSecs: m.undoSecs,
        actions: [{ id: "no", label: t("toast.welcome.no"), intent: DISMISS }, { id: "yes", label: t("toast.welcome.yes"), primary: true, intent: { intent: "label-absence", id: m.maybe.id } }],
      };
      // ADB-5: the session has already restarted. Fresh start (or no answer) keeps that; closing it (×, Esc, a
      // swipe) means Keep going, which takes it back
      return {
        variant: "welcome", icon: "mark", eyebrow: t("toast.welcome.title"), title: t("toast.welcome.wereAway", { time: away(m.awaySecs) }),
        undoSecs: m.undoSecs,
        actions: [{ id: "fresh", label: t("toast.welcome.fresh"), primary: true, intent: DISMISS }],
        close: { intent: { intent: "undo-natural-break" }, label: t("toast.welcome.keepGoing") },
      };
    case "ready": // NOT-8 / TYP-9
      return {
        variant: "ready", icon: m.icon, eyebrow: t("toast.ready.eyebrow"), title: t("toast.ready.title", { name: typeName(m) }),
        actions: [
          { id: "skip-today", label: t("toast.ready.skipToday"), intent: { intent: "skip-today", id: m.id } },
          { id: "later", label: t("toast.ready.later", { n: 10 }), intent: { intent: "ready-later", id: m.id } },
          { id: "start", label: t("toast.ready.start"), primary: true, intent: { intent: "start-type", id: m.id } },
        ],
      };
    case "smart": // NOT-3: "Take breaks anyway" (this time), "Don't show again" (for this kind of hold)
      return {
        variant: "smart", icon: SMART_ICON[m.hold] ?? "mic", eyebrow: m.eyebrow, title: m.title,
        actions: [
          { id: "never", label: t("toast.smart.never"), intent: { intent: "smart-notice-off", kind: m.hold } },
          { id: "anyway", label: t("toast.smart.anyway"), primary: true, intent: { intent: "take-breaks-anyway" } },
        ],
      };
    case "keepawake": { // NOT-4
      const tools = m.tools;
      const who = tools.length === 1 ? tools[0]
        : tools.length === 2 ? t("toast.keepAwake.two", { first: tools[0], second: tools[1] })
        : t("toast.keepAwake.more", { first: tools[0], n: tools.length - 1 });
      return {
        variant: "keepawake", icon: "cup", eyebrow: t("toast.keepAwake.eyebrow"), title: t("toast.keepAwake.title", { who }),
        actions: [{ id: "ok", label: t("toast.gotIt"), primary: true, intent: DISMISS }],
      };
    }
    case "history": { // HIS-9: the file was set aside, or nothing can be kept
      const p = m.problem;
      const damaged = p.kind === "fresh-after-damage";
      return {
        variant: "history", icon: "info",
        eyebrow: damaged ? t("toast.history.damaged") : p.diskFull ? t("toast.history.diskFull") : t("toast.history.cantSave"),
        title: damaged ? t("toast.history.setAside") : t("toast.history.carryOn"),
        actions: [
          { id: "reveal", label: t("toast.history.showInFinder"), intent: DISMISS, reveal: damaged ? "broken" : "folder" },
          { id: "ok", label: t("toast.gotIt"), primary: true, intent: DISMISS },
        ],
      };
    }
    case "update": // APP-14: told once; Later (or ×, Esc, a swipe) keeps it quiet until a newer one
      return {
        variant: "update", icon: "mark", eyebrow: t("toast.update.eyebrow"), title: t("toast.update.title", { version: m.version }),
        actions: [
          { id: "later", label: t("toast.update.later"), intent: DISMISS },
          { id: "whats-new", label: t("link.latest"), primary: !m.installable, intent: DISMISS, link: "latest" },
          // APP-10: when its release carries an update archive; Rust installs the version it knows
          ...(m.installable ? [{ id: "install", label: t("toast.update.install"), primary: true, intent: DISMISS, command: "install_update" }] : []),
        ],
      };
  }
}

/** ACC-1 AC2: what VoiceOver says as a toast appears: its heading, then its title ("Almost time. Break in 1 minute."). */
export function toastWords(m: ToastModel): string {
  const s = toastSpec(m);
  const secs = m.kind === "heads-up" ? m.secs : 0;
  return t("toast.announce", { eyebrow: s.eyebrow, title: s.title.replace("{t}", words(secs)) });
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
    if (a.command && !preview) invoke(a.command);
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
          <button class="close" aria-label={s().close ? t("toast.closeAnd", { action: s().close!.label }) : t("toast.dismiss")}
                  title={s().close ? t("toast.closeAndEsc", { action: s().close!.label }) : undefined} onClick={close}><Icon name="x" /></button>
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
              <p class="snooze-out" title={t("toast.snoozeOutTitle")}><Icon name="alarm" />{s().snoozeOut}</p>
            </Show>
            <Show when={s().snooze?.length && !s().snoozeOut}>
              <div class="snooze" role="group" aria-label={t("break.snooze")}>
                <For each={s().snooze}>{(m, i) => (
                  <button title={t("toast.snoozeFor", { time: t("time.min", { n: m }) })} aria-label={t("toast.snoozeFor", { time: t("time.minutes", { n: m }) })}
                          onClick={() => act({ id: `snooze${m}`, label: "", intent: { intent: "snooze", minutes: m } })}>
                    {t("toast.snoozePlus", { n: m })}<Show when={i() === s().snooze!.length - 1}><span class="unit"> {t("toast.snoozeUnit")}</span></Show>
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
