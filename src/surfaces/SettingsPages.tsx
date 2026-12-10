import { createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Icon, Mark } from "../design/icons";
import { Card, Choice, Duration, Row, Seg, Slider, Stepper, TimeField, Toggle } from "../design/controls";
import { DAY_NAMES, spoken } from "../lib/format";
import { MESSAGES } from "../lib/messages";
import { type AppRef, mic, smart } from "../lib/mic";
import { setSetting, settings } from "../lib/settings";
import { YourBreaks } from "./BreakTypes";
import { Shortcuts } from "./Shortcuts";

const preview = (id: string) => invoke("panel_action", { action: id });

// Settings pages (APP-5). Activity pages live in Activity.tsx.
export const ACTIVITY = [
  { id: "today", icon: "sun", label: "Today" },
  { id: "week", icon: "clock", label: "This week" },
];
export const PAGES = [
  { id: "general", icon: "sliders", label: "General" },
  { id: "breaks", icon: "clock", label: "Breaks" },
  { id: "alerts", icon: "bell", label: "Heads-up & alerts" },
  { id: "screen", icon: "monitor", label: "Break screen" },
  { id: "sounds", icon: "note", label: "Sounds" },
  { id: "check-ins", icon: "eye", label: "Check-ins" },
  { id: "smart", icon: "sparkle", label: "Smart Pause" },
  { id: "discipline", icon: "shield", label: "Discipline" },
  { id: "data", icon: "lock", label: "Data & privacy" },
  { id: "about", icon: "info", label: "About" },
];
/** Reachable but not in the sidebar: the debug page (APP-8, ⌥-click the panel's ring). */
export const HIDDEN = [{ id: "debug", icon: "gear", label: "Debug" }];
export const ALL = [...ACTIVITY, ...PAGES, ...HIDDEN];

/** APP-6: macOS owns the login item (System Settings › Login Items can turn it off), so the row asks it, and asks
 *  again whenever the window comes back. */
function LaunchAtLogin() {
  const [item, setItem] = createSignal<{ status: string; bundle?: string; error?: string } | null>(null);
  const [err, setErr] = createSignal<string | null>(null);
  const refresh = () => invoke<{ status: string; bundle?: string }>("login_item").then(setItem).catch(() => {});
  onMount(() => {
    refresh();
    window.addEventListener("focus", refresh);
    onCleanup(() => window.removeEventListener("focus", refresh));
  });
  // only an app bundle can be a login item (a fresh one says not-found until it is one; a debug build never can)
  const missing = () => !!item() && (item()!.status === "unavailable" || !(item()!.bundle ?? "").endsWith(".app"));
  const set = (on: boolean) => {
    setErr(null);
    invoke("set_setting", { key: "launchAtLogin", value: on }).catch((e) => setErr(String(e))).finally(refresh);
  };
  const sub = () =>
    err() ? `Couldn't change it: ${err()}`
    : missing() ? "Only the installed sustau.app can open at login"
    : item()?.status === "needs-approval" ? "Waiting for your OK in System Settings › Login Items"
    : "Start sustau quietly when you log in";
  return (
    <Row title="Launch at login" sub={sub()}>
      <Show when={item()?.status === "needs-approval"}>
        <button class="link" onClick={() => invoke("open_login_items")}>Open Login Items</button>
      </Show>
      <Toggle bind={{ get: () => settings().launchAtLogin, set }} disabled={missing()} />
    </Row>
  );
}

export function General() {
  return (<>
    <Card>
      <LaunchAtLogin />
      <Row title="Ask before quitting" sub="Quit asks first, so sustau isn't closed by mistake"><Toggle k="askBeforeQuit" /></Row>
      <Row title="Check for updates" sub="Once a day, asks GitHub for the newest version. Sends only sustau's version.">
        <Toggle k="checkUpdates" />
      </Row>
      <Row title="Menu bar shows"><Seg k="menuBar" options={[["icon-time", "Icon & time"], ["icon", "Icon"], ["time", "Time"]]} /></Row>
      <Row title="Language" sub="Nepali messages are coming later"><Seg k="language" options={[["en", "English"]]} /></Row>
    </Card>
    <Shortcuts />
  </>);
}

