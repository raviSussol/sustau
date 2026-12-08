import { createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** An app as macOS names it (`sustau_core::smart::AppRef`). */
export type AppRef = { id: string; name: string };

/** Smart Pause's live signals (the runner's `smart` event): what the Smart Pause page and the panel's chip show. */
export type Smart = {
  mic: { active: boolean; apps: AppRef[]; devices: { name: string; virtual: boolean }[] };
  camera: boolean;
  /** Apps playing video (keeping the display awake), wherever they are. */
  video: AppRef[];
  front: { app: AppRef | null; fullscreen: boolean };
  /** The holds in effect ("Microphone in use · Zoom"). */
  holds: string[];
  /** Apps seen using the mic or playing video since launch (offered as exclusions). */
  seen: { mic: AppRef[]; video: AppRef[] };
  running: AppRef[];
};

const empty: Smart = {
  mic: { active: false, apps: [], devices: [] }, camera: false, video: [], front: { app: null, fullscreen: false },
  holds: [], seen: { mic: [], video: [] }, running: [],
};
export const [smart, setSmart] = createSignal<Smart>(empty);
invoke<Smart | null>("get_smart").then((s) => s && setSmart({ ...empty, ...s })).catch(() => {});
listen<Smart>("smart", (e) => setSmart({ ...empty, ...e.payload }));

/** The microphone in short: in use, by which apps (names). */
export const mic = () => {
  const m = smart().mic;
  return { active: m.active, apps: m.apps.map((a) => a.name), devices: m.devices.map((d) => d.name) };
};
