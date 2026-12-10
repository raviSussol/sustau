import type { BreakView } from "./intent";
import { type ListKey, tl } from "./i18n";

/** Built-in break messages (specs/product/break-screen.md), in the language in use (APP-11). Editable in Settings →
 *  Break screen and per break type; a list you edited shows as you wrote it. */
export const MESSAGES = {
  short: () => tl("builtin.messages.short"),
  long: () => tl("builtin.messages.long"),
};

/** Your break types' built-in messages, by type id. Other types and custom breaks use the long-break list. */
const TYPE_MESSAGES: Record<string, ListKey> = {
  lunch: "builtin.messages.lunch",
  walk: "builtin.messages.walk",
  coffee: "builtin.messages.coffee",
  "stepping-out": "builtin.messages.stepping-out",
};

/** The built-in list for a break type (by id). */
export const builtIn = (id: string | null | undefined) => (id && TYPE_MESSAGES[id] ? tl(TYPE_MESSAGES[id]) : MESSAGES.long());

/** The messages a break screen picks from: your own list, else the built-in one for the break. */
export function messagesFor(v: BreakView, settings: Record<string, any> | null): string[] {
  if (v.own) return v.messages?.length ? v.messages : builtIn(v.own.id);
  const custom: string[] | undefined = settings?.[v.kind === "short" ? "messagesShort" : "messagesLong"];
  return custom?.length ? custom : MESSAGES[v.kind === "short" ? "short" : "long"]();
}
