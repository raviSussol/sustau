import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { useSheetFocus } from "../lib/keys";
import { invoke } from "@tauri-apps/api/core";
import { Icon, TYPE_ICONS } from "../design/icons";
import { type Bind, Card, Duration, Row, Seg, TimeField, Toggle } from "../design/controls";
import { DAY_NAMES, spoken } from "../lib/format";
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

const types = (): BreakType[] => settings().breakTypes ?? [];
const save = (list: BreakType[]) => setSetting("breakTypes", list);
const update = (id: string, patch: Partial<BreakType>) => save(types().map((t) => (t.id === id ? { ...t, ...patch } : t)));
/** A control bound to one field of one break type. */
const field = (id: string, k: keyof BreakType, limits?: string): Bind => ({
  get: () => types().find((t) => t.id === id)?.[k], set: (v) => update(id, { [k]: v }), limits,
});

const clockTime = (hhmm: string) => {
  const [h, m] = hhmm.split(":").map(Number);
  return new Date(2000, 0, 1, h, m).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
};
const dayList = (days: string[]) => {
  const on = DAYS.filter((d) => days.includes(d));
  if (on.length === 7) return "every day";
  if (on.length === 5 && WEEKDAYS.every((d) => on.includes(d))) return "weekdays";
  return on.join(", ");
};
/** "45 min · locks the Mac · 12:30 weekdays" */
export function typeSummary(t: BreakType): string {
  const parts = [t.secs === null ? "until I'm back" : spoken(t.secs), t.onStart === "lock" ? "locks the Mac" : "break screen"];
  if (!t.countsAsBreak) parts.push("counts as away");
  if (t.schedule && t.schedule.days.length) parts.push(`${clockTime(t.schedule.at)} ${dayList(t.schedule.days)}`);
  return parts.join(" · ");
}

