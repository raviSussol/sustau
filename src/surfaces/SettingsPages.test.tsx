import { expect, test } from "vitest";
import { render } from "@solidjs/testing-library";
import { answers, calls } from "../test/tauri";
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
