import { createEffect, For, type JSX, on } from "solid-js";
import { springTo } from "./motion";

// sustau's ticking clock (PRE-1, and every countdown): twelve short marks round the edge and a hand that snaps
// one mark clockwise each second, on a quick, bouncy spring that overshoots and settles, and keeps going round
// however long the count lasts. It ticks whenever `secs` changes, so it stops while the count stops. The hand is
// a bright mark on the rim, ticking round what sits in the middle: the chautari (or a break's own icon). The
// stage plays a tick and tock with it (SND-7).
// Drawn on a 40-unit face that fills its box. No motion with Reduce Motion.

const C = 20;
const MARKS = Array.from({ length: 12 }, (_, i) => i * 30);
/** One mark a second, clockwise like a clock's second hand. */
const STEP = 30;

/** Count the ticks of `secs` and spring `el` round one mark for each. */
export function tickHand(secs: () => number, el: () => Element | undefined) {
  let n = 0;
  createEffect(on(secs, (s, prev) => {
    // the first value is where it starts, and 0 is the toast's "not told yet": neither is a tick
    if (prev === undefined || prev === 0 || s === prev) return;
    n += 1;
    springTo(el(), (v) => `rotate(${v}deg)`, (n - 1) * STEP, n * STEP, 0.15, 0.45);
  }));
}

export function Dial(p: { secs: number; centre: JSX.Element; class?: string }) {
  let hand: SVGGElement | undefined;
  tickHand(() => p.secs, () => hand);
  return (
    <span class={`dial ${p.class ?? ""}`}>
      <svg class="face" viewBox="0 0 40 40" aria-hidden="true">
        <For each={MARKS}>{(a) => <rect class="m" x={C - 0.8} y="2.2" width="1.6" height="2.6" rx=".8" transform={`rotate(${a} ${C} ${C})`} />}</For>
        <g ref={hand} class="hand"><rect x={C - 1.2} y="1.2" width="2.4" height="5.4" rx="1.2" /></g>
      </svg>
      <span class="centre">{p.centre}</span>
    </span>
  );
}
