import { createSignal, For, onCleanup, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { Icon } from "../design/icons";
import { Card, Row, Slider, Toggle } from "../design/controls";
import { type Key, t } from "../lib/i18n";
import { setSetting, settings } from "../lib/settings";
import { addTheme, canAdd, mine, MineArt, ThemeSheet, themes, themeSummary, useTheme } from "./SoundThemes";

// Settings → Sounds (SND-5): theme cards that play the whole sequence, both volumes, and a ▶ and a switch per
// moment (SND-3). The sounds are made by sustau itself (sustau_core::sound); your own themes play your files
// (SND-8, SoundThemes.tsx) and choose like any theme.

const preview = (id: string) => invoke("panel_action", { action: id });

type Theme = { v: string; title: Key; sub: Key; bold?: boolean };
const THEMES: Theme[] = [
  { v: "chime", title: "sounds.theme.chime", sub: "sounds.theme.chime.sub" },
  { v: "bowl", title: "sounds.theme.bowl", sub: "sounds.theme.bowl.sub" },
  { v: "kalimba", title: "sounds.theme.kalimba", sub: "sounds.theme.kalimba.sub" },
  { v: "glass", title: "sounds.theme.glass", sub: "sounds.theme.glass.sub", bold: true },
  { v: "pulse", title: "sounds.theme.pulse", sub: "sounds.theme.pulse.sub", bold: true },
  { v: "none", title: "sounds.theme.none", sub: "sounds.theme.none.sub" },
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
      const f = (x * 4) % 1;
      return Math.exp(-f * 7) * (1 - x * 0.35);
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
      <button class="playbtn" title={t("sounds.play")} disabled={off()} onClick={() => preview(`gallery:sound:${p.cue}`)}><Icon name="play" /></button>
      <Toggle k={p.k} disabled={off()} />
    </Row>
  );
  return (<>
    <Card title={t("sounds.theme")}>
      <p class="cardnote">{t("sounds.themeNote")}</p>
      <div class="choices three">
        <For each={THEMES}>{(th) => (
          <div class="choice theme" classList={{ on: builtIn(th.v) }}>
            <button class="pick" onClick={() => pick(th.v)} aria-pressed={builtIn(th.v)}>
              <ThemeArt v={th.v} playing={playing() === th.v} />
              <p class="t">{t(th.title)}<Show when={th.bold}><span class="tag">{t("sounds.bold")}</span></Show></p><p class="s">{t(th.sub)}</p>
            </button>
            <Show when={th.v !== "none"}>
              <button class="playbtn corner" title={t("sounds.playTheme", { name: t(th.title) })}
                      onClick={() => play(th.v)}><Icon name="play" /></button>
            </Show>
          </div>
        )}</For>
      </div>
      <h4 class="ownhead">{t("sounds.yourThemes")}</h4>
      <div class="choices three">
        <For each={themes()}>{(th) => (
          <div class="choice theme mine" classList={{ on: mine()?.id === th.id }}>
            <button class="pick" onClick={() => useTheme(th.id)} aria-pressed={mine()?.id === th.id}>
              <MineArt t={th} playing={playing() === th.id} />
              <p class="t">{th.name}</p><p class="s">{themeSummary(th)}</p>
            </button>
            <button class="playbtn edit" title={t("sounds.editTheme", { name: th.name })} onClick={() => setEditing(th.id)}><Icon name="sliders" /></button>
            <button class="playbtn corner" title={t("sounds.playTheme", { name: th.name })}
                    onClick={() => play(th.id, `gallery:sounds:mine:${th.id}`)}><Icon name="play" /></button>
          </div>
        )}</For>
        <Show when={canAdd()}>
          <button class="choice theme add" onClick={() => setEditing(addTheme())}>
            <div class="soundart addart"><Icon name="plus" /></div>
            <p class="t">{t("sounds.addTheme")}</p><p class="s">{t("sounds.addThemeSub")}</p>
          </button>
        </Show>
      </div>
    </Card>
    <Show when={editing()}>{(id) => <ThemeSheet id={id()} close={() => setEditing(null)} />}</Show>
    <Card title={t("sounds.volume")}>
      <Row title={t("sounds.breakVolume")} sub={t("sounds.breakVolumeSub")} dim={off()}>
        <Slider k="volume" min={0} max={100} unit="%" disabled={off()} />
      </Row>
      <Row title={t("sounds.alertVolume")} sub={t("sounds.alertVolumeSub")} dim={off()}>
        <Slider k="alertVolume" min={0} max={100} unit="%" disabled={off()} />
      </Row>
    </Card>
    <Card title={t("sounds.when")}>
      <Moment title={t("sounds.moment.headsUp")} sub={t("sounds.moment.headsUpSub")} k="soundHeadsUp" cue="heads-up" />
      <Moment title={t("sounds.moment.lastSeconds")} sub={t("sounds.moment.lastSecondsSub")} k="soundCountdown" cue="step"
              note={settings().finalStyle === "off" ? t("sounds.moment.lastSecondsNeeds") : undefined} />
      <Moment title={t("sounds.moment.start")} sub={t("sounds.moment.startSub")} k="soundStart"
              cue="start" also={[[t("sounds.long"), "start-long"]]} />
      <Moment title={t("sounds.moment.end")} sub={t("sounds.moment.endSub")} k="soundEnd" cue="end" />
      <Moment title={t("sounds.moment.ready")} sub={t("sounds.moment.readySub")} k="soundReady" cue="ready" />
      <Moment title={t("sounds.moment.welcome")} sub={t("sounds.moment.welcomeSub")} k="soundWelcome"
              cue="welcome" also={[[t("sounds.moment.fresh"), "fresh"], [t("sounds.moment.keepGoing"), "keep-going"]]} />
      <Moment title={t("sounds.moment.timesUp")} sub={t("sounds.moment.timesUpSub")} k="soundOvertime" cue="times-up"
              note={settings().waitForDone ? undefined : t("sounds.moment.timesUpNeeds")} />
      <p class="rownote">{t("sounds.quietNote")}</p>
    </Card>
    <Card title={t("sounds.tick")}>
      <p class="cardnote">{t("sounds.tickNote")}</p>
      <Row title={t("sounds.volume")} dim={off()}>
        <button class="playbtn" title={t("sounds.tickPlay")} disabled={off()} onClick={() => preview("gallery:sound:tick")}><Icon name="play" /></button>
        <Slider k="tickVolume" min={0} max={100} unit="%" disabled={off()} />
      </Row>
      <Row title={t("sounds.moment.headsUp")} sub={t("sounds.tick.headsUpSub")} dim={off() || !settings().tickHeadsUp}><Toggle k="tickHeadsUp" disabled={off()} /></Row>
      <Row title={t("sounds.moment.lastSeconds")} sub={t("sounds.tick.lastSecondsSub")} dim={off() || !settings().tickCountdown}
           ><Toggle k="tickCountdown" disabled={off()} /></Row>
      <Row title={t("sounds.tick.break")} sub={t("sounds.tick.breakSub")} dim={off() || !settings().tickBreak}><Toggle k="tickBreak" disabled={off()} /></Row>
      <Row title={t("sounds.tick.panel")} sub={t("sounds.tick.panelSub")} dim={off() || !settings().tickPanel}><Toggle k="tickPanel" disabled={off()} /></Row>
    </Card>
  </>);
}
