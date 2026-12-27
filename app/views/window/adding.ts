// Adding a track or a clip, and what then becomes chosen.
import { useCallback, useRef } from "react";
import type { Act, View } from "../model.ts";

/** To the tile that's open in Clips, which is there a frame or two later. That also scrolls it into view. */
export const toTile = () => requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(".clips .tile.open")?.focus()));

export function useAdding({ act, view, select, setSlot, setNaming }: { act: Act; view: View; select: (track: string) => void; setSlot: (slot: number) => void; setNaming: (made: { id: string; group?: string }) => void }) {
  // A new track is selected, and in Song its name is ready to type.
  const viewNow = useRef(view);
  viewNow.current = view;
  const addTrack = useCallback(async (after?: string) => {
    const made = await act.addTrack(after);
    if (!made) return;
    select(made.id);
    if (viewNow.current !== "Song") return;
    (document.activeElement as HTMLElement | null)?.blur?.(); // so the field gives the keyboard to the new name, not back to what added it
    setNaming(made);
  }, [act]);
  // A new clip is selected and open. Enter that's held down asks for one, not one after another.
  const adding = useRef(false);
  const addClip = useCallback(async (track: string, at?: number) => {
    if (adding.current) return;
    adding.current = true;
    const made = await act.addClip(track, at);
    adding.current = false;
    if (!made) return;
    select(track);
    setSlot(made.slot);
    toTile();
    return made;
  }, [act]);
  return { addTrack, addClip };
}
