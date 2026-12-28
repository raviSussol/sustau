import { expect, test } from "vitest";
import { fireEvent, render } from "@solidjs/testing-library";
import { setSettings, settings } from "../lib/settings";
import { answers, calls, emit } from "../test/tauri";
import { About, Discipline, WorkHours } from "./SettingsPages";

const flush = (ms = 0) => new Promise((r) => setTimeout(r, ms));

/// Proves APP-13 AC3.
test("About shows the version, the copyright and the links, and opens a link by name", async () => {
  answers.about = {
    version: "9.8.7-rc.6",
    copyright: "Copyright © 2026 Someone. Apache License 2.0.",
    links: [
      { name: "guide", label: "sustau User Guide" },
      { name: "notes", label: "Release Notes" },
      { name: "issue", label: "Report an Issue…" },
      { name: "repo", label: "sustau on GitHub" },
    ],
  };
  const { container } = render(() => <About />);
  await flush();
  const text = container.textContent ?? "";
  expect(text).toContain("Version 9.8.7-rc.6");
  expect(text).not.toContain("0.1.0");
  expect(text).toContain("Copyright © 2026 Someone. Apache License 2.0.");
  const links = [...container.querySelectorAll<HTMLButtonElement>(".about-links button")];
  expect(links.map((b) => b.textContent)).toEqual(["sustau User Guide", "Release Notes", "Report an Issue…", "sustau on GitHub"]);
  // no address is made on this side
  expect(container.querySelector("a[href]")).toBeNull();
  links[2].click();
  links[0].click();
  expect(calls("open_link")).toEqual([{ name: "issue" }, { name: "guide" }]);
});

/// Proves APP-14 AC7.
test("About checks for updates by hand and says the result in place", async () => {
  answers.about = { version: "1.0.0", copyright: null, links: [] };
  answers.get_update = { state: "idle" };
  const { container } = render(() => <About />);
  await flush();
  const state = () => container.querySelector(".update-state")?.textContent ?? "";
  const button = () => [...container.querySelectorAll("button")].find((b) => b.textContent === "Check for updates");
  expect(state()).toBe("");
  button()!.click();
  expect(calls("check_updates")).toHaveLength(1);
  emit("update", { state: "checking" });
  await flush();
  expect(state()).toBe("Checking…");
  expect(button()!.disabled).toBe(true);
  emit("update", { state: "current" });
  await flush();
  expect(state()).toBe("You're up to date");
  emit("update", { state: "failed" });
  await flush();
  expect(state()).toBe("Couldn't check");
  emit("update", { state: "newer", version: "1.1.0" });
  await flush();
  expect(state()).toBe("sustau 1.1.0 is out · What's new");
  (container.querySelector(".update-state button") as HTMLButtonElement).click();
  expect(calls("open_link")).toEqual([{ name: "latest" }]);
  expect(button()!.disabled).toBe(false);
});

test("About shows a newer version an earlier check found", async () => {
  answers.about = { version: "1.0.0", copyright: null, links: [] };
  answers.get_update = { state: "newer", version: "1.2.0" };
  const { container } = render(() => <About />);
  await flush();
  expect(container.querySelector(".update-state")?.textContent).toBe("sustau 1.2.0 is out · What's new");
});

/// Proves APP-10 AC5.
test("About offers Install and restart for an installable version and says how the install goes", async () => {
  answers.about = { version: "1.1.0", copyright: null, links: [] };
  answers.get_update = { state: "newer", version: "1.2.0", installable: false };
  const { container } = render(() => <About />);
  await flush();
  const state = () => container.querySelector(".update-state")?.textContent ?? "";
  const button = (label: string) => [...container.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent === label);
  expect(state()).toBe("sustau 1.2.0 is out · What's new");
  expect(button("Install and restart")).toBeUndefined();
  expect(button("Check for updates")).toBeTruthy();

  emit("update", { state: "newer", version: "1.2.0", installable: true });
  await flush();
  expect(state()).toBe("sustau 1.2.0 is out · What's new");
  button("Install and restart")!.click();
  expect(calls("install_update")).toEqual([{}]);

  emit("update", { state: "downloading", version: "1.2.0" });
  await flush();
  expect(state()).toBe("Downloading…");
  expect(button("Install and restart")).toBeUndefined();
  expect(button("Check for updates")!.disabled).toBe(true);
  emit("update", { state: "ready", version: "1.2.0" });
  await flush();
  expect(state()).toBe("Restarts after this break");
  emit("update", { state: "restarting", version: "1.2.0" });
  await flush();
  expect(state()).toBe("Restarting…");

  emit("update", { state: "install-failed", version: "1.2.0" });
  await flush();
  expect(state()).toBe("Couldn't update · Download");
  expect(button("Check for updates")!.disabled).toBe(false);
  button("Download")!.click();
  emit("update", { state: "by-hand", version: "1.2.0" });
  await flush();
  expect(state()).toBe("Update by hand · Download");
  button("Download")!.click();
  expect(calls("open_link")).toEqual([{ name: "latest" }, { name: "latest" }]); // the release's page, by name
});

