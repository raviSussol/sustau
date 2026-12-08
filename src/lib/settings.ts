import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Live settings, as the Rust side holds them (camelCase keys). Rust validates every change. */
export type Settings = Record<string, any>;
export const [settings, setSettings] = createSignal<Settings>({});

/** Allowed range of each number setting, `[min, max]`, from Rust's own validation. */
export const [limits, setLimits] = createSignal<Record<string, [number, number]>>({});

export async function loadSettings() {
  setSettings(await invoke<Settings>("get_settings"));
  invoke<Record<string, [number, number]>>("get_limits").then(setLimits, () => {});
  return listen<Settings>("settings", (e) => setSettings(e.payload));
}

/** Change one setting. Optimistic; Rust rejects bad values and broadcasts the real state. Settles once Rust has
 *  applied it (or refused). */
export function setSetting(key: string, value: unknown): Promise<void> {
  setSettings({ ...settings(), [key]: value });
  return invoke<void>("set_setting", { key, value }).catch(async (err) => {
    console.warn(err);
    setSettings(await invoke<Settings>("get_settings"));
  });
}
