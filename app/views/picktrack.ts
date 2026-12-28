// Picking a track on the screen: the one a sidechain follows, or the one a device moves to. Its name is clicked, wherever
// it stands. A track with several Notes boxes then asks which of them is followed (see connecting.tsx).
import { channels, type Node, type Song } from "./model.ts";
import { waySays, wayRound } from "./round.ts";

export type ForTrack = "sidechain" | "move";

/** Every way a track's name is drawn: in the three views and in the mixer. */
export const NAMES = "button.track-name, button.mx-name, button.mx-to";

/** The track a device or a control is on. */
export const holderOf = (song: Song, id: string) => channels(song).find((t) => [...t.nodes, ...t.controls].some((n) => n.id === id));

/** The Notes boxes of a track, where it has several: each can be followed by itself. */
export const boxesOf = (song: Song, track: string): readonly Node[] => {
  const boxes = channels(song).find((t) => t.id === track)?.nodes.filter((n) => n.holds && !n.inside) ?? [];
  return boxes.length > 1 ? boxes : [];
};

/** What a track, or one of its Notes boxes, is called where a sidechain follows it: "Kick", or "Drums: Kick". */
export function followed(song: Pick<Song, "tracks">, id: string): string | undefined {
  for (const t of song.tracks) {
    if (t.id === id) return t.name;
    const box = t.nodes.find((n) => n.id === id);
    if (box) return `${t.name}: ${box.name}`;
  }
  return undefined;
}

/** What a press on this name would pick: `id`, or `no` for why it can't be. Nothing for anything else. */
export function trackHit(song: Song, what: ForTrack, from: string, on: Element): { to: Element; id: string; name: string } | { no: string } | undefined {
  const button = on.closest<HTMLElement>(NAMES);
  if (!button) return undefined;
  const at = button.dataset.trackName ?? button.dataset.dropTrack ?? button.closest<HTMLElement>("[data-track]")?.dataset.track;
  const own = holderOf(song, from), track = channels(song).find((t) => t.id === at);
  if (!own || !track) return undefined;
  const found = { to: button, id: track.id, name: track.name };
  if (what === "move") {
    const node = own.nodes.find((n) => n.id === from);
    if (track === own) return undefined;
    return track.id === "main" && (!node?.takes || node.holds) ? { no: "Only effects can go on Master." } : found;
  }
  if (track.id === "main") return undefined;
  // Its own track, but only for one of its Notes boxes.
  if (track === own) return boxesOf(song, track.id).length ? found : undefined;
  // It would get its own sound back.
  const way = own.id === "main" ? undefined : wayRound(song, own.id, track.id);
  const called = (id: string) => channels(song).find((t) => t.id === id)?.name ?? "";
  return way ? { no: `${own.name}: ${waySays(way, called)}, and sound can’t go in a circle.` } : found;
}
