// "Turn into a sample…" in a box's menu: what should become of the sound that rings after the last bar, asked at the box.
import { useState, type RefObject } from "react";
import { ActionsAt } from "../look/index.ts";
import { useSelectedBars } from "./buttons.tsx";
import type { Act, Song } from "./model.ts";
import { barsToTake, endings, type ToTake } from "./totake.ts";

/** `bars`: the selected ones, or else the loop. `ask`: opens the question for this box. */
export interface Taking { bars: ToTake; ask: (box: string) => void }

/** `menu` goes beside the boxes, each of which has `data-box-id` within `within`. */
export function useTaking(song: Song, track: string, act: Act, within: RefObject<HTMLElement | null>) {
  const bars = barsToTake(song, useSelectedBars(track)), [asks, set] = useState<{ box: string; from: number; to: number; at: { x: number; y: number } }>();
  const ask = (box: string) => {
    const at = within.current?.querySelector(`[data-box-id="${CSS.escape(box)}"]`)?.getBoundingClientRect();
    if (at && "from" in bars) set({ box, ...bars, at: { x: at.left, y: at.bottom + 4 } });
  };
  const menu = asks && <ActionsAt at={asks.at} label="Turn into a sample" onClose={() => set(undefined)} items={endings((tail) => act.sample(asks.box, asks.from, asks.to, tail))} />;
  return { take: { bars, ask }, menu };
}
