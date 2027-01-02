// Above the song: the Grid and "Whole song", then the sections (sections.tsx), the bar numbers, the changes of
// tempo and signature (marks.tsx), the playhead and the way back to it.
import { useLayoutEffect, useRef, type MouseEvent, type RefObject } from "react";
import { Button, Drawing, colours, drawPlayhead, hintOn, letters, useMenu, type Area, type BarStart, type MenuItem } from "../look/index.ts";
import { LOOP_EDGE, SECTIONS, drawBand, useBand } from "./band.ts";
import { barAt, beatFrom, startOf } from "./bars.ts";
import { cutAt, drawEndLine, endItems } from "./end.ts";
import { GridMenu, type Snap } from "./grid.tsx";
import { bandAt, inWords, pressLoop } from "./loop.ts";
import { awayFrom, beginsAt, drawMarkerFlag, markerHint, onFlag } from "./marker.ts";
import { Marks } from "./marks.tsx";
import { notYet, type Act, type Band, type Now, type Song } from "./model.ts";
import type { Picked } from "./picked.ts";
import { Sections } from "./sections.tsx";
import { useSeen, useWide, type Stretch, type Timeline } from "./timeline.ts";

/** For a button that comes and goes. If it goes while it has the keyboard, that goes to what `to` finds. Put `keeps` on what's round it. */
export function useKeeps(there: boolean, to: () => HTMLElement) {
  const used = useRef(false);
  useLayoutEffect(() => { if (used.current && document.activeElement === document.body) to().focus({ preventScroll: true }); }, [there]);
  return { onFocus: () => { used.current = true; }, onBlur: (e: { target: Element; currentTarget: Element }) => { const was = e.target, box = e.currentTarget; setTimeout(() => { if (was.isConnected && !box.contains(document.activeElement)) used.current = false; }); } };
}

/** Beside the ruler. "Whole song" is there while there's more to see, after the Grid, so that one never moves. */
export function Corner({ line, snap, children }: { line: Timeline; snap: Snap; children?: React.ReactNode }) {
  const zoomed = useSeen(line, () => line.zoomed), corner = useRef<HTMLDivElement>(null), keeps = useKeeps(zoomed, () => corner.current!.querySelector("button")!);
  return (
    <div className="corner-tools" ref={corner} {...keeps}>
      <GridMenu {...snap} line={line} />
      {zoomed && <Button small onPress={() => line.whole()}>Show all</Button>}
      {children}
    </div>
  );
}

/** The ruler. While the playhead is out of view, the way back to it is at the edge on that side. */
export function Ruler(p: { song: Song; now: Now; act: Act; line: Timeline; picked: Picked }) {
  const { line } = p, away = useSeen(line, () => line.away), strip = useRef<HTMLDivElement>(null), back = useRef<HTMLDivElement>(null), covers = useRef(0), bar = Math.abs(away);
  // How many pixels of the bar numbers it covers, at the left or, below 0, at the right.
  const names = useRef<Area[]>([]); // where the sections' names are drawn: the playhead passes behind them
  useLayoutEffect(() => { covers.current = back.current ? (away < 0 ? 1 : -1) * back.current.offsetWidth : 0; }, [away]);
  const ruler = () => strip.current!, keeps = useKeeps(!!away, ruler);
  return (
    <div className="ruler-place" {...keeps}>
      <Sections {...p} names={names} />
      <Strip {...p} strip={strip} covers={covers} names={names} />
      {(p.song.tempos.length > 1 || p.song.signatures.length > 1) && <Marks {...p} />}
      {away !== 0 && <div ref={back} className={"way-back" + (away < 0 ? " left" : "")}>
        <Button small label={`Bar ${bar}, follow the playhead`} title="(F)" onPress={() => { line.follow(); ruler().focus({ preventScroll: true }); }}>Bar {bar}</Button>
      </div>}
    </div>
  );
}

/** Click a bar to go to its start, or use the keys: a bar, a beat with Shift, or a section at a time. Drag along the numbers and
 *  those bars go round. */
