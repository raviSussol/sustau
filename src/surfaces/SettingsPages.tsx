import { createSignal, For, type JSX, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Icon, Mark } from "../design/icons";
import { type Bind, Card, Choice, Duration, Row, Seg, Slider, Stepper, TimeField, Toggle } from "../design/controls";
import { dayName, spoken } from "../lib/format";
import { type Key, language, num, t } from "../lib/i18n";
import { MESSAGES } from "../lib/messages";
import { type AppRef, mic, smart } from "../lib/mic";
import { setSetting, settings } from "../lib/settings";
import { YourBreaks } from "./BreakTypes";
import { Shortcuts } from "./Shortcuts";

const preview = (id: string) => invoke("panel_action", { action: id });

/** A sentence from the catalogue with markup in it: each `{name}` left in it is filled by `parts[name]`. */
function rich(s: string, parts: Record<string, JSX.Element>): JSX.Element {
  return s.split(/\{(\w+)\}/).map((x, i) => (i % 2 ? (x in parts ? parts[x] : `{${x}}`) : x)).filter((x) => x !== "");
}

// Settings pages (APP-5). Activity pages live in Activity.tsx.
export const ACTIVITY = [
  { id: "today", icon: "sun", get label() { return t("time.today"); } },
  { id: "week", icon: "clock", get label() { return t("activity.thisWeek"); } },
];
export const PAGES = [
  { id: "general", icon: "sliders", get label() { return t("settings.page.general"); } },
  { id: "breaks", icon: "clock", get label() { return t("settings.page.breaks"); } },
  { id: "alerts", icon: "bell", get label() { return t("settings.page.alerts"); } },
  { id: "screen", icon: "monitor", get label() { return t("settings.page.screen"); } },
  { id: "sounds", icon: "note", get label() { return t("settings.page.sounds"); } },
  { id: "check-ins", icon: "eye", get label() { return t("settings.page.checkIns"); } },
  { id: "smart", icon: "sparkle", get label() { return t("settings.page.smart"); } },
  { id: "discipline", icon: "shield", get label() { return t("settings.page.discipline"); } },
  { id: "data", icon: "lock", get label() { return t("settings.page.data"); } },
  { id: "about", icon: "info", get label() { return t("settings.page.about"); } },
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
    err() ? t("settings.general.loginError", { error: err()! })
    : missing() ? t("settings.general.loginInstalledOnly")
    : item()?.status === "needs-approval" ? t("settings.general.loginApproval")
    : t("settings.general.loginSub");
  return (
    <Row title={t("settings.general.launchAtLogin")} sub={sub()}>
      <Show when={item()?.status === "needs-approval"}>
        <button class="link" onClick={() => invoke("open_login_items")}>{t("settings.general.openLoginItems")}</button>
      </Show>
      <Toggle bind={{ get: () => settings().launchAtLogin, set }} disabled={missing()} />
    </Row>
  );
}

export function General() {
  return (<>
    <Card>
      <LaunchAtLogin />
      <Row title={t("settings.general.askBeforeQuit")} sub={t("settings.general.askBeforeQuitSub")}><Toggle k="askBeforeQuit" /></Row>
      <Row title={t("settings.general.checkUpdates")} sub={t("settings.general.checkUpdatesSub")}>
        <Toggle k="checkUpdates" />
      </Row>
      <Row title={t("settings.general.menuBar")}>
        <Seg k="menuBar" options={[["icon-time", t("settings.general.menuBarIconTime")], ["icon", t("settings.general.menuBarIcon")], ["time", t("settings.general.menuBarTime")]]} />
      </Row>
      {/* APP-11: each language by its own name; Devanagari digits only matter in नेपाली */}
      <Row title={t("settings.general.language")} sub={t("settings.general.languageSub")}>
        <Seg k="language" options={[["system", t("settings.general.languageSystem")], ["en", "English"], ["ne", "नेपाली"]]} />
      </Row>
      <Show when={language().lang === "ne"}>
        <Row title={t("settings.general.devanagariDigits")} sub={t("settings.general.devanagariDigitsSub", { deva: "१२:४५", latin: "12:45" })}><Toggle k="devanagariDigits" /></Row>
      </Show>
    </Card>
    <Shortcuts />
  </>);
}

