import { expect, test } from "vitest";
import { render, screen } from "@solidjs/testing-library";
import { Row, Seg, Slider, Stepper, Toggle } from "./controls";
import { setSettings } from "../lib/settings";
import { tabbable } from "../lib/keys";
import { previewAnswers } from "../test/tauri";
import { Window } from "../surfaces/Window";

const flush = (ms = 0) => new Promise((r) => setTimeout(r, ms));

/// Checks ACC-1 AC1.
test("a control in a settings row is named by the row, and says its state", () => {
  setSettings({ on: true, mode: "b", n: 3, vol: 40 });
  render(() => (<>
    <Row title="Sound"><Toggle k="on" /></Row>
    <Row title="Mode"><Seg k="mode" options={[["a", "A"], ["b", "B"]]} /></Row>
    <Row title="Snoozes"><Stepper k="n" unit="per day" /></Row>
    <Row title="Volume"><Slider k="vol" min={0} max={100} unit="%" /></Row>
    <Toggle k="on" label="Lunch" />
  </>));
  expect(screen.getByRole("switch", { name: "Sound" }).getAttribute("aria-checked")).toBe("true");
  expect(screen.getByRole("switch", { name: "Lunch" })).toBeTruthy();
  const seg = screen.getByRole("group", { name: "Mode" });
  expect([...seg.querySelectorAll("button")].map((b) => b.getAttribute("aria-pressed"))).toEqual(["false", "true"]);
  expect(screen.getByRole("group", { name: "Snoozes" })).toBeTruthy();
  expect(screen.getByRole("slider", { name: "Volume" }).getAttribute("aria-valuetext")).toBe("40%");
});

/// Checks ACC-2 AC1: WebKit's Tab reaches a button only with an explicit tabindex (unless macOS's keyboard
/// navigation is on).
test("every button is in the Tab order, including ones added later", async () => {
  const stop = tabbable(document.body);
  render(() => <div><button>One</button><button tabIndex={-1}>Kept out</button></div>);
  await flush();
  const [one, out] = screen.getAllByRole("button");
  expect(one.tabIndex).toBe(0);
  expect(out.tabIndex).toBe(-1);
  const late = document.createElement("button");
  document.body.append(late);
  await flush();
  expect(late.getAttribute("tabindex")).toBe("0");
  late.remove();
  stop();
});

/// Checks ACC-2 AC2.
test("a sheet takes focus as it opens, keeps Tab inside, and Esc gives focus back to what opened it", async () => {
  await previewAnswers();
  (window as any).__SUSTAU_PAGE__ = "breaks";
  render(() => <Window />);
  await flush(20);
  const opener = document.querySelector<HTMLButtonElement>(".types .trow")!;
  opener.focus();
  opener.click();
  await flush(10);
  const dialog = screen.getByRole("dialog");
  expect(document.activeElement).toBe(dialog);
  // ⇧Tab from the dialog wraps to its last control, not out to the page
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", shiftKey: true, cancelable: true }));
  expect(dialog.contains(document.activeElement)).toBe(true);
  (document.activeElement as HTMLElement).blur();
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
  await flush(10);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(opener);
});
