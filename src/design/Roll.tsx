import { type Accessor, createEffect, createSignal, Index, on, Show } from "solid-js";

// Rolling figures for a countdown: each digit that changes drops out downwards while the new one drops in from
// above and settles with a little bounce; digits that stay put don't move. Tabular, so nothing jitters.

function Slot(p: { ch: Accessor<string>; jump: () => boolean }) {
  const [s, setS] = createSignal({ ch: p.ch(), prev: "", n: 0 });
  createEffect(on(p.ch, (c, old) => {
    if (old === undefined || c === old) return;
    setS((v) => (p.jump() ? { ch: c, prev: "", n: 0 } : { ch: c, prev: old, n: v.n + 1 }));
  }));
  return (
    <span class="slot">
      <Show when={s().n} keyed fallback={<span class="ch">{s().ch}</span>}>
        {(_n: number) => <><span class="ch out" aria-hidden="true">{s().prev}</span><span class="ch in">{s().ch}</span></>}
      </Show>
    </span>
  );
}

/** `jump`: this change isn't a tick but a catch-up (the panel was closed and missed the ticks): show it, no roll. */
export function Roll(p: { text: string; class?: string; jump?: boolean }) {
  return <span class={`roll ${p.class ?? ""}`}><Index each={[...p.text]}>{(c) => <Slot ch={c} jump={() => !!p.jump} />}</Index></span>;
}