const ordinal = (n: number) => `${n}${n % 100 >= 11 && n % 100 <= 13 ? "th" : ["th", "st", "nd", "rd"][n % 10] ?? "th"}`;

/** The running count, as the menu bar shows it (only what the Breaks page needs). */
type Count = { phase: string; next: number; snoozed?: boolean };
/** "Next break in 15 min · snoozed" while the coming break is snoozed: a snooze moves that one break, not the
 *  interval, so the page says why the menu bar and the interval differ. */
function useSnoozedLine() {
  const [count, setCount] = createSignal<Count | null>(null);
  onMount(() => {
    invoke<Count | null>("get_status").then((s) => s?.phase && setCount(s)).catch(() => {});
    const un = listen<Count>("status", (e) => setCount(e.payload));
    onCleanup(() => void un.then((f) => f()).catch(() => {}));
  });
  return () => {
    const c = count();
    if (!c?.snoozed || c.phase !== "working") return undefined;
    const when = c.next >= 60 ? `${Math.ceil(c.next / 60)} min` : `${Math.max(0, c.next)} s`;
    return `Next break in ${when} · snoozed`;
  };
}

export function Breaks() {
  const longEvery = () => settings().longEvery ?? 3;
  const snoozed = useSnoozedLine();
  return (<>
    <p class="summary">
      Every <b>{spoken(settings().shortEverySecs ?? 1200)}</b> of screen time, a <b>{spoken(settings().shortForSecs ?? 20)}</b> eye break.
      <Show when={settings().longOn}> Every <b>{ordinal(longEvery())}</b> one becomes a <b>{spoken(settings().longForSecs ?? 300)}</b> long break.</Show>
      <Show when={!settings().longOn}> Long breaks (<b>{spoken(settings().longForSecs ?? 300)}</b>) only when you start one.</Show>
    </p>
    <Card title="Short break">
      <Row title="Every" sub={snoozed() ?? "Of screen time"}><Duration k="shortEverySecs" units={[60, 3600]} /></Row>
      <Row title="Lasts"><Duration k="shortForSecs" /></Row>
    </Card>
    <Card title="Long break">
      <Row title="Scheduled long breaks" sub="Turn some scheduled breaks into a longer one to move around. You can always start a long break yourself from the menu bar."><Toggle k="longOn" /></Row>
      <Row title="Every" dim={!settings().longOn}><Stepper k="longEvery" unit="breaks" disabled={!settings().longOn} /></Row>
      <Row title="Lasts" sub={settings().longOn ? undefined : "For the long breaks you start yourself"}><Duration k="longForSecs" /></Row>
    </Card>
    <YourBreaks />
    <Card title="Work hours">
      <Row title="Only during work hours" sub="Outside these hours sustau stays quiet"><Toggle k="workHours" /></Row>
      <Row title="Days" dim={!settings().workHours}>
        <div class="days">
          <For each={["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]}>{(d) => {
            const on = () => (settings().workDays ?? []).includes(d);
            return <button classList={{ on: on() }} aria-pressed={on()} aria-label={DAY_NAMES[d]} disabled={!settings().workHours}
                           onClick={() => setSetting("workDays", on() ? settings().workDays.filter((x: string) => x !== d) : [...(settings().workDays ?? []), d])}>{d[0]}</button>;
          }}</For>
        </div>
      </Row>
      <Row title="From – to" dim={!settings().workHours}
           sub={settings().workStart === settings().workEnd ? "Same time: all day on these days"
             : settings().workEnd < settings().workStart ? "Ends the next morning (overnight hours)" : undefined}>
        <span class="times">
          <TimeField k="workStart" label="From" disabled={!settings().workHours} /> to
          <TimeField k="workEnd" label="To" disabled={!settings().workHours} />
        </span>
      </Row>
    </Card>
  </>);
}

