import { expect, test } from "vitest";
import { render } from "@solidjs/testing-library";
import { answers, calls, emit } from "../test/tauri";
import { About } from "./SettingsPages";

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
