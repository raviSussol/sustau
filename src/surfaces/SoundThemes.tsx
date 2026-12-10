import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { useSheetFocus } from "../lib/keys";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Icon } from "../design/icons";
import { type Bind, Row, Seg } from "../design/controls";
import { type Key, num, t } from "../lib/i18n";
import { setSetting, settings } from "../lib/settings";

// SND-8: your own sound themes. Each has a name, your files for the moments you choose, and a built-in theme that
// plays the rest. Rust checks, measures and copies each file (src-tauri/src/sounds.rs) and plays it at the
// built-in theme's loudness for that moment unless you choose As is. You choose one like any theme.

type Own = { file: string; name: string; ms: number; loudDb: number; peakDb: number; matched: boolean };
/** `sustau_core::settings::SoundTheme`, camelCase. */
export type SoundTheme = { id: string; name: string; base: string; sounds: Record<string, Own> };

const MAX_THEMES = 10;
const MAX_NAME = 40;

/** The moments a theme can give a file, as on the "When sounds play" card; `[slot, title, falls back to]`. */
const AROUND: [string, Key, string?][] = [
  ["heads-up", "sounds.moment.headsUp"],
  ["step", "sounds.moment.lastSeconds"],
  ["start", "sounds.moment.start"],
  ["start-long", "sounds.moment.startLong", "start"],
  ["end", "sounds.moment.end"],
  ["ready", "sounds.moment.ready"],
  ["welcome", "sounds.moment.welcome"],
  ["fresh", "sounds.moment.fresh", "welcome"],
  ["keep-going", "sounds.moment.keepGoing", "welcome"],
  ["times-up", "sounds.moment.timesUp"],
];
const CHECK_INS: [string, Key, string?][] = [
  ["blink", "builtin.checkIn.blink"],
  ["posture", "builtin.checkIn.posture"],
  ["nudge", "sounds.moment.nudge"],
  ["ticked", "sounds.moment.ticked"],
];
export const MOMENTS = [...AROUND, ...CHECK_INS];
const TITLE: Record<string, Key> = Object.fromEntries(MOMENTS.map(([s, k]) => [s, k]));

/** The built-in themes that can fill a theme's gaps. */
const BASES: [string, Key][] = [["chime", "sounds.theme.chime"], ["bowl", "themes.base.bowl"], ["kalimba", "sounds.theme.kalimba"],
                                ["glass", "sounds.theme.glass"], ["pulse", "sounds.theme.pulse"], ["none", "themes.silent"]];
const baseName = (b: string) => {
  const k = BASES.find(([v]) => v === b)?.[1];
  return k ? t(k) : b;
};

export const themes = (): SoundTheme[] => settings().soundThemes ?? [];
/** The theme of yours in use, if one is. */
export const mine = (): SoundTheme | undefined => themes().find((t) => t.id === settings().myTheme);
const save = (l: SoundTheme[]) => setSetting("soundThemes", l);
const update = (id: string, patch: Partial<SoundTheme>) => save(themes().map((t) => (t.id === id ? { ...t, ...patch } : t)));
/** Use one of your themes; `null` = the built-in one chosen. */
export const useTheme = (id: string | null) => setSetting("myTheme", id);
export const canAdd = () => themes().length < MAX_THEMES;

/** A new theme, in use straight away, filled in by the built-in theme you had (Chime if it was None). */
export function addTheme(): string {
  const used = new Set(themes().map((t) => t.id));
  let n = 1;
  while (used.has(`theme-${n}`)) n++;
  const id = `theme-${n}`;
  const base = settings().sound === "none" ? "chime" : settings().sound ?? "chime";
  save([...themes(), { id, name: n === 1 ? t("themes.newName") : t("themes.newNameN", { n }), base, sounds: {} }]);
  useTheme(id);
  return id;
}

/** "5 of 14 · the rest Chime" */
export function themeSummary(th: SoundTheme): string {
  const n = Object.keys(th.sounds).length;
  const rest = th.base === "none" ? t("themes.summary.restSilent") : t("themes.summary.rest", { base: baseName(th.base) });
  return n === 0 ? t("themes.summary.none", { base: baseName(th.base) }) : t("themes.summary.some", { n, total: MOMENTS.length, rest });
}

