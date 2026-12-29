// Where the song ends, for playing and export: where somebody has set it, or else where the last clip on the timeline does.
// After an end that's set nothing on the timeline is heard.
import { colours, type MenuItem } from "../look/index.ts";
import { barAt, beatFrom, startOf, through } from "./bars.ts";
import { nearestLine } from "./loop.ts";
import type { Act, Song } from "./model.ts";
import type { Stretch } from "./timeline.ts";

/** Once somebody has set it, nothing says that it can be dragged: they know. */
export const endHint = (song: Pick<Song, "end">) => (song.end === undefined ? "Playback and exports stop here. Drag it to set the end." : "Playback and exports stop here.");
export const AFTER = "After the end marker. Not played or exported.";

export const clipsEnd = (song: Pick<Song, "tracks">) => song.tracks.reduce((most, t) => t.placed.reduce((m, p) => Math.max(m, p.from + p.beats), most), 0);
/** Nothing in a song with no clips and no end that's set. */
export const endOf = (song: Pick<Song, "tracks" | "end">) => song.end ?? (clipsEnd(song) || undefined);
/** Where a file of the song ends. That's the song as it's written, so what still waits to land is in it and what's leaving isn't. */
export const fileEnd = (song: Pick<Song, "tracks" | "end" | "endComing">) => (song.endComing ? song.endComing.at : song.end)
  ?? clipsEnd({ tracks: song.tracks.filter((t) => !t.leaving) });
/** The end that's set, with where a hand has it while it's dragged. What's after it is dim. */
export const cutAt = (song: Pick<Song, "end">, line: Stretch) => line.draftEnd ?? song.end;

/** "bar 65", or "bar 65, beat 3". */
export const endWords = (song: Pick<Song, "time">, at: number) => {
  const bar = barAt(song, at), beat = Math.floor(song.time.beatAt(Math.round(at * 960)));
  return Math.abs(startOf(song, bar) - at) < 0.001 ? `bar ${bar}` : `bar ${bar}, beat ${beat}`;
};

/** The bar line or, `byBeat`, the beat nearest to there. Never the song's start: an end is after it. */
export function endNear(song: Pick<Song, "time">, beat: number, byBeat: boolean, most: number) {
  const at = Math.max(0, beat);
  if (byBeat) {
    const after = beatFrom(song, Math.max(0, at - 0.001), 1), before = beatFrom(song, after, -1);
    return Math.min(most, Math.max(beatFrom(song, 0, 1), after - at < at - before ? after : before));
  }
  return Math.min(most, startOf(song, Math.max(2, nearestLine(song, at))));
}

/** A bar or a beat on from where it is. Nothing when there's no further to go. */
export function endStep(song: Pick<Song, "time">, at: number, way: 1 | -1, byBeat: boolean, most: number) {
  const bar = barAt(song, at), mid = through(song, at) > 0.0005;
  const to = byBeat ? beatFrom(song, at, way) : startOf(song, way > 0 ? bar + 1 : mid ? bar : bar - 1);
  return to > 0.0005 && to <= most && Math.abs(to - at) > 0.0005 ? to : undefined;
}

/** "Set end marker here", at a bar line, and "Remove end marker" once one is set. */
export function endItems(song: Pick<Song, "end">, act: Act, here: number): MenuItem[] {
  return [
    { name: "Set end marker here", disabled: here <= 0, onPress: () => act.setEnd(here) },
    ...(song.end !== undefined ? [{ name: "Remove end marker", onPress: () => act.setEnd(undefined) }] : []),
  ];
}

/** The end that's set, as a thin line. Dashed: where a change that waits will set it. */
export function drawEndLine(c: CanvasRenderingContext2D, line: Stretch, from: number, to: number, set?: number, coming?: number) {
  c.lineWidth = 1;
  c.strokeStyle = colours.dim;
  for (const [at, dashed] of [[set, false], [coming === set ? undefined : coming, true]] as const) {
    if (at === undefined) continue;
    const x = Math.round(line.x(at)) - 0.5;
    c.setLineDash(dashed ? [4, 3] : []);
    c.beginPath();
    c.moveTo(x, from);
    c.lineTo(x, to);
    c.stroke();
  }
  c.setLineDash([]);
}

/** For a lane of automation or stutter, once all is drawn on it: what's after the end that's set is dim. */
export function dimAfter(c: CanvasRenderingContext2D, x: number, w: number, h: number) {
  if (x >= w) return;
  c.save();
  c.globalCompositeOperation = "destination-out";
  c.globalAlpha = 0.6;
  c.fillStyle = colours.dark;
  c.fillRect(Math.max(0, x), 0, w, h);
  c.restore();
}