function Strip({ song, now, act, line, strip, covers, names }: { song: Song; now: Now; act: Act; line: Timeline; strip: RefObject<HTMLDivElement | null>; covers: RefObject<number>; names: RefObject<Area[]> }) {
  const last = useSeen(line, () => line.last);
  const shown = barAt(song, now.beat()) - 1, section = song.sections.findLast((s) => s.bar <= shown), begins = beginsAt(song);
  useWide(strip, line);
  const { draft, dragged, start, step, point } = useBand(line, song, act), menuAt = useRef<number>(undefined), loop = song.loop, on = !!loop?.now?.on, inside = on && now.beat() >= loop!.now!.from && now.beat() < loop!.now!.to;
  // What it offers is about the place that was right-clicked, or by keyboard the playhead's.
  const here = bandAt(song, menuAt.current ?? now.beat()), items: MenuItem[] = notYet(act, "loop") ? [] : [
    { name: here.section === undefined ? `Loop ${inWords(song, here)}` : `Loop “${here.section}”, ${inWords(song, here)}`, onPress: () => act.loop(here.from, here.to) },
    ...(loop?.now || loop?.waiting ? [{ name: "Loop", keys: "L", ticked: on || !!loop.waiting, onPress: () => pressLoop(song, act, now.beat()) }] : []),
    ...(loop?.now ? [{ name: "Remove the loop", onPress: act.removeLoop }] : []),
  ];
  // The song ends at the start of the bar that was pressed, or by keyboard the playhead's.
  items.push(...endItems(song, act, startOf(song, barAt(song, Math.max(0, menuAt.current ?? now.beat())))));
  const { props, menu } = useMenu("The ruler", items);
  /** A loop that's on, or one being dragged, starts right at the marker: its bright edge is there, and the flag stands beside it. */
  const edgeAt = () => {
    const band = draft.current ?? (loop?.now?.on ? loop.now : undefined);
    return band && song.playMarker !== undefined && !awayFrom(song.playMarker, band.from) ? LOOP_EDGE : 0;
  };
  return (<>
    <div ref={strip} className="ruler-strip" role="slider" tabIndex={0} aria-label="Place in the song" aria-valuemin={1} aria-valuemax={last} aria-valuenow={shown + 1} aria-valuetext={`Bar ${shown + 1}${section ? `, ${section.name}` : ""}${inside ? ", in the loop" : ""}${awayFrom(begins, now.beat()) ? `, Play starts at bar ${barAt(song, begins!)}` : ""}`}
      onPointerDown={start} {...props}
      onPointerMove={(e) => {
        point(e);
        const box = e.currentTarget.getBoundingClientRect();
        hintOn(e.currentTarget, onFlag(line, song.playMarker, e.clientX - box.left, box.bottom - e.clientY) ? markerHint(song) : undefined);
      }}
      onPointerLeave={(e) => hintOn(e.currentTarget, undefined)}
      onContextMenu={props && ((e: MouseEvent<HTMLElement>) => { menuAt.current = line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left); props.onContextMenu(e); })}
      onKeyDownCapture={props && ((e) => { menuAt.current = undefined; props.onKeyDownCapture(e); })}
      onClick={(e) => {
        if (e.detail > 1 || dragged.current) return; // the first of these may have been on the way back, which is gone now
        const there = startOf(song, Math.min(line.last, barAt(song, line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left))));
        line.stay(there);
        act.seek(there);
        line.reveal(there); // zoomed in far, the bar may start before what's shown
      }}
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey) return;
        if (e.altKey) {
          if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
          e.preventDefault();
          return step(e.key === "ArrowRight" ? 1 : -1, e.shiftKey);
        }
        // Asked again for each key: the last one may not have been drawn yet.
        const beat = now.beat(), bar = barAt(song, beat), on = e.shiftKey ? beatFrom(song, beat, 1) : startOf(song, bar + 1), back = e.shiftKey ? beatFrom(song, beat, -1) : startOf(song, bar - 1), end = startOf(song, song.bars);
        const next = song.sections.find((s) => s.bar >= bar)?.bar, before = song.sections.findLast((s) => s.bar < bar - 1)?.bar ?? 0;
        const to = ({ ArrowRight: on, ArrowUp: on, ArrowLeft: back, ArrowDown: back, PageUp: next === undefined ? Math.max(beat, end) : startOf(song, next + 1), PageDown: startOf(song, before + 1), Home: 0, End: end } as Record<string, number>)[e.key];
        if (to === undefined) return;
        e.preventDefault();
        const there = Math.max(0, Math.min(beatFrom(song, line.end, -1), to));
        act.seek(there);
        line.reveal(there);
      }}>
      <Drawing moves={() => [now.beat(), covers.current, names.current, draft.current, ...line.moves()]} draw={(c, w, h) => drawRuler(c, w, h, song, line, now.beat(), covers.current, names.current, draft.current)} />
    </div>
    {/* The play marker's flag, over the playhead, which often stands right there. A layer of its own: it reaches further down than the ruler, and takes no presses. */}
    <div className="ruler-flag">
      <Drawing moves={() => [song.playMarker, edgeAt(), ...line.moves()]} draw={(c, _, h) => drawMarkerFlag(c, line, h, song.playMarker, edgeAt())} />
    </div>
    {menu}
  </>);
}

