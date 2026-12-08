import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { useSheetFocus } from "../lib/keys";
import { invoke } from "@tauri-apps/api/core";
import { Icon, Mark, CHECK_IN_ICONS } from "../design/icons";
import { type Bind, Card, Choice, Duration, Row, Slider, Toggle } from "../design/controls";
import { spoken } from "../lib/format";
import { setSetting, settings } from "../lib/settings";
import type { CheckInKind } from "./CheckIn";

// Settings → Check-ins (CHK): small wordless nudges between breaks, acted out by the chautari in a glass orb.
// Blink and Posture come built in (change them or turn them off); up to five of your own. The name is for this
// list and VoiceOver. Rust validates every change.

/** One check-in (`sustau_core::settings::CheckIn`, camelCase). `message: null` = the built-in line. */
export type CheckIn = {
  id: string; kind: CheckInKind; name: string; message?: string | null; icon: string;
  everySecs: number; showSecs: number; held: boolean; sound: boolean; on: boolean;
};

const MAX_OWN = 5;
const MAX_NAME = 40;

const list = (): CheckIn[] => settings().checkIns ?? [];
const save = (l: CheckIn[]) => setSetting("checkIns", l);
const update = (id: string, patch: Partial<CheckIn>) => save(list().map((r) => (r.id === id ? { ...r, ...patch } : r)));
const field = (id: string, k: keyof CheckIn, limits?: string): Bind => ({
  get: () => list().find((r) => r.id === id)?.[k], set: (v) => update(id, { [k]: v }), limits,
});
const preview = (id: string) => invoke("panel_action", { action: `gallery:check-in:${id}` });
const own = () => list().filter((r) => r.kind === "custom").length;

/** The little picture for a check-in in a list: Blink's eye, the chautari for Posture, or your icon. */
function Badge(p: { r: CheckIn; big?: boolean }) {
  return (
    <span class="tic" classList={{ big: !!p.big }}>
      {p.r.kind === "posture" ? <Mark progress={1} /> : <Icon name={p.r.kind === "blink" ? "eye" : p.r.icon} />}
    </span>
  );
}

/** "Every 20 min · 6 s · sound" */
export function checkInSummary(r: CheckIn): string {
  const parts = [`Every ${spoken(r.everySecs)}`, r.held ? "waits for Done" : `${r.showSecs} s on screen`];
  if (!r.sound) parts.push("silent");
  return parts.join(" · ");
}

export function CheckIns() {
  const [editing, setEditing] = createSignal<string | null>(null);
  const on = () => !!settings().checkInsOn;
  const add = () => {
    let n = 1;
    while (list().some((r) => r.id === `check-in-${n}`)) n++;
    const id = `check-in-${n}`;
    save([...list(), { id, kind: "custom", name: "Drink some water", message: null, icon: "drop", everySecs: 2700, showSecs: 4,
                       held: false, sound: true, on: true }]);
    setEditing(id);
  };
  return (<>
    <Card>
      <Row title="Check-ins" sub="A small glass orb between breaks where the chautari acts out a nudge; they never move a break">
        <Toggle k="checkInsOn" />
      </Row>
    </Card>
    <Card title="Your check-ins">
      <ul class="types" classList={{ dimmed: !on() }}>
        <For each={list()}>{(r) => (
          <li classList={{ off: !r.on }}>
            <button class="trow" onClick={() => setEditing(r.id)} title="Edit">
              <Badge r={r} />
              <span class="ttxt"><span class="t">{r.name}</span><span class="s">{checkInSummary(r)}</span></span>
            </button>
            <button class="link" onClick={() => preview(r.id)}>Preview</button>
            <Toggle bind={field(r.id, "on")} label={r.name} />
          </li>
        )}</For>
      </ul>
      <div class="addtype">
        <button class="link" disabled={own() >= MAX_OWN} onClick={add}><Icon name="plus" />Add your own</button>
        <Show when={own() >= MAX_OWN}><span class="s">{MAX_OWN} of your own at most</span></Show>
      </div>
    </Card>
    <Card title="How they look">
      <div class="choices two">
        <Choice k="checkInLook" v="glass" title="Glass" sub="The chautari in a glass orb"
                art={<div class="mini"><span class="orbdot"><Mark /></span></div>} />
        <Choice k="checkInLook" v="skeleton" title="Skeleton" sub="Builds itself, acts, flies apart"
                art={<div class="mini"><span class="skel"><Mark /></span></div>} />
      </div>
    </Card>
    <Card title="Where they appear">
      <div class="choices four">
        <Choice k="checkInPos" v="top-center" title="Top centre" sub="Under the menu bar" art={<div class="mini"><i class="rem tc" /></div>} />
        <Choice k="checkInPos" v="center" title="Centre" sub="Hard to miss" art={<div class="mini"><i class="rem mc" /></div>} />
        <Choice k="checkInPos" v="top-right" title="Top right" sub="Out of the way" art={<div class="mini"><i class="rem tr" /></div>} />
        <Choice k="checkInPos" v="bottom-right" title="Bottom right" sub="Quietest" art={<div class="mini"><i class="rem br" /></div>} />
      </div>
      <Row title="Dim the screen" sub="The rest of the screen darkens a little while the orb is up"><Toggle k="checkInDim" /></Row>
      <Row title="Ripple" sub="Rings spread out from the orb as it comes"><Toggle k="checkInRipple" /></Row>
      <Row title="Hide from screen sharing" sub="Not seen in recordings, screenshots or shared screens"><Toggle k="checkInHidden" /></Row>
    </Card>
    <Card title="When they come">
      <Row title="Start over after each break" sub="A break is a rest for your eyes too, so every count begins again">
        <Toggle k="checkInRestart" />
      </Row>
      <Row title="Show several together" sub="Check-ins due within a minute of each other share one orb, a chautari each">
        <Toggle k="checkInCombine" />
      </Row>
      <Row title="During Smart Pause" sub="Off: a call or a full-screen video holds check-ins back too">
        <Toggle k="checkInSmartPause" />
      </Row>
      <p class="cardnote">Only screen time counts. A check-in waits while a heads-up or countdown is up, and never comes
        in the last minute before a break.</p>
    </Card>
    <Card title="Sound">
      <Row title="Check-in volume" sub="Each check-in's sound can be turned off in its own settings">
        <Slider k="checkInVolume" min={0} max={100} unit="%" />
      </Row>
    </Card>
    <Show when={list().find((r) => r.id === editing())}>
      {(r) => <CheckInSheet r={r()} close={() => setEditing(null)} />}
    </Show>
  </>);
}

