import { invoke } from "@tauri-apps/api/core";

/** The engine's intents (`sustau_core::engine::Intent`, JSON-tagged by `intent`). */
export type Intent =
  | { intent: "start-now" }
  | { intent: "start-type"; id: string }
  | { intent: "start-ad-hoc"; secs: number }
  | { intent: "snooze"; minutes: number }
  | { intent: "skip" }
  | { intent: "end-early" }
  | { intent: "cancel" }
  | { intent: "done" }
  | { intent: "dismiss-toast" }
  | { intent: "undo-natural-break" }
  | { intent: "label-absence"; id: string }
  | { intent: "ready-later"; id: string }
  | { intent: "skip-today"; id: string }
  | { intent: "lock-screen" }
  | { intent: "take-breaks-anyway" }
  | { intent: "smart-notice-off"; kind: HoldKind };

/** The kinds of Smart Pause hold (`HoldKind`). */
export type HoldKind = "microphone" | "camera" | "video" | "fullscreen" | "app";

/** Every button on a break surface ends up here; the engine (or, for a preview, the stage) decides. */
export const send = (intent: Intent, preview = false) => invoke("engine_intent", { intent, preview });

/** One of your breaks as the screens show it (`OwnView`). `id: null` = a custom break; `open` = until I'm back. */
export type OwnView = { id: string | null; name: string; icon: string; open: boolean };

/** A scheduled break waiting to be started (`ReadyView`). */
export type ReadyView = { id: string; name: string; icon: string };

/** What the break screen shows (`stage.rs`, `view`). `own` and `messages` for your break types; `message` is this
 *  break's turn of its list and `seed` the order they're shuffled in (BRK-3, `pick`). */
export type BreakView = {
  kind: "short" | "long" | "own"; secs: number; skipIn: number | null; canSnooze: boolean;
  own: OwnView | null; messages: string[] | null;
  message: number; seed: number; lockButton: boolean; escEsc: "skip" | "snooze" | "nothing";
  background: "frosted" | "wallpaper" | "dusk"; preview: boolean;
};

/** The engine's `Progress`, sent as `break-tick`. `skipIn: null` = no skipping (Strict, or your own break). */
export type BreakProgress = {
  elapsed: number; secs: number; skipIn: number | null; canEnd: boolean; overtime: boolean; canCancel?: boolean;
};

/** BRK-13: what the break screen shows of the battery (`sustau_core::battery`), sent as `battery` and in `break`;
 *  `null` = nothing. `low` only on battery, never while charging. */
export type BatteryShown = { percent: number; charging: boolean; low: boolean } | null;

/** What the toast shows (`stage.rs`). */
export type ToastModel =
  | { kind: "heads-up"; next: "short" | "long"; length: number; secs: number; total: number; canSnooze: boolean;
      /** Why it can't snooze ("No snoozes left today"); none while it can't: no snoozing at all (Strict). */
      snoozeOut?: string | null; canSkip: boolean; preview: boolean }
  | { kind: "welcome"; awaySecs: number; long: boolean; undoSecs: number; maybe?: ReadyView | null; preview: boolean }
  | { kind: "ready"; id: string; name: string; icon: string; preview: boolean }
  /** NOT-3: `eyebrow` "Microphone in use · zoom.us", `title` "Breaks paused during your call". */
  | { kind: "smart"; eyebrow: string; title: string; hold: HoldKind; preview: boolean }
  /** NOT-4: what keeps the Mac awake. */
  | { kind: "keepawake"; tools: string[]; preview: boolean }
  /** HIS-9: the history file couldn't be used at launch. */
  | { kind: "history"; problem: HistoryProblem; preview: boolean }
  /** APP-14: a newer version is out. */
  | { kind: "update"; version: string; installable?: boolean; preview: boolean };

/** HIS-9: what was wrong with the history file at launch (`data_info().problem`, the `history` toast). */
export type HistoryProblem =
  /** It was damaged: set aside as `broken`, and a fresh file started. */
  | { kind: "fresh-after-damage"; broken: string; error: string }
  /** It couldn't be opened or written: nothing is kept this run. */
  | { kind: "unavailable"; path: string; diskFull: boolean; error: string };
