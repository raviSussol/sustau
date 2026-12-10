import { CATALOGUES, type Key, t } from "./i18n";

// APP-11: built-in break types and check-ins keep their English name in the settings file; until you rename one, it
// shows the catalogue's name in the language in use. What you typed shows as you typed it.

const TYPE_NAMES: Record<string, Key> = {
  lunch: "builtin.type.lunch",
  walk: "builtin.type.walk",
  coffee: "builtin.type.coffee",
  "stepping-out": "builtin.type.stepping-out",
};
const CHECK_IN_NAMES: Record<string, Key> = { blink: "builtin.checkIn.blink", posture: "builtin.checkIn.posture" };

function shown(keys: Record<string, Key>, id: string | null | undefined, name: string): string {
  const key = id ? keys[id] : undefined;
  return key && CATALOGUES.en[key] === name ? t(key) : name;
}

/** A break type's name as shown: `{id, name}` as settings (or a running break's `own`) have it. A custom break (no
 *  id) is "Custom break". */
export const typeName = (x: { id: string | null; name: string }) =>
  x.id === null ? t("builtin.custom") : shown(TYPE_NAMES, x.id, x.name);

/** A check-in's name as shown. */
export const checkInName = (x: { id: string; name: string }) => shown(CHECK_IN_NAMES, x.id, x.name);
