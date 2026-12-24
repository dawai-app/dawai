// A clip's notes in the note editor: a piano roll, or steps on drums. The tab in tabs/notes.tsx shows it.
import { useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore, type CSSProperties } from "react";
import { Drawing, colours, drawGrid, drawNotes, drawPlace, drawPlayhead, drawSelected, heard, letters, trackPaint, useFrame, type Note, type Run } from "../look/index.ts";
import { boxOf, stepOf } from "./grid.tsx";
import { STRIP, barFoot, barHigh, barsOf, chosenIn, ownBars, pitchName, reached, repeatsIn, shown, type Loop } from "./notes.ts";
import { position } from "./bars.ts";
import { usePencil } from "./pencil.tsx";
import { onRows } from "./model.ts";
import { boxUnder } from "./steps.ts";
import { OTHER, boxes, firstTop, many, mostRows, repeats, rowHigh, rowsOf } from "./rows.ts";
import { drawNumbers } from "./ruler.tsx";
import { useScrolling } from "./scroll.ts";
import { stepLong } from "./snap.ts";
import type { TabPart } from "./slot.ts";
import { useWide, Zooming } from "./timeline.ts";

const NONE: Note[] = [];
const KEYS = 34, NAMES = 60; // pixels: the strip left of the first beat, with a piano's keys or the drums' names
const FULL = 0.8; // of a row: how much of it a note or a box fills
const REPEATS = 20; // pixels: closer together than this, repeats have no line, as in Song
const black = (pitch: number) => [1, 3, 6, 8, 10].includes(pitch % 12);

/** The clip's notes, repeated from `from` until `until`. The rows scroll in a box of their own. What's drawn stays put in it
 *  and is drawn from where it's scrolled to, so the notes and what's beside them are always at the same place.
 *  `sized`: how many pixels high an open track was made, for how many rows. There, a place without a clip has only the keys. */