/** 1 → "1st", 3 → "3rd", 12 → "12th" (English's rule picks the form; a language with one form gives all four the same). */
const ORDINAL_KEYS: Key[] = ["settings.breaks.ordinal.other", "settings.breaks.ordinal.one", "settings.breaks.ordinal.two", "settings.breaks.ordinal.few"];
const ordinal = (n: number) =>
  t(n % 100 >= 11 && n % 100 <= 13 ? "settings.breaks.ordinal.other" : ORDINAL_KEYS[n % 10] ?? "settings.breaks.ordinal.other", { n });

/** ACC-1: the work-day buttons' one letter, by the settings' day names. */
const DAY_LETTER_KEYS: Record<string, Key> = {
  Mon: "settings.breaks.dayLetter.mon", Tue: "settings.breaks.dayLetter.tue", Wed: "settings.breaks.dayLetter.wed",
  Thu: "settings.breaks.dayLetter.thu", Fri: "settings.breaks.dayLetter.fri", Sat: "settings.breaks.dayLetter.sat",
  Sun: "settings.breaks.dayLetter.sun",
};

const WEEK = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/** SCH-3: the line under a From–To: all day when start and end are the same time, overnight when the end comes first. */
const hoursHint = (start: string, end: string, allDay: Key) =>
  start === end ? t(allDay) : end < start ? t("settings.breaks.overnight") : undefined;

/** SCH-3: a From and a To, placed as the language orders them ("{from} देखि {to} सम्म"). */
function FromTo(p: { from: Bind; to: Bind; labels: [string, string]; disabled: boolean }) {
  return (
    <span class="times">
      {(() => {
        const [a, b, c = ""] = t("settings.breaks.range", { from: "\u0000", to: "\u0001" }).split(/\u0000|\u0001/);
        return <>{a}<TimeField bind={p.from} label={p.labels[0]} disabled={p.disabled} />{b}
          <TimeField bind={p.to} label={p.labels[1]} disabled={p.disabled} />{c}</>;
      })()}
    </span>
  );
}

/** SCH-3: the Work hours card. With *Same hours every day* on, the Days and From–To rows; off, a row for each day,
 *  Monday first, with its switch (the active days) and its own From–To (only that day, from the shared hours). */
