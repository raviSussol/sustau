import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { useSheetFocus } from "../lib/keys";
import { invoke } from "@tauri-apps/api/core";
import { Icon, Mark, CHECK_IN_ICONS } from "../design/icons";
import { type Bind, Card, Choice, Duration, Row, Slider, Toggle } from "../design/controls";
import { spoken } from "../lib/format";
import { type Key, t } from "../lib/i18n";
import { checkInName } from "../lib/builtin";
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
/** The icons' names, as their buttons' tooltips and VoiceOver say them. */
const ICON_KEYS: Record<string, Key> = {
  drop: "checkIns.icon.drop", eye: "checkIns.icon.eye", walk: "checkIns.icon.walk", leaf: "checkIns.icon.leaf",
  sun: "checkIns.icon.sun", cup: "checkIns.icon.cup", book: "checkIns.icon.book", bell: "checkIns.icon.bell",
  moon: "checkIns.icon.moon",
};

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
  const parts = [t("checkIns.summary.every", { time: spoken(r.everySecs) }),
                 r.held ? t("checkIns.summary.held") : t("checkIns.summary.onScreen", { time: t("time.s", { n: r.showSecs }) })];
  if (!r.sound) parts.push(t("checkIns.summary.silent"));
  return parts.join(" · ");
}

