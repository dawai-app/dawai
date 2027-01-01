// A track's clips on the timeline.
import { useMemo, useRef, useState } from "react";
import { Drawing, attempt, colours, drawGrid, drawNotes, drawPlace, drawPlayhead, drawSelected, fontsLoaded, letters, trackPaint, type Area, type Run } from "../look/index.ts";
import { onRows, pitches, placedAt, reachesNothing, type Leaving, type Placed } from "./model.ts";
import { saidLeaving } from "./leaving.tsx";
import { apart } from "./apart.ts";
import { drawWrong } from "./label.ts";
import { cutAt, dimAfter, drawEndLine } from "./end.ts";
import { drawMarkerLine } from "./marker.ts";
import type { Picked } from "./picked.ts";
import { stepOf } from "./grid.tsx";
import { stepLong } from "./snap.ts";
import { forTrack, type LanePart, type Slots } from "./slot.ts";
import type { Timeline } from "./timeline.ts";

const NARROW = 28; // pixels: a clip narrower than this has no name
const REPEATS = 20; // pixels: closer together than this, repeats have no mark

/** A track's clips on the timeline, and every drawing over them. They're kept until they change, or another one sounds.
 *  `picked`: what's selected or dragged is drawn over them on every change of it. */
export function Lane({ part, over, picked }: { part: LanePart; over: Slots["over"]; picked: Picked }) {
  const { now, track: t, line } = part, drawings = useOver(over, part);
  const names = useRef<Area[]>([]); // where the clips' names are drawn: the playhead passes behind them
  const { colour, rows } = t, paint = trackPaint(colour), away = t.launched !== undefined, faded = away || !!t.muted || reachesNothing(t);
  /** Those of the song, and those that are only still heard. */
  const placed: (Placed & { leaving?: Leaving })[] = useMemo(() => [...t.placed, ...(t.lingering ?? []).flatMap(({ clip, from, beats, into, leaving }) => (from === undefined ? [] : [{ clip, from, beats: beats!, into, leaving }]))], [t.placed, t.lingering]);
  const runs = useMemo(() => placed.map((p): Run => ({ notes: t.lack?.all ? [] : onRows({ rows }, p.clip.notes), from: p.from, until: p.from + p.beats, every: p.clip.beats, into: p.into, pitches: pitches({ rows }, p.clip.notes) })), [placed, rows, t.lack?.all]);
  const end = part.song.end;
  const label = useMemo(() => placed.map((p) => [p.clip.name, t.lack?.says, p.waiting && "waiting to land", p.leaving && saidLeaving(p.leaving), end !== undefined && p.from >= end - 0.001 && "after the end marker"].filter(Boolean).join(": ")).join(", ") + (t.lack && placed.length ? `. ${t.lack.why}` : "") || "empty", [placed, t.lack, end]);
  /** Without the notes of those being moved. Each keeps its place in the list, as that says which one is lit. */
  // No notes of one that's dragged away, and none after the end, as on a muted track.
  const here = () => {
    const gone = picked.lifted(t), cut = cutAt(part.song, line), all = cut === undefined ? runs : runs.map((r) => ({ ...r, until: Math.max(r.from, Math.min(r.until, cut)) }));
    return gone ? all.map((r, i) => (gone.has(placed[i]!.clip.id!) ? { ...r, notes: [] } : r)) : all;
  };
  const lit = () => { if (now.beat() >= (cutAt(part.song, line) ?? Infinity)) return -1; const here = faded || t.hushed || t.paused ? undefined : placedAt(t, now.beat()); return here ? t.placed.indexOf(here) : placed.findIndex((p) => p.leaving && !faded && !t.hushed && !t.paused && now.beat() >= p.from && now.beat() < p.from + p.beats); };
  return (
    <Drawing label={`${t.name} on the timeline: ${label}${drawings.words && `. ${drawings.words}`}`} when={() => [placed, rows, t.lack, colour, faded, !!t.leaving, picked.lifted(t), line.bars(), lit(), cutAt(part.song, line), part.song.endComing?.at, ...line.view, ...drawings.when()]}
        notes={(w, h) => ({ runs: faded ? [] : here(), area: { x: 0, y: 22, w, h: h - 29 }, view: line.view, edge: 1, note: paint.rest.note, lit: { run: lit(), note: paint.lit.note } })}
        draw={(c, w, h, put) => {
          const on = lit();
          drawGrid(c, { x: 0, y: 0, w, h }, line.view, line.bars());
          const cut = cutAt(part.song, line), xe = cut === undefined ? Infinity : line.x(cut);
          drawEndLine(c, line, 0, h, cut, part.song.endComing?.at); // behind the clips
          c.globalAlpha = faded ? 0.4 : 1; // the timeline isn't what's playing here
          c.font = `${letters.strong} 12px ${letters.font}`;
          const shown: { p: (typeof placed)[number]; l: number; r: number; ink: string; ground: string }[] = [];
          const gone = picked.lifted(t), usual = c.globalAlpha;
          placed.forEach((p, i) => {
            if (gone?.has(p.clip.id!)) return;
            const left = line.x(p.from) + 1, right = line.x(p.from + p.beats) - 1, look = paint[i === on ? "lit" : "rest"];
            if (right <= 0 || left >= w || right <= left) return;
            const l = Math.max(-6, left), r = Math.min(w + 6, right); // one that goes on past the edge has no corners there
            c.fillStyle = p.waiting ? paint.tint : look.fill;
            c.beginPath();
            c.roundRect(l, 2, r - l, h - 4, 3);
            if (r <= xe) c.fill(); // Not by way of a clip, which is slow when there are hundreds, in every frame of a scroll.
            else { // silent from `xe` on
              c.save();
              c.clip();
              if (xe > l) c.fillRect(l, 0, xe - l, h);
              c.globalAlpha = 0.4;
              c.fillRect(Math.max(l, xe), 0, r - Math.max(l, xe), h);
              c.restore();
            }
            shown.push({ p, l, r, ink: look.text, ground: p.waiting ? paint.tint : look.fill });
          });
          put(c);
          names.current = [];
          for (const { p, l, r, ink, ground } of shown) {
            const from = Math.max(0, l), wide = Math.min(w, r) - from, words = t.lack?.says ?? p.leaving?.words;
            c.globalAlpha = l >= xe - 1 ? 0.4 : usual;
            c.fillStyle = ink;
            if (wide > NARROW) {
              const name = fit(c, p.clip.name, wide - 12);
              c.fillText(name, from + 7, 15);
              names.current.push({ x: from + 7, y: 4, w: wideOf(c, name), h: 15 });
              const long = words && !t.lack?.wrong ? wideOf(c, words) : Infinity;
              if (long <= wide - 12) { // whole or not at all, on the clip's own ground so that no note is drawn through it
                c.fillStyle = ground;
                c.fillRect(from + 3, 24, long + 8, 17);
                c.fillStyle = ink;
                c.fillText(words!, from + 7, 36);
              }
            }
            if (p.clip.beats * line.beat >= REPEATS) drawRepeats(c, p, line, h, cut);
            if (p.waiting || p.leaving || t.leaving) {
              c.strokeStyle = p.waiting ? paint.colour : colours.ink; // on a clip that stays filled, its own colour wouldn't show
              c.lineWidth = 1.5;
              c.setLineDash([4, 3]);
              c.strokeRect(l + 0.5, 2.5, r - l - 1, h - 5);
              c.setLineDash([]);
            }
            if (!t.lack?.wrong) continue;
            c.save();
            c.globalAlpha = 1; // also where the clips are faded
            const tight = wide < 32; // no room for the space beside it
            drawWrong(c, t.lack.says, 22, tight ? { left: from, room: wide } : { left: from + 7, room: wide - 14 });
            c.restore();
          }
          c.globalAlpha = 1;
          drawings.still(c, w, h);
        }}
        moves={() => [now.beat(), part.song.playMarker, picked.changes, part.grid, ...line.moves(), ...drawings.moves()]}
        over={(c, w, h) => { drawings.moving(c, w, h); drawPicked(c, w, h, part, picked); drawMarkerLine(c, line, h, part.song.playMarker, names.current); drawPlayhead(c, line.x(now.beat()), 0, h, names.current); }} />
  );
}