export function WorkHours() {
  const off = () => !settings().workHours;
  const days = (): string[] => settings().workDays ?? [];
  const setDay = (d: string, on: boolean) => setSetting("workDays", on ? [...days(), d] : days().filter((x) => x !== d));
  const shared = (k: string): Bind => ({ get: () => settings()[k], set: (v) => setSetting(k, v) });
  return (
    <Card title={t("settings.breaks.workHours")}>
      <Row title={t("settings.breaks.workHoursOnly")} sub={t("settings.breaks.workHoursSub")}><Toggle k="workHours" /></Row>
      <Row title={t("settings.breaks.sameHours")} dim={off()}
           sub={settings().workSameHours !== false ? t("settings.breaks.sameHoursSub") : undefined}>
        <Toggle bind={{ get: () => settings().workSameHours !== false, set: (v) => setSetting("workSameHours", v) }} disabled={off()} />
      </Row>
      <Show when={settings().workSameHours !== false} fallback={
        <For each={WEEK}>{(d) => {
          const own = () => settings().workByDay?.[d] as { start: string; end: string } | undefined;
          const start = () => own()?.start ?? settings().workStart;
          const end = () => own()?.end ?? settings().workEnd;
          // SCH-3: a day's times change only that day; a day without its own starts from the shared hours
          const setHours = (h: { start: string; end: string }) => setSetting("workByDay", { ...(settings().workByDay ?? {}), [d]: h });
          const on = () => days().includes(d);
          return (
            <Row title={dayName(d)} dim={off()} sub={on() ? hoursHint(start(), end(), "settings.breaks.allDayOne") : undefined}>
              <FromTo from={{ get: start, set: (v) => setHours({ start: v, end: end() }) }} to={{ get: end, set: (v) => setHours({ start: start(), end: v }) }}
                      labels={[t("settings.breaks.dayFrom", { day: dayName(d) }), t("settings.breaks.dayTo", { day: dayName(d) })]} disabled={off() || !on()} />
              <Toggle bind={{ get: on, set: (v) => setDay(d, v) }} disabled={off()} />
            </Row>
          );
        }}</For>
      }>
        <Row title={t("settings.breaks.days")} dim={off()}>
          <div class="days">
            <For each={WEEK}>{(d) => {
              const on = () => days().includes(d);
              return <button classList={{ on: on() }} aria-pressed={on()} aria-label={dayName(d)} disabled={off()}
                             onClick={() => setDay(d, !on())}>{t(DAY_LETTER_KEYS[d])}</button>;
            }}</For>
          </div>
        </Row>
        <Row title={t("settings.breaks.fromTo")} dim={off()} sub={hoursHint(settings().workStart, settings().workEnd, "settings.breaks.allDay")}>
          <FromTo from={shared("workStart")} to={shared("workEnd")} labels={[t("settings.breaks.from"), t("settings.breaks.to")]} disabled={off()} />
        </Row>
      </Show>
    </Card>
  );
}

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
    const when = c.next >= 60 ? t("time.min", { n: Math.ceil(c.next / 60) }) : t("time.s", { n: Math.max(0, c.next) });
    return t("settings.breaks.snoozed", { time: when });
  };
}

export function Breaks() {
  const longEvery = () => settings().longEvery ?? 3;
  const snoozed = useSnoozedLine();
  return (<>
    <p class="summary">
      {rich(t("settings.breaks.summary"), { every: <b>{spoken(settings().shortEverySecs ?? 1200)}</b>, length: <b>{spoken(settings().shortForSecs ?? 20)}</b> })}
      <Show when={settings().longOn}> {rich(t("settings.breaks.summaryLong"), { nth: <b>{ordinal(longEvery())}</b>, length: <b>{spoken(settings().longForSecs ?? 300)}</b> })}</Show>
      <Show when={!settings().longOn}> {rich(t("settings.breaks.summaryLongOff"), { length: <b>{spoken(settings().longForSecs ?? 300)}</b> })}</Show>
    </p>
    <Card title={t("settings.breaks.short")}>
      <Row title={t("settings.breaks.every")} sub={snoozed() ?? t("settings.breaks.everySub")}><Duration k="shortEverySecs" units={[60, 3600]} /></Row>
      <Row title={t("settings.breaks.lasts")}><Duration k="shortForSecs" /></Row>
    </Card>
    <Card title={t("settings.breaks.long")}>
      <Row title={t("settings.breaks.longOn")} sub={t("settings.breaks.longOnSub")}><Toggle k="longOn" /></Row>
      <Row title={t("settings.breaks.every")} dim={!settings().longOn}><Stepper k="longEvery" unit={t("settings.breaks.unitBreaks")} disabled={!settings().longOn} /></Row>
      <Row title={t("settings.breaks.lasts")} sub={settings().longOn ? undefined : t("settings.breaks.longLastsSub")}><Duration k="longForSecs" /></Row>
    </Card>
    <YourBreaks />
    <WorkHours />
  </>);
}

/** PRE-1: the heads-up shows at most half the interval before a break (`Settings::heads_up_secs`); say so when that
 *  cuts it short. */
function headsUpCap(): string | undefined {
  const lead = settings().headsUpLead ?? 60;
  const half = Math.floor((settings().shortEverySecs ?? 1200) / 2);
  return lead > half ? t("settings.alerts.headsUpCap", { time: spoken(half) }) : undefined;
}

