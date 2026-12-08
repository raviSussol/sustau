import { expect, test } from "vitest";
import { render, screen } from "@solidjs/testing-library";
import { answers, calls, emit } from "../test/tauri";
import { followDisplay } from "../lib/display";
import { Overlay } from "./Overlay";

const flush = () => new Promise((r) => setTimeout(r, 0));
const view = (background: string) => ({
  kind: "short", secs: 20, skipIn: 5, canSnooze: true, own: null, messages: null, message: 0, lockButton: false,
  escEsc: "skip", background, preview: false,
});
const progress = { elapsed: 2, secs: 20, skipIn: 3, canEnd: false, overtime: false };

/// Proves ACC-4 AC1, AC2.
test("the break screen is dusk under Reduce Transparency, whatever its background", async () => {
  answers.get_display = { reduceTransparency: true, increaseContrast: false, reduceMotion: false };
  answers.get_break = { view: view("frosted"), progress };
  answers.get_settings = {};
  const un = await followDisplay("");
  render(() => <Overlay />);
  await flush();
  await screen.findByText("Rest your eyes");
  expect(document.documentElement.dataset.bg).toBe("dusk");
  // turned off mid-break: back to what was chosen, at once
  emit("display", { reduceTransparency: false, increaseContrast: false, reduceMotion: false });
  expect(document.documentElement.dataset.bg).toBe("frosted");
  emit("display", { reduceTransparency: true, increaseContrast: false, reduceMotion: false });
  expect(document.documentElement.dataset.bg).toBe("dusk");
  un();
});

/// Proves ACC-1 AC3.
test("the break screen says its title and the time left", async () => {
  answers.get_break = { view: view("dusk"), progress };
  answers.get_settings = {};
  render(() => <Overlay />);
  await screen.findByText("Rest your eyes");
  await flush();
  expect(calls("announce")).toEqual([{ text: "Rest your eyes. 18 seconds left." }]);
  // and VoiceOver reads the time as words, not digit by digit
  expect(screen.getByRole("timer").getAttribute("aria-label")).toBe("18 seconds left");
  emit("break-tick", { ...progress, elapsed: 7 });
  expect(screen.getByRole("timer").getAttribute("aria-label")).toBe("13 seconds left");
});

/// Checks ACC-2 AC2.
test("Esc closes the break screen's snooze menu without skipping", async () => {
  answers.get_break = { view: view("dusk"), progress };
  answers.get_settings = {};
  render(() => <Overlay />);
  await screen.findByText("Rest your eyes");
  const snooze = screen.getByRole("button", { name: /Snooze/ });
  snooze.click();
  expect(snooze.getAttribute("aria-expanded")).toBe("true");
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
  expect(snooze.getAttribute("aria-expanded")).toBe("false");
  expect(calls("engine_intent")).toEqual([]);
});