/** PRE-1: the heads-up shows at most half the interval before a break (`Settings::heads_up_secs`); say so when that
 *  cuts it short. */
function headsUpCap(): string | undefined {
  const lead = settings().headsUpLead ?? 60;
  const half = Math.floor((settings().shortEverySecs ?? 1200) / 2);
  return lead > half ? `Up to half the break interval: ${spoken(half)} now` : undefined;
}

export function Alerts() {
  const pops: [string, string, string][] = [
    ["notSmart", "Smart pause notice", "smart"],
    ["notKeepAwake", "Keep-awake warning", "keepawake"], ["notSnoozeLimit", "Snooze limit", "snoozelimit"],
    ["notOvertime", "Overtime nudge", "overtime"],
  ];
  return (<>
    <Card title="Before a break">
      <Row title="Heads-up toast" sub="A glass card at the top of the screen with Start now and snooze">
        <button class="link" onClick={() => preview("gallery:heads-up")}>Preview</button><Toggle k="headsUp" />
      </Row>
      <Row title="Show it" dim={!settings().headsUp} sub={headsUpCap()}>
        <Duration k="headsUpLead" disabled={!settings().headsUp} units={[1, 60]} />
      </Row>
    </Card>
    <Card title="Toast position">
      <div class="choices two">
        <Choice k="toastPos" v="center" title="Top centre" sub="Right where you look"
                art={<div class="mini"><i class="tc" /></div>} />
        <Choice k="toastPos" v="right" title="Top right" sub="Out of the way"
                art={<div class="mini"><i class="tr" /></div>} />
      </div>
    </Card>
    <Card title="Last seconds">
      <div class="choices three">
        <Choice k="finalStyle" v="orb" title="Centre orb" sub="The chautari builds itself, then ticks"
                art={<div class="mini"><span class="orbdot"><Mark /></span></div>} />
        <Choice k="finalStyle" v="cursor" title="Cursor countdown" sub="5 · 4 · 3 next to the mouse"
                art={<div class="mini"><span class="curdot">3</span></div>} />
        <Choice k="finalStyle" v="off" title="None" sub="Straight to the break" art={<div class="mini" />} />
      </div>
      <Row title="Show for" sub="Seconds before the break; with sounds on, each of the last five steps up to it"
           dim={settings().finalStyle === "off"}>
        <Seg k="finalSecs" options={[[3, "3 s"], [5, "5 s"], [10, "10 s"]]} disabled={settings().finalStyle === "off"} />
      </Row>
      <Row title="Try the whole sequence" sub="A heads-up, your last-seconds style, then a 20 s break">
        <button class="link" onClick={() => preview("demo")}>Run demo</button>
      </Row>
    </Card>
    <Card title="When you come back">
      <Row title="Welcome back toast" sub="“You were away 12 min” · Fresh start or Keep going; no answer in 20 s keeps the fresh start">
        <button class="link" onClick={() => preview("gallery:welcome")}>Preview</button><Toggle k="notWelcome" />
      </Row>
      <Row title="Fresh start after" sub="Away this long counts as a break and starts a new session (never less than 3 short breaks)">
        <Duration k="freshAfterSecs" units={[60]} />
      </Row>
    </Card>
    <Card title="Pop-ups">
      <For each={pops}>{([k, t, g]) => (
        <Row title={t}><button class="link" onClick={() => preview(`gallery:${g}`)}>Preview</button><Toggle k={k} /></Row>
      )}</For>
    </Card>
  </>);
}