export function Alerts() {
  const pops: [string, Key, string][] = [
    ["notSmart", "settings.alerts.popSmart", "smart"],
    ["notKeepAwake", "settings.alerts.popKeepAwake", "keepawake"], ["notSnoozeLimit", "settings.alerts.popSnoozeLimit", "snoozelimit"],
    ["notOvertime", "settings.alerts.popOvertime", "overtime"],
  ];
  return (<>
    <Card title={t("settings.alerts.beforeBreak")}>
      <Row title={t("settings.alerts.headsUp")} sub={t("settings.alerts.headsUpSub")}>
        <button class="link" onClick={() => preview("gallery:heads-up")}>{t("settings.preview")}</button><Toggle k="headsUp" />
      </Row>
      <Row title={t("settings.alerts.showIt")} dim={!settings().headsUp} sub={headsUpCap()}>
        <Duration k="headsUpLead" disabled={!settings().headsUp} units={[1, 60]} />
      </Row>
    </Card>
    <Card title={t("settings.alerts.toastPos")}>
      <div class="choices two">
        <Choice k="toastPos" v="center" title={t("settings.alerts.topCentre")} sub={t("settings.alerts.topCentreSub")}
                art={<div class="mini"><i class="tc" /></div>} />
        <Choice k="toastPos" v="right" title={t("settings.alerts.topRight")} sub={t("settings.alerts.topRightSub")}
                art={<div class="mini"><i class="tr" /></div>} />
      </div>
    </Card>
    <Card title={t("settings.alerts.lastSeconds")}>
      <div class="choices three">
        <Choice k="finalStyle" v="orb" title={t("settings.alerts.orb")} sub={t("settings.alerts.orbSub")}
                art={<div class="mini"><span class="orbdot"><Mark /></span></div>} />
        <Choice k="finalStyle" v="cursor" title={t("settings.alerts.cursor")} sub={t("settings.alerts.cursorSub", { countdown: num("5 · 4 · 3") })}
                art={<div class="mini"><span class="curdot">{num(3)}</span></div>} />
        <Choice k="finalStyle" v="off" title={t("settings.alerts.none")} sub={t("settings.alerts.noneSub")} art={<div class="mini" />} />
      </div>
      <Row title={t("settings.alerts.showFor")} sub={t("settings.alerts.showForSub")}
           dim={settings().finalStyle === "off"}>
        <Seg k="finalSecs" options={[[3, t("time.s", { n: 3 })], [5, t("time.s", { n: 5 })], [10, t("time.s", { n: 10 })]]} disabled={settings().finalStyle === "off"} />
      </Row>
      <Row title={t("settings.alerts.demo")} sub={t("settings.alerts.demoSub", { length: spoken(20) })}>
        <button class="link" onClick={() => preview("demo")}>{t("settings.alerts.runDemo")}</button>
      </Row>
    </Card>
    <Card title={t("settings.alerts.comeBack")}>
      <Row title={t("settings.alerts.welcome")} sub={t("settings.alerts.welcomeSub", { away: spoken(720), wait: spoken(20) })}>
        <button class="link" onClick={() => preview("gallery:welcome")}>{t("settings.preview")}</button><Toggle k="notWelcome" />
      </Row>
      <Row title={t("settings.alerts.freshAfter")} sub={t("settings.alerts.freshAfterSub", { n: 3 })}>
        <Duration k="freshAfterSecs" units={[60]} />
      </Row>
    </Card>
    <Card title={t("settings.alerts.popUps")}>
      <For each={pops}>{([k, title, g]) => (
        <Row title={t(title)}><button class="link" onClick={() => preview(`gallery:${g}`)}>{t("settings.preview")}</button><Toggle k={k} /></Row>
      )}</For>
    </Card>
  </>);
}

