import { invoke } from "@tauri-apps/api/core";

/** ACC-1: have VoiceOver say `text` now, without moving focus (`announce` → Swift `sm_announce`). sustau's panels never
 *  activate the app, so a live region in the page isn't reliably read; the native announcement is. */
export const announce = (text: string) => { invoke("announce", { text }).catch(() => {}); };