export function Screen() {
  const [kind, setKind] = createSignal<"short" | "long">("short");
  const [draft, setDraft] = createSignal("");
  const key = () => (kind() === "short" ? "messagesShort" : "messagesLong");
  const list = (): string[] => settings()[key()] ?? MESSAGES[kind()];
  const add = () => { if (draft().trim()) { setSetting(key(), [...list(), draft().trim()]); setDraft(""); } };
  return (<>
    <Card title="Background">
      <Row title="See the break screen" sub="A short break with your settings, on every display">
        <button class="link" onClick={() => preview("gallery:break")}>Preview</button>
      </Row>
      <div class="choices three">
        <Choice k="background" v="frosted" title="Frosted glass" sub="Your screen, softly blurred" art={<div class="bg frosted" />} />
        <Choice k="background" v="wallpaper" title="Wallpaper" sub="Blurred desktop picture" art={<div class="bg wall" />} />
        <Choice k="background" v="dusk" title="Dusk" sub="Calm colour gradient" art={<div class="bg dusk" />} />
      </div>
    </Card>
    <Card>
      <Row title="Lock screen button" sub="Lock your Mac from the break screen; the break keeps counting"><Toggle k="lockButton" /></Row>
      <Row title="Show battery" sub="Beside the clock on the break screen, while on battery or charging"><Toggle k="showBattery" /></Row>
      <Row title="Wait for Done" sub="When time is up, keep the break open and count overtime until you press Done"><Toggle k="waitForDone" /></Row>
      <Row title="Keep Mac awake"><Seg k="keepAwake" options={[["never", "Never"], ["long", "Long breaks"], ["always", "Always"]]} /></Row>
    </Card>
    <Card title="Messages">
      <div class="tabs">
        <button classList={{ on: kind() === "short" }} aria-pressed={kind() === "short"} onClick={() => setKind("short")}>Short break</button>
        <button classList={{ on: kind() === "long" }} aria-pressed={kind() === "long"} onClick={() => setKind("long")}>Long break</button>
      </div>
      <ul class="msgs">
        <For each={list()}>{(m, i) => (
          <li><span>{m}</span><button class="x" title="Remove" aria-label={`Remove “${m}”`} onClick={() => setSetting(key(), list().filter((_, j) => j !== i()))}><Icon name="x" /></button></li>
        )}</For>
      </ul>
      <div class="addmsg">
        <input placeholder="Add your own message…" aria-label="Your own message" value={draft()} onInput={(e) => setDraft(e.currentTarget.value)}
               onKeyDown={(e) => e.key === "Enter" && add()} />
        <button onClick={add} aria-label="Add the message"><Icon name="plus" /></button>
      </div>
    </Card>
  </>);
}