export function Screen() {
  const [kind, setKind] = createSignal<"short" | "long">("short");
  const [draft, setDraft] = createSignal("");
  const key = () => (kind() === "short" ? "messagesShort" : "messagesLong");
  const list = (): string[] => settings()[key()] ?? MESSAGES[kind()]();
  const add = () => { if (draft().trim()) { setSetting(key(), [...list(), draft().trim()]); setDraft(""); } };
  return (<>
    <Card title={t("settings.breakScreen.background")}>
      <Row title={t("settings.breakScreen.see")} sub={t("settings.breakScreen.seeSub")}>
        <button class="link" onClick={() => preview("gallery:break")}>{t("settings.preview")}</button>
      </Row>
      <div class="choices three">
        <Choice k="background" v="frosted" title={t("settings.breakScreen.frosted")} sub={t("settings.breakScreen.frostedSub")} art={<div class="bg frosted" />} />
        <Choice k="background" v="wallpaper" title={t("settings.breakScreen.wallpaper")} sub={t("settings.breakScreen.wallpaperSub")} art={<div class="bg wall" />} />
        <Choice k="background" v="dusk" title={t("settings.breakScreen.dusk")} sub={t("settings.breakScreen.duskSub")} art={<div class="bg dusk" />} />
      </div>
    </Card>
    <Card>
      <Row title={t("settings.breakScreen.lockButton")} sub={t("settings.breakScreen.lockButtonSub")}><Toggle k="lockButton" /></Row>
      <Row title={t("settings.breakScreen.showBattery")} sub={t("settings.breakScreen.showBatterySub")}><Toggle k="showBattery" /></Row>
      <Row title={t("settings.breakScreen.waitForDone")} sub={t("settings.breakScreen.waitForDoneSub")}><Toggle k="waitForDone" /></Row>
      <Row title={t("settings.breakScreen.keepAwake")}>
        <Seg k="keepAwake" options={[["never", t("settings.never")], ["long", t("settings.breakScreen.keepAwakeLong")], ["always", t("settings.breakScreen.keepAwakeAlways")]]} />
      </Row>
    </Card>
    <Card title={t("settings.breakScreen.messages")}>
      <div class="tabs">
        <button classList={{ on: kind() === "short" }} aria-pressed={kind() === "short"} onClick={() => setKind("short")}>{t("settings.breaks.short")}</button>
        <button classList={{ on: kind() === "long" }} aria-pressed={kind() === "long"} onClick={() => setKind("long")}>{t("settings.breaks.long")}</button>
      </div>
      <ul class="msgs">
        <For each={list()}>{(m, i) => (
          <li><span>{m}</span><button class="x" title={t("settings.breakScreen.remove")} aria-label={t("settings.breakScreen.removeMessage", { message: m })} onClick={() => setSetting(key(), list().filter((_, j) => j !== i()))}><Icon name="x" /></button></li>
        )}</For>
      </ul>
      <div class="addmsg">
        <input placeholder={t("settings.breakScreen.addPlaceholder")} aria-label={t("settings.breakScreen.ownMessage")} value={draft()} onInput={(e) => setDraft(e.currentTarget.value)}
               onKeyDown={(e) => e.key === "Enter" && add()} />
        <button onClick={add} aria-label={t("settings.breakScreen.addMessage")}><Icon name="plus" /></button>
      </div>
    </Card>
  </>);
}