function drawRuler(c: CanvasRenderingContext2D, w: number, h: number, song: Song, line: Timeline, beat: number, covers: number, names: readonly Area[], draft?: Band) {
  const { now, waiting } = song.loop ?? {}, bright = draft ?? (now?.on ? now : undefined);
  if (now && !draft) drawBand(c, h, line, now, now.on ? "on" : "off");
  if (waiting && !draft) drawBand(c, h, line, waiting, "waiting");
  if (draft) drawBand(c, h, line, draft, "on");
  drawEndLine(c, line, SECTIONS, h, cutAt(song, line), song.endComing && song.endComing.at);
  const numbers = drawNumbers(c, w, line, SECTIONS + 14, line.bars(), covers, (b) => !!bright && b.at >= bright.from && b.at < bright.to);
  // Out of view, it waits at the edge.
  drawPlayhead(c, covers > 0 ? 0 : covers < 0 ? w - 2 : line.x(beat), 0, h, [...names, ...numbers]);
}

/** The numbers of those bars, with their feet at `y`: as many as there's room for. `bright`: those that aren't dim. Gives
 *  back where each was drawn. */
export function drawNumbers(c: CanvasRenderingContext2D, w: number, line: Stretch, y: number, bars: readonly BarStart[], covers = 0, bright?: (bar: BarStart) => boolean) {
  c.font = `${letters.normal} 12px ${letters.font}`;
  // How many bars there's room for. One that's cut by the edge counts for the part that shows, so the numbers don't come and go while it scrolls.
  const [from, to] = line.view, many = bars.reduce((n, b) => n + (Math.min(to, b.at + b.length) - Math.max(from, b.at)) / b.length, 0);
  const every = [1, 2, 4, 8, 16, 32].find((n) => (n * w) / many > 34) ?? 64;
  // Numbers never touch each other, also where bars are short, and never the way back.
  let room = Math.max(0, covers);
  const end = w + Math.min(0, covers), drawn: Area[] = [];
  bars.forEach((b, i) => {
    // Zoomed in close, the bar it starts partway through has its number at the edge, until the next one is there.
    const cut = b.at < from, x = Math.max(0, line.x(b.at)), number = String(b.bar), wide = c.measureText(number).width, next = bars[i + 1];
    if ((b.bar - 1) % every || x < room || x + 4 + wide > end) return;
    if (cut && (every > 1 || (next && line.x(next.at) < wide + 10))) return;
    c.fillStyle = bright?.(b) ? colours.ink : colours.dim;
    c.fillText(number, x + 4, y);
    drawn.push({ x: x + 4, y: y - 11, w: wide, h: 14 });
    room = x + 30;
  });
  return drawn;
}
