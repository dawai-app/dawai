// A clip's notes in the note editor: a piano roll, or steps on drums. The tab in tabs/notes.tsx shows it.
import { useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore, type CSSProperties, type PointerEvent as Press } from "react";
import { Drawing, hintOn, colours, drawGrid, drawNotes, drawPlace, drawPlayhead, drawSelected, heard, letters, trackPaint, useFrame, type Note, type Run } from "../look/index.ts";
import { boxOf, stepOf } from "./grid.tsx";
import { barFoot, barHigh, barsOf, chosenIn, ownBars, pitchName, reached, repeatsIn, shown, type Loop } from "./notes.ts";
import { position } from "./bars.ts";
import { usePencil } from "./pencil.tsx";
import { follow } from "./drag.ts";
import { useTried } from "./tried.ts";
import { onRows } from "./model.ts";
import { boxUnder } from "./steps.ts";
import { OTHER, boxes, firstTop, many, repeats, rowHigh, rowsOf } from "./rows.ts";
import { drawNumbers } from "./ruler.tsx";
import { useScrolling } from "./scroll.ts";
import { stepLong } from "./snap.ts";
import type { TabPart } from "./slot.ts";
import { useWide, Zooming } from "./timeline.ts";

const NONE: Note[] = [];
const KEYS = 34, NAMES = 60; // pixels: the strip left of the first beat, with a piano's keys or the drums' names
const FULL = 0.8; // of a row: how much of it a note or a box fills
const EDGED = 8; // pixels: a waiting note narrower than this has no dashed edge
const REPEATS = 20; // pixels: closer together than this, repeats have no line, as in Song
const NEVER = "Not played: the clip is shorter than its loop.";
const black = (pitch: number) => [1, 3, 6, 8, 10].includes(pitch % 12);

/** The clip's notes, repeated from `from` until `until`. The rows scroll in a box of their own. What's drawn stays put in it
 *  and is drawn from where it's scrolled to, so the notes and what's beside them are always at the same place. */
