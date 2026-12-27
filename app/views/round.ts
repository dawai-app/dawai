// The way sound, or what a box listens to, already gets from one track to another. A send back along it would go round.
import type { Song } from "./model.ts";

/** One stretch of the way: to this track, which gets it by a send or a plain connection, or by listening. */
export interface Hop { to: string; listens: boolean }

/** The shortest way from `from` to `to`. One through a track with a Delay may be allowed to go round, so it's not given:
 *  dawai decides then, and says so if it won't. */
export function wayRound(song: Pick<Song, "tracks">, from: string, to: string): Hop[] | undefined {
  const late = new Set(song.tracks.filter((t) => t.delays).map((t) => t.id));
  if (late.has(from) || late.has(to)) return undefined;
  const holder = new Map(song.tracks.flatMap((t) => [t, ...t.nodes].map((x) => [x.id, t.id] as const)));
  const next = (at: string): Hop[] => [
    ...(song.tracks.find((t) => t.id === at)?.goes ?? []).map((g) => ({ to: g.to, listens: false })),
    ...song.tracks.filter((t) => [...t.nodes, ...t.controls].some((n) => n.hears?.from.some((id) => holder.get(id) === at))).map((t) => ({ to: t.id, listens: true })),
  ];
  const seen = new Set([from]), ways: Hop[][] = [[]];
  for (const way of ways) {
    for (const hop of next(way.at(-1)?.to ?? from)) {
      if (hop.to === to) return [...way, hop];
      if (seen.has(hop.to) || late.has(hop.to)) continue;
      seen.add(hop.to);
      ways.push([...way, hop]);
    }
  }
  return undefined;
}

/** Said of where the way starts, after its name: "already goes to Drums, then Bass". `name`: what a track is called. */
export function waySays(way: readonly Hop[], name: (id: string) => string): string {
  const [first, ...rest] = way;
  if (!first) return "";
  const at = name(first.to);
  if (first.listens && !rest.length) return `${at} already has it as its sidechain`;
  return rest.reduce((said, hop) => said + (hop.listens ? `, which is ${name(hop.to)}’s sidechain` : `, then ${name(hop.to)}`),
    first.listens ? `${at} already has it as its sidechain, and it goes on` : `already goes to ${at}`);
}
