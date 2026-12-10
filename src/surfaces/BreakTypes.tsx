import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { useSheetFocus } from "../lib/keys";
import { invoke } from "@tauri-apps/api/core";
import { Icon, TYPE_ICONS } from "../design/icons";
import { type Bind, Card, Duration, Row, Seg, TimeField, Toggle } from "../design/controls";
import { dayName, dayShort, spoken } from "../lib/format";
import { type Key, num, t } from "../lib/i18n";
import { typeName } from "../lib/builtin";
import { builtIn } from "../lib/messages";
import { setSetting, settings } from "../lib/settings";

/** One of your break types (`sustau_core::settings::BreakType`, camelCase). `secs: null` = until I'm back. */
export type BreakType = {
  id: string; name: string; icon: string; secs: number | null; onStart: "screen" | "lock"; keepAwake: boolean;
  countsAsBreak: boolean; messages?: string[] | null; schedule?: { at: string; days: string[] } | null; on: boolean;
};

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const WEEKDAYS = DAYS.slice(0, 5);
const MAX_TYPES = 20;
const MAX_NAME = 40;
/** The icons' names, as their buttons' tooltips and VoiceOver say them. */
const ICON_KEYS: Record<string, Key> = {
  cup: "types.icon.cup", fork: "types.icon.fork", walk: "types.icon.walk", door: "types.icon.door", moon: "types.icon.moon",
  book: "types.icon.book", leaf: "types.icon.leaf", sun: "types.icon.sun",
};

const types = (): BreakType[] => settings().breakTypes ?? [];
const save = (list: BreakType[]) => setSetting("breakTypes", list);
const update = (id: string, patch: Partial<BreakType>) => save(types().map((x) => (x.id === id ? { ...x, ...patch } : x)));
/** A control bound to one field of one break type. */
const field = (id: string, k: keyof BreakType, limits?: string): Bind => ({
  get: () => types().find((x) => x.id === id)?.[k], set: (v) => update(id, { [k]: v }), limits,
});

const clockTime = (hhmm: string) => {
  const [h, m] = hhmm.split(":").map(Number);
  return num(new Date(2000, 0, 1, h, m).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }));
};
const dayList = (days: string[]) => {
  const on = DAYS.filter((d) => days.includes(d));
  if (on.length === 7) return t("types.everyDay");
  if (on.length === 5 && WEEKDAYS.every((d) => on.includes(d))) return t("types.weekdays");
  return on.map(dayShort).join(", ");
};
/** "45 min · locks the Mac · 12:30 weekdays" */
export function typeSummary(b: BreakType): string {
  const parts = [b.secs === null ? t("types.summary.untilBack") : spoken(b.secs),
                 b.onStart === "lock" ? t("types.summary.locks") : t("types.summary.screen")];
  if (!b.countsAsBreak) parts.push(t("types.summary.away"));
  if (b.schedule && b.schedule.days.length) parts.push(t("types.summary.at", { time: clockTime(b.schedule.at), days: dayList(b.schedule.days) }));
  return parts.join(" · ");
}