export function Smart() {
  const on = (k: string) => !!settings()[k];
  const live = () => {
    const h = smart().holds;
    if (h.length) return t("settings.smart.holding", { holds: h.join(", ") });
    const m = mic();
    if (!m.active) return t("settings.smart.nothingHolding");
    return m.apps.length ? t("settings.smart.micInUseApps", { apps: m.apps.join(", ") }) : t("settings.smart.micInUse");
  };
  const after = () => {
    const c = Number(settings().smartCooldownSecs ?? 60);
    return c === 0 ? t("settings.smart.afterNow") : t("settings.smart.after", { time: spoken(c) });
  };
  const noticeOff = (): string[] => settings().smartNoticeOff ?? [];
  return (<>
    <p class="summary">
      {rich(t("settings.smart.summary"), {
        call: <b>{t("settings.smart.inCall")}</b>, video: <b>{t("settings.smart.watchingVideo")}</b>,
        fullscreen: <b>{t("settings.smart.inFullscreen")}</b>, after: after(),
      })}
      <span class="live" classList={{ on: smart().holds.length > 0 || mic().active }}><Icon name="mic" />{live()}</span>
    </p>
    <Card title={t("settings.smart.calls")}>
      <Row title={t("hold.microphone")} sub={t("settings.smart.micSub")}><Toggle k="smartMic" /></Row>
      <Row title={t("settings.smart.ignoreVirtual")} sub={t("settings.smart.ignoreVirtualSub")} dim={!on("smartMic")}>
        <Toggle k="smartIgnoreVirtual" disabled={!on("smartMic")} />
      </Row>
      <AppList k="smartMicExclude" title={t("settings.smart.neverForApps")} sub={t("settings.smart.micExcludeSub")}
               offer={() => smart().seen.mic} offerLabel={t("settings.smart.usedMic")} disabled={!on("smartMic")} />
      <Row title={t("hold.camera")} sub={t("settings.smart.cameraSub")}><Toggle k="smartCamera" /></Row>
    </Card>
    <Card title={t("settings.smart.videoCard")}>
      <Row title={t("settings.smart.video")} sub={t("settings.smart.videoSub")}><Toggle k="smartVideo" /></Row>
      <Row title={t("settings.smart.whichVideo")} sub={t("settings.smart.whichVideoSub")} dim={!on("smartVideo")}>
        <Seg k="smartVideoMode" disabled={!on("smartVideo")} options={[["frontmost", t("settings.smart.inFront")], ["any", t("settings.smart.anyApp")]]} />
      </Row>
      <AppList k="smartVideoExclude" title={t("settings.smart.neverForApps")} sub={t("settings.smart.videoExcludeSub")}
               offer={() => smart().seen.video} offerLabel={t("settings.smart.playedVideo")} disabled={!on("smartVideo")} />
      <Row title={t("settings.smart.fullscreenApps")} sub={t("settings.smart.fullscreenSub")}><Toggle k="smartFullscreen" /></Row>
    </Card>
    <ChosenApps />
    <Card title={t("settings.smart.timing")}>
      <Row title={t("settings.smart.typing")} sub={t("settings.smart.typingSub", { time: spoken(30) })}><Toggle k="typingDelay" /></Row>
      <Row title={t("settings.smart.thenWait")} sub={t("settings.smart.thenWaitSub")}>
        <Duration k="smartCooldownSecs" units={[1, 60]} />
      </Row>
      <Row title={t("settings.smart.maxHold")} sub={t("settings.smart.maxHoldSub", { n: 0 })}><Duration k="maxHoldSecs" units={[60, 3600]} /></Row>
      <Show when={noticeOff().length}>
        <Row title={t("settings.smart.noticeOff")} sub={t("settings.smart.noticeOffSub", { kinds: noticeOff().map((k) => (HOLD_NAMES[k] ? t(HOLD_NAMES[k]) : k)).join(", ") })}>
          <button class="link small" onClick={() => setSetting("smartNoticeOff", [])}>{t("settings.smart.showAgain")}</button>
        </Row>
      </Show>
    </Card>
  </>);
}

