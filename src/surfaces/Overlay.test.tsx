import { expect, test } from "vitest";
import { render, screen } from "@solidjs/testing-library";
import { answers, calls, emit } from "../test/tauri";
import { followDisplay } from "../lib/display";
import { Overlay } from "./Overlay";

const flush = () => new Promise((r) => setTimeout(r, 0));
const view = (background: string) => ({
  kind: "short", secs: 20, skipIn: 5, canSnooze: true, own: null, messages: null, message: 0, seed: 0, lockButton: false,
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

/// Proves DSC-3 AC6.
test("in Strict a short break only offers Lock screen", async () => {
  answers.get_break = { view: { ...view("dusk"), kind: "short", skipIn: null, canSnooze: false, lockButton: true },
                        progress: { ...progress, skipIn: null, canEnd: false } };
  answers.get_settings = {};
  render(() => <Overlay />);
  await screen.findByText("Rest your eyes");
  expect([...document.querySelectorAll(".actions button")].map((b) => b.textContent)).toEqual(["Lock screen"]);
});

/// Proves BRK-13 AC3.
test("the break screen shows the battery as told and follows a change", async () => {
  answers.get_break = { view: view("dusk"), progress, battery: { percent: 64, charging: false, low: false } };
  answers.get_settings = {};
  const { container } = render(() => <Overlay />);
  await screen.findByText("Rest your eyes");
  await flush();
  const shown = () => container.querySelector(".clock .battery");
  const bolt = () => !!shown()?.querySelector("svg.icon path")?.getAttribute("d")?.includes("M12 9.2");
  // on battery: the battery mark and the level, in the clock's colour
  expect(shown()?.textContent).toBe("64%");
  expect(shown()?.querySelector("svg.icon rect")).not.toBeNull();
  expect(bolt()).toBe(false);
  expect(shown()?.classList.contains("low")).toBe(false);
  // low: the warning colour
  emit("battery", { percent: 18, charging: false, low: true });
  expect(shown()?.textContent).toBe("18%");
  expect(shown()?.classList.contains("low")).toBe(true);
  // plugged in and charging: the charging mark (the bolt), no warning
  emit("battery", { percent: 19, charging: true, low: false });
  expect(shown()?.textContent).toBe("19%");
  expect(bolt()).toBe(true);
  expect(shown()?.classList.contains("low")).toBe(false);
  // full on the charger, no battery or the setting off: nothing
  emit("battery", null);
  expect(shown()).toBeNull();
  // the clock is still there
  expect(container.querySelector(".clock")?.textContent).toMatch(/\d/);
});

/// Proves BRK-13 AC4.
test("the battery has a spoken label and isn't announced", async () => {
  answers.get_break = { view: view("dusk"), progress, battery: { percent: 64, charging: false, low: false } };
  answers.get_settings = {};
  render(() => <Overlay />);
  await screen.findByText("Rest your eyes");
  await flush();
  expect(screen.getByRole("img", { name: "Battery 64%" })).toBeTruthy();
  emit("battery", { percent: 64, charging: true, low: false });
  expect(screen.getByRole("img", { name: "Battery 64%, charging" })).toBeTruthy();
  emit("battery", { percent: 18, charging: false, low: true });
  expect(screen.getByRole("img", { name: "Battery 18%, low" })).toBeTruthy();
  // the break says only its title and the time left (ACC-1 AC3)
  expect(calls("announce")).toEqual([{ text: "Rest your eyes. 18 seconds left." }]);
});

/// Checks BRK-13: a break screen made before the first reading shows nothing, then the battery as it comes.
test("the battery arrives after the break screen is made", async () => {
  answers.get_break = { view: view("dusk"), progress, battery: null };
  answers.get_settings = {};
  const { container } = render(() => <Overlay />);
  await screen.findByText("Rest your eyes");
  await flush();
  expect(container.querySelector(".clock .battery")).toBeNull();
  emit("battery", { percent: 42, charging: false, low: false });
  expect(container.querySelector(".clock .battery")?.textContent).toBe("42%");
});