export function CheckIns() {
  const [editing, setEditing] = createSignal<string | null>(null);
  const on = () => !!settings().checkInsOn;
  const add = () => {
    let n = 1;
    while (list().some((r) => r.id === `check-in-${n}`)) n++;
    const id = `check-in-${n}`;
    save([...list(), { id, kind: "custom", name: t("checkIns.newName"), message: null, icon: "drop", everySecs: 2700, showSecs: 4,
                       held: false, sound: true, on: true }]);
    setEditing(id);
  };
  return (<>
    <Card>
      <Row title={t("checkIns.title")} sub={t("checkIns.titleSub")}>
        <Toggle k="checkInsOn" />
      </Row>
    </Card>
    <Card title={t("checkIns.yours")}>
      <ul class="types" classList={{ dimmed: !on() }}>
        <For each={list()}>{(r) => (
          <li classList={{ off: !r.on }}>
            <button class="trow" onClick={() => setEditing(r.id)} title={t("checkIns.edit")}>
              <Badge r={r} />
              <span class="ttxt"><span class="t">{checkInName(r)}</span><span class="s">{checkInSummary(r)}</span></span>
            </button>
            <button class="link" onClick={() => preview(r.id)}>{t("checkIns.preview")}</button>
            <Toggle bind={field(r.id, "on")} label={checkInName(r)} />
          </li>
        )}</For>
      </ul>
      <div class="addtype">
        <button class="link" disabled={own() >= MAX_OWN} onClick={add}><Icon name="plus" />{t("checkIns.add")}</button>
        <Show when={own() >= MAX_OWN}><span class="s">{t("checkIns.atMost", { n: MAX_OWN })}</span></Show>
      </div>
    </Card>
    <Card title={t("checkIns.look")}>
      <div class="choices two">
        <Choice k="checkInLook" v="glass" title={t("checkIns.look.glass")} sub={t("checkIns.look.glassSub")}
                art={<div class="mini"><span class="orbdot"><Mark /></span></div>} />
        <Choice k="checkInLook" v="skeleton" title={t("checkIns.look.skeleton")} sub={t("checkIns.look.skeletonSub")}
                art={<div class="mini"><span class="skel"><Mark /></span></div>} />
      </div>
    </Card>
    <Card title={t("checkIns.where")}>
      <div class="choices four">
        <Choice k="checkInPos" v="top-center" title={t("checkIns.pos.topCentre")} sub={t("checkIns.pos.topCentreSub")} art={<div class="mini"><i class="rem tc" /></div>} />
        <Choice k="checkInPos" v="center" title={t("checkIns.pos.centre")} sub={t("checkIns.pos.centreSub")} art={<div class="mini"><i class="rem mc" /></div>} />
        <Choice k="checkInPos" v="top-right" title={t("checkIns.pos.topRight")} sub={t("checkIns.pos.topRightSub")} art={<div class="mini"><i class="rem tr" /></div>} />
        <Choice k="checkInPos" v="bottom-right" title={t("checkIns.pos.bottomRight")} sub={t("checkIns.pos.bottomRightSub")} art={<div class="mini"><i class="rem br" /></div>} />
      </div>
      <Row title={t("checkIns.dim")} sub={t("checkIns.dimSub")}><Toggle k="checkInDim" /></Row>
      <Row title={t("checkIns.ripple")} sub={t("checkIns.rippleSub")}><Toggle k="checkInRipple" /></Row>
      <Row title={t("checkIns.hidden")} sub={t("checkIns.hiddenSub")}><Toggle k="checkInHidden" /></Row>
    </Card>
    <Card title={t("checkIns.when")}>
      <Row title={t("checkIns.restart")} sub={t("checkIns.restartSub")}>
        <Toggle k="checkInRestart" />
      </Row>
      <Row title={t("checkIns.combine")} sub={t("checkIns.combineSub")}>
        <Toggle k="checkInCombine" />
      </Row>
      <Row title={t("checkIns.smartPause")} sub={t("checkIns.smartPauseSub")}>
        <Toggle k="checkInSmartPause" />
      </Row>
      <p class="cardnote">{t("checkIns.whenNote")}</p>
    </Card>
    <Card title={t("checkIns.sound")}>
      <Row title={t("checkIns.volume")} sub={t("checkIns.volumeSub")}>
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
      <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" ref={sheet} aria-label={t("checkIns.editNamed", { name: checkInName(p.r) })}>
        <div class="sheethead">
          <Badge r={p.r} big />
          <input class="name" value={p.r.name} maxLength={MAX_NAME} aria-label={t("checkIns.name")}
                 onBlur={(e) => rename(e.currentTarget)} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
          <button class="link" onClick={() => preview(id)}>{t("checkIns.preview")}</button>
        </div>
        <div class="sheetbody">
          <Show when={custom()}>
            <Row title={t("checkIns.icon")}>
              <div class="icons">
                <For each={CHECK_IN_ICONS}>{(ic) => (
                  <button classList={{ on: p.r.icon === ic }} aria-pressed={p.r.icon === ic} title={ICON_KEYS[ic] ? t(ICON_KEYS[ic]) : ic} onClick={() => update(id, { icon: ic })}><Icon name={ic} /></button>
                )}</For>
              </div>
            </Row>
          </Show>
          <Row title={t("checkIns.every")} sub={t("checkIns.everySub")}><Duration bind={field(id, "everySecs", "checkInEverySecs")} units={[60, 3600]} /></Row>
          <Row title={t("checkIns.held")} sub={t("checkIns.heldSub", { min: t("time.min", { n: 2 }) })}><Toggle bind={field(id, "held")} /></Row>
          <Row title={t("checkIns.staysFor")} dim={p.r.held}>
            <Duration bind={field(id, "showSecs", "checkInShowSecs")} units={[1]} disabled={p.r.held} />
          </Row>
          <Row title={t("checkIns.sound")}><Toggle bind={field(id, "sound")} /></Row>
        </div>
        <div class="sheetfoot">
          <Show when={!confirm()} fallback={<>
            <span class="s">{t("checkIns.deleteConfirm", { name: checkInName(p.r) })}</span>
            <button class="ghost" onClick={() => setConfirm(false)}>{t("checkIns.keep")}</button>
            <button class="danger" onClick={() => { p.close(); save(list().filter((r) => r.id !== id)); }}>{t("checkIns.delete")}</button>
          </>}>
            <Show when={custom()}><button class="ghost" onClick={() => setConfirm(true)}>{t("checkIns.deleteEllipsis")}</button></Show>
            <span class="grow" />
            <button class="primary" onClick={p.close}>{t("checkIns.done")}</button>
          </Show>
        </div>
      </div>
    </div>
  );
}
