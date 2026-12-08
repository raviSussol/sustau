import { createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Icon, Mark } from "../design/icons";
import { loadSettings } from "../lib/settings";
import { DataPage, Today, Week } from "./Activity";
import { Debug } from "./Debug";
import { About, ACTIVITY, ALL, Alerts, Breaks, Discipline, General, PAGES, Screen, Smart } from "./SettingsPages";
import { Sounds } from "./Sounds";
import { CheckIns } from "./CheckIns";
import "./window.css";

/** The app window: Activity (Today, This week) and Settings behind one sidebar. Hidden, not destroyed, on close. */
export function Window() {
  const first: string = (window as any).__SUSTAU_PAGE__ ?? new URLSearchParams(location.search).get("page") ?? "today";
  const [page, setPage] = createSignal(ALL.some((p) => p.id === first) ? first : "today");
  onMount(async () => {
    const un = loadSettings();
    const unGo = listen<string>("goto", (e) => ALL.some((p) => p.id === e.payload) && setPage(e.payload));
    const onKey = (e: KeyboardEvent) => { if (e.metaKey && e.key === "w") getCurrentWindow().close(); };
    window.addEventListener("keydown", onKey);
    onCleanup(() => { un.then((f) => f()); unGo.then((f) => f()); window.removeEventListener("keydown", onKey); });
  });
  const cur = () => ALL.find((p) => p.id === page())!;
  const isActivity = () => ACTIVITY.some((p) => p.id === page());
  const subs: Record<string, string> = {
    general: "Start-up, menu bar and shortcuts", breaks: "Your rhythm of screen time and rest",
    alerts: "How sustau lets you know a break is coming", screen: "What you see while resting",
    sounds: "What you hear around a break, and how loud",
    "check-ins": "Wordless nudges between breaks: blink, sit up tall, and your own",
    smart: "When breaks should politely wait", discipline: "Skipping, snoozing and ending early",
    data: "What sustau keeps, and where", about: "", debug: "The engine and its signals, live",
  };
  return (
    <div class="win">
      <aside>
        <div class="drag" data-tauri-drag-region />
        <div class="brand"><Mark progress={1} /><div><span class="deva" aria-hidden="true">सुस्ताउ</span><small>sustau</small></div></div>
        <nav>
          <p class="group">Activity</p>
          <For each={ACTIVITY}>{(p) => (
            <button classList={{ on: page() === p.id }} aria-current={page() === p.id ? "page" : undefined} onClick={() => setPage(p.id)}><Icon name={p.icon} />{p.label}</button>
          )}</For>
          <p class="group">Settings</p>
          <For each={PAGES}>{(p) => (
            <button classList={{ on: page() === p.id }} aria-current={page() === p.id ? "page" : undefined} onClick={() => setPage(p.id)}><Icon name={p.icon} />{p.label}</button>
          )}</For>
        </nav>
        <p class="ver">Settings apply instantly · history stays on this Mac</p>
      </aside>
      <section class="content" classList={{ activity: isActivity() }}>
        <div class="drag" data-tauri-drag-region />
        <Switch>
          <Match when={page() === "today"}><Today /></Match>
          <Match when={page() === "week"}><Week /></Match>
        </Switch>
        <Show when={!isActivity()}>
        <header><h1>{cur().label}</h1><Show when={subs[page()]}><p>{subs[page()]}</p></Show></header>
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
    </div>
  );
}
