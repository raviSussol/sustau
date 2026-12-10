import { createEffect, createSignal, For, on, Show } from "solid-js";
import { listen } from "@tauri-apps/api/event";
import { tickHand } from "../design/Dial";
import { Icon, Mark } from "../design/icons";
import { kick } from "../design/motion";
import { Roll } from "../design/Roll";
import { num, t } from "../lib/i18n";
import "./cursor.css";

/** `countdown` from the stage: seconds to the break; `run` changes with each new countdown. */
type Tick = { secs: number; total: number; run: number };

// ── Centre orb: the last seconds before a break (PRE-2). The chautari builds itself piece by piece, then ticks:
//   1. the base slides in from the left, the step from the right, the legs draw in;
//   2. the trunk shoots up, the canopy drops onto it, lands with a squash (the trunk gives, the shadow spreads) and
//      a few leaves fly off; the seconds appear inside the canopy;
//   3. it ticks like sustau's clock (Dial): twelve marks round the canopy and a hand that snaps one mark each
//      second; the digit rolls, the canopy beats, a ripple spreads and the tree sways and settles like a pendulum;
//   4. on the last second the canopy lifts off the trunk and glows, and leaves drift up out of it.
// No glass round it: just the skeleton on a clear window, its strokes haloed so it reads on any screen, and a warm
// glow behind the canopy that breathes with the seconds to draw the eye without covering the work.
const SPRING = "cubic-bezier(.2, 1.6, .4, 1)";
const R = 6;
const C = 2 * Math.PI * R;
/** Where the leaves fly: [angle, distance] in canopy units. */
const LEAVES: [number, number][] = [[-70, 9], [-25, 11], [20, 10], [65, 9], [115, 8], [160, 10], [205, 9], [250, 11]];
/** The clock's twelve marks round the canopy. */
const TICKS = Array.from({ length: 12 }, (_, i) => i * 30);
const DRIFT: [number, number][] = [[-50, 12], [-20, 14], [10, 13], [40, 12], [-35, 9], [25, 10]];

/** Ring and hand for second `secs` of `total`: one segment per second, full on the last one. */
const stepOf = (t: Tick) => Math.min(1, Math.max(0, (t.total - t.secs + 1) / Math.max(1, t.total)));

export function Orb() {
  const [tick, setTick] = createSignal<Tick>({ secs: 3, total: 3, run: 0 });
  listen<Tick>("countdown", (e) => setTick(e.payload));
  return (
    <main class="orb">
      <Show when={tick().run} keyed>{(_run: number) => <>
        <div class="ostage" classList={{ last: tick().secs <= 1 }}>
          <Show when={tick().secs} keyed>{(_n: number) => <span class="oglow" />}</Show>
          <OrbMark t={tick()} />
        </div>
        <p class="lbl">{t("cursor.timeForBreak")}</p>
      </>}</Show>
    </main>
  );
}

function Leaves(p: { list: [number, number][]; class: string }) {
  return (
    <g class={`o-leaves ${p.class}`}>
      <For each={p.list}>{([a, d], i) => (
        <path class={i() % 3 === 1 ? "teal" : ""} d="M12 8.1q.85.9 0 1.8q-.85-.9 0-1.8z"
              style={{ "--a": `${a}deg`, "--d": `${-d}px`, "animation-delay": `calc(var(--at) + ${i() * 0.025}s)` }} />
      )}</For>
    </g>
  );
}

function OrbMark(p: { t: Tick }) {
  let beat: SVGGElement | undefined;
  let hand: SVGGElement | undefined;
  let sway: SVGGElement | undefined;
  const step = () => stepOf(p.t);
  const last = () => p.t.secs <= 1;
  let swing = 1;
  const [shown, setShown] = createSignal({ n: Math.max(0, p.t.secs), prev: -1 });
  tickHand(() => p.t.secs, () => hand);
  createEffect(on(() => p.t.secs, (secs, prev) => {
    if (prev === undefined || secs === prev) return; // the first second is the entrance
    setShown({ n: Math.max(0, secs), prev: Math.max(0, prev) });
    kick(beat, (v) => `scale(${1 + v * 0.13})`, 0.3, 0.38);
    swing = -swing;
    kick(sway, (v) => `rotate(${swing * 6 * v}deg)`, 0.6, 0.3);
  }));
  return (
    <svg class="omark" classList={{ last: last() }} viewBox="-4 -6 32 32" fill="none" stroke="currentColor"
         stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <defs><clipPath id="o-win"><circle cx="12" cy="9" r="5.15" /></clipPath></defs>
      <ellipse class="o-shadow" cx="12" cy="23" rx="7.5" ry=".9" />
      <g ref={sway} class="o-sway">
        <g class="o-step1"><path d="M5 21.5h14" /></g>
        <g class="o-step2"><path d="M8 18.5h8" /></g>
        <path class="o-legs" d="M8 18.5l-1 3M16 18.5l1 3" pathLength="1" />
        <g class="o-trunk"><path class="o-stretch" d="M12 15v3.5" /></g>
        <g class="o-canopy"><g class="o-lift"><g ref={beat} class="o-beat">
          <Show when={p.t.secs !== p.t.total && p.t.secs} keyed>{(_n: number) => <circle class="o-ripple" cx="12" cy="9" r={R} />}</Show>
          <circle class="o-base" cx="12" cy="9" r={R} />
          <circle class="o-fill" cx="12" cy="9" r={R} stroke-dasharray={String(C)} stroke-dashoffset={String(C * (1 - step()))}
                  style={{ transition: `stroke-dashoffset .5s ${SPRING}` }} />
          <g class="o-digits" clip-path="url(#o-win)">
            <Show when={shown()} keyed>{(d) => (<>
              <Show when={d.prev >= 0}><text class="o-digit out" classList={{ two: d.prev >= 10 }} x="12" y="9">{num(d.prev)}</text></Show>
              <text class="o-digit" classList={{ in: d.prev >= 0, two: d.n >= 10 }} x="12" y="9">{num(d.n)}</text>
            </>)}</Show>
          </g>
          <g class="o-marks">
            <For each={TICKS}>{(a) => <rect x="11.78" y="1.25" width=".44" height=".8" rx=".22" transform={`rotate(${a} 12 9)`} />}</For>
          </g>
          <g ref={hand} class="o-hand"><rect x="11.7" y=".95" width=".6" height="1.6" rx=".3" /></g>
        </g></g></g>
      </g>
      <Leaves list={LEAVES} class="land" />
      <Show when={last()}><Leaves list={DRIFT} class="drift" /></Show>
    </svg>
  );
}

// ── Cursor countdown (PRE-2): the orb's skeleton in small by the pointer, its canopy filling a step a second
// with the seconds rolling inside it; no glass, the same halo and breathing glow
export function Countdown() {
  const [t, setT] = createSignal<Tick>({ secs: 5, total: 5, run: 0 });
  listen<Tick>("countdown", (e) => setT(e.payload));
  return (
    <main class="countdown" classList={{ last: t().secs <= 1 }}>
      <Show when={t().secs} keyed>{(_n: number) => <span class="cglow" />}</Show>
      <span class="cmark"><Mark progress={stepOf(t())} /><span class="cnum"><Roll text={num(Math.max(0, t().secs))} /></span></span>
    </main>
  );
}

export function Hugger() {
  const [h, setH] = createSignal({ icon: "mark", text: "" });
  listen<{ icon: string; text: string }>("pill", (e) => setH(e.payload));
  return <main class="hugger"><Icon name={h().icon} /><span>{h().text}</span></main>;
}
