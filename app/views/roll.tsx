// A clip's notes in the note editor: a piano roll, or steps on drums. The tab in tabs/notes.tsx shows it.
import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { Drawing, colours, drawGrid, drawNotes, drawPlayhead, heard, letters, trackPaint, useFrame, type Note, type Run } from "../look/index.ts";
import { boxOf, type Grid } from "./grid.tsx";
import type { Kept } from "./kept.ts";
import type { Track } from "./model.ts";
import { boxes, firstTop, many, mostRows, repeats, rowHigh, rowsOf } from "./rows.ts";
import { drawNumbers } from "./ruler.tsx";
import { useScrolling } from "./scroll.ts";
import type { TabPart } from "./slot.ts";
import { useWide, Zooming } from "./timeline.ts";

const NONE: Note[] = [];
const KEYS = 34, NAMES = 60; // pixels: the strip left of the first beat, with a piano's keys or the drums' names
const FULL = 0.8; // of a row: how much of it a note or a box fills
const REPEATS = 20; // pixels: closer together than this, repeats have no line, as in Song
const black = (pitch: number) => [1, 3, 6, 8, 10].includes(pitch % 12);

/** The clip's notes, repeated from `from` until `until`. The rows scroll in a box of their own. What's drawn stays put in it
 *  and is drawn from where it's scrolled to, so the notes and what's beside them are always at the same place.
 *  `opened`: how many pixels high an open track was made, for how many rows. There, a place without a clip has only the keys. */
export function Roll({ track, grid, kept, openTrack, inSong, inClip, opened: given }: { track: Track; grid: Grid; kept: Kept; openTrack: boolean; opened?: { high: number; most: number } } & Pick<TabPart, "inSong" | "inClip">) {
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

  const paint = trackPaint(track.colour), runs = useMemo((): Run[] => [{ notes: rows.notes, from, until, every, into, pitches: [low, high] }], [rows, from, until, every, into]);
  const notes = (w: number) => ({ x: 0, y: -top.current, w, h: all }), tallest = row * FULL, step = () => (names ? boxOf(grid) : 0);
  const strip = { "--strip": `${names ? NAMES : KEYS}px` } as CSSProperties;
  const lane = (
    <div className={"lane notes" + (names ? " drums" : "")} style={{ ...strip, height: given?.high }}>
      <div ref={box} className={"rows" + (clip ? "" : " empty")} role="group" tabIndex={0} aria-label={`${clip?.name ?? "No clip"}, ${names ? "steps" : "notes"}`} onScroll={(e) => { top.current = e.currentTarget.scrollTop; if (place) kept.put(place, top.current); }}>
        <div className="stays">
          <div className="strip-rows">
            {names ? <div ref={list}>{names.map((name, i) => <div key={i} style={{ height: row }}><span title={name}>{name}</span></div>)}</div>
              : <Drawing moves={() => [top.current]} draw={(c, w, h) => drawKeys(c, w, h, top.current, high, row)} />}
          </div>
          <div ref={area} className="area">
            <Drawing label={clip && `${clip.name}: ${clip.notes.length} notes`} when={() => [runs, paint.editor.note, row, openTrack, top.current, step(), line.bars(), ...line.view]}
              notes={(w) => ({ runs, area: notes(w), view: line.view, edge: 0, tallest, note: paint.editor.note })}
              draw={(c, w, box, put) => {
                if (!clip) return;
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
              moves={() => [at(), sounds?.(), top.current, ...line.moves()]}
              over={(c, w, box) => {
                if (!clip) return;
                const h = Math.min(box, all), now = at(), { view } = line;
                if (now >= from && now < until && sounds?.()) {
                  const through = (now - from + into) % every, loop = now - through;
                  const on = heard(rows.notes, every).filter((n) => through >= n.at && through < n.at + n.long).map((n) => {
                    const start = Math.max(from, loop + n.at);
                    return { ...n, at: start, long: Math.min(until, loop + n.at + n.long) - start };
                  });
                  drawNotes(c, on, notes(w), view, [low, high], { ...paint.editor, note: paint.colour }, tallest);
                }
                if (now >= view[0] && now <= view[1]) drawPlayhead(c, line.x(now), 0, h);
              }} />
            {!clip && <p className="none inside">No clip here.</p>}
          </div>
        </div>
        <div style={{ height: Math.max(0, all - tall) }} />
      </div>
    </div>
  );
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