/** The Breaks page's *Your breaks* card (TYP-1): your types, in menu order, each opening the edit sheet. */
export function YourBreaks() {
  const [editing, setEditing] = createSignal<string | null>(null);
  const [deleting, setDeleting] = createSignal<string | null>(null);
  const remove = (id: string) => { setDeleting(null); save(types().filter((x) => x.id !== id)); };
  const move = (i: number, d: number) => {
    const list = [...types()];
    [list[i], list[i + d]] = [list[i + d], list[i]];
    save(list);
  };
  const add = () => {
    let n = 1;
    while (types().some((x) => x.id === `break-${n}`)) n++;
    const id = `break-${n}`;
    save([...types(), { id, name: t("types.newName"), icon: "leaf", secs: 900, onStart: "screen", keepAwake: false, countsAsBreak: true, on: true }]);
    setEditing(id);
  };
  return (<>
    <Card title={t("types.yourBreaks")}>
      <p class="cardnote">{t("types.note")}</p>
      <ul class="types">
        <For each={types()}>{(b, i) => (
          <li classList={{ off: !b.on }}>
            <button class="trow" onClick={() => setEditing(b.id)} title={t("types.edit")}>
              <span class="tic"><Icon name={b.icon} /></span>
              <span class="ttxt"><span class="t">{typeName(b)}</span><span class="s">{typeSummary(b)}</span></span>
            </button>
            <Show when={deleting() !== b.id} fallback={
              <span class="tconfirm">
                <span class="s">{t("types.deleteConfirm", { name: typeName(b) })}</span>
                <button class="ghost" onClick={() => setDeleting(null)}>{t("types.keep")}</button>
                <button class="danger" onClick={() => remove(b.id)}>{t("types.delete")}</button>
              </span>
            }>
              <span class="tmove">
                <button title={t("types.moveUp")} disabled={i() === 0} onClick={() => move(i(), -1)}><Icon name="chevron" class="up" /></button>
                <button title={t("types.moveDown")} disabled={i() === types().length - 1} onClick={() => move(i(), 1)}><Icon name="chevron" class="down" /></button>
              </span>
              <button class="tdel" title={t("types.deleteNamed", { name: typeName(b) })} onClick={() => setDeleting(b.id)}><Icon name="trash" /></button>
              <Toggle bind={field(b.id, "on")} label={typeName(b)} />
            </Show>
          </li>
        )}</For>
      </ul>
      <div class="addtype">
        <button class="link" disabled={types().length >= MAX_TYPES} onClick={add}><Icon name="plus" />{t("types.add")}</button>
        <Show when={types().length >= MAX_TYPES}><span class="s">{t("types.atMost", { n: MAX_TYPES })}</span></Show>
      </div>
    </Card>
    <Show when={types().find((x) => x.id === editing())}>
      {(b) => <TypeSheet t={b()} close={() => setEditing(null)} />}
    </Show>
  </>);
}

