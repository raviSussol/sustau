import { expect, test } from "vitest";
import tokensCss from "./tokens.css?raw";
import componentsCss from "./components.css?raw";
import toastCss from "../surfaces/toast.css?raw";
import panelCss from "../surfaces/panel.css?raw";
import overlayCss from "../surfaces/overlay.css?raw";
import cursorCss from "../surfaces/cursor.css?raw";
import { colour, contrast, over, parseColour, type RGB, type RGBA, tokens } from "./contrast";

// ACC-6: every text and control colour in the tokens against the lightest surface it sits on. Text 4.5:1; icons and
// control colours 3:1 (WCAG 2.2 AA: 1.4.3, 1.4.11). A button identified by its text needs no edge of its own.

const root = tokens(tokensCss, ":root");
const ic = { ...root, ...tokens(tokensCss, "html.ic") };
const W = (a: number): RGBA => [255, 255, 255, a];
const rgb = (c: RGBA): RGB => [c[0], c[1], c[2]];

const WINDOW: RGB = [20, 24, 44]; // window.css: #14182c
const SOLID = rgb(colour(root, "--solid"));
/** The glass at its lightest, over a white window, dark appearance (specs/design/native-macos.md, measured): macOS
 *  26's glass 127, the `.menu` material before it 123; the break screen's `.fullScreenUI` 162. */
const GLASS: RGB = [127, 127, 127];
const FROSTED: RGB = [162, 165, 164];

/** The colour in the first `pattern(rgba(…))` of the rule for `selector` in a stylesheet. */
function paint(css: string, selector: string, pattern: string): RGBA {
  const at = css.indexOf(`${selector} {`);
  const m = css.slice(at).match(new RegExp(`${pattern}\\((?:[^()]*?)(rgba\\([^)]*\\))`));
  const c = at >= 0 && m ? parseColour(m[1]) : null;
  if (!c) throw new Error(`no ${pattern} colour for ${selector}`);
  return c;
}
/** A rule's plain `background: rgba(…)`. */
const fill = (css: string, selector: string): RGBA =>
  parseColour(css.match(new RegExp(`(?:^|\\n)${selector.replace(/\./g, "\\.")} \\{[^}]*background: (rgba\\([^)]*\\))`))![1])!;
/** A tint as the page paints it: its dark layer, and its teal glow at the strength it has where text sits (the
 *  glow fades from the top-left corner: about .65 of it under the toast's eyebrow, .62 under the panel's header). */
const tint = (css: string, sel: string) => ({ dark: paint(css, sel, "linear-gradient"), glow: paint(css, sel, "radial-gradient") });
const TOAST = tint(toastCss, ".toast");
const PANEL = tint(panelCss, ".panel");
const glowAt = (t: ReturnType<typeof tint>, k: number, base: RGB) => over([t.glow[0], t.glow[1], t.glow[2], t.glow[3] * k], over(t.dark, base));
const VEIL = paint(overlayCss, 'html[data-bg="frosted"] .overlay, html[data-bg="wallpaper"] .overlay', "linear-gradient");
const PILL = fill(cursorCss, ".hugger");
const toastTint = (base: RGB) => glowAt(TOAST, 0.65, base);
const panelTint = (base: RGB) => glowAt(PANEL, 0.62, base);

const PANEL_MID = over(PANEL.dark, SOLID);
const TILE = fill(panelCss, ".tile");
const TILE_SEL = fill(panelCss, ".tile.sel");
const TILE_OPEN = fill(panelCss, ".tile.open");
const ALL_TEXT = ["--ink", "--ink-2", "--ink-3", "--accent", "--marigold"];
/** A tile's label and hint; its icon is a mark (3:1). */
const TILE_TEXT = ["--ink", "--ink-3"];
/** Icons, the toggle, the focus ring, the timer ring, the overtime count; rose and violet only colour tile icons,
 *  which sit on squares of their own (TONES). */
const MARKS = ["--accent", "--marigold"];

/** Every surface where it's lightest, with the text colours drawn there: the opaque ones, and the glass over a
 *  white window (measured, specs/design/native-macos.md). */
