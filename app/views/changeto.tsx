// A box's "Replace…": the panel of "+ Add", with what can take the box's place.
import { useEffect, useState, type RefObject } from "react";
import { AddPanel, canReplace, type Changing } from "./addnode.tsx";
import type { Act, Channel, Node, Song } from "./model.ts";

/** `of`: what a box's menu does for it, or nothing where nothing can take its place. `panel`: goes beside the boxes, each of
 *  which has `data-box-id` within `within`. `changed`: the box that has just become another. */
export function useChangeTo(song: Song, track: Channel, act: Act, within: RefObject<HTMLElement | null>, changed: (box: string) => void) {
  const [open, set] = useState<{ under: HTMLElement; box: Changing }>(), [done, setDone] = useState<string>();
  const of = (n: Node) => {
    const is = act.boxIs?.(n.id);
    if (!act.swapNode || !is || !song.modules?.some((m) => canReplace(m, track, { id: n.id, ...is }))) return undefined;
    return () => set({ under: within.current!.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(n.id)}"]`)!, box: { id: n.id, name: n.name, inside: n.inside, ...is } });
  };
  // The box stays where it is and stays chosen, and the keyboard goes back to it.
  useEffect(() => {
    if (done === undefined) return;
    setDone(undefined);
    changed(done);
    within.current?.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(done)}"] [data-item]`)?.focus();
  }, [done]);
  const panel = open && <AddPanel under={open.under} change={open.box} song={song} track={track} act={act} onClose={() => set(undefined)} onAdded={(id) => { set(undefined); setDone(id); }} />;
  return { of, panel };
}
