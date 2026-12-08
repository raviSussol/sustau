import { onCleanup, onMount } from "solid-js";

/** Hook a window keydown handler for the component's lifetime. */
export function useKeys(fn: (e: KeyboardEvent) => void) {
  onMount(() => {
    window.addEventListener("keydown", fn);
    onCleanup(() => window.removeEventListener("keydown", fn));
  });
}

/** ACC-2: WebKit's Tab skips buttons unless macOS's keyboard navigation is on; an explicit `tabindex` puts them in
 *  the Tab order whatever that setting is. Every button under `root` gets one, now and as the page changes. */
export function tabbable(root: Node = document.body) {
  const fix = () => {
    for (const b of (root as ParentNode).querySelectorAll<HTMLButtonElement>("button:not([tabindex])")) b.tabIndex = 0;
  };
  fix();
  const mo = new MutationObserver(fix);
  mo.observe(root, { childList: true, subtree: true });
  return () => mo.disconnect();
}

const FOCUSABLE = "button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea, [tabindex]:not([tabindex='-1'])";

/** ACC-2: a sheet takes the keyboard while it's open: focus moves into it, Tab and ⇧Tab stay inside, and when it
 *  closes focus goes back to what opened it. The dialog element needs `tabindex="-1"`. */
export function useSheetFocus(dialog: () => HTMLElement | undefined) {
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const onKey = (e: KeyboardEvent) => {
    const d = dialog();
    if (e.key !== "Tab" || !d) return;
    const all = [...d.querySelectorAll<HTMLElement>(FOCUSABLE)];
    if (!all.length) return;
    const [first, last] = [all[0], all[all.length - 1]];
    const at = document.activeElement;
    if (e.shiftKey && (at === first || at === d)) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && (at === last || !d.contains(at))) { e.preventDefault(); first.focus(); }
  };
  onMount(() => {
    dialog()?.focus({ preventScroll: true });
    window.addEventListener("keydown", onKey);
  });
  onCleanup(() => {
    window.removeEventListener("keydown", onKey);
    if (opener?.isConnected) opener.focus({ preventScroll: true });
  });
}
