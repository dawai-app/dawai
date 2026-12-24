// A track's clips on the timeline.
import { useMemo, useRef, useState } from "react";
import { Drawing, attempt, drawGrid, drawPlayhead, fontsLoaded, letters, trackPaint, type Run } from "../look/index.ts";
import { onRows, pitches, placedAt, type Clip, type Placed } from "./model.ts";
import { apart } from "./apart.ts";
import { drawWrong } from "./label.ts";
import { forTrack, type LanePart, type Slots } from "./slot.ts";
import type { Timeline } from "./timeline.ts";

const NARROW = 28; // pixels: a clip narrower than this has no name
const REPEATS = 20; // pixels: closer together than this, repeats have no mark

/** What a clip on the timeline says besides its name, if anything. */
export const says = (clip: Clip) => clip.problem ?? (clip.loading ? "Loading" : undefined);

/** A track's clips on the timeline, and every drawing over them. They're kept until they change, or another one sounds. */
export function Lane({ part, over }: { part: LanePart; over: Slots["over"] }) {
  const { now, track: t, line } = part, drawings = useOver(over, part);
  const { placed, colour, rows } = t, paint = trackPaint(colour), away = t.launched !== undefined, faded = away || !!t.muted;
  const runs = useMemo(() => placed.map((p): Run => ({ notes: says(p.clip) ? [] : onRows({ rows }, p.clip.notes), from: p.from, until: p.from + p.beats, every: p.clip.beats, into: p.into, pitches: pitches({ rows }, p.clip.notes) })), [placed, rows]);
  const label = useMemo(() => placed.map((p) => [p.clip.name, says(p.clip), p.waiting && "waiting to land"].filter(Boolean).join(": ")).join(", ") || "empty", [placed]);
  const lit = () => { const here = faded || t.hushed || t.silent || t.paused ? undefined : placedAt(t, now.beat()); return here ? placed.indexOf(here) : -1; };
  return (
    <Drawing label={`${t.name} on the timeline: ${label}${drawings.words && `. ${drawings.words}`}`} when={() => [placed, rows, colour, faded, line.bars(), lit(), ...line.view, ...drawings.when()]}
        notes={(w, h) => ({ runs: faded ? [] : runs, area: { x: 0, y: 22, w, h: h - 29 }, view: line.view, edge: 1, note: paint.rest.note, lit: { run: lit(), note: paint.lit.note } })}
        draw={(c, w, h, put) => {
          const on = lit();
          drawGrid(c, { x: 0, y: 0, w, h }, line.view, line.bars());
          c.globalAlpha = faded ? 0.4 : 1; // the timeline isn't what's playing here
          c.font = `${letters.strong} 12px ${letters.font}`;
          const shown: { p: Placed; l: number; r: number; ink: string }[] = [];
          placed.forEach((p, i) => {
            const left = line.x(p.from) + 1, right = line.x(p.from + p.beats) - 1, look = paint[i === on ? "lit" : "rest"];
            if (right <= 0 || left >= w || right <= left) return;
            const l = Math.max(-6, left), r = Math.min(w + 6, right); // one that goes on past the edge has no corners there
            c.save();
            c.beginPath();
            c.roundRect(l, 2, r - l, h - 4, 3);
            c.clip();
            c.fillStyle = p.waiting ? paint.tint : look.fill;
            c.fillRect(l, 0, r - l, h);
            c.restore();
            shown.push({ p, l, r, ink: look.text });
          });
          put(c);
          for (const { p, l, r, ink } of shown) {
            const from = Math.max(0, l), wide = Math.min(w, r) - from, words = says(p.clip);
            c.fillStyle = ink;
            if (wide > NARROW) {
              c.fillText(fit(c, p.clip.name, wide - 12), from + 7, 15);
              if (words && !p.clip.problem && c.measureText(words).width <= wide - 12) c.fillText(words, from + 7, 36); // whole or not at all
            }
            if (p.clip.beats * line.beat >= REPEATS) drawRepeats(c, p, line, h);
            if (p.waiting) {
              c.strokeStyle = paint.colour;
              c.lineWidth = 1.5;
              c.setLineDash([4, 3]);
              c.strokeRect(l + 0.5, 2.5, r - l - 1, h - 5);
              c.setLineDash([]);
            }
            if (!p.clip.problem) continue;
            c.save();
            c.globalAlpha = 1; // also where the clips are faded
            const tight = wide < 32; // no room for the space beside it
            drawWrong(c, p.clip.problem, 22, tight ? { left: from, room: wide } : { left: from + 7, room: wide - 14 });
            c.restore();
          }
          c.globalAlpha = 1;
          drawings.still(c, w, h);
        }}
        moves={() => [now.beat(), ...line.moves(), ...drawings.moves()]}
        over={(c, w, h) => { drawings.moving(c, w, h); drawPlayhead(c, line.x(now.beat()), 0, h, t.silent); }} />
  );
}

/** A mark at the foot of a clip wherever its loop starts again. */
function drawRepeats(c: CanvasRenderingContext2D, p: Placed, line: Timeline, h: number) {
  const { beats } = p.clip, first = p.from - (p.into ?? 0) + beats, [from, to] = line.view;
  c.beginPath();
  for (let at = first + Math.max(0, Math.floor((from - first) / beats)) * beats; at < Math.min(to, p.from + p.beats - 0.001); at += beats) {
    const x = line.x(at);
    c.moveTo(x - 3.5, h - 2);
    c.lineTo(x + 3.5, h - 2);
    c.lineTo(x, h - 7);
  }
  c.fill();
}

/** `text`, or as much of it as fits, with "…". How wide each length of it is gets measured once. */
function fit(c: CanvasRenderingContext2D, text: string, wide: number) {
  if (fontsLoaded() !== measured.fonts || measured.widths.size > 5000) measured = { fonts: fontsLoaded(), widths: new Map() };
  let widths = measured.widths.get(text);
  if (!widths) measured.widths.set(text, (widths = Array.from({ length: text.length + 1 }, (_, n) => c.measureText(n < text.length ? text.slice(0, n) + "…" : text).width)));
  if (widths[text.length]! <= wide) return text;
  let n = text.length - 1;
  while (n > 1 && widths[n]! > wide) n--;
  return text.slice(0, n).trimEnd() + "…";
}
let measured = { fonts: 0, widths: new Map<string, number[]>() };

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