/** The selected bars, the edge of each selected clip, what's being moved here, and the keyboard's place. */
function drawPicked(c: CanvasRenderingContext2D, w: number, h: number, { track: t, line, song, grid }: LanePart, { clips, bars, place, draft }: Picked) {
  const [from, to] = line.view;
  if (bars?.tracks.includes(t.id)) {
    const l = line.x(bars.from), r = line.x(bars.to);
    c.save();
    c.fillStyle = colours.ink;
    c.globalAlpha = 0.14;
    c.fillRect(l, 0, r - l, h);
    c.globalAlpha = 1;
    c.fillRect(l, 0, 2, h);
    c.fillRect(r - 2, 0, 2, h);
    if (bars.tracks[0] === t.id) c.fillRect(l, 0, r - l, 2);
    if (bars.tracks.at(-1) === t.id) c.fillRect(l, h - 2, r - l, 2);
    c.restore();
  }
  // An edge that's far out of sight is only drawn as far as just past the window.
  const box = (at: number, long: number) => { const l = Math.max(-6, line.x(at) + 1), r = Math.min(w + 6, line.x(at + long) - 1); return { x: l, y: 2, w: Math.max(4, r - l), h: h - 4 }; };
  const seen = (at: number, long: number) => at < to && at + long > from;
  if (clips.size) for (const p of t.placed) if (clips.has(p.clip.id!) && !draft?.lifted.has(p.clip.id!) && seen(p.from, p.beats)) drawSelected(c, box(p.from, p.beats));
  for (const { track, at, is } of draft?.to ?? []) {
    if (track !== t.id || !seen(at, is.beats)) continue;
    const a = box(at, is.beats), paint = trackPaint(t.colour).rest, p = { ...is, from: at }, { clip } = is, start = at - (is.into ?? 0), left = Math.max(0, a.x), wide = Math.min(w, a.x + a.w) - left;
    c.save();
    c.beginPath();
    c.roundRect(a.x, a.y, a.w, a.h, 3);
    c.clip();
    c.fillStyle = paint.fill; // it isn't sounding here yet
    c.fillRect(a.x, 0, a.w, h);
    if (!t.lack?.all) for (let s = start + Math.max(0, Math.floor((from - start) / clip.beats)) * clip.beats; s < Math.min(to, at + is.beats); s += clip.beats) drawNotes(c, onRows(t, clip.notes).filter((n) => s + n.at > at - 1e-4 && s + n.at < at + is.beats), { x: 0, y: 22, w, h: h - 29 }, [from - s, to - s], pitches(t, clip.notes), paint);
    c.fillStyle = paint.text;
    c.font = `${letters.strong} 12px ${letters.font}`;
    if (wide > NARROW) c.fillText(fit(c, clip.name, wide - 12), left + 7, 15);
    if (clip.beats * line.beat >= REPEATS) drawRepeats(c, p, line, h);
    const cut = cutAt(song, line);
    if (cut !== undefined) dimAfter(c, line.x(cut), w, h); // dragged past the end, it's seen to go dim
    c.restore();
    drawSelected(c, a);
  }
  // Where a selected clip begins, its edge says it already, and the place would cover its name.
  if (place?.track === t.id && !t.placed.some((p) => p.from === place.at && clips.has(p.clip.id!))) drawPlace(c, { x: line.x(place.at) + 7, y: 9, w: Math.max(6, stepLong(song, place.at, stepOf(grid, line.beat)) * line.beat - 14), h: h - 18 });
}

