// A fake Tauri runtime for component tests, like the previews' (scripts/preview/mock.js): `invoke` answers from
// `answers` and records every call in `invoked`; `emit` delivers an event to the page's `listen` handlers.

type Call = { cmd: string; args: any };
const callbacks = new Map<number, (x: unknown) => void>();
let listeners: Record<string, number[]> = {};
let next = 1;

/** Every `invoke` the page made, oldest first (event plumbing left out). */
export const invoked: Call[] = [];
/** What a command answers: a value, or a function of its arguments. */
export const answers: Record<string, unknown> = {};

/** The calls to one command, as their arguments. */
export const calls = (cmd: string) => invoked.filter((c) => c.cmd === cmd).map((c) => c.args);

/** Send an event to the page, as Rust's `emit` would. */
export function emit(event: string, payload: unknown) {
  for (const id of listeners[event] ?? []) callbacks.get(id)?.({ event, id, payload });
}

export function resetTauri() {
  invoked.length = 0;
  for (const k of Object.keys(answers)) delete answers[k];
  listeners = {};
}

export function installTauri() {
  (window as any).__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "test" }, currentWebview: { label: "test", windowLabel: "test" } },
    transformCallback(cb: (x: unknown) => void) { const id = next++; callbacks.set(id, cb); return id; },
    unregisterCallback(id: number) { callbacks.delete(id); },
    async invoke(cmd: string, args: any) {
      if (cmd === "plugin:event|listen") { (listeners[args.event] ??= []).push(args.handler); return args.handler; }
      if (cmd === "plugin:event|unlisten") return;
      invoked.push({ cmd, args });
      const a = answers[cmd];
      return typeof a === "function" ? a(args) : a;
    },
  };
  (window as any).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
}

/** The previews' canned answers (scripts/preview/mock.js), so a page renders as it does in a preview. */
export async function previewAnswers() {
  const src = (await import("../../scripts/preview/mock.js?raw")).default as string;
  const saved = (window as any).__TAURI_INTERNALS__;
  delete (window as any).__MOCK__;
  new Function(src)();
  const mock = (window as any).__MOCK__ as Record<string, unknown>;
  (window as any).__TAURI_INTERNALS__ = saved;
  Object.assign(answers, mock);
}
