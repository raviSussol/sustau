import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Icon } from "../design/icons";
import { Card } from "../design/controls";
import { settings } from "../lib/settings";

// APP-7: global shortcuts, recorded here. Stored as the modifiers and the physical key (`KeyboardEvent.code`),
// e.g. "ctrl+alt+KeyB"; Rust checks them (`sustau_core::shortcut`) and Swift registers them (Carbon hot keys).
// The fixed actions have defaults (⌃⌥B, ⌃⌥P, ⌃⌥S, ⌃⌥M); the settings keep only what you changed, "" = removed.

const FIXED: [string, string][] = [
  ["break", "Take a break now"], ["pause", "Pause / resume"], ["snooze5", "Snooze 5 minutes"], ["panel", "Open the menu-bar panel"],
];
const MODS: [string, string][] = [["ctrl", "⌃"], ["alt", "⌥"], ["shift", "⇧"], ["cmd", "⌘"]];
const SPECIAL: Record<string, string> = {
  Space: "Space", Enter: "↩", Tab: "⇥", Backspace: "⌫", ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓",
  Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Backslash: "\\", Semicolon: ";", Quote: "'", Comma: ",",
  Period: ".", Slash: "/", Backquote: "`",
};
/** As `sustau_core::shortcut::label`: "ctrl+alt+KeyB" → "⌃⌥B". */
export function keysLabel(text: string): string {
  const parts = text.split("+");
  const code = parts[parts.length - 1];
  const key = SPECIAL[code] ?? code.replace(/^Key|^Digit/, "");
  return MODS.filter(([m]) => parts.includes(m)).map(([, s]) => s).join("") + key;
}
/** The keys of a keydown as stored, or null while only modifiers are down. */
function keysOf(e: KeyboardEvent): string | null {
  if (/^(Shift|Control|Alt|Meta|CapsLock|Fn)/.test(e.code) || !e.code) return null;
  const mods = [e.ctrlKey && "ctrl", e.altKey && "alt", e.shiftKey && "shift", e.metaKey && "cmd"].filter(Boolean);
  return [...mods, e.code].join("+");
}

export function Shortcuts() {
  const [recording, setRecording] = createSignal<string | null>(null);
  const [errors, setErrors] = createSignal<Record<string, string>>({});
  const [status, setStatus] = createSignal<Record<string, number>>({});
  const [defaults, setDefaults] = createSignal<Record<string, string>>({});
  onMount(() => {
    invoke<Record<string, string>>("shortcut_defaults").then(setDefaults).catch(() => {});
    invoke<Record<string, number>>("shortcut_status").then(setStatus).catch(() => {});
    const un = listen<Record<string, number>>("shortcuts", (e) => setStatus(e.payload));
    onCleanup(() => { un.then((f) => f()); stop(); });
  });
  const changed = (): Record<string, string> => settings().shortcuts ?? {};
  /** In effect: the defaults with your changes, removed ones left out. */
  const map = (): Record<string, string> =>
    Object.fromEntries(Object.entries({ ...defaults(), ...changed() }).filter(([, k]) => k));
  const types = () => (settings().breakTypes ?? []) as { id: string; name: string; icon: string; on: boolean }[];

  /** `keys` null = remove. Only differences from the defaults are kept. */
  const save = (action: string, keys: string | null) => {
    const next = { ...changed() };
    const def = defaults()[action];
    if (keys === null) { if (def) next[action] = ""; else delete next[action]; }
    else if (keys === def) delete next[action];
    else next[action] = keys;
    setErrors({ ...errors(), [action]: "" });
    invoke("set_setting", { key: "shortcuts", value: next })
      .catch((e) => setErrors({ ...errors(), [action]: String(e) }));
  };
  // While recording, sustau's own shortcuts are let go, so pressing one of them records it instead of doing it.
  let onKey: ((e: KeyboardEvent) => void) | null = null;
  const stop = () => {
    if (onKey) window.removeEventListener("keydown", onKey, true);
    onKey = null;
    if (recording()) { setRecording(null); invoke("record_shortcut", { on: false }); }
  };
  const record = (action: string) => {
    stop();
    setRecording(action);
    setErrors({ ...errors(), [action]: "" });
    invoke("record_shortcut", { on: true });
    onKey = (e: KeyboardEvent) => {
      e.preventDefault(); e.stopPropagation();
      if (e.key === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey) return stop();
      const keys = keysOf(e);
      if (!keys) return;
      stop();
      save(action, keys);
    };
    window.addEventListener("keydown", onKey, true);
  };

  const row = (action: string, title: string, icon?: string, off?: boolean) => {
    const keys = () => map()[action];
    const refused = () => keys() && (status()[action] ?? 0) !== 0 && !off;
    const sub = () =>
      recording() === action ? "Type the keys, with ⌘, ⌃ or ⌥ · Esc to cancel"
      : errors()[action] ? errors()[action]
      : refused() ? "macOS wouldn't take these keys; another app may use them"
      : off ? "This break is turned off" : undefined;
    return (
      <div class="row" classList={{ dim: off }}>
        <div class="txt"><p class="t">{icon && <Icon name={icon} />}{title}</p>
          <Show when={sub()}><p class="s" classList={{ warn: !!errors()[action] || !!refused() }}>{sub()}</p></Show></div>
        <div class="ctl">
          <button class="kbd rec" classList={{ on: recording() === action, empty: !keys() }} onClick={() => recording() === action ? stop() : record(action)}>
            {recording() === action ? "Recording…" : keys() ? keysLabel(keys()!) : "Record shortcut"}
          </button>
          <Show when={defaults()[action] && keys() !== defaults()[action] && recording() !== action}>
            <button class="link" title="Back to the default" onClick={() => save(action, defaults()[action])}>Use {keysLabel(defaults()[action])}</button>
          </Show>
          <Show when={keys() && recording() !== action}>
            <button class="x" title="Remove the shortcut" onClick={() => save(action, null)}><Icon name="x" /></button>
          </Show>
        </div>
      </div>
    );
  };

  return (<>
    <Card title="Keyboard shortcuts">
      <p class="cardnote">They work in any app. Click one to record your own keys, or remove any you don't want.</p>
      <For each={FIXED}>{([a, t]) => row(a, t)}</For>
    </Card>
    <Card title="Start one of your breaks">
      <For each={types()}>{(t) => row(`type:${t.id}`, t.name, t.icon, !t.on)}</For>
    </Card>
  </>);
}
