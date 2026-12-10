import { createSignal, Index, Match, Show, Switch } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Icon, RING } from "../design/icons";
import { checkInName } from "../lib/builtin";
import { CATALOGUES, type Key, t } from "../lib/i18n";
import "./check-in.css";

// ── Check-ins (CHK): no words, just the chautari acting the check-in out in a glass orb. Native glass
// springs out of a point (Surfaces.swift); one check-in is a 60 pt orb, several together a short capsule with a
// chautari each, acting a beat apart. Blink = an eye opens in the canopy and blinks twice; Posture = the slouched
// tree straightens up and an arrow rises; your own = its icon pops into the canopy and wiggles. The canopy ring
// runs down while it is up. A held one (CHK-4) wears a small check: click the orb when done, and the canopy
// fills, a tick draws in, the tree hops. Names stay for VoiceOver.
// The Skeleton look (CHK-5) has no glass: the haloed chautari builds itself (base from the left, step from the right,
// legs, trunk, the canopy drops on), acts, and as it goes flies apart piece by piece, its canopy spinning away last.

export type CheckInKind = "blink" | "posture" | "custom";
export type CheckInItem = { id: string; kind: CheckInKind; name: string; message: string; icon: string };
export type CheckInView = {
  items: CheckInItem[]; held: boolean; secs: number;
  pos: "top-center" | "center" | "top-right" | "bottom-right";
  dim: boolean; ripple: boolean; look?: "glass" | "skeleton"; hidden: boolean; preview: boolean;
};

const act = (what: "done" | "dismiss") => invoke("check_in_action", { what });

/** APP-11: a built-in check-in's message, still as built in, in the language in use; one you wrote, as you wrote it. */
const MESSAGES: Record<string, Key> = { blink: "builtin.checkIn.blink.message", posture: "builtin.checkIn.posture.message" };
const messageOf = (i: CheckInItem) => {
  const key = MESSAGES[i.id];
  return key && CATALOGUES.en[key] === i.message ? t(key) : i.message;
};
/** What VoiceOver says for one check-in: "Blink: Close your eyes slowly, twice". */
const spokenItem = (i: CheckInItem) => (i.message ? t("checkIn.named", { name: checkInName(i), message: messageOf(i) }) : checkInName(i));

/** The chautari acting a check-in out. Drawn on the mark's 24-unit grid. */
export function Actor(p: { item: CheckInItem; secs: number; done?: boolean }) {
  return (
    <svg class={`actor k-${p.item.kind}`} classList={{ done: !!p.done }} viewBox="0 0 24 24" fill="none" stroke="currentColor"
         stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path class="plat p-base" d="M5 21.5h14" />
      <path class="plat p-top" d="M8 18.5h8" />
      <path class="plat p-legs" d="M8 18.5l-1 3M16 18.5l1 3" />
      <g class="tree">
        <path class="trunk" d="M12 15v3.5" />
        <g class="canopy">
        <circle class="base" cx="12" cy="9" r="6" />
        <circle class="ring" cx="12" cy="9" r="6" stroke-dasharray={String(RING)} style={{ "animation-duration": `${Math.max(1, p.secs - 0.8)}s` }} />
        <Switch>
          <Match when={p.done}>
            <path class="tick" d="m9.3 9.2 1.9 1.9 3.6-3.9" />
          </Match>
          <Match when={p.item.kind === "blink"}>
            <g class="eye">
              <path d="M8.2 9c1-1.7 2.3-2.5 3.8-2.5s2.8.8 3.8 2.5c-1 1.7-2.3 2.5-3.8 2.5S9.2 10.7 8.2 9z" />
              <circle class="pupil" cx="12" cy="9" r="1.2" fill="currentColor" stroke="none" />
            </g>
          </Match>
          <Match when={p.item.kind === "posture"}>
            <path class="up" d="M9.8 9.6 12 7.4l2.2 2.2M12 7.6v4" />
          </Match>
          <Match when={true}>
            <g class="place" transform="translate(8.4 5.4) scale(.3)"><g class="own"><Icon name={p.item.icon} /></g></g>
          </Match>
        </Switch>
        </g>
      </g>
    </svg>
  );
}

/** Keep in step with Surfaces.swift (`orb`, `orbStep`, `orbMargin`; the skeleton's window has a wider margin,
 *  so the chautari and the check are placed from the window's middle). */
const ORB = 60;
const STEP = 46;
/** The skeleton's chautari are bigger (52 px, the cursor countdown's): `skeletonStep` apart. */
const SKELETON_STEP = 60;
const MARGIN = 14;

export function CheckIn() {
  const [view, setView] = createSignal<CheckInView | null>(null);
  const [shown, setShown] = createSignal(0);
  const [closing, setClosing] = createSignal(false);
  const [done, setDone] = createSignal(false);

  listen<CheckInView | null>("check-in", (e) => {
    const v = e.payload;
    if (!v) return setClosing(true);
    setView(v);
    setClosing(false);
    setDone(false);
    setShown(shown() + 1);
  });
  // the tick plays out before the orb goes
  const finish = () => {
    if (!view()?.held || done()) return;
    setDone(true);
    setTimeout(() => void act("done"), 650);
  };
  const step = (v: CheckInView) => (v.look === "skeleton" ? SKELETON_STEP : STEP);
  const width = (v: CheckInView) => ORB + (v.items.length - 1) * step(v);

  return (
    <Show when={view()}>
      {(v) => (
        <Show when={shown()} keyed>{(_n: number) => (
          <main class="check-in" classList={{ closing: closing(), held: v().held, done: done(), skeleton: v().look === "skeleton" }}
                role="status" aria-label={v().items.map(spokenItem).join(t("checkIn.between"))}
                onClick={finish}>
            <span class="halo" style={{ left: `${MARGIN}px`, top: `${MARGIN}px`, width: `${width(v())}px`, height: `${ORB}px` }} />
            <Index each={v().items}>{(it, i) => (
              <span class="who" style={{ left: `calc(50% + ${(i - (v().items.length - 1) / 2) * step(v())}px)`, "--d": `${i * 0.22}s` }}>
                <Show when={v().look === "skeleton"}><span class="glow" /></Show>
                <Show when={done()} keyed fallback={<Actor item={it()} secs={v().secs} />}>
                  {(_d: boolean) => <Actor item={it()} secs={v().secs} done />}
                </Show>
              </span>
            )}</Index>
            <Show when={v().held && !done()}>
              <span class="check" style={{ left: `calc(50% + ${width(v()) / 2 - 14}px)`, top: `calc(50% + ${ORB / 2 - 14}px)` }}>
                <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4.6 8.3 2.3 2.3 4.6-5" /></svg>
              </span>
            </Show>
          </main>
        )}</Show>
      )}
    </Show>
  );
}