export function Smart() {
  const on = (k: string) => !!settings()[k];
  const live = () => {
    const h = smart().holds;
    if (h.length) return `Holding · ${h.join(", ")}`;
    const m = mic();
    return m.active ? `Mic in use${m.apps.length ? ` · ${m.apps.join(", ")}` : ""}` : "Nothing holding breaks right now";
  };
  const after = () => {
    const c = Number(settings().smartCooldownSecs ?? 60);
    return c === 0 ? "as soon as it ends" : `${spoken(c)} after`;
  };
  const noticeOff = (): string[] => settings().smartNoticeOff ?? [];
  return (<>
    <p class="summary">Breaks wait while you're <b>in a call</b>, <b>watching video</b> or <b>in a fullscreen app</b>, then pick up again {after()}.
      Time in a call or a video counts as screen time, even without typing.
      <span class="live" classList={{ on: smart().holds.length > 0 || mic().active }}><Icon name="mic" />{live()}</span>
    </p>
    <Card title="Calls and meetings">
      <Row title="Microphone in use" sub="Any app recording, named per app"><Toggle k="smartMic" /></Row>
      <Row title="Ignore virtual microphones" sub="BlackHole, Loopback and other virtual or combined devices that can stay on without a call" dim={!on("smartMic")}>
        <Toggle k="smartIgnoreVirtual" disabled={!on("smartMic")} />
      </Row>
      <AppList k="smartMicExclude" title="Never for these apps" sub="Their microphone use doesn't hold breaks (dictation, always-listening apps)"
               offer={() => smart().seen.mic} offerLabel="Used the microphone" disabled={!on("smartMic")} />
      <Row title="Camera in use" sub="Any app using a camera"><Toggle k="smartCamera" /></Row>
    </Card>
    <Card title="Video and full screen">
      <Row title="Watching video" sub="An app keeping the display awake to play media"><Toggle k="smartVideo" /></Row>
      <Row title="Which video" sub="Video in the app in front, or video anywhere (behind other windows too)" dim={!on("smartVideo")}>
        <Seg k="smartVideoMode" disabled={!on("smartVideo")} options={[["frontmost", "In front"], ["any", "Any app"]]} />
      </Row>
      <AppList k="smartVideoExclude" title="Never for these apps" sub="Their video doesn't hold breaks"
               offer={() => smart().seen.video} offerLabel="Played video" disabled={!on("smartVideo")} />
      <Row title="Fullscreen apps" sub="Games, presentations and other windows covering the screen"><Toggle k="smartFullscreen" /></Row>
    </Card>
    <ChosenApps />
    <Card title="Timing">
      <Row title="Let me finish typing" sub="Wait up to 30 s while you're typing or dragging"><Toggle k="typingDelay" /></Row>
      <Row title="Then wait" sub="Once nothing holds breaks, the break comes this long after; the heads-up shows meanwhile">
        <Duration k="smartCooldownSecs" units={[1, 60]} />
      </Row>
      <Row title="Hold for at most" sub="After this long the break shows anyway (0 = as long as it takes)"><Duration k="maxHoldSecs" units={[60, 3600]} /></Row>
      <Show when={noticeOff().length}>
        <Row title="Notice turned off" sub={`No "Breaks paused" notice for ${noticeOff().map((k) => HOLD_NAMES[k] ?? k).join(", ")}`}>
          <button class="link small" onClick={() => setSetting("smartNoticeOff", [])}>Show again</button>
        </Row>
      </Show>
    </Card>
  </>);
}

/** The kinds of hold, as the "notice turned off" row names them. */
const HOLD_NAMES: Record<string, string> = { microphone: "calls", camera: "the camera", video: "video", fullscreen: "full screen", app: "your apps" };

/** An app's name: the one macOS gives it now (open, or seen this session), else its bundle ID. */
const appName = (id: string): string =>
  [...smart().running, ...smart().seen.mic, ...smart().seen.video, ...((settings().smartApps ?? []) as AppRef[])]
    .find((a) => a.id === id)?.name ?? id;

/** "+ Add an app": apps seen doing the thing, apps open now, or Choose… (an app picker). */
function AddApp(p: { taken: string[]; offer: AppRef[]; offerLabel: string; add: (a: AppRef) => void; disabled?: boolean }) {
  const [open, setOpen] = createSignal(false);
  const fresh = (list: AppRef[]) => list.filter((a, i) => !p.taken.includes(a.id) && list.findIndex((b) => b.id === a.id) === i);
  const seen = () => fresh(p.offer);
  const running = () => fresh(smart().running).filter((a) => !seen().some((b) => b.id === a.id))
    .sort((a, b) => a.name.localeCompare(b.name)).slice(0, 14);
  const pick = (a: AppRef) => { setOpen(false); p.add(a); };
  const choose = async () => {
    setOpen(false);
    const a = await invoke<AppRef | null>("choose_app").catch(() => null);
    if (a && !p.taken.includes(a.id)) p.add(a);
  };
  const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); setOpen(false); } };
  // a click anywhere else closes the menu
  let box: HTMLDivElement | undefined;
  const outside = (e: MouseEvent) => { if (box && !box.contains(e.target as Node)) setOpen(false); };
  onMount(() => { document.addEventListener("mousedown", outside); onCleanup(() => document.removeEventListener("mousedown", outside)); });
  return (
    <div class="addapp" ref={box} onKeyDown={onKey}>
      <button class="link" disabled={p.disabled} onClick={() => setOpen(!open())}><Icon name="plus" />Add an app</button>
      <Show when={open()}>
        <div class="appmenu" role="menu">
          <Show when={seen().length}>
            <p class="ah">{p.offerLabel}</p>
            <For each={seen()}>{(a) => <button role="menuitem" onClick={() => pick(a)}>{a.name}</button>}</For>
          </Show>
          <Show when={running().length}>
            <p class="ah">Open now</p>
            <For each={running()}>{(a) => <button role="menuitem" onClick={() => pick(a)}>{a.name}</button>}</For>
          </Show>
          <button role="menuitem" class="choose" onClick={choose}>Choose…</button>
        </div>
      </Show>
    </div>
  );
}

