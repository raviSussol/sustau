import { createSignal, For, onCleanup, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { Icon } from "../design/icons";
import { Card, Row, Slider, Toggle } from "../design/controls";
import { setSetting, settings } from "../lib/settings";
import { addTheme, canAdd, mine, MineArt, ThemeSheet, themes, themeSummary, useTheme } from "./SoundThemes";

// Settings → Sounds (SND-5): theme cards that play the whole sequence, both volumes, and a ▶ and a switch per
// moment (SND-3). The sounds are made by sustau itself (sustau_core::sound); your own themes play your files
// (SND-8, SoundThemes.tsx) and choose like any theme.

const preview = (id: string) => invoke("panel_action", { action: id });

type Theme = { v: string; title: string; sub: string; bold?: boolean };
const THEMES: Theme[] = [
  { v: "chime", title: "Chime", sub: "Clear and light" },
  { v: "bowl", title: "Singing bowl", sub: "Warm, long swell" },
  { v: "kalimba", title: "Kalimba", sub: "Soft, wooden plucks" },
  { v: "glass", title: "Glass", sub: "Bright bell, crisp strike", bold: true },
  { v: "pulse", title: "Pulse", sub: "Synth, with a whoosh", bold: true },
  { v: "none", title: "None", sub: "No sounds at all" },
];

/** A little picture of how each theme rings: bars of its loudness over a strike or two. */
function envelope(v: string, i: number, n: number): number {
  const x = i / (n - 1);
  switch (v) {
    case "chime": { // quick, bright strikes that ring out
      const a = Math.exp(-x * 9), b = x > 0.38 ? Math.exp(-(x - 0.38) * 7) * 0.8 : 0;
      return Math.max(a, b);
    }
    case "bowl": // swells in, then a long, slow ring
      return Math.min(1, x * 6) * Math.exp(-x * 1.6) * (0.9 + 0.1 * Math.sin(i * 1.7));
    case "kalimba": { // short plucks, one after another
      const t = (x * 4) % 1;
      return Math.exp(-t * 7) * (1 - x * 0.35);
    }
    case "glass": { // a crisp strike, a bright ring, a second strike
      const a = Math.exp(-x * 6), b = x > 0.3 ? Math.exp(-(x - 0.3) * 5) * 0.9 : 0;
      return Math.max(a, b) * (0.85 + 0.15 * Math.cos(i * 2.3));
    }
    case "pulse": // air rising, the pluck lands, then a long tail
      return x < 0.35 ? (x / 0.35) ** 2 * 0.7 : Math.exp(-(x - 0.35) * 3) * (0.9 + 0.1 * Math.sin(i * 3.1));
    default:
      return 0.04;
  }
}
const BARS = 26;

function ThemeArt(p: { v: string; playing: boolean }) {
  return (
    <div class="soundart" classList={{ playing: p.playing, none: p.v === "none" }}>
      <For each={Array.from({ length: BARS }, (_, i) => i)}>{(i) => (
        <i style={{ height: `${Math.max(6, envelope(p.v, i, BARS) * 100)}%`, "animation-delay": `${i * 0.05}s` }} />
      )}</For>
    </div>
  );
}

/** How long a theme's whole sequence plays (sound::tour), for the playing look. */
const TOUR_MS = 12_000;

export function Sounds() {
  const [playing, setPlaying] = createSignal<string | null>(null);
  let timer: number | undefined;
  onCleanup(() => clearTimeout(timer));
  const [editing, setEditing] = createSignal<string | null>(null);
  const play = (v: string, id = `gallery:sounds:${v}`) => {
    preview(id);
    setPlaying(v);
    clearTimeout(timer);
    timer = window.setTimeout(() => setPlaying(null), TOUR_MS);
  };
  /** SND-1: no theme of yours in use and the built-in choice is None. */
  const off = () => !mine() && settings().sound === "none";
  const builtIn = (v: string) => !mine() && settings().sound === v;
  const pick = (v: string) => { setSetting("sound", v); if (settings().myTheme) useTheme(null); };
  /** A moment: its ▶ (plays even while switched off) and its switch. */
  const Moment = (p: { title: string; sub: string; k: string; cue: string; also?: [string, string][]; note?: string }) => (
    <Row title={p.title} sub={p.note ?? p.sub} dim={off() || !settings()[p.k]}>
      <For each={p.also ?? []}>{([label, cue]) => (
        <button class="link small" disabled={off()} onClick={() => preview(`gallery:sound:${cue}`)}>{label}</button>
      )}</For>
      <button class="playbtn" title="Play" disabled={off()} onClick={() => preview(`gallery:sound:${p.cue}`)}><Icon name="play" /></button>
      <Toggle k={p.k} disabled={off()} />
    </Row>
  );
  return (<>
    <Card title="Theme">
      <p class="cardnote">Every sound below is played by the same instrument in the same key, so the heads-up, the last
        seconds, the break and its end sound like one piece. The bold ones are brighter and their alerts louder. Or make
        a theme of your own from sound files you like.</p>
      <div class="choices three">
        <For each={THEMES}>{(t) => (
          <div class="choice theme" classList={{ on: builtIn(t.v) }}>
            <button class="pick" onClick={() => pick(t.v)} aria-pressed={builtIn(t.v)}>
              <ThemeArt v={t.v} playing={playing() === t.v} />
              <p class="t">{t.title}<Show when={t.bold}><span class="tag">Bold</span></Show></p><p class="s">{t.sub}</p>
            </button>
            <Show when={t.v !== "none"}>
              <button class="playbtn corner" title={`Play ${t.title}: heads-up, last seconds, start and end`}
                      onClick={() => play(t.v)}><Icon name="play" /></button>
            </Show>
          </div>
        )}</For>
      </div>
      <h4 class="ownhead">Your themes</h4>
      <div class="choices three">
        <For each={themes()}>{(t) => (
          <div class="choice theme mine" classList={{ on: mine()?.id === t.id }}>
            <button class="pick" onClick={() => useTheme(t.id)} aria-pressed={mine()?.id === t.id}>
              <MineArt t={t} playing={playing() === t.id} />
              <p class="t">{t.name}</p><p class="s">{themeSummary(t)}</p>
            </button>
            <button class="playbtn edit" title={`Edit ${t.name}`} onClick={() => setEditing(t.id)}><Icon name="sliders" /></button>
            <button class="playbtn corner" title={`Play ${t.name}: heads-up, last seconds, start and end`}
                    onClick={() => play(t.id, `gallery:sounds:mine:${t.id}`)}><Icon name="play" /></button>
          </div>
        )}</For>
        <Show when={canAdd()}>
          <button class="choice theme add" onClick={() => setEditing(addTheme())}>
            <div class="soundart addart"><Icon name="plus" /></div>
            <p class="t">Add your own theme</p><p class="s">Your sound files, for the moments you choose</p>
          </button>
        </Show>
      </div>
    </Card>
    <Show when={editing()}>{(id) => <ThemeSheet id={id()} close={() => setEditing(null)} />}</Show>
    <Card title="Volume">
      <Row title="Break sounds" sub="The last seconds, a break's start and its end" dim={off()}>
        <Slider k="volume" min={0} max={100} unit="%" disabled={off()} />
      </Row>
      <Row title="Alerts and nudges" sub="Heads-up, your break is ready, welcome back, time's up" dim={off()}>
        <Slider k="alertVolume" min={0} max={100} unit="%" disabled={off()} />
      </Row>
    </Card>
    <Card title="When sounds play">
      <Moment title="Heads-up" sub="A soft question as the heads-up toast appears" k="soundHeadsUp" cue="heads-up" />
      <Moment title="Last seconds" sub="One step per second of the countdown, climbing to the break" k="soundCountdown" cue="step"
              note={settings().finalStyle === "off" ? "Needs a last-seconds style (Heads-up & alerts)" : undefined} />
      <Moment title="Break starts" sub="Arrives on the home note; fuller for long breaks and long ones of your own" k="soundStart"
              cue="start" also={[["Long", "start-long"]]} />
      <Moment title="Break ends" sub="Settles back down" k="soundEnd" cue="end" />
      <Moment title="Your break is ready" sub="When a scheduled break of yours comes round" k="soundReady" cue="ready" />
      <Moment title="Welcome back" sub="Back from away, and a reply to your answer" k="soundWelcome"
              cue="welcome" also={[["Fresh start", "fresh"], ["Keep going", "keep-going"]]} />
      <Moment title="Time's up" sub="When a break's time is up and it waits for Done" k="soundOvertime" cue="times-up"
              note={settings().waitForDone ? undefined : "Only with Wait for Done (Break screen)"} />
      <p class="rownote">No sound for snoozing, skipping or a refused button: those stay quiet.</p>
    </Card>
    <Card title="Clock ticking">
      <p class="cardnote">An analog clock's tick and tock, once a second wherever sustau's clock ticks on screen. Clocks
        showing together tick once.</p>
      <Row title="Volume" dim={off()}>
        <button class="playbtn" title="Play four seconds of ticking" disabled={off()} onClick={() => preview("gallery:sound:tick")}><Icon name="play" /></button>
        <Slider k="tickVolume" min={0} max={100} unit="%" disabled={off()} />
      </Row>
      <Row title="Heads-up" sub="While the toast counts down to the break" dim={off() || !settings().tickHeadsUp}><Toggle k="tickHeadsUp" disabled={off()} /></Row>
      <Row title="Last seconds" sub="The centre orb or the cursor countdown, with its steps" dim={off() || !settings().tickCountdown}
           ><Toggle k="tickCountdown" disabled={off()} /></Row>
      <Row title="Break screen" sub="All through the break" dim={off() || !settings().tickBreak}><Toggle k="tickBreak" disabled={off()} /></Row>
      <Row title="Menu-bar panel" sub="While the panel is open and its count runs" dim={off() || !settings().tickPanel}><Toggle k="tickPanel" disabled={off()} /></Row>
    </Card>
  </>);
}