/** A theme of yours as a picture: a dot per moment, lit where it has a file. */
export function MineArt(p: { t: SoundTheme; playing?: boolean }) {
  return (
    <div class="soundart mineart" classList={{ playing: !!p.playing }}>
      <For each={MOMENTS}>{([slot], i) => (
        <i classList={{ on: !!p.t.sounds[slot] }} style={{ "animation-delay": `${i() * 0.06}s` }} title={t(TITLE[slot])} />
      )}</For>
    </div>
  );
}

const [busy, setBusy] = createSignal<string | null>(null);
const [errors, setErrors] = createSignal<Record<string, string>>({});
const [over, setOver] = createSignal<string | null>(null);
const length = (ms: number) => t("time.s", { n: num((Math.min(ms, 10_000) / 1000).toFixed(ms < 10_000 ? 1 : 0)) });
const preview = (id: string) => invoke("panel_action", { action: id });

async function run(slot: string, call: () => Promise<unknown>) {
  setBusy(slot);
  setErrors((e) => ({ ...e, [slot]: "" }));
  try { await call(); } catch (e) { setErrors((x) => ({ ...x, [slot]: String(e) })); } finally { setBusy(null); }
}

/** Files dropped on a moment's row (`data-slot`) become its file in `theme`. */
function useSoundDrop(theme: string) {
  onMount(() => {
    const at = (pos: { x: number; y: number }) => {
      const el = document.elementFromPoint(pos.x / devicePixelRatio, pos.y / devicePixelRatio)?.closest("[data-slot]");
      return el?.getAttribute("data-slot") ?? null;
    };
    let un: Promise<() => void> | undefined;
    try {
      un = getCurrentWebview().onDragDropEvent(({ payload: p }) => {
        if (p.type === "enter" || p.type === "over") setOver(at(p.position));
        else if (p.type === "drop") {
          const slot = at(p.position);
          setOver(null);
          if (slot && p.paths[0]) run(slot, () => invoke("import_sound", { theme, slot, path: p.paths[0] }));
        } else setOver(null);
      });
    } catch { /* not in the app (the preview harness) */ }
    onCleanup(() => { setErrors({}); un?.then((f) => f()).catch(() => {}); });
  });
}

/** One moment of a theme: your file, or what fills the gap. ▶ plays it as it would play. */
function Moment(p: { t: SoundTheme; slot: string; title: Key; from?: string }) {
  const c = () => p.t.sounds[p.slot];
  const err = () => errors()[p.slot];
  const gap = () => {
    const via = p.from && p.t.sounds[p.from] ? t("themes.sameAs", { moment: t(TITLE[p.from]) }) : null;
    return via ?? (p.t.base === "none" ? t("themes.silent") : t("themes.baseSound", { base: baseName(p.t.base) }));
  };
  const args = { theme: p.t.id, slot: p.slot };
  return (
    <div class="row own" data-slot={p.slot} classList={{ over: over() === p.slot, mine: !!c() }}>
      <div class="txt">
        <p class="t">{t(p.title)}</p>
        <p class="s" classList={{ err: !!err() }}>
          <Show when={!err()} fallback={err()}>
            <Show when={c()} fallback={gap()}>
              <Icon name="note" /><span class="file" title={c()!.name}>{c()!.name}</span> · {length(c()!.ms)}
            </Show>
          </Show>
        </p>
      </div>
      <div class="ctl">
        <Show when={c()}>
          <button class="chip" classList={{ on: c()!.matched }} disabled={busy() === p.slot}
                  title={c()!.matched ? t("themes.matchedTitle") : t("themes.asIsTitle")}
                  onClick={() => run(p.slot, () => invoke("match_sound", { ...args, on: !c()!.matched }))}>
            {c()!.matched ? t("themes.matched") : t("themes.asIs")}
          </button>
        </Show>
        <button class="playbtn" title={t("themes.play")} onClick={() => preview(`gallery:sound:mine:${p.t.id}:${p.slot}`)}><Icon name="play" /></button>
        <button class="link small" disabled={busy() === p.slot} onClick={() => run(p.slot, () => invoke("choose_sound", args))}>
          {busy() === p.slot ? "…" : c() ? t("themes.replace") : t("themes.choose")}
        </button>
        <Show when={c()}>
          <button class="playbtn" title={t("themes.backTo", { sound: gap() })} disabled={busy() === p.slot}
                  onClick={() => run(p.slot, () => invoke("remove_sound", args))}><Icon name="x" /></button>
        </Show>
      </div>
    </div>
  );
}

