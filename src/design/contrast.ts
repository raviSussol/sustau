// ACC-6: colour contrast as WCAG 2.2 defines it, and the design tokens read from tokens.css, so the check in
// contrast.test.ts runs on the colours the app really uses.

export type RGBA = [number, number, number, number];
export type RGB = [number, number, number];

/** `#7dd3c0`, `#fff`, `rgb(…)` or `rgba(…)` → [r, g, b, a]. */
export function parseColour(text: string): RGBA | null {
  const t = text.trim();
  const hex = t.match(/^#([0-9a-f]{3}|[0-9a-f]{6})$/i);
  if (hex) {
    const h = hex[1].length === 3 ? [...hex[1]].map((c) => c + c).join("") : hex[1];
    return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)).concat(1) as RGBA;
  }
  const fn = t.match(/^rgba?\(([^)]+)\)$/);
  if (!fn) return null;
  const n = fn[1].split(/[\s,/]+/).filter(Boolean).map(Number);
  return [n[0], n[1], n[2], n[3] ?? 1];
}

/** A colour painted over an opaque one. */
export const over = ([r, g, b, a]: RGBA, bg: RGB): RGB => [r * a + bg[0] * (1 - a), g * a + bg[1] * (1 - a), b * a + bg[2] * (1 - a)];

const channel = (c: number) => { const s = c / 255; return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; };
export const luminance = ([r, g, b]: RGB) => 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);

/** WCAG contrast ratio of a (possibly translucent) colour on an opaque surface, 1–21. */
export function contrast(fg: RGBA, bg: RGB): number {
  const [a, b] = [luminance(over(fg, bg)), luminance(bg)];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/** The custom properties set by the rule whose selector is exactly `selector` (`:root`, `html.ic`), as text. */
export function tokens(css: string, selector: string): Record<string, string> {
  const out: Record<string, string> = {};
  const esc = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  for (const block of css.matchAll(new RegExp(`(?:^|\\n)${esc}\\s*\\{([^}]*)\\}`, "g"))) {
    for (const m of block[1].matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  }
  return out;
}

/** A token's colour, following `var(--x)` references. */
export function colour(t: Record<string, string>, name: string): RGBA {
  let v = t[name];
  for (let i = 0; v?.startsWith("var("); i++) v = t[v.slice(4, -1).trim()];
  const c = v ? parseColour(v) : null;
  if (!c) throw new Error(`${name} isn't a colour: ${t[name]}`);
  return c;
}
