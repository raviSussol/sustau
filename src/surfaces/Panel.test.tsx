import { expect, test } from "vitest";
import { render } from "@solidjs/testing-library";
import { calls, emit, previewAnswers } from "../test/tauri";
import { Panel } from "./Panel";

const flush = (ms = 0) => new Promise((r) => setTimeout(r, ms));
const key = (k: string, more: KeyboardEventInit = {}) =>
  (document.activeElement ?? window).dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...more }));
const focused = () => (document.activeElement as HTMLElement | null)?.dataset.nav;

async function openPanel(payload: object = {}) {
  await previewAnswers();
  render(() => <Panel />);
  await flush(10);
  emit("panel-open", payload);
  await flush(10);
}

/// Checks ACC-2 AC1 (WebKit and VoiceOver themselves are a hand check).
test("Tab moves the panel's focus through every control in reading order, and round", async () => {
  await openPanel();
  expect(focused()).toBe("break");
  const order: (string | undefined)[] = [];
  for (let i = 0; i < 9; i++) { key("Tab"); order.push(focused()); }
  expect(order).toEqual(["long", "snooze", "pause", "settings", "quit", "today", "week", "smart", "break"]);
  key("Tab", { shiftKey: true });
  expect(focused()).toBe("smart");
});

/// Checks ACC-2 AC1.
test("Return and Space press the focused control", async () => {
  await openPanel();
  key("Tab");
  key("Enter");
  expect(calls("panel_action").at(-1)).toEqual({ action: "long" });
  key("Tab", { shiftKey: true });
  key("Tab", { shiftKey: true }); // smart
  key(" ");
  expect(calls("panel_action").at(-1)).toEqual({ action: "smart" });
});

/// Checks ACC-2 AC2.
test("Esc closes an open row with focus back on its tile, then closes the panel", async () => {
  await openPanel();
  key("Tab"); key("Tab"); // snooze
  key("Enter");
  await flush();
  expect(focused()).toBe("snooze5");
  key("Escape");
  expect(focused()).toBe("snooze");
  expect(calls("panel_action")).toEqual([]);
  key("Escape");
  expect(calls("panel_action").at(-1)).toEqual({ action: "close" });
});

/// Checks ACC-2 AC1.
test("every part of a custom break can be reached and used from the keyboard", async () => {
  await openPanel({ custom: true });
  await flush();
  const order: (string | undefined)[] = [];
  for (let i = 0; i < 4; i++) { key("Tab"); order.push(focused()); }
  expect(order.slice(0, 3)).toEqual(["unit:60", "unit:3600", "custom-start"]);
  while (focused() !== "unit:3600") key("Tab");
  key("Enter");
  expect(document.querySelector("[data-nav='unit:3600']")!.getAttribute("aria-pressed")).toBe("true");
});
