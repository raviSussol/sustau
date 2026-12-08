import { expect, test } from "vitest";
import { render, screen } from "@solidjs/testing-library";
import { calls, emit } from "../test/tauri";
import { Toast, toastWords } from "./Toast";

const flush = () => new Promise((r) => setTimeout(r, 0));
const HEADS_UP = { kind: "heads-up", next: "short", length: 20, secs: 60, total: 60, canSnooze: true, canSkip: true, preview: false } as const;

/// Proves ACC-1 AC2.
test("a toast's heading and title are announced when it appears, without moving focus", async () => {
  render(() => <Toast />);
  await flush();
  const before = document.activeElement;
  emit("toast", HEADS_UP);
  await flush();
  expect(calls("announce")).toEqual([{ text: "Almost time. Break in 1 minute." }]);
  expect(document.activeElement).toBe(before);
  emit("toast", { kind: "welcome", awaySecs: 262, long: false, undoSecs: 20, preview: false });
  await flush();
  expect(calls("announce").at(-1)).toEqual({ text: "Welcome back. You were away 4 min." });
  expect(screen.getByText("Fresh start")).toBeTruthy();
});

test("every kind of toast has words to say", () => {
  expect(toastWords({ ...HEADS_UP, next: "long", secs: 42 })).toBe("Long break soon. Break in 42 seconds.");
  expect(toastWords({ kind: "ready", id: "lunch", name: "Lunch", icon: "fork", preview: false }))
    .toBe("Scheduled break. Lunch is ready when you are.");
  expect(toastWords({ kind: "keepawake", tools: ["Amphetamine"], preview: false }))
    .toBe("Keeps your Mac awake. Amphetamine can hide your time away.");
});

/// Checks ACC-2 AC1 (and PRE-1a's keys).
test("a focused toast's Return starts the break, Esc dismisses it, and its snooze buttons say what they do", async () => {
  render(() => <Toast />);
  await flush();
  emit("toast", HEADS_UP);
  await flush();
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
  expect(calls("engine_intent").at(-1)).toEqual({ intent: { intent: "start-now" }, preview: false });
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
  expect(calls("engine_intent").at(-1)).toEqual({ intent: { intent: "dismiss-toast" }, preview: false });
  expect(screen.getByRole("button", { name: "Snooze 5 minutes" })).toBeTruthy();
});
