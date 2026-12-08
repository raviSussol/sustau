import { expect, test } from "vitest";
import { answers, emit } from "../test/tauri";
import { followDisplay, forced } from "./display";

const root = document.documentElement;
const flush = () => new Promise((r) => setTimeout(r, 0));

/// Proves ACC-4 AC1, AC2; ACC-5 AC1.
test("the display options reach the page now and on every change", async () => {
  answers.get_display = { reduceTransparency: true, increaseContrast: false, reduceMotion: false };
  const un = await followDisplay("");
  await flush();
  expect(root.classList.contains("rt")).toBe(true); // every surface is told to be opaque
  expect(root.classList.contains("ic")).toBe(false);
  // turned off, and Increase Contrast on, while sustau runs
  emit("display", { reduceTransparency: false, increaseContrast: true, reduceMotion: false });
  expect(root.classList.contains("rt")).toBe(false);
  expect(root.classList.contains("ic")).toBe(true);
  un();
});

test("a preview can force each option without the system's settings", async () => {
  expect(forced("?view=toast&display=rt,ic")).toEqual({ reduceTransparency: true, increaseContrast: true });
  answers.get_display = { reduceTransparency: false, increaseContrast: false, reduceMotion: false };
  const un = await followDisplay("?display=rm,ic");
  await flush();
  expect([...root.classList].sort()).toEqual(["ic", "rm"]);
  un();
});
