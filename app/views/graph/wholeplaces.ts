// Which column each track's card stands in, and which tracks are heard.
import { drawn, runs, sounding, type Channel, type Song, type Track } from "../model.ts";

/** The tracks that nothing goes into are rows, in their order. One that others go into, by its output or a send, stands to
 *  the right of all of those: `hubs[0]` is the first column after the rows. Master isn't among them: it's last. */
export function columns(tracks: readonly Track[]): { rows: Track[]; hubs: Track[][] } {
  const into = new Map<string, Track[]>(tracks.map((t) => [t.id, []]));
  for (const t of tracks) for (const g of t.goes ?? []) into.get(g.to)?.push(t);
  const levels = new Map<string, number>(), seen = new Set<string>();
  // Sound can only go round through a Delay. Then the way back doesn't count.
  const level = (t: Track): number => {
    const known = levels.get(t.id);
    if (known !== undefined) return known;
    seen.add(t.id);
    const at = into.get(t.id)!.reduce((most, from) => (seen.has(from.id) && !levels.has(from.id) ? most : Math.max(most, level(from) + 1)), 0);
    levels.set(t.id, at);
    return at;
  };
  const rows: Track[] = [], hubs: Track[][] = [];
  for (const t of tracks) {
    const at = level(t);
    if (!at) rows.push(t);
    else (hubs[at - 1] ??= []).push(t);
  }
  return { rows, hubs: hubs.filter(Boolean) };
}

/** The tracks that are heard, each by what's on it: its clip's name, or "playing" when it's only others that play through it. */
export function heardTracks(tracks: readonly Track[], beat: number): Map<string, string> {
  const heard = new Map<string, string>(), by = new Map(tracks.map((t) => [t.id, t]));
  const through = (from: Track) => {
    for (const g of from.goes ?? []) {
      const to = by.get(g.to);
      if (!to || heard.has(to.id) || to.muted || to.hushed || to.silent || to.paused) continue;
      heard.set(to.id, runs(to, beat)?.name ?? "playing");
      through(to);
    }
  };
  for (const t of tracks) {
    const clip = sounding(t, beat);
    if (clip) heard.set(t.id, clip.name);
  }
  for (const t of tracks) if (heard.has(t.id)) through(t);
  return heard;
}

/** Whether sound goes through it now, so that it's bright. Master's does while any track is heard. */
export function heard(song: Song, track: Channel, beat: number): boolean {
  const all = heardTracks(drawn(song), beat);
  if (track.id === "main") return all.size > 0;
  const t = track as Track;
  return all.has(t.id) && !t.muted && !t.hushed;
}