/** Edit one of your themes: its name, what fills its gaps, a file per moment; use it, delete it. */
export function ThemeSheet(p: { id: string; close: () => void }) {
  // Read once: the sheet's props go stale the moment it closes, and a delete or a rename can finish after that.
  const id = p.id;
  const theme = () => themes().find((x) => x.id === id);
  const [confirm, setConfirm] = createSignal(false);
  useSoundDrop(id);
  const rename = (el: HTMLInputElement) => {
    const name = el.value.trim().slice(0, MAX_NAME);
    if (name && name !== theme()?.name) update(id, { name });
    else el.value = theme()?.name ?? "";
  };
  const base: Bind = { get: () => theme()?.base, set: (v) => update(id, { base: v }) };
  const onKey = (e: KeyboardEvent) => { if (e.key === "Escape" && !(e.target instanceof HTMLInputElement)) p.close(); };
  let sheet: HTMLDivElement | undefined;
  useSheetFocus(() => sheet); // ACC-2
  onMount(() => { window.addEventListener("keydown", onKey); onCleanup(() => window.removeEventListener("keydown", onKey)); });
  const remove = () => {
    if (settings().myTheme === id) useTheme(null);
    save(themes().filter((x) => x.id !== id));
    p.close();
  };
  const rows = (list: [string, Key, string?][]) => (
    <For each={list}>{([slot, title, from]) => <Moment t={theme()!} slot={slot} title={title} from={from} />}</For>
  );
  return (
    <Show when={theme()}>
      <div class="sheetwrap" onClick={(e) => e.target === e.currentTarget && p.close()}>
        <div class="sheet" role="dialog" aria-modal="true" tabindex="-1" ref={sheet} aria-label={t("themes.editNamed", { name: theme()!.name })}>
          <div class="sheethead">
            <span class="tic big"><Icon name="note" /></span>
            <input class="name" value={theme()!.name} maxLength={MAX_NAME} aria-label={t("themes.name")}
                   onBlur={(e) => rename(e.currentTarget)} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
            <button class="link" title={t("themes.playTitle")} onClick={() => preview(`gallery:sounds:mine:${id}`)}>{t("themes.play")}</button>
          </div>
          <div class="sheetbody">
            <p class="cardnote">{t("themes.note", { secs: 10, mb: 5 })}</p>
            <Row title={t("themes.base")} sub={t("themes.baseSub")}><Seg bind={base} options={BASES.map(([v, k]) => [v, t(k)])} /></Row>
            <h4>{t("themes.around")}</h4>
            {rows(AROUND)}
            <h4>{t("themes.checkIns")}</h4>
            {rows(CHECK_INS)}
          </div>
          <div class="sheetfoot">
            <Show when={!confirm()} fallback={<>
              <span class="s">{t("themes.deleteConfirm", { name: theme()!.name })}</span>
              <button class="ghost" onClick={() => setConfirm(false)}>{t("themes.keep")}</button>
              <button class="danger" onClick={remove}>{t("themes.delete")}</button>
            </>}>
              <button class="ghost" onClick={() => setConfirm(true)}>{t("themes.deleteEllipsis")}</button>
              <span class="grow" />
              <Show when={settings().myTheme !== id}>
                <button class="ghost" onClick={() => useTheme(id)}>{t("themes.use")}</button>
              </Show>
              <button class="primary" onClick={p.close}>{t("themes.done")}</button>
            </Show>
          </div>
        </div>
      </div>
    </Show>
  );
}
