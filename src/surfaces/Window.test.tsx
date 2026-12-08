import { expect, test } from "vitest";
import { render } from "@solidjs/testing-library";
import { calls, emit, previewAnswers } from "../test/tauri";
import { Window } from "./Window";

const flush = (ms = 0) => new Promise((r) => setTimeout(r, ms));
const key = (k: string, more: KeyboardEventInit = {}) =>
  (document.activeElement ?? window).dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...more }));
const dialog = () => document.querySelector("[role='alertdialog']");

/// Proves APP-12 AC6.
test("⌘Q in the window asks in a sheet with Cancel focused; Esc keeps sustau running, ⌘Q again quits", async () => {
  await previewAnswers();
  render(() => <Window />);
  await flush(10);
  emit("ask-quit", null); // the app menu's Quit, as Rust sends it
  await flush();
  expect(dialog()?.textContent).toContain("Quit sustau?");
  expect(document.activeElement?.textContent).toBe("Cancel");
  key("Escape");
  await flush();
  expect(dialog()).toBeNull();
  emit("ask-quit", null);
  await flush();
  (document.activeElement as HTMLElement).click(); // Return on Cancel
  await flush();
  expect(dialog()).toBeNull();
  expect(calls("panel_action")).toEqual([]);
  emit("ask-quit", null);
  await flush();
  emit("ask-quit", null); // ⌘Q again
  expect(calls("panel_action")).toEqual([{ action: "quit-now" }]);
});