/** The kinds of hold, as the "notice turned off" row names them. */
const HOLD_NAMES: Record<string, Key> = {
  microphone: "settings.smart.holdName.microphone", camera: "settings.smart.holdName.camera", video: "settings.smart.holdName.video",
  fullscreen: "settings.smart.holdName.fullscreen", app: "settings.smart.holdName.app",
};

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
      <button class="link" disabled={p.disabled} onClick={() => setOpen(!open())}><Icon name="plus" />{t("settings.smart.addApp")}</button>
      <Show when={open()}>
        <div class="appmenu" role="menu">
          <Show when={seen().length}>
            <p class="ah">{p.offerLabel}</p>
            <For each={seen()}>{(a) => <button role="menuitem" onClick={() => pick(a)}>{a.name}</button>}</For>
          </Show>
          <Show when={running().length}>
            <p class="ah">{t("settings.smart.openNow")}</p>
            <For each={running()}>{(a) => <button role="menuitem" onClick={() => pick(a)}>{a.name}</button>}</For>
          </Show>
          <button role="menuitem" class="choose" onClick={choose}>{t("settings.smart.choose")}</button>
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
              <button aria-label={t("settings.smart.removeApp", { app: appName(id) })} disabled={p.disabled}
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
    <Card title={t("settings.smart.yourApps")}>
      <p class="cardnote">{t("settings.smart.yourAppsNote")}</p>
      <Show when={apps().length}>
        <ul class="types apps">
          <For each={apps()}>{(a) => (
            <li>
              <span class="tic"><Icon name="sparkle" /></span>
              <span class="ttxt"><span class="t">{appName(a.id)}</span><span class="s">{a.id}</span></span>
              <Seg bind={mode(a.id)} label={t("settings.smart.waitWhile", { app: appName(a.id) })}
                   options={[["running", t("settings.smart.modeOpen")], ["frontmost", t("settings.smart.inFront")], ["fullscreen", t("settings.smart.modeFullscreen")]]} />
              <button class="tdel" title={t("settings.smart.removeApp", { app: appName(a.id) })} onClick={() => save(apps().filter((x) => x.id !== a.id))}><Icon name="trash" /></button>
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
    <Card title={t("settings.discipline.howFirm")}>
      <div class="choices three">
        <Choice k="strictness" v="relaxed" title={t("settings.discipline.relaxed")} sub={t("settings.discipline.relaxedSub")} art={<div class="mini"><span class="pill">{t("break.skip")}</span></div>} />
        <Choice k="strictness" v="balanced" title={t("settings.discipline.balanced")} sub={t("settings.discipline.balancedSub")} art={<div class="mini"><span class="pill ring">{t("break.skipIn", { secs: 5 })}</span></div>} />
        <Choice k="strictness" v="strict" title={t("settings.discipline.strict")} sub={t("settings.discipline.strictSub")} art={<div class="mini"><span class="pill off">{t("settings.discipline.locked")}</span></div>} />
      </div>
      <Row title={t("settings.discipline.skipUnlocks")} sub={t("settings.discipline.skipUnlocksSub")} dim={st() !== "balanced"}>
        <Slider k="skipHold" min={0} max={10} unit={t("settings.discipline.secondsUnit")} disabled={st() !== "balanced"} />
      </Row>
      <Row title={t("settings.discipline.escEsc")} dim={st() === "strict"}>
        <Seg k="escEsc" disabled={st() === "strict"} options={[["skip", t("settings.discipline.skips")], ["snooze", t("settings.discipline.snoozes")], ["nothing", t("settings.discipline.nothing")]]} />
      </Row>
    </Card>
    <Card title={t("settings.discipline.endEarly")}>
      <Row title={t("settings.discipline.endLong")} sub={settings().endLongAfter
             ? t("settings.discipline.endLongSub", { pct: Number(settings().endLongAfter) })
             : t("settings.discipline.endLongNever")}>
        <Seg k="endLongAfter" options={[[50, t("settings.discipline.afterPct", { pct: 50 })], [80, t("settings.discipline.afterPct", { pct: 80 })], [0, t("settings.never")]]} />
      </Row>
      <p class="rownote">{t("settings.discipline.shortNote")}</p>
    </Card>
    <Card title={t("settings.discipline.snoozeLimits")}>
      <Row title={t("settings.discipline.perDay")} sub={t("settings.discipline.noLimit", { n: 0 })} dim={st() === "strict"}><Stepper k="snoozePerDay" disabled={st() === "strict"} unit={t("settings.discipline.unitSnoozes")} /></Row>
      <Row title={t("settings.discipline.inARow")} sub={t("settings.discipline.inARowSub", { n: 0 })} dim={st() === "strict"}><Stepper k="snoozePerSession" disabled={st() === "strict"} unit={t("settings.discipline.unitSnoozes")} /></Row>
    </Card>
  </>);
}

