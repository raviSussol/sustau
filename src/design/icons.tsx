import { JSX, Match, Switch } from "solid-js";

/** The sustau mark: chautari (a tree's round canopy over the resting platform). The canopy is the timer ring. */
export const RING = 2 * Math.PI * 6;
export function Mark(p: { progress?: number; intro?: boolean; class?: string }) {
  const clamped = () => Math.min(1, Math.max(0, p.progress ?? 0));
  const off = () => (p.progress === undefined ? undefined : String(RING * (1 - clamped())));
  return (
    <svg class={`mark ${p.intro ? "intro" : ""} ${p.class ?? ""}`} viewBox="0 0 24 24" fill="none"
         stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <circle class="base" cx="12" cy="9" r="6" />
      <circle class="fill" cx="12" cy="9" r="6" stroke-dasharray={String(RING)} stroke-dashoffset={off()} />
      <path class="trunk" d="M12 15v3.5" />
      <path class="plat" d="M8 18.5h8M5 21.5h14" />
      <path class="plat" d="M8 18.5l-1 3M16 18.5l1 3" />
    </svg>
  );
}

/** Gear with square teeth, generated so it stays crisp at any size. */
function gear(teeth = 8, ro = 9.3, ri = 7.1): string {
  const pts: string[] = [];
  const step = (Math.PI * 2) / teeth;
  for (let i = 0; i < teeth; i++) {
    const a = i * step;
    for (const [r, da] of [[ri, -0.5], [ro, -0.28], [ro, 0.28], [ri, 0.5]] as const) {
      const t = a + da * step;
      pts.push(`${(12 + r * Math.cos(t)).toFixed(2)} ${(12 + r * Math.sin(t)).toFixed(2)}`);
    }
  }
  return `M${pts.join("L")}Z`;
}
const GEAR = gear();

