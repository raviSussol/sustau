import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** ACC-3/4/5: macOS's display options, as the native layer reads them (`get_display`, then `display` on a change).
 *  WebKit has no `prefers-reduced-transparency`, so the page is told rather than asking CSS. */
export type Display = { reduceTransparency: boolean; increaseContrast: boolean; reduceMotion: boolean };

const NONE: Display = { reduceTransparency: false, increaseContrast: false, reduceMotion: false };
const CLASSES: [keyof Display, string][] = [["reduceTransparency", "rt"], ["increaseContrast", "ic"], ["reduceMotion", "rm"]];

export const [display, setDisplay] = createSignal<Display>(NONE);

/** `?display=rt,ic,rm` turns options on, for previews (scripts/preview/) without the system's settings. */
export function forced(search: string): Partial<Display> {
  const on = (new URLSearchParams(search).get("display") ?? "").split(",");
  return Object.fromEntries(CLASSES.filter(([, c]) => on.includes(c)).map(([k]) => [k, true]));
}

/** The options as classes on the page's root: `rt` nothing shows through, `ic` stronger text and edges, `rm` no
 *  movement (for previews; the system's Reduce Motion also reaches CSS as `prefers-reduced-motion`). */
export function apply(d: Display, root: HTMLElement = document.documentElement) {
  for (const [k, c] of CLASSES) root.classList.toggle(c, d[k]);
}

/** Follow the options for this page's lifetime: now, and whenever one changes while sustau runs (ACC-4 AC2). */
export function followDisplay(search = location.search) {
  const force = forced(search);
  const set = (d: Partial<Display> | null | undefined) => {
    const v = { ...NONE, ...(d ?? {}), ...force };
    setDisplay(v);
    apply(v);
  };
  set(null);
  invoke<Display>("get_display").then(set, () => {});
  return listen<Display>("display", (e) => set(e.payload));
}

/** BRK-2, ACC-4: the break screen's background. Under Reduce Transparency nothing may show through: dusk, whatever
 *  was chosen (Surfaces.swift `backdrop` does the same natively). */
export const shownBackground = (chosen: string, d: Display = display()) => (d.reduceTransparency ? "dusk" : chosen);
