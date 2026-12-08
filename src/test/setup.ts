import { afterEach } from "vitest";
import { cleanup } from "@solidjs/testing-library";
import { installTauri, resetTauri } from "./tauri";

installTauri();
// jsdom has no layout or media queries: give matchMedia a "no preference" answer
window.matchMedia ??= ((q: string) => ({ matches: false, media: q, addEventListener() {}, removeEventListener() {} })) as any;
Element.prototype.getAnimations ??= () => [];
(globalThis as any).ResizeObserver ??= class { observe() {} unobserve() {} disconnect() {} };
(Element.prototype as any).animate ??= () => ({ cancel() {}, finished: Promise.resolve() });
afterEach(() => { cleanup(); resetTauri(); });