const P: Record<string, () => JSX.Element> = {
  cup: () => <path d="M4 9h12v5a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zM16 10.5h1.5a2.5 2.5 0 0 1 0 5H16M8 3.5c0 1.5 1.5 1.5 1.5 3M12 3.5c0 1.5 1.5 1.5 1.5 3" />,
  alarm: () => <><circle cx="12" cy="13" r="7.5" /><path d="M12 9.5V13l2.5 1.6M4.5 4.5 2.8 6.2M19.5 4.5l1.7 1.7" /></>,
  pause: () => <><circle cx="12" cy="12" r="9" /><path d="M10 9v6M14 9v6" /></>,
  note: () => <><path d="M9 17.5V6l10-2.5v11.5" /><circle cx="6.5" cy="17.5" r="2.5" /><circle cx="16.5" cy="15" r="2.5" /></>,
  play: () => <><circle cx="12" cy="12" r="9" /><path d="M10.5 8.8v6.4l5-3.2z" /></>,
  gear: () => <><path d={GEAR} /><circle cx="12" cy="12" r="3" /></>,
  power: () => <path d="M12 3.5v7.5M7.2 6.6a7.5 7.5 0 1 0 9.6 0" />,
  moon: () => <path d="M19.5 14.5A8 8 0 1 1 9.5 4.5a6.3 6.3 0 0 0 10 10z" />,
  eye: () => <><path d="M2.5 12s3.5-6.5 9.5-6.5 9.5 6.5 9.5 6.5-3.5 6.5-9.5 6.5S2.5 12 2.5 12z" /><circle cx="12" cy="12" r="2.8" /></>,
  bell: () => <path d="M6 16v-5a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5a2 2 0 0 0 4 0" />,
  monitor: () => <><rect x="3" y="4" width="18" height="12" rx="2.2" /><path d="M9 20h6M12 16v4" /></>,
  shield: () => <path d="M12 3l7.5 3v5.5c0 4.5-3.2 8-7.5 9.5-4.3-1.5-7.5-5-7.5-9.5V6z" />,
  sliders: () => <><path d="M4 7h10M18 7h2M4 17h4M12 17h8" /><circle cx="16" cy="7" r="2" /><circle cx="10" cy="17" r="2" /></>,
  info: () => <><circle cx="12" cy="12" r="9" /><path d="M12 11v5.5M12 7.6v.2" /></>,
  sparkle: () => <path d="M11 3.5l1.8 5.2 5.2 1.8-5.2 1.8L11 17.5l-1.8-5.2L4 10.5l5.2-1.8zM18.5 15.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z" />,
  chevron: () => <path d="M9.5 6.5 15 12l-5.5 5.5" />,
  lock: () => <><rect x="5" y="11" width="14" height="9.5" rx="2.5" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></>,
  clock: () => <><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3.2 2" /></>,
  check: () => <><circle cx="12" cy="12" r="9" /><path d="m8.2 12.3 2.6 2.6 5-5.4" /></>,
  mic: () => <><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" /></>,
  sun: () => <><circle cx="12" cy="12" r="4" /><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4" /></>,
  stop: () => <><circle cx="12" cy="12" r="8.5" /><path d="M6 6l12 12" /></>,
  plus: () => <path d="M12 5v14M5 12h14" />,
  x: () => <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />,
  // your break types (TYP-1): cup, moon and sun above, and these
  fork: () => <path d="M7 3v6a2.5 2.5 0 0 0 5 0V3M9.5 3v18M17 21V3c-1.9 1.2-3 3.6-3 6.8V13h3" />,
  walk: () => <><circle cx="13.5" cy="4.5" r="1.8" /><path d="M12.8 8.2 10.5 13l3 2.6.9 5.4M10.5 13l-2.4 7.5M12.8 8.2l3.2 3.1 2.6.6M12.8 8.2 9.4 9.6 7.6 12.6" /></>,
  door: () => <><path d="M4 21h16M6.5 21V4.6A1.6 1.6 0 0 1 8.1 3h7.8a1.6 1.6 0 0 1 1.6 1.6V21" /><path d="M14.3 11.6v1.6" /></>,
  book: () => <path d="M12 6.6C10 5 7 4.5 3.5 5v13.2c3.5-.5 6.5 0 8.5 1.6 2-1.6 5-2.1 8.5-1.6V5C17 4.5 14 5 12 6.6zM12 6.6v13.2" />,
  trash: () => <path d="M4.5 6.5h15M9.5 6.5V4.8c0-.7.6-1.3 1.3-1.3h2.4c.7 0 1.3.6 1.3 1.3v1.7M6.5 6.5l.9 12.3c.1 1 .9 1.7 1.9 1.7h5.4c1 0 1.8-.7 1.9-1.7l.9-12.3M10 10.5v6M14 10.5v6" />,
  // your own check-ins (CHK-2): eye, walk, leaf, sun, cup, book, bell, moon above, and this
  drop: () => <path d="M12 3.5c3.6 4.3 6 7.6 6 10.6a6 6 0 0 1-12 0c0-3 2.4-6.3 6-10.6z" />,
  leaf: () => <path d="M5 19.5C5 11 10 5.5 19.5 4.5c0 9.5-5.5 15-14 15zM5 19.5l7.5-7.5" />,
  // BRK-13: the battery beside the break screen's clock; the level is the number beside it, so no fill
  battery: () => <><rect x="2.5" y="7" width="17" height="10" rx="2.6" /><path d="M22 10.5v3" /></>,
  "battery-charging": () => <><rect x="2.5" y="7" width="17" height="10" rx="2.6" /><path d="M22 10.5v3M12 9.2l-2.6 3.2h3.2L10 15.6" /></>,
};

/** The icons a break type can have, in the order the editor offers them (`settings::ICONS`). */
export const TYPE_ICONS = ["cup", "fork", "walk", "door", "moon", "book", "leaf", "sun"];

/** The icons your own check-ins can have, in the order the editor offers them (`settings::CHECK_IN_ICONS`). */
export const CHECK_IN_ICONS = ["drop", "eye", "walk", "leaf", "sun", "cup", "book", "bell", "moon"];

export function Icon(p: { name: string; progress?: number; intro?: boolean; class?: string }) {
  return (
    <Switch fallback={<Mark progress={p.progress} intro={p.intro} class={`icon ${p.class ?? ""}`} />}>
      <Match when={P[p.name]}>
        <svg class={`icon ${p.class ?? ""}`} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"
             stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{P[p.name]()}</svg>
      </Match>
    </Switch>
  );
}