export function Roll({ sized: given, ...part }: TabPart & { sized?: { high: number; most: number } }) {
  const { track, grid, kept, openTrack, inSong, inClip, song } = part;
  const { line, at } = inClip ?? inSong, { clip, id, from = 0, until = 0, into = 0, heard: sounds } = inClip ?? {}, every = clip?.beats ?? 1, own = clip?.notes ?? NONE;
  const rows = useMemo(() => rowsOf(track.rows, own), [track.rows, own]), { names, low, high } = rows, count = many(rows);
  const most = useMemo(() => (given ? Math.max(given.most, mostRows(track)) : count), [given, track.rows, track.clips, track.placed, count]); // so a drum is as high in every clip, and no higher once there are fewer
  const box = useRef<HTMLDivElement>(null), area = useRef<HTMLDivElement>(null), list = useRef<HTMLDivElement>(null), around = useRef<HTMLDivElement>(null), top = useRef(0);
  const [tall, measure] = useState(0), row = rowHigh(rows, tall, most), all = row * count;
  useLayoutEffect(() => {
    const look = () => measure(box.current!.clientHeight), watch = new ResizeObserver(look);
    look();
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  useWide(area, ...(openTrack ? [] : [line])); // in an open track it's the song's, which the ruler measures
  useScrolling(around, !openTrack && line instanceof Zooming ? line : undefined, () => area.current!.getBoundingClientRect().left, true); // and Song scrolls it there
  // Each clip is where it was left. Only a person moves it, so not when its notes change.
  // Where there's no clip, the rows stay as they are.
  const place = id === undefined ? undefined : `top ${id}`, opened = useRef(false);
  useLayoutEffect(() => {
    if (!tall || (!place && opened.current)) return;
    opened.current = true;
    box.current!.scrollTop = place ? kept.get(place, firstTop(rows, tall)) : firstTop(rows, tall);
    top.current = box.current!.scrollTop;
  }, [place, !tall]);
  useFrame(() => {
    const e = list.current, to = `translateY(${-top.current}px)`;
    if (e && e.style.transform !== to) e.style.transform = to;
  });

  const pencil = usePencil({ part, box, area, rows: () => ({ high, row, top: top.current }) });
  /** What's chosen and being dragged here. */
  const chosen = () => chosenIn(kept, id);
  // What's selected, or where the place is, for a screen reader.
  const said = useSyncExternalStore(kept.watch, () => {
    const { ids, place } = chosen();
    if (!clip) return "";
    if (ids.size > 1) return `${ids.size} notes selected`;
    const one = ids.size ? clip.notes.find((n) => ids.has(n.id!)) : undefined, at = place ?? one;
    const row = track.rows ? (track.rows.find((r) => r.note === at?.pitch)?.name ?? OTHER) : at && pitchName(at.pitch);
    if (!at) return "";
    // On drums it says what's in the box, so switching it is heard.
    const there = pencil.hitsHere(), held = there && (there.length > 1 ? `${there.length} hits` : there.length ? `velocity ${Math.round(there[0]!.loud * 127)}` : "empty");
    return `${row}, ${position(openTrack ? song : ownBars(song, clip), (openTrack ? from - into : 0) + at.at)}, ${held ?? (one ? "selected" : "the place")}`;
  });
  /** The row whose velocities show on drums: the one the place is on, or the top one. -1 for "Other notes". */
  const stripRow = () => { const place = chosen().place; return !track.rows ? undefined : !place ? track.rows[0]?.note : (track.rows.find((r) => r.note === place.pitch)?.note ?? -1); };
  const shownRow = useSyncExternalStore(kept.watch, () => stripRow() ?? -2), rowName = track.rows ? (track.rows.find((r) => r.note === shownRow)?.name ?? OTHER) : "";
  const loud = useSyncExternalStore(kept.watch, () => pencil.loudness());
  // Without the notes that are being dragged: those are drawn on top, so the rest aren't drawn again on every move.
  const lifted = () => chosen().drafts.map((d) => d.lifted);
  const unlifted = (notes: typeof NONE) => { const gone = lifted().filter((l) => l.size); return gone.length ? notes.filter((n) => !gone.some((l) => l.has(n.id!))) : notes; };
  const picture = useRef<{ of: readonly unknown[]; runs: Run[] }>(undefined);
  const runs = () => {
    const of = [rows, from, until, every, into, ...lifted()], was = picture.current;
    if (was && was.of.length === of.length && was.of.every((x, i) => x === of[i])) return was.runs;
    return (picture.current = { of, runs: [{ notes: unlifted(rows.notes), from, until, every, into, pitches: [low, high] }] }).runs;
  };
  const paint = trackPaint(track.colour);
  const notes = (w: number) => ({ x: 0, y: -top.current, w, h: all }), tallest = row * FULL, step = () => (names ? boxOf(grid) : 0);
  const strip = { "--strip": `${names ? NAMES : KEYS}px` } as CSSProperties;
  const lane = (
    <>
    <div className={"lane notes" + (names ? " drums" : "")} style={{ ...strip, height: given && given.high + STRIP }}>
      <div ref={box} className={"rows" + (clip ? "" : " empty")} role="group" tabIndex={0} aria-label={`${clip?.name ?? "No clip"}, ${names ? "steps" : "notes"}`} onKeyDown={pencil.key} onScroll={(e) => { top.current = e.currentTarget.scrollTop; if (place) kept.put(place, top.current); }}>
        <div className="stays">
          <div className="strip-rows">
            {names ? <div ref={list}>{names.map((name, i) => <div key={i} style={{ height: row }}><span title={name}>{name}</span></div>)}</div>
              : <Drawing moves={() => [top.current]} draw={(c, w, h) => drawKeys(c, w, h, top.current, high, row)} />}
          </div>
          <div ref={area} className="area" onPointerDown={pencil.press} onDoubleClick={pencil.twice} onPointerMove={pencil.point}>
            {clip ? <Drawing label={`${clip.name}: ${clip.notes.length} notes`} when={() => [runs(), paint.editor.note, row, openTrack, top.current, step(), line.bars(), ...line.view]}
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
                c.fillStyle = colours.ground; // there's nothing to edit outside the clip
                c.globalAlpha = 0.7;
                const l = Math.max(0, Math.min(w, line.x(from))), r = Math.max(0, Math.min(w, line.x(until)));
                c.fillRect(0, 0, l, h);
                c.fillRect(r, 0, w - r, h);
                c.globalAlpha = 1;
              }}
              moves={() => [at(), sounds?.(), top.current, kept.changes, grid, ...line.moves()]}
              over={(c, w, box) => {
                const h = Math.min(box, all), now = at(), { view } = line;
                if (now >= from && now < until && sounds?.()) {
                  const through = (now - from + into) % every, loop = now - through;
                  const on = heard(unlifted(rows.notes), every).filter((n) => through >= n.at && through < n.at + n.long).map((n) => {
                    const start = Math.max(from, loop + n.at);
                    return { ...n, at: start, long: Math.min(until, loop + n.at + n.long) - start };
                  });
                  drawNotes(c, on, notes(w), view, [low, high], { ...paint.editor, note: paint.colour }, tallest);
                }
                drawChosen(c, w, h);
                if (now >= view[0] && now <= view[1]) drawPlayhead(c, line.x(now), 0, h, track.silent);
              }} /> : <p className="none inside">No clip here.</p>}
          </div>
        </div>
        <div style={{ height: Math.max(0, all - tall), visibility: "hidden" }} />
      </div>
      <div className="velocity">
        {rowName && <span title={rowName}>{rowName}</span>}
        <div className="bars" role="slider" tabIndex={0} aria-label={rowName ? `Velocity, ${rowName}` : "Velocity"} aria-valuemin={1} aria-valuemax={127} aria-valuenow={loud || 1} aria-valuetext={loud ? String(loud) : "No note selected"} onPointerDown={pencil.louder} onKeyDown={pencil.loudKey}>
          {clip && <Drawing moves={() => [kept.changes, own, track.rows, from, until, every, into, paint.editor.note, ...line.moves()]} draw={drawVelocities} />}
        </div>
      </div>
    </div>
    <span className="spoken" role="status">{said}</span>
    </>
  );
  /** A bar at each note's start, at every repeat. */
  function drawVelocities(c: CanvasRenderingContext2D) {
    const { ids, drafts } = chosen(), row = stripRow(), there = reached(shown(own, drafts), every);
    const mine = row === undefined ? there : there.filter((n) => (row === -1 ? track.rows!.every((r) => r.note !== n.pitch) : n.pitch === row));
    const bars = barsOf(mine, ids), loop: Loop = { from, into, every }, [left, right] = line.view;
    for (const origin of repeatsIn(loop, [Math.max(from, left), Math.min(until, right)])) for (const n of bars) {
      const beat = origin + n.at;
      if (beat < from || beat >= until || beat < left - 1 || beat > right) continue;
      c.fillStyle = ids.has(n.id!) ? colours.ink : paint.editor.note;
      c.fillRect(Math.round(line.x(beat)), barFoot - barHigh(n.loud), 3, barHigh(n.loud));
    }
  }
  /** The notes being dragged, the edge of each selected one and the keyboard's place, at every repeat that's in sight. */
  function drawChosen(c: CanvasRenderingContext2D, w: number, h: number) {
    const { ids, place, drafts, box: area } = chosen();
    if (!clip || !inClip || (!ids.size && !place && !drafts.length && !area)) return;
    const { line } = inClip, loop: Loop = { from, into, every }, [left, right] = line.view, repeats = repeatsIn(loop, [Math.max(from, left), Math.min(until, right)]);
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
      const l = inClip.line.x(area.from), t = (high - area.high) * row - top.current;
      c.save();
      c.fillStyle = c.strokeStyle = colours.ink;
      c.globalAlpha = 0.14;
      c.fillRect(l, t, inClip.line.x(area.to) - l, (area.high - area.low + 1) * row);
      c.globalAlpha = 1;
      c.strokeRect(l + 0.5, t + 0.5, inClip.line.x(area.to) - l - 1, (area.high - area.low + 1) * row - 1);
      c.restore();
    }
    if (!place) return;
    const [spot] = onRows(track, [{ at: place.at, long: 0, pitch: place.pitch, loud: 0 }]), pitch = spot!.pitch;
    if (!inSight(pitch)) return;
    const there = track.rows ? undefined : all.find((n) => n.pitch === pitch && Math.abs(n.at - place.at) < 1e-4), by = stepOf(grid, line.beat);
    const cells = track.rows ? boxes(line.bars(), step(), from, until, line.beat) : [];
    for (const origin of repeats) {
      const long = there?.long ?? boxUnder(cells, origin + place.at + 1e-4)?.long ?? stepLong(song, openTrack ? origin + place.at : place.at, track.rows ? step() : by);
      const p = part(place.at, long, origin);
      if (p) drawPlace(c, box(p, pitch));
    }
  }
  if (openTrack) return lane; // the ruler above the song has the numbers
  return (
    <div ref={around} className="with-numbers" style={strip}>
      <div className="numbers"><Drawing moves={() => line.moves()} draw={(c, w) => drawNumbers(c, w, line, 13, line.bars().filter((b) => b.at < until - 0.001))} /></div>
      {lane}
    </div>
  );
}

/** The keys that show, with each C named. */
function drawKeys(c: CanvasRenderingContext2D, w: number, h: number, top: number, high: number, row: number) {
  c.font = `${letters.normal} 12px ${letters.font}`;
  for (let i = Math.floor(top / row); i <= high && i * row - top < h; i++) {
    const pitch = high - i, y = i * row - top;
    c.fillStyle = black(pitch) ? colours.ground : colours.raised;
    c.fillRect(0, y + 0.5, black(pitch) ? w - 12 : w, row - 1);
    if (pitch % 12 || y < 0 || y + row > h) continue; // a name shows whole or not at all
    c.fillStyle = colours.ink;
    c.fillText(`C${pitch / 12 - 1}`, 5, y + 10.5);
  }
}