export function Roll(part: TabPart & { inClip: NonNullable<TabPart["inClip"]> }) {
  const { track, grid, kept, inClip, song } = part;
  const { line, at, clip, id, from, until, into, heard: sounds, played } = inClip, every = clip.beats, own = clip.notes;
  const rows = useMemo(() => rowsOf(track.rows, own), [track.rows, own]), { names, low, high } = rows, count = many(rows);
  const box = useRef<HTMLDivElement>(null), area = useRef<HTMLDivElement>(null), list = useRef<HTMLDivElement>(null), around = useRef<HTMLDivElement>(null), top = useRef(0);
  const [tall, measure] = useState(0), row = rowHigh(rows, tall), all = row * count;
  useLayoutEffect(() => {
    const look = () => measure(box.current!.clientHeight), watch = new ResizeObserver(look);
    look();
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  useWide(area, line);
  useScrolling(around, line instanceof Zooming ? line : undefined, () => area.current!.getBoundingClientRect().left, true);
  // Each clip is where it was left. Only a person moves it, so not when its notes change.
  const place = `top ${id}`;
  useLayoutEffect(() => {
    if (!tall) return;
    // As high as it is now: `tall` can be from before the panel took its height.
    box.current!.scrollTop = kept.get(place, firstTop(rows, box.current!.clientHeight));
    top.current = box.current!.scrollTop;
  }, [place, !tall]);
  useFrame(() => {
    const e = list.current, to = `translateY(${-top.current}px)`;
    if (e && e.style.transform !== to) e.style.transform = to;
  });

  const tried = useTried(track.id, () => part.act), down = tried.down;
  const pencil = usePencil({ part, box, area, tried, rows: () => ({ high, row, top: top.current }) });
  /** A press on a key or a drum's name, and a drag along them. */
  function pressKey(e: Press<HTMLElement>) {
    if (e.button || e.ctrlKey) return;
    const from = e.currentTarget.getBoundingClientRect().top;
    /** The note of the row there. "Other notes" has none of its own. */
    const at = (m: { clientY: number }) => {
      const index = Math.floor((m.clientY - from + top.current) / row);
      return track.rows ? track.rows[index]?.note : Math.max(0, Math.min(127, high - index));
    };
    const pitch = at(e);
    e.preventDefault(); // nothing is marked as text on the way
    if (pitch === undefined) return;
    tried.press(e.pointerId, pitch, 96, true);
    follow(e, { move: (m) => { const to = at(m); if (to !== undefined) tried.to(to); }, over: tried.stop });
  }
  /** What's chosen and being dragged here. */
  const chosen = () => chosenIn(kept, id);
  // What's selected, or where the place is, for a screen reader.
  const said = useSyncExternalStore(kept.watch, () => {
    const { ids, place } = chosen();
    if (ids.size > 1) return `${ids.size} notes selected`;
    const one = ids.size ? clip.notes.find((n) => ids.has(n.id!)) : undefined, at = place ?? one;
    const row = track.rows ? (track.rows.find((r) => r.note === at?.pitch)?.name ?? OTHER) : at && pitchName(at.pitch);
    if (!at) return "";
    // On drums it says what's in the box, so switching it is heard.
    const there = pencil.hitsHere(), held = there && (there.length > 1 ? `${there.length} hits` : there.length ? `velocity ${Math.round(there[0]!.loud * 127)}` : "empty");
    return `${row}, ${position(ownBars(song, clip), at.at)}, ${held ?? (one ? "selected" : "the place")}`;
  });
  /** The row whose velocities show on drums: the one the place is on, or the top one. -1 for "Other notes". */
  const stripRow = () => { const place = chosen().place; return !track.rows ? undefined : !place ? track.rows[0]?.note : (track.rows.find((r) => r.note === place.pitch)?.note ?? -1); };
  const shownRow = useSyncExternalStore(kept.watch, () => stripRow() ?? -2), rowName = track.rows ? (track.rows.find((r) => r.note === shownRow)?.name ?? OTHER) : "";
  const loud = useSyncExternalStore(kept.watch, () => pencil.loudness());
  // Without the notes that are being dragged: those are drawn on top, so the rest aren't drawn again on every move.
  const lifted = () => chosen().drafts.map((d) => d.lifted);
  // What waits for its bar is drawn by itself, pale, and never lights up: it hasn't been heard.
  const coming = track.coming?.notes, waits = rows.notes.filter((n) => coming?.has(n.id!)), waiting = waits.map((n) => n.id).join();
  const landed = (notes: typeof NONE) => (waits.length ? notes.filter((n) => !coming!.has(n.id!)) : notes);
  const unlifted = (notes: typeof NONE) => { const gone = lifted().filter((l) => l.size); return gone.length ? notes.filter((n) => !gone.some((l) => l.has(n.id!))) : notes; };
  const picture = useRef<{ of: readonly unknown[]; runs: Run[] }>(undefined);
  const runs = () => {
    const of = [rows, from, until, every, into, waiting, ...lifted()], was = picture.current;
    if (was && was.of.length === of.length && was.of.every((x, i) => x === of[i])) return was.runs;
    return (picture.current = { of, runs: [{ notes: landed(unlifted(rows.notes)), from, until, every, into, pitches: [low, high] }] }).runs;
  };
  const paint = trackPaint(track.colour);
  const notes = (w: number) => ({ x: 0, y: -top.current, w, h: all }), tallest = row * FULL, step = () => (names ? boxOf(grid) : 0);
  const strip = { "--strip": `${names ? NAMES : KEYS}px` } as CSSProperties;
  /** Dims what isn't the clip's, `h` high: left and right of it, and what of its loop the song never plays. */
  const dim = (c: CanvasRenderingContext2D, w: number, h: number) => {
    const x = (beat: number) => Math.max(0, Math.min(w, line.x(beat)));
    c.fillStyle = colours.ground;
    c.globalAlpha = 0.7;
    let left = 0;
    for (const [a, b] of played ?? [[from, until] as const]) {
      c.fillRect(left, 0, x(a) - left, h);
      left = x(b);
    }
    c.fillRect(left, 0, w - left, h);
    c.globalAlpha = 1;
  };
  /** Pointing at a part of the loop that's never played says so. */
  const says = (e: { currentTarget: HTMLElement; clientX: number }) => {
    const beat = line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left);
    const never = !!played && beat >= from && beat < until && !played.some(([a, b]) => beat >= a && beat < b);
    // On drums the pencil has its own words there, so only these are ever taken away.
    if (never) hintOn(e.currentTarget, NEVER);
    else if (e.currentTarget.dataset.hint === NEVER) hintOn(e.currentTarget, undefined);
  };
  const lane = (
    <>
    <div className={"lane notes" + (names ? " drums" : "")} style={strip}>
      <div ref={box} className="rows" role="group" tabIndex={0} aria-label={`${clip.name}, ${names ? "steps" : "notes"}`} onKeyDown={pencil.key} onScroll={(e) => { top.current = e.currentTarget.scrollTop; kept.put(place, top.current); }}>
        <div className="stays">
          <div className="strip-rows" onPointerDown={pressKey}>
            {names ? <div ref={list}>{names.map((name, i) => <div key={i} className={down !== undefined && track.rows![i]?.note === down ? "down" : undefined} style={{ height: row }}><span data-hint={name}>{name}</span></div>)}</div>
              : <Drawing moves={() => [top.current, down]} draw={(c, w, h) => drawKeys(c, w, h, top.current, high, row, down)} />}
          </div>
          <div ref={area} className="area" onPointerDown={pencil.press} onDoubleClick={pencil.twice} onPointerMove={(e) => { pencil.point(e); says(e); }}>
            <Drawing label={`${clip.name}: ${clip.notes.length} notes${waits.length ? `, ${waits.length} waiting` : ""}`} when={() => [runs(), played?.join(), paint.editor.note, row, top.current, step(), line.bars(), ...line.view]}
              notes={(w) => ({ runs: runs(), area: notes(w), view: line.view, edge: 0, tallest, note: paint.editor.note })}
              draw={(c, w, box, put) => {
                const h = Math.min(box, all); // nothing under the last drum
                const { view, beat } = line, bars = line.bars(), y = (i: number) => i * row - top.current;
                c.fillStyle = colours.ink;
                for (let i = Math.floor(top.current / row); i < count && y(i) < h; i++) {
                  c.globalAlpha = names ? (i % 2 ? 0.03 : 0.07) : black(high - i) ? 0.05 : 0;
                  c.fillRect(0, y(i), w, row);
                }
                c.globalAlpha = 1;
                drawGrid(c, { x: 0, y: 0, w, h }, view, bars);
                c.fillStyle = colours.ink;
                for (const b of boxes(bars, step(), Math.max(from, view[0]), Math.min(until, view[1]), beat)) {
                  c.globalAlpha = b.strong ? 0.12 : 0.06;
                  for (let i = 0; i < count; i++) c.fillRect(line.x(b.at) + 1, y(i) + (row * (1 - FULL)) / 2, Math.max(1, b.long * beat - 2), row * FULL);
                }
                c.fillStyle = colours.dim;
                c.globalAlpha = 0.5;
                if (every * beat >= REPEATS) for (const b of repeats({ from, until, into, every }, view)) c.fillRect(Math.round(line.x(b)), 0, 1, h);
                c.globalAlpha = 1;
                put(c);
                drawWaiting(c, h);
                dim(c, w, h);
              }}
              moves={() => [at(), sounds?.(), top.current, kept.changes, grid, ...line.moves()]}
              over={(c, w, box) => {
                const h = Math.min(box, all), now = at(), { view } = line;
                if (now >= from && now < until && sounds?.()) {
                  const through = (now - from + into) % every, loop = now - through;
                  const on = heard(landed(unlifted(rows.notes)), every).filter((n) => through >= n.at && through < n.at + n.long).map((n) => {
                    const start = Math.max(from, loop + n.at);
                    return { ...n, at: start, long: Math.min(until, loop + n.at + n.long) - start };
                  });
                  drawNotes(c, on, notes(w), view, [low, high], { ...paint.editor, note: paint.colour }, tallest);
                }
                drawChosen(c, w, h);
                if (now >= view[0] && now <= view[1]) drawPlayhead(c, line.x(now), 0, h, track.silent);
              }} />
          </div>
        </div>
        <div style={{ height: Math.max(0, all - tall), visibility: "hidden" }} />
      </div>
      <div className="velocity">
        {rowName && <span data-hint={rowName}>{rowName}</span>}
        <div className="bars" role="slider" tabIndex={0} aria-label={rowName ? `Velocity, ${rowName}` : "Velocity"} aria-valuemin={1} aria-valuemax={127} aria-valuenow={loud || 1} aria-valuetext={loud ? String(loud) : "No note selected"} onPointerDown={pencil.louder} onPointerMove={says} onKeyDown={pencil.loudKey}>
          <Drawing moves={() => [kept.changes, own, track.rows, from, until, every, into, waiting, played?.join(), paint.editor.note, ...line.moves()]} draw={drawVelocities} />
        </div>
      </div>
    </div>
    <span className="spoken" role="status">{said}</span>
    </>
  );
  /** A bar at each note's start, at every repeat. */
  function drawVelocities(c: CanvasRenderingContext2D, w: number, h: number) {
    const { ids, drafts } = chosen(), row = stripRow(), there = reached(shown(own, drafts), every);
    const mine = row === undefined ? there : there.filter((n) => (row === -1 ? track.rows!.every((r) => r.note !== n.pitch) : n.pitch === row));
    const bars = barsOf(mine, ids), loop: Loop = { from, into, every }, [left, right] = line.view;
    for (const origin of repeatsIn(loop, [Math.max(from, left), Math.min(until, right)])) for (const n of bars) {
      const beat = origin + n.at;
      if (beat < from || beat >= until || beat < left - 1 || beat > right) continue;
      c.fillStyle = ids.has(n.id!) ? colours.ink : paint.editor.note;
      c.globalAlpha = !ids.has(n.id!) && coming?.has(n.id!) ? 0.35 : 1; // pale while it waits, as the note above is
      c.fillRect(Math.round(line.x(beat)), barFoot - barHigh(n.loud), 3, barHigh(n.loud));
    }
    c.globalAlpha = 1;
    if (played) dim(c, w, h);
  }
  /** Notes that wait for their bar, as a new clip in Song: a pale fill and a dashed edge in the track's colour. */
  function drawWaiting(c: CanvasRenderingContext2D, h: number) {
    const all = unlifted(waits);
    if (!all.length) return;
    const tall = Math.max(2, row * FULL), [left, right] = line.view;
    c.save();
    c.fillStyle = paint.tint;
    c.strokeStyle = paint.colour;
    c.lineWidth = 1.5;
    c.setLineDash([4, 3]);
    for (const origin of repeatsIn({ from, into, every }, [Math.max(from, left), Math.min(until, right)])) for (const n of all) {
      const l = Math.max(from, origin + n.at), r = Math.min(until, origin + n.at + n.long), y = (high - n.pitch) * row - top.current + (row - tall) / 2;
      if (r <= l || r <= left || l >= right || y + tall <= 0 || y >= h) continue;
      const x = line.x(l), wide = Math.max(2, (r - l) * line.beat - 1);
      c.fillRect(x, y, wide, tall);
      if (wide >= EDGED) c.strokeRect(x + 0.75, y + 0.75, wide - 1.5, tall - 1.5);
    }
    c.restore();
  }
  /** The notes being dragged, the edge of each selected one and the keyboard's place, at every repeat that's in sight. */
  function drawChosen(c: CanvasRenderingContext2D, w: number, h: number) {
    const { ids, place, drafts, box: area } = chosen();
    if (!ids.size && !place && !drafts.length && !area) return;
    const loop: Loop = { from, into, every }, [left, right] = line.view, repeats = repeatsIn(loop, [Math.max(from, left), Math.min(until, right)]);
    // The draft and the place have real notes. On drums they're drawn on their rows.
    const drafted = onRows(track, drafts.flatMap((d) => d.notes)), tall = Math.max(2, row * FULL), y = (pitch: number) => (high - pitch) * row - top.current + (row - tall) / 2;
    const inSight = (pitch: number) => y(pitch) + tall > 0 && y(pitch) < h;
    /** The part of the line it takes in one repeat, if that shows. */
    const part = (at: number, long: number, origin: number): [number, number] | undefined => {
      const l = Math.max(from, origin + at), r = Math.min(until, origin + at + long);
      return r > l && r > left && l < right ? [l, r] : undefined;
    };
    const box = ([l, r]: [number, number], pitch: number) => ({ x: line.x(l), y: y(pitch), w: Math.max(2, (r - l) * line.beat - 1), h: tall });
    if (drafted.length) {
      const all = repeats.flatMap((origin) => drafted.flatMap((n) => { const p = inSight(n.pitch) && part(n.at, n.long, origin); return p ? [{ ...n, at: p[0], long: p[1] - p[0] }] : []; }));
      drawNotes(c, all, { x: 0, y: -top.current, w, h: count * row }, line.view, [low, high], paint.editor, tallest);
    }
    const all = ids.size || place ? reached(shown(rows.notes, drafts), every) : NONE;
    if (ids.size) {
      const mine = all.filter((n) => ids.has(n.id!) && inSight(n.pitch));
      for (const origin of repeats) for (const n of mine) { const p = part(n.at, n.long, origin); if (p) drawSelected(c, box(p, n.pitch)); }
    }
    if (area) {
      const l = line.x(area.from), t = (high - area.high) * row - top.current;
      c.save();
      c.fillStyle = c.strokeStyle = colours.ink;
      c.globalAlpha = 0.14;
      c.fillRect(l, t, line.x(area.to) - l, (area.high - area.low + 1) * row);
      c.globalAlpha = 1;
      c.strokeRect(l + 0.5, t + 0.5, line.x(area.to) - l - 1, (area.high - area.low + 1) * row - 1);
      c.restore();
    }
    if (!place) return;
    const [spot] = onRows(track, [{ at: place.at, long: 0, pitch: place.pitch, loud: 0 }]), pitch = spot!.pitch;
    if (!inSight(pitch)) return;
    const there = track.rows ? undefined : all.find((n) => n.pitch === pitch && Math.abs(n.at - place.at) < 1e-4), by = stepOf(grid, line.beat);
    const cells = track.rows ? boxes(line.bars(), step(), from, until, line.beat) : [];
    for (const origin of repeats) {
      const long = there?.long ?? boxUnder(cells, origin + place.at + 1e-4)?.long ?? stepLong(song, place.at, track.rows ? step() : by);
      const p = part(place.at, long, origin);
      if (p) drawPlace(c, box(p, pitch));
    }
  }
  return (
    <div ref={around} className="with-numbers" style={strip}>
      <div className="numbers"><Drawing moves={() => line.moves()} draw={(c, w) => drawNumbers(c, w, line, 13, line.bars().filter((b) => b.at < until - 0.001))} /></div>
      {lane}
    </div>
  );
}

/** The keys that show, with each C named. */
function drawKeys(c: CanvasRenderingContext2D, w: number, h: number, top: number, high: number, row: number, down?: number) {
  c.font = `${letters.normal} 12px ${letters.font}`;
  for (let i = Math.floor(top / row); i <= high && i * row - top < h; i++) {
    const pitch = high - i, y = i * row - top;
    c.fillStyle = pitch === down ? colours.ink : black(pitch) ? colours.ground : colours.raised;
    c.fillRect(0, y + 0.5, black(pitch) ? w - 12 : w, row - 1);
    if (pitch % 12 || y < 0 || y + row > h) continue; // a name shows whole or not at all
    c.fillStyle = pitch === down ? colours.dark : colours.ink;
    c.fillText(`C${pitch / 12 - 1}`, 5, y + 10.5);
  }
}