/** The Breaks page's *Your breaks* card (TYP-1): your types, in menu order, each opening the edit sheet. */
export function YourBreaks() {
  const [editing, setEditing] = createSignal<string | null>(null);
  const [deleting, setDeleting] = createSignal<string | null>(null);
  const remove = (id: string) => { setDeleting(null); save(types().filter((t) => t.id !== id)); };
  const move = (i: number, d: number) => {
    const list = [...types()];
    [list[i], list[i + d]] = [list[i + d], list[i]];
    save(list);
  };
  const add = () => {
    let n = 1;
    while (types().some((t) => t.id === `break-${n}`)) n++;
    const id = `break-${n}`;
    save([...types(), { id, name: "New break", icon: "leaf", secs: 900, onStart: "screen", keepAwake: false, countsAsBreak: true, on: true }]);
    setEditing(id);
  };
  return (<>
    <Card title="Your breaks">
      <p class="cardnote">Breaks you start yourself from the menu bar (Break now ▸), or that remind you at a set time.
        They never skip, snooze or lock you in: End break is always there.</p>
      <ul class="types">
        <For each={types()}>{(t, i) => (
          <li classList={{ off: !t.on }}>
            <button class="trow" onClick={() => setEditing(t.id)} title="Edit">
              <span class="tic"><Icon name={t.icon} /></span>
              <span class="ttxt"><span class="t">{t.name}</span><span class="s">{typeSummary(t)}</span></span>
            </button>
            <Show when={deleting() !== t.id} fallback={
              <span class="tconfirm">
                <span class="s">Delete {t.name}? Past breaks keep its name.</span>
                <button class="ghost" onClick={() => setDeleting(null)}>Keep</button>
                <button class="danger" onClick={() => remove(t.id)}>Delete</button>
              </span>
            }>
              <span class="tmove">
                <button title="Move up" disabled={i() === 0} onClick={() => move(i(), -1)}><Icon name="chevron" class="up" /></button>
                <button title="Move down" disabled={i() === types().length - 1} onClick={() => move(i(), 1)}><Icon name="chevron" class="down" /></button>
              </span>
              <button class="tdel" title={`Delete ${t.name}`} onClick={() => setDeleting(t.id)}><Icon name="trash" /></button>
              <Toggle bind={field(t.id, "on")} label={t.name} />
            </Show>
          </li>
        )}</For>
      </ul>
      <div class="addtype">
        <button class="link" disabled={types().length >= MAX_TYPES} onClick={add}><Icon name="plus" />Add a break</button>
        <Show when={types().length >= MAX_TYPES}><span class="s">{MAX_TYPES} at most</span></Show>
      </div>
    </Card>
    <Show when={types().find((t) => t.id === editing())}>
      {(t) => <TypeSheet t={t()} close={() => setEditing(null)} />}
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
      <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" ref={sheet} aria-label={`Edit ${p.t.name}`}>
        <div class="sheethead">
          <span class="tic big"><Icon name={p.t.icon} /></span>
          <input class="name" value={p.t.name} maxLength={MAX_NAME} aria-label="Name"
                 onBlur={(e) => rename(e.currentTarget)} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
          <button class="link" onClick={() => invoke("panel_action", { action: `gallery:type:${id}` })}>Preview</button>
        </div>
        <div class="sheetbody" ref={body} onScroll={measure}>
          <Row title="Icon">
            <div class="icons">
              <For each={TYPE_ICONS}>{(ic) => (
                <button classList={{ on: p.t.icon === ic }} aria-pressed={p.t.icon === ic} title={ic} onClick={() => update(id, { icon: ic })}><Icon name={ic} /></button>
              )}</For>
            </div>
          </Row>
          <Row title="Length">
            <Seg bind={{ get: () => (timed() ? "timed" : "open"), set: (v) => update(id, { secs: v === "open" ? null : 900 }) }}
                 options={[["timed", "For a time"], ["open", "Until I'm back"]]} />
          </Row>
          <Show when={timed()}>
            <Row title="Lasts"><Duration bind={field(id, "secs", "breakTypeSecs")} units={[60, 3600]} /></Row>
          </Show>
          <Show when={!timed()}>
            <p class="rownote">No countdown: the screen counts your time away, and the break ends when you come back.</p>
          </Show>
          <Row title="When it starts" sub={p.t.onStart === "lock" ? "Locks after the screen fades in" : undefined}>
            <Seg bind={field(id, "onStart")} options={[["screen", "Show the break screen"], ["lock", "Lock the Mac"]]} />
          </Row>
          <Row title="Keep the Mac awake" sub="Only with the break screen" dim={p.t.onStart === "lock"}>
            <Toggle bind={field(id, "keepAwake")} disabled={p.t.onStart === "lock"} />
          </Row>
          <Row title="Counts as a break" sub={p.t.countsAsBreak ? "Adds to your breaks in Activity" : "Shows as away time, labelled with its name"}>
            <Toggle bind={field(id, "countsAsBreak")} />
          </Row>
          <Row title="Remind me at a set time" sub="A reminder you can start, put off 10 min or skip for the day">
            <Toggle bind={{ get: () => !!sched(), set: (on) => update(id, { schedule: on ? { at: "12:30", days: WEEKDAYS } : null }) }} />
          </Row>
          <Show when={sched()}>
            {(s) => (
              <Row title="At" sub={s().days.length ? undefined : "Pick at least one day"}>
                <TimeField label="Time" bind={{ get: () => s().at, set: (at) => update(id, { schedule: { ...s(), at } }) }} />
                <div class="days">
                  <For each={DAYS}>{(d) => <button classList={{ on: s().days.includes(d) }} aria-pressed={s().days.includes(d)} aria-label={DAY_NAMES[d]}
                                                   onClick={() => toggleDay(d)}>{d[0]}</button>}</For>
                </div>
              </Row>
            )}
          </Show>
          <h4>Messages <Show when={!ownMsgs()}><span>built in</span></Show>
            <Show when={ownMsgs()}><button class="link small" onClick={() => update(id, { messages: null })}>Use the built-in ones</button></Show>
          </h4>
          <ul class="msgs">
            <For each={msgs()}>{(m, i) => (
              <li><span>{m}</span>
                <button class="x" title="Remove" aria-label={`Remove “${m}”`} disabled={msgs().length <= 1}
                        onClick={() => update(id, { messages: msgs().filter((_, j) => j !== i()) })}><Icon name="x" /></button></li>
            )}</For>
          </ul>
          <div class="addmsg">
            <input placeholder="Add your own message…" aria-label="Your own message" value={draft()} onInput={(e) => setDraft(e.currentTarget.value)}
                   onKeyDown={(e) => e.key === "Enter" && addMsg()} />
            <button onClick={addMsg} aria-label="Add the message"><Icon name="plus" /></button>
          </div>
        </div>
        <div class="sheetfoot" classList={{ more: more() }}>
          <Show when={!confirm()} fallback={<>
            <span class="s">Delete {p.t.name}? Past breaks keep its name.</span>
            <button class="ghost" onClick={() => setConfirm(false)}>Keep</button>
            <button class="danger" onClick={() => { p.close(); save(types().filter((t) => t.id !== id)); }}>Delete</button>
          </>}>
            <button class="ghost" onClick={() => setConfirm(true)}>Delete…</button>
            <span class="grow" />
            <button class="primary" onClick={p.close}>Done</button>
          </Show>
        </div>
      </div>
    </div>
  );
}