/** SMP-1/3: an exclusion list (bundle IDs). */
function AppList(p: { k: string; title: string; sub: string; offer: () => AppRef[]; offerLabel: string; disabled?: boolean }) {
  const ids = (): string[] => settings()[p.k] ?? [];
  return (
    <div class="applist" classList={{ dim: p.disabled }}>
      <div class="alhead"><span class="t">{p.title}</span><span class="s">{p.sub}</span></div>
      <Show when={ids().length}>
        <ul class="appchips">
          <For each={ids()}>{(id) => (
            <li title={id}>{appName(id)}
              <button aria-label={`Remove ${appName(id)}`} disabled={p.disabled}
                      onClick={() => setSetting(p.k, ids().filter((x) => x !== id))}><Icon name="x" /></button>
            </li>
          )}</For>
        </ul>
      </Show>
      <AddApp taken={ids()} offer={p.offer()} offerLabel={p.offerLabel} disabled={p.disabled}
              add={(a) => setSetting(p.k, [...ids(), a.id])} />
    </div>
  );
}

type ChosenApp = AppRef & { mode: "running" | "frontmost" | "fullscreen" };

/** SMP-5: apps that hold breaks, each with when. */
function ChosenApps() {
  const apps = (): ChosenApp[] => settings().smartApps ?? [];
  const save = (list: ChosenApp[]) => setSetting("smartApps", list);
  const mode = (id: string) => ({
    get: () => apps().find((a) => a.id === id)?.mode,
    set: (m: ChosenApp["mode"]) => save(apps().map((a) => (a.id === id ? { ...a, mode: m } : a))),
  });
  return (
    <Card title="Your apps">
      <p class="cardnote">Breaks also wait while one of these is open, in front, or in front and full screen.</p>
      <Show when={apps().length}>
        <ul class="types apps">
          <For each={apps()}>{(a) => (
            <li>
              <span class="tic"><Icon name="sparkle" /></span>
              <span class="ttxt"><span class="t">{appName(a.id)}</span><span class="s">{a.id}</span></span>
              <Seg bind={mode(a.id)} label={`Breaks wait while ${appName(a.id)} is`} options={[["running", "Open"], ["frontmost", "In front"], ["fullscreen", "Full screen"]]} />
              <button class="tdel" title={`Remove ${appName(a.id)}`} onClick={() => save(apps().filter((x) => x.id !== a.id))}><Icon name="trash" /></button>
            </li>
          )}</For>
        </ul>
      </Show>
      <AddApp taken={apps().map((a) => a.id)} offer={[]} offerLabel="" add={(a) => save([...apps(), { ...a, mode: "frontmost" }])} />
    </Card>
  );
}