const SURFACES: { name: string; bg: RGB; text: string[]; edges?: boolean }[] = [
  { name: "the window", bg: WINDOW, text: ALL_TEXT, edges: true },
  { name: "the window's sidebar", bg: over(W(0.035), WINDOW), text: ALL_TEXT, edges: true },
  { name: "a card", bg: over(W(0.045), WINDOW), text: ALL_TEXT, edges: true },
  { name: "a sheet", bg: [27, 32, 56], text: ALL_TEXT, edges: true },
  { name: "the selected sidebar row", bg: over(W(0.11), WINDOW), text: ["--ink", "--marigold"] },
  // the clock and message at the top, the overtime count; the wordmark is decorative
  { name: "the dusk break screen's lightest corner", bg: over([53, 112, 138, 0.55], rgb(colour(root, "--dusk-1"))),
    text: ["--ink", "--ink-2", "--marigold"] },
  // Reduce Transparency: the tint over --solid; the eyebrow and the panel's header sit in the teal corner
  { name: "an opaque toast's header", bg: toastTint(SOLID), text: ["--ink", "--ink-2", "--marigold", "--accent"] },
  { name: "an opaque panel's header", bg: panelTint(SOLID), text: ALL_TEXT },
  { name: "a selected tile on an opaque panel", bg: over(TILE_SEL, PANEL_MID), text: TILE_TEXT },
  // the glass over a white window (ACC-6's lightest), dark appearance
  { name: "the toast's header on glass over white", bg: toastTint(GLASS), text: ["--ink", "--ink-2"] },
  { name: "the toast on glass over white", bg: over(TOAST.dark, GLASS), text: ["--ink", "--ink-2", "--marigold", "--accent"] },
  { name: "the panel's header on glass over white", bg: panelTint(GLASS), text: ALL_TEXT },
  { name: "a tile on glass over white", bg: over(TILE, over(PANEL.dark, GLASS)), text: TILE_TEXT },
  { name: "a selected tile on glass over white", bg: over(TILE_SEL, over(PANEL.dark, GLASS)), text: TILE_TEXT },
  { name: "an open tile on glass over white", bg: over(TILE_OPEN, over(PANEL.dark, GLASS)), text: TILE_TEXT },
  { name: "a cursor pill on glass over white", bg: over(PILL, GLASS), text: ["--ink"] },
  // the overtime count is marigold but large (100 px): MARKS checks it at 3:1
  { name: "the frosted break screen over white", bg: over(VEIL, FROSTED), text: ["--ink", "--ink-2"] },
];

/** A tile's icon sits on a square of its own colour over a dark base (panel.css `.tile .ic`, `.tone-* .ic`). */
const SQUARE_BASE = parseColour(panelCss.match(/\n\.tile \.ic \{[^}]*background-color: (rgba\([^)]*\))/)![1])!;
const TONES = ["marigold", "teal", "violet", "rose"].map((tone) => ({
  mark: tone === "teal" ? "--accent" : `--${tone}`,
  square: paint(panelCss, `.tone-${tone} .ic`, "linear-gradient"),
}));
const TILE_BACKS: [string, RGB][] = [
  ["an opaque panel", over(TILE_OPEN, PANEL_MID)],
  ["glass over white", over(TILE_OPEN, over(PANEL.dark, GLASS))],
];

function failures(t: Record<string, string>, pick: (s: (typeof SURFACES)[number]) => string[], min: number) {
  const out: string[] = [];
  for (const s of SURFACES) {
    for (const n of pick(s)) {
      const r = contrast(colour(t, n), s.bg);
      if (r < min) out.push(`${n} on ${s.name}: ${r.toFixed(2)}:1`);
    }
  }
  return out;
}

/// Proves ACC-6 AC1.
test("every text and control colour is readable on the lightest surface it sits on", () => {
  expect(failures(root, (s) => s.text, 4.5)).toEqual([]);
  expect(failures(root, () => MARKS, 3)).toEqual([]);
  const icons = TILE_BACKS.flatMap(([where, back]) => TONES.map(({ mark, square }) => {
    const r = contrast(colour(root, mark), over(square, over(SQUARE_BASE, back)));
    return r < 3 ? [`${mark} tile icon on ${where}: ${r.toFixed(2)}:1`] : [];
  })).flat();
  expect(icons).toEqual([]);
});

/// Proves ACC-5 AC1.
test("with Increase Contrast, secondary text is at full strength and every control and card has a visible edge", () => {
  for (const n of ["--ink-2", "--ink-3"]) expect(colour(ic, n)).toEqual(colour(ic, "--ink"));
  expect(failures(ic, () => ["--edge"], 3)).toEqual([]);
  expect(failures(ic, (s) => (s.edges ? ["--line"] : []), 3)).toEqual([]);
  expect(failures(ic, (s) => s.text, 4.5)).toEqual([]);
  // the edge is drawn on every kind of control and card, and focus rings thicken
  const rule = componentsCss.match(/html\.ic :is\(([^)]*)\) \{ outline: 1px solid var\(--edge\)/);
  expect(rule?.[1].split(",").map((s) => s.trim())).toEqual(
    expect.arrayContaining(["button", ".card", ".tile", ".choice", ".seg", ".stepper", ".toggle", "input", "select"]));
  expect(componentsCss).toMatch(/html\.ic :is\([^)]*\):focus-visible \{ outline: 3px solid var\(--accent\)/);
});
