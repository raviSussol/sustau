import { createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Icon, Mark } from "../design/icons";
import { invoke } from "@tauri-apps/api/core";
import { type Key, t } from "../lib/i18n";
import { useSheetFocus } from "../lib/keys";
import { loadSettings } from "../lib/settings";
import { DataPage, Today, Week } from "./Activity";
import { Debug } from "./Debug";
import { About, ACTIVITY, ALL, Alerts, Breaks, Discipline, General, PAGES, Screen, Smart } from "./SettingsPages";
import { Sounds } from "./Sounds";
import { CheckIns } from "./CheckIns";
import "./window.css";

/** Each page's line under its title. Debug's is developer-only and stays English. */
const SUBS: Record<string, Key> = {
  general: "window.sub.general", breaks: "window.sub.breaks", alerts: "window.sub.alerts", screen: "window.sub.screen",
  sounds: "window.sub.sounds", "check-ins": "window.sub.checkIns", smart: "window.sub.smart",
  discipline: "window.sub.discipline", data: "window.sub.data",
};

/** The app window: Activity (Today, This week) and Settings behind one sidebar. Hidden, not destroyed, on close. */
export function Window() {
  const first: string = (window as any).__SUSTAU_PAGE__ ?? new URLSearchParams(location.search).get("page") ?? "today";
  const [page, setPage] = createSignal(ALL.some((p) => p.id === first) ? first : "today");
  /** APP-12: the app menu's Quit (⌘Q) asks here; asked again while the question shows, it's the answer. */
  const [askQuit, setAskQuit] = createSignal(false);
  const quit = () => invoke("panel_action", { action: "quit-now" });
  onMount(async () => {
    const un = loadSettings();
    const unGo = listen<string>("goto", (e) => ALL.some((p) => p.id === e.payload) && setPage(e.payload));
    const unQuit = listen("ask-quit", () => (askQuit() ? quit() : setAskQuit(true)));
    const onKey = (e: KeyboardEvent) => { if (e.metaKey && e.key === "w") getCurrentWindow().close(); };
    window.addEventListener("keydown", onKey);
    onCleanup(() => { un.then((f) => f()); unGo.then((f) => f()); unQuit.then((f) => f()); window.removeEventListener("keydown", onKey); });
  });
  const cur = () => ALL.find((p) => p.id === page())!;
  const isActivity = () => ACTIVITY.some((p) => p.id === page());
  const sub = () => (page() === "debug" ? "The engine and its signals, live" : SUBS[page()] ? t(SUBS[page()]) : "");
  return (
    <div class="win">
      <aside>
        <div class="drag" data-tauri-drag-region />
        <div class="brand"><Mark progress={1} /><div><span class="deva" aria-hidden="true">सुस्ताउ</span><small>sustau</small></div></div>
        <nav>
          <p class="group">{t("window.group.activity")}</p>
          <For each={ACTIVITY}>{(p) => (
            <button classList={{ on: page() === p.id }} aria-current={page() === p.id ? "page" : undefined} onClick={() => setPage(p.id)}><Icon name={p.icon} />{p.label}</button>
          )}</For>
          <p class="group">{t("window.group.settings")}</p>
          <For each={PAGES}>{(p) => (
            <button classList={{ on: page() === p.id }} aria-current={page() === p.id ? "page" : undefined} onClick={() => setPage(p.id)}><Icon name={p.icon} />{p.label}</button>
          )}</For>
        </nav>
        <p class="ver">{t("window.footer")}</p>
      </aside>
      <section class="content" classList={{ activity: isActivity() }}>
        <div class="drag" data-tauri-drag-region />
        <Switch>
          <Match when={page() === "today"}><Today /></Match>
          <Match when={page() === "week"}><Week /></Match>
        </Switch>
        <Show when={!isActivity()}>
        <header><h1>{cur().label}</h1><Show when={sub()}><p>{sub()}</p></Show></header>
        <div class="page">
          <Switch>
            <Match when={page() === "general"}><General /></Match>
            <Match when={page() === "breaks"}><Breaks /></Match>
            <Match when={page() === "alerts"}><Alerts /></Match>
            <Match when={page() === "screen"}><Screen /></Match>
            <Match when={page() === "sounds"}><Sounds /></Match>
            <Match when={page() === "check-ins"}><CheckIns /></Match>
            <Match when={page() === "smart"}><Smart /></Match>
            <Match when={page() === "discipline"}><Discipline /></Match>
            <Match when={page() === "data"}><DataPage /></Match>
            <Match when={page() === "about"}><About /></Match>
            <Match when={page() === "debug"}><Debug /></Match>
          </Switch>
        </div>
        </Show>
      </section>
      <Show when={askQuit()}><QuitSheet quit={quit} close={() => setAskQuit(false)} /></Show>
    </div>
  );
}

/** APP-12: *Quit sustau?* over the window. Cancel has the focus, so a stray Return keeps sustau running. */
function QuitSheet(p: { quit: () => void; close: () => void }) {
  let sheet: HTMLDivElement | undefined;
  let cancel: HTMLButtonElement | undefined;
  useSheetFocus(() => sheet); // ACC-2
  const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); p.close(); } };
  onMount(() => {
    cancel?.focus({ preventScroll: true });
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });
  return (
    <div class="sheetwrap" onClick={(e) => e.target === e.currentTarget && p.close()}>
      <div class="sheet quitsheet" role="alertdialog" aria-modal="true" tabindex="-1" ref={sheet}
           aria-labelledby="wquit-q" aria-describedby="wquit-why">
        <span class="qic"><Icon name="power" /></span>
        <h2 id="wquit-q">{t("panel.quit.question")}</h2>
        <p id="wquit-why">{t("panel.quit.why")}</p>
        <div class="qbtns">
          <button class="ghost" ref={cancel} onClick={() => p.close()} aria-keyshortcuts="Escape">{t("panel.quit.cancel")}</button>
          <button class="primary" onClick={() => p.quit()} title={t("panel.quit.quitTitle")} aria-keyshortcuts="Meta+Q">{t("panel.quit.quit")}</button>
        </div>
        <p class="qoff">{t("panel.quit.off")}</p>
      </div>
    </div>
  );
}