export function Discipline() {
  const st = () => settings().strictness;
  return (<>
    <Card title="How firm should breaks be?">
      <div class="choices three">
        <Choice k="strictness" v="relaxed" title="Relaxed" sub="Skip any time" art={<div class="mini"><span class="pill">Skip</span></div>} />
        <Choice k="strictness" v="balanced" title="Balanced" sub="Skip after a short hold" art={<div class="mini"><span class="pill ring">Skip in 5s</span></div>} />
        <Choice k="strictness" v="strict" title="Strict" sub="No skipping" art={<div class="mini"><span class="pill off">Locked</span></div>} />
      </div>
      <Row title="Skip unlocks after" sub="Gives you a moment to actually look away" dim={st() !== "balanced"}>
        <Slider k="skipHold" min={0} max={10} unit=" s" disabled={st() !== "balanced"} />
      </Row>
      <Row title="Esc Esc on the break screen" dim={st() === "strict"}>
        <Seg k="escEsc" disabled={st() === "strict"} options={[["skip", "Skips"], ["snooze", "Snoozes"], ["nothing", "Nothing"]]} />
      </Row>
    </Card>
    <Card title="Ending a break early">
      <Row title="End break on long breaks" sub={settings().endLongAfter
             ? `Shows once ${settings().endLongAfter}% of the break has passed, in place of Skip; counts as taken`
             : "Long breaks run their full length (Skip still follows the setting above)"}>
        <Seg k="endLongAfter" options={[[50, "After 50%"], [80, "After 80%"], [0, "Never"]]} />
      </Row>
      <p class="rownote">Short breaks never end early: twenty seconds is the whole point. Your own breaks (Lunch, Walk…)
        can always be ended, whatever the strictness.</p>
    </Card>
    <Card title="Snooze limits">
      <Row title="Per day" sub="0 = no limit"><Stepper k="snoozePerDay" unit="snoozes" /></Row>
      <Row title="In a row" sub="Resets after a completed break · 0 = no limit"><Stepper k="snoozePerSession" unit="snoozes" /></Row>
    </Card>
  </>);
}

/** APP-13: the one About. Rust says the running version, the copyright (`bundle.copyright`) and the Help menu's links;
 *  a link is opened by its name, never by an address made here. */
type AboutInfo = { version: string; copyright: string | null; links: { name: string; label: string }[] };

/** APP-14: what the last check said (`get_update`, then the `update` event). */
type UpdateState = { state: "idle" | "checking" | "current" | "newer" | "failed"; version?: string };

/** APP-14: *Check for updates*, and its answer in place. Works with the daily check off. */
function Updates() {
  const [u, setU] = createSignal<UpdateState>({ state: "idle" });
  onMount(() => {
    invoke<UpdateState>("get_update").then((x) => x && setU(x)).catch(() => {});
    const un = listen<UpdateState>("update", (e) => setU(e.payload));
    onCleanup(() => void un.then((f) => f()).catch(() => {}));
  });
  return (
    <div class="updates">
      <p class="update-state" role="status">
        <Switch>
          <Match when={u().state === "checking"}>Checking…</Match>
          <Match when={u().state === "current"}>You're up to date</Match>
          <Match when={u().state === "newer"}>
            sustau {u().version} is out · <button class="link" onClick={() => invoke("open_link", { name: "latest" })}>What's new</button>
          </Match>
          <Match when={u().state === "failed"}>Couldn't check</Match>
        </Switch>
      </p>
      <button class="ghost" disabled={u().state === "checking"} onClick={() => invoke("check_updates")}>Check for updates</button>
    </div>
  );
}

export function About() {
  const [info, setInfo] = createSignal<AboutInfo | null>(null);
  onMount(() => invoke<AboutInfo>("about").then(setInfo).catch(() => {}));
  return (
    <div class="about">
      <Mark class="big" progress={1} />
      <h2 class="deva">सुस्ताउ</h2>
      <p class="latin">sustau</p>
      <p class="s">"Take a breather." Named after the chautari, the stone resting place under a pipal tree where travellers put down their load.</p>
      <Show when={info()}>
        {(i) => (
          <>
            <p class="version">Version {i().version}</p>
            <Updates />
            <div class="about-links" role="group" aria-label="Help">
              <For each={i().links}>
                {(l) => <button class="link" onClick={() => invoke("open_link", { name: l.name })}>{l.label}</button>}
              </For>
            </div>
            <Show when={i().copyright}>{(c) => <p class="tiny copyright">{c()}</p>}</Show>
          </>
        )}
      </Show>
      <p class="tiny credits">Tauri 2 · SolidJS · Swift · Fonts: SF Pro (system), Instrument Serif, Tiro Devanagari (SIL OFL)</p>
    </div>
  );
}

