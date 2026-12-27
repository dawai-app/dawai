// The track the panel below shows, when the person has selected none or the selected one goes.
import { useEffect, useRef, useState } from "react";
import { clipId, type Keeping } from "../kept.ts";
import { drawn, type Act, type Song, type View } from "../model.ts";

export function useSelected({ song, act, view, open, selected, select, keeping }: { song: Song; act: Act; view: View; open: boolean; selected?: string; select: (track: string | undefined) => void; keeping: Keeping }) {
  // The panel below shows a track also before the person has selected one: the first, and when the selected one is removed,
  // the one after it, or the one before. The window picks it, so agents aren't told of it. A new track that's selected
  // before the song has it is waited for.
  const listed = drawn(song).map((t) => t.id), [order, setOrder] = useState<string[]>([]);
  if (selected && listed.includes(selected)) {
    if (order.join() !== listed.join()) setOrder(listed);
  } else if ((view !== "Song" || open) && listed.length && (!selected || order.includes(selected))) {
    const at = order.indexOf(selected ?? ""), stays = (id: string) => listed.includes(id);
    select(order.slice(at + 1).find(stays) ?? order.slice(0, Math.max(0, at)).reverse().find(stays) ?? listed[0]);
  }

  // The selected track goes while the panel below shows it. Of one that was still heard it's been said all along.
  const watched = view !== "Song" || open ? selected : undefined, there = drawn(song).find((t) => t.id === watched), had = useRef<{ id: string; name: string; leaving: boolean }>(undefined);
  /** The clip that the editor shows, for "Add player". Read when it's asked for, since the editor alone knows which. */
  const openClip = () => {
    const t = open ? drawn(song).find((t) => t.id === watched) : undefined; // a shut panel shows no clip
    const clip = t && [...t.clips, ...t.placed.map((p) => p.clip)].find((c) => c && clipId(t, c) === keeping.shown);
    return t && clip?.id !== undefined ? { id: clip.id, name: clip.name, track: t.name } : undefined;
  };
  useEffect(() => {
    const was = had.current;
    had.current = there && { id: there.id, name: there.name, leaving: !!there.leaving };
    if (was && !was.leaving && !drawn(song).some((t) => t.id === was.id)) act.lostTrack(was.id, was.name);
  }, [there, watched]);
  return openClip;
}