/** A mark at the foot of a clip wherever its loop starts again. From where the song ends, `cut`, they're dim. */
function drawRepeats(c: CanvasRenderingContext2D, p: Placed, line: Timeline, h: number, cut = Infinity) {
  const { beats } = p.clip, first = p.from - (p.into ?? 0) + beats, [from, to] = line.view;
  const usual = c.globalAlpha;
  let dim = false;
  c.beginPath(); // one for all the marks, and a second from the end on: a long song has thousands
  for (let at = first + Math.max(0, Math.floor((from - first) / beats)) * beats; at < Math.min(to, p.from + p.beats - 0.001); at += beats) {
    if (!dim && at >= cut - 0.001) {
      c.fill();
      c.beginPath();
      c.globalAlpha = 0.4;
      dim = true;
    }
    const x = line.x(at);
    c.moveTo(x - 3.5, h - 2);
    c.lineTo(x + 3.5, h - 2);
    c.lineTo(x, h - 7);
  }
  c.fill();
  c.globalAlpha = usual;
}

/** `text`, or as much of it as fits, with "…". How wide each length of it is gets measured once. */
function fit(c: CanvasRenderingContext2D, text: string, wide: number) {
  forget();
  let widths = measured.widths.get(text);
  if (!widths) measured.widths.set(text, (widths = Array.from({ length: text.length + 1 }, (_, n) => c.measureText(n < text.length ? text.slice(0, n) + "…" : text).width)));
  if (widths[text.length]! <= wide) return text;
  let n = text.length - 1;
  while (n > 1 && widths[n]! > wide) n--;
  return text.slice(0, n).trimEnd() + "…";
}
/** How wide a clip's words are, in the lanes' letters. Measured once: asking on every frame of a scroll is slow. */
function wideOf(c: CanvasRenderingContext2D, text: string) {
  forget();
  let wide = measured.words.get(text);
  if (wide === undefined) measured.words.set(text, (wide = c.measureText(text).width));
  return wide;
}
let measured = { fonts: 0, widths: new Map<string, number[]>(), words: new Map<string, number>() };
function forget() {
  if (fontsLoaded() !== measured.fonts || measured.widths.size > 5000 || measured.words.size > 5000) measured = { fonts: fontsLoaded(), widths: new Map(), words: new Map() };
}

