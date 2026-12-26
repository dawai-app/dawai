// Which bars "Turn into a sample" records.
import type { MenuItem } from "../look/index.ts";
import type { Clip, Song, Tail, Track } from "./model.ts";

/** From where to where, in the song's beats, or why there are none. */
export type ToTake = { from: number; to: number } | { why: string };

/** What can become of the sound that still rings after the last bar. The words are designer-2's (#1605). */
export const endings = (take: (tail?: Tail) => void): MenuItem[] => [
  { name: "Cut at the last bar", onPress: () => take() },
  { name: "Let it ring out", onPress: () => take("keep") },
  { name: "Loop, keeping the ring", onPress: () => take("wrap") },
];

/** The bars that are selected in Song. Without those, the ones the clip is on that's being looked at, and else the loop. */
export function barsToTake(song: Pick<Song, "loop">, picked?: readonly [from: number, to: number], on?: { track: Track; clip?: Clip }): ToTake {
  if (picked) return { from: picked[0], to: picked[1] };
  const id = on?.clip?.id, placed = id === undefined ? undefined : on!.track.placed.find((p) => p.clip.id === id && !p.waiting);
  if (placed) return { from: placed.from, to: placed.from + placed.beats };
  // Only what's on the timeline can be recorded, and the loop would be something else than what's shown.
  if (on?.clip) return { why: "This clip isn’t in the song yet. Put it in the song first." };
  const loop = song.loop?.now;
  return loop?.on ? { from: loop.from, to: loop.to } : { why: "Select some bars in Song, or turn on the loop." };
}