/// Proves SCH-3 AC5.
test("Work hours show the Days and From–To rows with the same hours every day, and a row for each day without", () => {
  setSettings({ workHours: true, workDays: ["Mon", "Tue", "Wed", "Thu", "Fri"], workStart: "09:00", workEnd: "18:00",
                workSameHours: true, workByDay: { Sat: { start: "10:00", end: "13:00" } } });
  const { container } = render(() => <WorkHours />);
  const titles = () => [...container.querySelectorAll(".row .t")].map((p) => p.textContent);
  const row = (title: string) => [...container.querySelectorAll(".row")].find((r) => r.querySelector(".t")?.textContent === title)!;
  const toggle = (title: string) => row(title).querySelector<HTMLButtonElement>("[role=switch]")!;
  const times = (title: string) => [...row(title).querySelectorAll<HTMLInputElement>("input.time")];
  const hint = (title: string) => row(title).querySelector(".s")?.textContent;
  const lastSet = () => calls("set_setting").at(-1);

  expect(titles()).toEqual(["Only during work hours", "Same hours every day", "Days", "From – to"]);
  expect(container.querySelectorAll(".days button")).toHaveLength(7);
  expect(times("From – to").map((i) => i.value)).toEqual(["09:00", "18:00"]);

  // off: a row for each day, Monday first, with its switch and its From–To (its own, or the shared hours)
  toggle("Same hours every day").click();
  expect(lastSet()).toEqual({ key: "workSameHours", value: false });
  expect(titles()).toEqual(["Only during work hours", "Same hours every day",
                            "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]);
  expect(container.querySelector(".days")).toBeNull();
  expect(times("Monday").map((i) => i.value)).toEqual(["09:00", "18:00"]);
  expect(times("Saturday").map((i) => i.value)).toEqual(["10:00", "13:00"]);
  expect(times("Monday").map((i) => i.getAttribute("aria-label"))).toEqual(["Monday from", "Monday to"]);
  expect([toggle("Monday"), toggle("Saturday")].map((b) => b.getAttribute("aria-checked"))).toEqual(["true", "false"]);
  expect(times("Saturday").every((i) => i.disabled)).toBe(true);

  // a day's switch changes the active days
  toggle("Saturday").click();
  expect(lastSet()).toEqual({ key: "workDays", value: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] });
  expect(times("Saturday").some((i) => i.disabled)).toBe(false);
  toggle("Tuesday").click();
  expect(lastSet()).toEqual({ key: "workDays", value: ["Mon", "Wed", "Thu", "Fri", "Sat"] });

  // its times change only that day, starting from the shared hours
  fireEvent.change(times("Monday")[1], { target: { value: "17:00" } });
  expect(lastSet()).toEqual({ key: "workByDay", value: { Sat: { start: "10:00", end: "13:00" }, Mon: { start: "09:00", end: "17:00" } } });
  expect([settings().workStart, settings().workEnd]).toEqual(["09:00", "18:00"]);
  expect(times("Wednesday").map((i) => i.value)).toEqual(["09:00", "18:00"]);

  // the hints, row by row
  expect(hint("Monday")).toBeUndefined();
  fireEvent.change(times("Friday")[0], { target: { value: "22:00" } });
  fireEvent.change(times("Friday")[1], { target: { value: "02:00" } });
  expect(settings().workByDay.Fri).toEqual({ start: "22:00", end: "02:00" });
  expect(hint("Friday")).toBe("Ends the next morning (overnight hours)");
  fireEvent.change(times("Thursday")[1], { target: { value: "09:00" } });
  expect(hint("Thursday")).toBe("Same time: all day");

  // the whole card is dimmed while Work hours is off
  setSettings({ ...settings(), workHours: false });
  expect([...container.querySelectorAll(".row")].slice(1).every((r) => r.classList.contains("dim"))).toBe(true);
  expect([...container.querySelectorAll<HTMLInputElement | HTMLButtonElement>(".row input, .row button")].slice(1).every((c) => c.disabled)).toBe(true);
  setSettings({ ...settings(), workHours: true });

  // Same hours every day again: the shared rows, and each day's own hours kept
  toggle("Same hours every day").click();
  expect(titles()).toEqual(["Only during work hours", "Same hours every day", "Days", "From – to"]);
  expect(Object.keys(settings().workByDay)).toEqual(["Sat", "Mon", "Fri", "Thu"]);
});

/// Proves DSC-1 AC6.
test("Discipline dims the snooze limits in Strict only", () => {
  setSettings({ strictness: "balanced", skipHold: 5, escEsc: "skip", endLongAfter: 80, snoozePerDay: 6, snoozePerSession: 2 });
  const { container } = render(() => <Discipline />);
  const rows = () => ["Per day", "In a row"].map((title) =>
    [...container.querySelectorAll(".row")].find((r) => r.querySelector(".t")?.textContent === title)!);
  const off = () => rows().map((r) => r.classList.contains("dim") && [...r.querySelectorAll<HTMLInputElement>("button, input")].every((c) => c.disabled));
  expect(off()).toEqual([false, false]);
  setSettings({ strictness: "strict" });
  expect(off()).toEqual([true, true]);
  expect(container.textContent).toContain("No skipping or snoozing");
});
