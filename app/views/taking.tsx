// "Turn into a sample…" in a menu: what should become of the sound that rings after the end, asked at what the menu was for.
import { useState, type RefObject } from "react";
import { ActionsAt } from "../look/index.ts";
import { useSelectedBars } from "./buttons.tsx";
import type { Act, Song, Tail } from "./model.ts";
import { barsToTake, endings, type ToTake } from "./totake.ts";

/** `ask`: opens the question under this, or at this point, and `does` it with the answer. `menu` goes beside it. */
export function useEndings() {
  const [asks, set] = useState<{ at: { x: number; y: number }; does: (tail?: Tail) => void }>();
  const ask = (at: Element | { x: number; y: number } | null | undefined, does: (tail?: Tail) => void) => {
    if (!at) return;
    const r = at instanceof Element ? at.getBoundingClientRect() : undefined;
    set({ at: r ? { x: r.left, y: r.bottom + 4 } : (at as { x: number; y: number }), does });
  };
  return { ask, menu: asks && <ActionsAt at={asks.at} label="Turn into a sample" onClose={() => set(undefined)} items={endings(asks.does)} /> };
}

/** `bars`: the selected ones, or else the loop. `ask`: opens the question for this box. */
export interface Taking { bars: ToTake; ask: (box: string) => void }

/** For boxes, each of which has `data-box-id` within `within`. */
export function useTaking(song: Song, track: string, act: Act, within: RefObject<HTMLElement | null>) {
  const bars = barsToTake(song, useSelectedBars(track)), { ask, menu } = useEndings();
  const at = (box: string) => {
    if ("from" in bars) ask(within.current?.querySelector(`[data-box-id="${CSS.escape(box)}"]`), (tail) => act.sample(box, bars.from, bars.to, tail));
  };
  return { take: { bars, ask: at }, menu };
}
