import { expect, test } from "vitest";
import { render } from "@solidjs/testing-library";
import { answers, calls, emit, previewAnswers } from "../test/tauri";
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

/// Proves APP-12 AC1.
test("Quit asks first, with Cancel focused; Esc and Cancel keep sustau running, ⌘Q again quits", async () => {
  await openPanel();
  key("q", { metaKey: true });
  await flush();
  expect(document.querySelector("[role='alertdialog']")?.textContent).toContain("Quit sustau?");
  expect(focused()).toBe("quit-cancel");
  key("b"); // the tiles' letters do nothing here
  key("Escape");
  await flush();
  expect(document.querySelector("[role='alertdialog']")).toBeNull();
  expect(focused()).toBe("quit");
  key("Enter"); // the footer's Quit asks again
  await flush();
  key("Enter"); // Return on Cancel
  await flush();
  expect(document.querySelector("[role='alertdialog']")).toBeNull();
  expect(calls("panel_action")).toEqual([]);
  key("q", { metaKey: true });
  await flush();
  key("q", { metaKey: true });
  expect(calls("panel_action")).toEqual([{ action: "quit-now" }]);
});

/// Proves APP-12 AC2.
test("the menu's Quit opens the panel on the question", async () => {
  await openPanel({ quit: true });
  await flush();
  expect(focused()).toBe("quit-cancel");
  key("Tab");
  expect(focused()).toBe("quit-now");
  key("Enter");
  expect(calls("panel_action")).toEqual([{ action: "quit-now" }]);
});

/// Proves APP-12 AC3.
test("with Ask before quitting off, Quit quits at once", async () => {
  await previewAnswers();
  const base = answers.get_settings as object;
  answers.get_settings = { ...base, askBeforeQuit: false };
  render(() => <Panel />);
  await flush(10);
  emit("panel-open", {});
  await flush(10);
  key("q", { metaKey: true });
  expect(calls("panel_action")).toEqual([{ action: "quit-now" }]);
  expect(document.querySelector("[role='alertdialog']")).toBeNull();
});

/// Proves DSC-3 AC3.
test("in Strict the Snooze row says why and offers the strictness, not the limit", async () => {
  await previewAnswers();
  const why = "Strict mode: breaks can't be snoozed";
  answers.get_settings = { ...(answers.get_settings as object), strictness: "strict" };
  render(() => <Panel />);
  await flush(10);
  emit("panel-open", {});
  emit("status", { phase: "working", next: 278, nextLong: false, held: null, paused: 0, breakLeft: null, snoozesLeft: 0, snoozeOut: why,
                   worked: 2820, breaks: 3, interval: 1200, breakFor: 20, longFor: 300 });
  await flush(10);
  const tile = document.querySelector<HTMLElement>("[data-nav=snooze]")!;
  expect(tile.textContent).toContain("not in Strict");
  tile.click();
  await flush();
  expect(document.querySelector(".subs .why")?.textContent).toBe(why);
  expect(document.querySelector("[data-nav=snooze5]")).toBeNull();
  const link = document.querySelector<HTMLElement>("[data-nav=discipline]")!;
  expect(link.textContent).toBe("Change strictness");
  link.click();
  expect(calls("panel_action").at(-1)).toEqual({ action: "discipline" });
});