/** APP-13: the one About. Rust says the running version, the copyright (`bundle.copyright`) and the Help menu's links;
 *  a link is opened by its name, never by an address made here. */
type AboutInfo = { version: string; copyright: string | null; links: { name: string; label: string }[] };

/** APP-14: what the last check said (`get_update`, then the `update` event); APP-10: how an install is going. */
type UpdateState = {
  state: "idle" | "checking" | "current" | "newer" | "failed" | "downloading" | "ready" | "restarting" | "install-failed" | "by-hand";
  version?: string;
  installable?: boolean;
};

/** APP-14: *Check for updates*, and its answer in place. Works with the daily check off. APP-10: *Install and
 *  restart* when the newer version can be installed, and how that goes. */
function Updates() {
  const [u, setU] = createSignal<UpdateState>({ state: "idle" });
  onMount(() => {
    invoke<UpdateState>("get_update").then((x) => x && setU(x)).catch(() => {});
    const un = listen<UpdateState>("update", (e) => setU(e.payload));
    onCleanup(() => void un.then((f) => f()).catch(() => {}));
  });
  const installing = () => ["downloading", "ready", "restarting"].includes(u().state);
  /** *Download* after a failed install, or for a copy that can't replace itself: the release's page. */
  const download = () => <button class="link" onClick={() => invoke("open_link", { name: "latest" })}>{t("settings.about.download")}</button>;
  return (
    <div class="updates">
      <p class="update-state" role="status">
        <Switch>
          <Match when={u().state === "checking"}>{t("settings.about.checking")}</Match>
          <Match when={u().state === "current"}>{t("settings.about.upToDate")}</Match>
          <Match when={u().state === "newer"}>
            {rich(t("settings.about.newer", { version: u().version ?? "" }), {
              link: <button class="link" onClick={() => invoke("open_link", { name: "latest" })}>{t("link.latest")}</button>,
            })}
          </Match>
          <Match when={u().state === "failed"}>{t("settings.about.failed")}</Match>
          <Match when={u().state === "downloading"}>{t("settings.about.downloading")}</Match>
          <Match when={u().state === "ready"}>{t("settings.about.restartsAfterBreak")}</Match>
          <Match when={u().state === "restarting"}>{t("settings.about.restarting")}</Match>
          <Match when={u().state === "install-failed"}>{rich(t("settings.about.installFailed"), { link: download() })}</Match>
          <Match when={u().state === "by-hand"}>{rich(t("settings.about.byHand"), { link: download() })}</Match>
        </Switch>
      </p>
      <Show when={u().state === "newer" && u().installable}
            fallback={<button class="ghost" disabled={u().state === "checking" || installing()} onClick={() => invoke("check_updates")}>{t("settings.general.checkUpdates")}</button>}>
        <button class="primary" onClick={() => invoke("install_update")}>{t("settings.about.install")}</button>
      </Show>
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
      <p class="s">{t("settings.about.quote")}</p>
      <Show when={info()}>
        {(i) => (
          <>
            <p class="version">{t("settings.about.version", { version: i().version })}</p>
            <Updates />
            <div class="about-links" role="group" aria-label={t("settings.about.help")}>
              <For each={i().links}>
                {(l) => <button class="link" onClick={() => invoke("open_link", { name: l.name })}>{l.label}</button>}
              </For>
            </div>
            <Show when={i().copyright}>{(c) => <p class="tiny copyright">{c()}</p>}</Show>
          </>
        )}
      </Show>
      <p class="tiny credits">{t("settings.about.credits", { tauri: "Tauri 2" /* a name, its figure as written */ })}</p>
    </div>
  );
}