/** Every drawing over one track. If one fails, the lane and the others stay as they were, and the lane says which. */
function useOver(over: Slots["over"], part: LanePart) {
  const whos = useRef(new Map<string, object>()).current, failed = useRef(new Set<string>()).current;
  /** `layer`: always the same object for it, so it's reported once and not sixty times a second. */
  const run = (layer: string, step: (who: object) => boolean) => {
    if (!whos.has(layer)) whos.set(layer, {});
    if (step(whos.get(layer)!)) failed.delete(layer);
    else failed.add(layer);
  };
  const all = forTrack(over, part.track), [words, say] = useState("");
  const lists = (layer: string, list: (o: (typeof all)[number]) => readonly unknown[] | undefined) => all.flatMap((o) => {
    let found: readonly unknown[] = [];
    run(`${o.id} ${layer}`, (who) => attempt(who, () => { found = list(o) ?? []; }));
    return [o.id, found.length, ...found];
  });
  return {
    words, // for a screen reader
    when: () => lists("when", (o) => o.still?.when(part)),
    // One that failed is tried again on every frame.
    moves: () => [...lists("moves", (o) => o.moves?.(part)), part.kept.changes, failed.size ? {} : undefined],
    still: (c: CanvasRenderingContext2D, w: number, h: number) => all.forEach((o) => o.still && run(`${o.id} still`, (who) => apart(c, who, () => o.still!.draw(c, w, h, part)))),
    moving: (c: CanvasRenderingContext2D, w: number, h: number) => {
      all.forEach((o) => o.moving && run(`${o.id} moving`, (who) => apart(c, who, () => o.moving!(c, w, h, part))));
      const names = all.filter((o) => ["when", "still", "moves", "moving"].some((l) => failed.has(`${o.id} ${l}`))).map((o) => o.name);
      const words = names.length ? `${names[0]}${names.length > 1 ? ` and ${names.length - 1} more` : ""} failed` : "";
      if (words) apart(c, failed, () => drawWrong(c, words, h - 21, { right: w - 4 }));
      say(words);
    },
  };
}