/** Edit one check-in; every change applies at once. */
function CheckInSheet(p: { r: CheckIn; close: () => void }) {
  const id = p.r.id;
  const custom = () => p.r.kind === "custom";
  const [confirm, setConfirm] = createSignal(false);
  const rename = (el: HTMLInputElement) => {
    const name = el.value.trim().slice(0, MAX_NAME);
    if (name && name !== p.r.name) update(id, { name });
    else el.value = p.r.name;
  };
  const onKey = (e: KeyboardEvent) => { if (e.key === "Escape" && !(e.target instanceof HTMLInputElement)) p.close(); };
  let sheet: HTMLDivElement | undefined;
  useSheetFocus(() => sheet); // ACC-2
  onMount(() => { window.addEventListener("keydown", onKey); onCleanup(() => window.removeEventListener("keydown", onKey)); });
  return (
    <div class="sheetwrap" onClick={(e) => e.target === e.currentTarget && p.close()}>
      <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" ref={sheet} aria-label={`Edit ${p.r.name}`}>
        <div class="sheethead">
          <Badge r={p.r} big />
          <input class="name" value={p.r.name} maxLength={MAX_NAME} aria-label="Name"
                 onBlur={(e) => rename(e.currentTarget)} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
          <button class="link" onClick={() => preview(id)}>Preview</button>
        </div>
        <div class="sheetbody">
          <Show when={custom()}>
            <Row title="Icon">
              <div class="icons">
                <For each={CHECK_IN_ICONS}>{(ic) => (
                  <button classList={{ on: p.r.icon === ic }} aria-pressed={p.r.icon === ic} title={ic} onClick={() => update(id, { icon: ic })}><Icon name={ic} /></button>
                )}</For>
              </div>
            </Row>
          </Show>
          <Row title="Every" sub="Of screen time"><Duration bind={field(id, "everySecs", "checkInEverySecs")} units={[60, 3600]} /></Row>
          <Row title="Wait for Done" sub="Stays, with a small check, until you click it (2 min at most)"><Toggle bind={field(id, "held")} /></Row>
          <Row title="Stays for" dim={p.r.held}>
            <Duration bind={field(id, "showSecs", "checkInShowSecs")} units={[1]} disabled={p.r.held} />
          </Row>
          <Row title="Sound"><Toggle bind={field(id, "sound")} /></Row>
        </div>
        <div class="sheetfoot">
          <Show when={!confirm()} fallback={<>
            <span class="s">Delete {p.r.name}?</span>
            <button class="ghost" onClick={() => setConfirm(false)}>Keep</button>
            <button class="danger" onClick={() => { p.close(); save(list().filter((r) => r.id !== id)); }}>Delete</button>
          </>}>
            <Show when={custom()}><button class="ghost" onClick={() => setConfirm(true)}>Delete…</button></Show>
            <span class="grow" />
            <button class="primary" onClick={p.close}>Done</button>
          </Show>
        </div>
      </div>
    </div>
  );
}
