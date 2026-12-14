import { expect, test } from "vitest";
import { render, screen } from "@solidjs/testing-library";
import { emit, previewAnswers } from "../test/tauri";
import { Window } from "./Window";
import { Panel } from "./Panel";
import { Toast } from "./Toast";
import { Overlay } from "./Overlay";

const flush = (ms = 0) => new Promise((r) => setTimeout(r, ms));
const ROLES = ["button", "switch", "textbox", "spinbutton", "slider", "combobox", "group", "timer"] as const;

/** Every control on screen that VoiceOver would reach without a name. */
function unnamed(): string[] {
  const out: string[] = [];
  for (const role of ROLES) {
    for (const el of screen.queryAllByRole(role)) {
      if (!screen.queryAllByRole(role, { name: /\S/ }).includes(el)) out.push(`${role}: ${el.outerHTML.slice(0, 140)}`);
    }
  }
  for (const el of document.querySelectorAll<HTMLElement>("[tabindex='0']:not(button):not(input)")) {
    if (!el.getAttribute("aria-label") && !el.textContent?.trim()) out.push(`focusable: ${el.outerHTML.slice(0, 140)}`);
  }
  return out;
}

const PAGES = ["today", "week", "general", "breaks", "alerts", "screen", "sounds", "check-ins", "smart", "discipline", "data", "about"];

/// Checks ACC-1 AC1 (VoiceOver itself is a hand check).
test.each(PAGES)("every control on the %s page has a spoken name", async (page) => {
  await previewAnswers();
  (window as any).__SUSTAU_PAGE__ = page;
  render(() => <Window />);
  await flush(20);
  expect(unnamed()).toEqual([]);
});

/// Checks ACC-1 AC1.
test("every control in the panel, the toasts and the break screen has a spoken name", async () => {
  await previewAnswers();
  const p = render(() => <Panel />);
  await flush(20);
  expect(unnamed()).toEqual([]);
  p.unmount();
  const t = render(() => <Toast />);
  await flush();
  for (const kind of [
    { kind: "heads-up", next: "short", length: 20, secs: 42, total: 60, canSnooze: true, canSkip: true, preview: false },
    { kind: "welcome", awaySecs: 262, long: false, undoSecs: 20, preview: false },
    { kind: "ready", id: "lunch", name: "Lunch", icon: "fork", preview: false },
  ]) {
    emit("toast", kind);
    await flush();
    expect(unnamed()).toEqual([]);
  }
  t.unmount();
  (window as any).__MOCK__ = undefined;
  emit("break", null);
  render(() => <Overlay />);
  emit("break", { view: { kind: "short", secs: 20, skipIn: 5, canSnooze: true, own: null, messages: null, message: 0, seed: 0, lockButton: true,
                          escEsc: "skip", background: "frosted", preview: false },
                  progress: { elapsed: 2, secs: 20, skipIn: 3, canEnd: false, overtime: false } });
  await flush();
  expect(unnamed()).toEqual([]);
});

const SHEETS: [string, string][] = [["breaks", ".types .trow"], ["check-ins", ".types li:nth-child(3) .trow"], ["sounds", ".choice.mine .edit"]];

/// Checks ACC-1 AC1.
test.each(SHEETS)("every control in the %s page's sheet has a spoken name", async (page, opener) => {
  await previewAnswers();
  (window as any).__SUSTAU_PAGE__ = page;
  render(() => <Window />);
  await flush(20);
  document.querySelector<HTMLElement>(opener)!.click();
  await flush(20);
  expect(screen.getByRole("dialog")).toBeTruthy();
  expect(unnamed()).toEqual([]);
});
