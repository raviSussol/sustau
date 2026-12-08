import type { BreakView } from "./intent";

/** Built-in break messages (specs/product/break-screen.md). English for now; editable in Settings → Break screen and per break type. */
export const MESSAGES = {
  short: [
    "Look at something far away", "Find the farthest thing you can see", "Look out of the window",
    "Blink slowly a few times", "Close your eyes and breathe out", "Take one slow, deep breath",
    "Relax your jaw and shoulders", "Soften your gaze; let the screen blur",
  ],
  long: [
    "Stand up and stretch", "Have a glass of water", "Walk around for a few minutes",
    "Roll your shoulders and neck slowly", "Step outside for some fresh air", "Make yourself a cup of tea",
    "Shake out your hands and wrists", "Sustau a while — the work will wait",
  ],
};

/** Your break types' built-in messages (specs/product/break-screen.md), by type id. Other types and custom breaks use the long-break list. */
export const TYPE_MESSAGES: Record<string, string[]> = {
  lunch: ["Enjoy your meal, away from the screen", "Eat slowly; the work will wait", "Take a few steps after you eat"],
  walk: ["Get some daylight if you can", "Let your eyes rest on things far away", "Walk at an easy pace and breathe"],
  coffee: ["Enjoy it away from the screen", "Have a glass of water too", "Look out of the window while it brews"],
  "stepping-out": ["See you when you're back", "sustau will pick up where you left off"],
};

/** The built-in list for a break type (by id). */
export const builtIn = (id: string | null | undefined) => (id && TYPE_MESSAGES[id]) || MESSAGES.long;

/** The messages a break screen picks from: your own list, else the built-in one for the break. */
export function messagesFor(v: BreakView, settings: Record<string, any> | null): string[] {
  if (v.own) return v.messages?.length ? v.messages : builtIn(v.own.id);
  const custom: string[] | undefined = settings?.[v.kind === "short" ? "messagesShort" : "messagesLong"];
  return custom?.length ? custom : MESSAGES[v.kind === "short" ? "short" : "long"];
}
