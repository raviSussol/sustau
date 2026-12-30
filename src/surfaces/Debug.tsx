import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { Card, Row } from "../design/controls";

type DebugState = {
  ui: { phase: string; nextIn: number; nextKind: string; held: string | null; pausedFor: number | null; snoozesLeft: number | null; active: number; inBreak: unknown };
  idleMs: number; monoMs: number; locked: string[];
  /** Smart Pause: the signals as observed, the holds in effect (mic delays applied), typing as last told. */
  smart: {
    signals: {
      mic: { devices: { name: string; virtual: boolean }[]; apps: Ref[]; daemons: Ref[]; apps_known: boolean };
      camera: boolean;
      assertions: { process: string; type: string; name: string; app: Ref | null }[];
      front: { app: Ref | null; fullscreen: boolean };
      running: Ref[];
    };
    holds: { kind: string; app: Ref | null }[];
    typing: boolean;
  };
  open: { since: number; what: string } | null;
  log: string[];
};

type Ref = { id: string; name: string };
const names = (r: Ref[]) => r.map((a) => a.name).join(", ");
const secs = (ms: number) => `${(ms / 1000).toFixed(1)} s`;

/** APP-8: what the engine thinks and what the signals say, refreshed twice a second. */
export function Debug() {
  const [d, setD] = createSignal<DebugState | null>(null);
  onMount(() => {
    const poll = async () => setD(await invoke<DebugState | null>("debug_state"));
    poll();
    const t = setInterval(poll, 500);
    onCleanup(() => clearInterval(t));
  });
  return (
    <Show when={d()} fallback={<p class="summary">Waiting for the engine…</p>}>
      {(x) => (<>
        <Card title="Engine">
          <Row title="Phase"><code>{x().ui.phase}</code></Row>
          <Row title="Next break"><code>{x().ui.nextKind} in {x().ui.nextIn} s</code></Row>
          <Row title="Active this session"><code>{x().ui.active} s</code></Row>
          <Row title="Held by"><code>{x().ui.held ?? "—"}</code></Row>
          <Row title="Paused for"><code>{x().ui.phase === "paused" ? (x().ui.pausedFor === null ? "until resumed" : `${x().ui.pausedFor} s`) : "—"}</code></Row>
          <Row title="Snoozes left"><code>{x().ui.snoozesLeft ?? "unlimited"}</code></Row>
          <Row title="Open interval"><code>{x().open ? `${x().open!.what} since ${new Date(x().open!.since).toLocaleTimeString()}` : "—"}</code></Row>
        </Card>
        <Card title="Signals">
          <Row title="Idle" sub="Since the last keyboard or mouse input; away after 60 s"><code>{secs(x().idleMs)}</code></Row>
          <Row title="Screen locked by"><code>{x().locked.length ? x().locked.join(", ") : "—"}</code></Row>
          <Row title="Microphone" sub="Holds after 5 s on, lets go 3 s after off">
            <code>{x().smart.signals.mic.devices.length
              ? `on ${x().smart.signals.mic.devices.map((d) => d.name + (d.virtual ? " (virtual)" : "")).join(", ")} · ${names(x().smart.signals.mic.apps) || names(x().smart.signals.mic.daemons) || (x().smart.signals.mic.apps_known ? "nobody recording" : "app unknown")}`
              : "off"}</code>
          </Row>
          <Row title="Camera"><code>{x().smart.signals.camera ? "on" : "off"}</code></Row>
          <Row title="App in front"><code>{x().smart.signals.front.app?.name ?? "—"}{x().smart.signals.front.fullscreen ? " · full screen" : ""}</code></Row>
          <Row title="Display kept awake by" sub="Power assertions, every 5 s">
            <code>{x().smart.signals.assertions.length ? x().smart.signals.assertions.map((a) => `${a.app?.name ?? a.process}: ${a.name}`).join(" · ") : "—"}</code>
          </Row>
          <Row title="Holds"><code>{x().smart.holds.length ? x().smart.holds.map((h) => h.kind + (h.app ? ` · ${h.app.name}` : "")).join(", ") : "—"}</code></Row>
          <Row title="Typing" sub="Read only while a break is about to start"><code>{x().smart.typing ? "yes" : "no"}</code></Row>
          <Row title="Monotonic clock"><code>{secs(x().monoMs)}</code></Row>
        </Card>
        <Card title="Recent">
          <ul class="debuglog"><For each={x().log}>{(l) => <li>{l}</li>}</For></ul>
        </Card>
      </>)}
    </Show>
  );
}