/** Edit one break type. Every change applies at once, like the rest of Settings; Rust validates it. */
function TypeSheet(p: { t: BreakType; close: () => void }) {
  const id = p.t.id;
  const [confirm, setConfirm] = createSignal(false);
  const [draft, setDraft] = createSignal("");
  const timed = () => p.t.secs !== null;
  const msgs = (): string[] => (p.t.messages?.length ? p.t.messages : builtIn(id));
  const ownMsgs = () => !!p.t.messages?.length;
  const addMsg = () => {
    const m = draft().trim();
    if (m) { update(id, { messages: [...msgs(), m] }); setDraft(""); }
  };
  const rename = (el: HTMLInputElement) => {
    const name = el.value.trim().slice(0, MAX_NAME);
    if (name && name !== p.t.name) update(id, { name });
    else el.value = p.t.name;
  };
  const sched = () => p.t.schedule ?? null;
  const toggleDay = (d: string) => {
    const s = sched();
    if (!s) return;
    update(id, { schedule: { ...s, days: s.days.includes(d) ? s.days.filter((x) => x !== d) : DAYS.filter((x) => x === d || s.days.includes(x)) } });
  };
  const onKey = (e: KeyboardEvent) => { if (e.key === "Escape" && !(e.target instanceof HTMLInputElement)) p.close(); };
  let sheet: HTMLDivElement | undefined;
  useSheetFocus(() => sheet); // ACC-2
  // a shadow over the footer while there is more below (the body scrolls; head and foot stay put)
  let body: HTMLDivElement | undefined;
  const [more, setMore] = createSignal(false);
  const measure = () => body && setMore(body.scrollTop + body.clientHeight < body.scrollHeight - 2);
  onMount(() => {
    window.addEventListener("keydown", onKey);
    const ro = new ResizeObserver(measure);
    if (body) { ro.observe(body); for (const c of body.children) ro.observe(c); }
    measure();
    onCleanup(() => { window.removeEventListener("keydown", onKey); ro.disconnect(); });
  });
  return (
    <div class="sheetwrap" onClick={(e) => e.target === e.currentTarget && p.close()}>
      <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" ref={sheet} aria-label={t("types.editNamed", { name: typeName(p.t) })}>
        <div class="sheethead">
          <span class="tic big"><Icon name={p.t.icon} /></span>
          <input class="name" value={p.t.name} maxLength={MAX_NAME} aria-label={t("types.name")}
                 onBlur={(e) => rename(e.currentTarget)} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
          <button class="link" onClick={() => invoke("panel_action", { action: `gallery:type:${id}` })}>{t("types.preview")}</button>
        </div>
        <div class="sheetbody" ref={body} onScroll={measure}>
          <Row title={t("types.icon")}>
            <div class="icons">
              <For each={TYPE_ICONS}>{(ic) => (
                <button classList={{ on: p.t.icon === ic }} aria-pressed={p.t.icon === ic} title={ICON_KEYS[ic] ? t(ICON_KEYS[ic]) : ic} onClick={() => update(id, { icon: ic })}><Icon name={ic} /></button>
              )}</For>
            </div>
          </Row>
          <Row title={t("types.length")}>
            <Seg bind={{ get: () => (timed() ? "timed" : "open"), set: (v) => update(id, { secs: v === "open" ? null : 900 }) }}
                 options={[["timed", t("types.forATime")], ["open", t("types.untilBack")]]} />
          </Row>
          <Show when={timed()}>
            <Row title={t("types.lasts")}><Duration bind={field(id, "secs", "breakTypeSecs")} units={[60, 3600]} /></Row>
          </Show>
          <Show when={!timed()}>
            <p class="rownote">{t("types.openNote")}</p>
          </Show>
          <Row title={t("types.onStart")} sub={p.t.onStart === "lock" ? t("types.onStartLockSub") : undefined}>
            <Seg bind={field(id, "onStart")} options={[["screen", t("types.onStartScreen")], ["lock", t("types.onStartLock")]]} />
          </Row>
          <Row title={t("types.keepAwake")} sub={t("types.keepAwakeSub")} dim={p.t.onStart === "lock"}>
            <Toggle bind={field(id, "keepAwake")} disabled={p.t.onStart === "lock"} />
          </Row>
          <Row title={t("types.countsAsBreak")} sub={p.t.countsAsBreak ? t("types.countsAsBreakSub") : t("types.countsAsAwaySub")}>
            <Toggle bind={field(id, "countsAsBreak")} />
          </Row>
          <Row title={t("types.remind")} sub={t("types.remindSub", { min: t("time.min", { n: 10 }) })}>
            <Toggle bind={{ get: () => !!sched(), set: (on) => update(id, { schedule: on ? { at: "12:30", days: WEEKDAYS } : null }) }} />
          </Row>
          <Show when={sched()}>
            {(s) => (
              <Row title={t("types.at")} sub={s().days.length ? undefined : t("types.pickADay")}>
                <TimeField label={t("types.time")} bind={{ get: () => s().at, set: (at) => update(id, { schedule: { ...s(), at } }) }} />
                <div class="days">
                  <For each={DAYS}>{(d) => <button classList={{ on: s().days.includes(d) }} aria-pressed={s().days.includes(d)} aria-label={dayName(d)}
                                                   onClick={() => toggleDay(d)}>{dayShort(d)[0]}</button>}</For>
                </div>
              </Row>
            )}
          </Show>
          <h4>{t("types.messages")} <Show when={!ownMsgs()}><span>{t("types.builtIn")}</span></Show>
            <Show when={ownMsgs()}><button class="link small" onClick={() => update(id, { messages: null })}>{t("types.useBuiltIn")}</button></Show>
          </h4>
          <ul class="msgs">
            <For each={msgs()}>{(m, i) => (
              <li><span>{m}</span>
                <button class="x" title={t("types.remove")} aria-label={t("types.removeMessage", { message: m })} disabled={msgs().length <= 1}
                        onClick={() => update(id, { messages: msgs().filter((_, j) => j !== i()) })}><Icon name="x" /></button></li>
            )}</For>
          </ul>
          <div class="addmsg">
            <input placeholder={t("types.addMessagePlaceholder")} aria-label={t("types.ownMessage")} value={draft()} onInput={(e) => setDraft(e.currentTarget.value)}
                   onKeyDown={(e) => e.key === "Enter" && addMsg()} />
            <button onClick={addMsg} aria-label={t("types.addMessage")}><Icon name="plus" /></button>
          </div>
        </div>
        <div class="sheetfoot" classList={{ more: more() }}>
          <Show when={!confirm()} fallback={<>
            <span class="s">{t("types.deleteConfirm", { name: typeName(p.t) })}</span>
            <button class="ghost" onClick={() => setConfirm(false)}>{t("types.keep")}</button>
            <button class="danger" onClick={() => { p.close(); save(types().filter((x) => x.id !== id)); }}>{t("types.delete")}</button>
          </>}>
            <button class="ghost" onClick={() => setConfirm(true)}>{t("types.deleteEllipsis")}</button>
            <span class="grow" />
            <button class="primary" onClick={p.close}>{t("types.done")}</button>
          </Show>
        </div>
      </div>
    </div>
  );
}
