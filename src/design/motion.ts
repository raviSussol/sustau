// Springs for the ticking surfaces (PRE-1, PRE-2): a damped spring sampled into keyframes, so a hand can jump,
// overshoot and settle the way a real one does. `response` is the period in seconds and `damping` the damping
// fraction (1 = no overshoot, lower = more wobble).

/** Reduce Motion: the system's (`prefers-reduced-motion`), or forced on for a preview (`html.rm`, src/lib/display.ts). */
export const reducedMotion = () =>
  document.documentElement.classList.contains("rm") || matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Progress 0 → 1 of a damped spring, sampled until it settles; `ms` is how long that takes. */
export function springCurve(response: number, damping: number): { x: number[]; ms: number } {
  const w0 = (2 * Math.PI) / response;
  const z = Math.min(damping, 0.999);
  const wd = w0 * Math.sqrt(1 - z * z);
  const ms = Math.min(1600, Math.max(200, (-Math.log(0.004) / (z * w0)) * 1000));
  const n = Math.max(12, Math.round(ms / 16));
  const x: number[] = [];
  for (let i = 0; i <= n; i++) {
    const t = (i / n) * (ms / 1000);
    x.push(1 - Math.exp(-z * w0 * t) * (Math.cos(wd * t) + ((z * w0) / wd) * Math.sin(wd * t)));
  }
  x[n] = 1;
  return { x, ms };
}

/** Spring `el` from `from` to `to`; `make(v)` gives the transform for a value. Without motion it just jumps. */
export function springTo(el: Element | undefined, make: (v: number) => string, from: number, to: number,
                         response = 0.35, damping = 0.6) {
  if (!el) return;
  const st = (el as HTMLElement | SVGElement).style;
  for (const a of el.getAnimations()) a.cancel();
  st.transform = make(to);
  if (from === to || reducedMotion()) return;
  const { x, ms } = springCurve(response, damping);
  el.animate(x.map((k) => ({ transform: make(from + (to - from) * k) })), { duration: ms, easing: "linear" });
}

/** A kick that springs back to rest: `make(0)` is rest, `make(1)` the kick. */
export function kick(el: Element | undefined, make: (v: number) => string, response = 0.45, damping = 0.4) {
  springTo(el, make, 1, 0, response, damping);
}
