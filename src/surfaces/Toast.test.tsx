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

/// Proves APP-14 AC6.
test("the new-version toast names the version and opens What's new by name", async () => {
  render(() => <Toast />);
  await flush();
  emit("toast", { kind: "update", version: "1.1.0", preview: false });
  await flush();
  expect(calls("announce").at(-1)).toEqual({ text: "New version. sustau 1.1.0 is out." });
  const buttons = [...document.querySelectorAll<HTMLButtonElement>(".foot button")].map((b) => b.textContent);
  expect(buttons).toEqual(["Later", "What's new"]);
  screen.getByText("What's new").click();
  expect(calls("open_link")).toEqual([{ name: "latest" }]); // a name: the address is Rust's
  expect(calls("engine_intent").at(-1)).toEqual({ intent: { intent: "dismiss-toast" }, preview: false });
  screen.getByText("Later").click();
  expect(calls("open_link")).toHaveLength(1);
  expect(calls("engine_intent").at(-1)).toEqual({ intent: { intent: "dismiss-toast" }, preview: false });
  // a preview opens nothing
  emit("toast", { kind: "update", version: "1.1.0", preview: true });
  await flush();
  screen.getByText("What's new").click();
  expect(calls("open_link")).toHaveLength(1);
});

/// Proves APP-10 AC4.
test("the new-version toast offers Install and restart only when the version can be installed", async () => {
  render(() => <Toast />);
  await flush();
  const buttons = () => [...document.querySelectorAll<HTMLButtonElement>(".foot button")];
  const labels = () => buttons().map((b) => b.textContent);
  emit("toast", { kind: "update", version: "1.2.0", installable: false, preview: false });
  await flush();
  expect(labels()).toEqual(["Later", "What's new"]);
  expect(buttons()[1].classList.contains("primary")).toBe(true);
  emit("toast", { kind: "update", version: "1.2.0", installable: true, preview: false });
  await flush();
  expect(labels()).toEqual(["Later", "What's new", "Install and restart"]);
  expect(buttons().filter((b) => b.classList.contains("primary")).map((b) => b.textContent)).toEqual(["Install and restart"]);
  screen.getByText("Install and restart").click();
  expect(calls("install_update")).toEqual([{}]); // the version and the addresses are Rust's
  expect(calls("open_link")).toHaveLength(0);
  expect(calls("engine_intent").at(-1)).toEqual({ intent: { intent: "dismiss-toast" }, preview: false });
  // a preview installs nothing
  emit("toast", { kind: "update", version: "1.1.0", installable: true, preview: true });
  await flush();
  screen.getByText("Install and restart").click();
  expect(calls("install_update")).toHaveLength(1);
});

/// Proves DSC-3 AC4.
test("in Strict the heads-up only offers Start now", async () => {
  render(() => <Toast />);
  await flush();
  emit("toast", { ...HEADS_UP, canSnooze: false, snoozeOut: null, canSkip: false });
  await flush();
  expect([...document.querySelectorAll(".foot button")].map((b) => b.textContent)).toEqual(["Start now"]);
  expect(document.querySelector(".snooze-out")).toBeNull();
  // out of snoozes is another matter: it says why
  emit("toast", { ...HEADS_UP, canSnooze: false, snoozeOut: "No snoozes left today" });
  await flush();
  expect(document.querySelector(".snooze-out")?.textContent).toBe("No snoozes left today");
});
