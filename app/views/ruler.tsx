// Above the song: the Grid and "Whole song", then the sections, the bar numbers, the playhead and the way back to it.
import { useLayoutEffect, useRef, type RefObject } from "react";
import { Button, Drawing, colours, drawPlayhead, letters, type BarStart } from "../look/index.ts";
import { barAt, beatFrom, startOf } from "./bars.ts";
import { GridMenu, type Snap } from "./grid.tsx";
import type { Act, Now, Song } from "./model.ts";
import { useSeen, useWide, type Stretch, type Timeline } from "./timeline.ts";

/** For a button that comes and goes. If it goes while it has the keyboard, that goes to what `to` finds. Put `keeps` on what's round it. */
export function useKeeps(there: boolean, to: () => HTMLElement) {
  const used = useRef(false);
  useLayoutEffect(() => { if (used.current && document.activeElement === document.body) to().focus({ preventScroll: true }); }, [there]);
  return { onFocus: () => { used.current = true; }, onBlur: (e: { target: Element; currentTarget: Element }) => { const was = e.target, box = e.currentTarget; setTimeout(() => { if (was.isConnected && !box.contains(document.activeElement)) used.current = false; }); } };
}

/** Beside the ruler. "Whole song" is there while there's more to see, after the Grid, so that one never moves. */
export function Corner({ line, snap }: { line: Timeline; snap: Snap }) {
  const zoomed = useSeen(line, () => line.zoomed), corner = useRef<HTMLDivElement>(null), keeps = useKeeps(zoomed, () => corner.current!.querySelector("button")!);
  return (
    <div className="corner-tools" ref={corner} {...keeps}>
      <GridMenu {...snap} line={line} />
      {zoomed && <Button small onPress={() => line.whole()}>Whole song</Button>}
    </div>
  );
}

/** The ruler. While the playhead is out of view, the way back to it is at the edge on that side. */
export function Ruler(p: { song: Song; now: Now; act: Act; line: Timeline }) {
  const { line } = p, away = useSeen(line, () => line.away), strip = useRef<HTMLDivElement>(null), back = useRef<HTMLDivElement>(null), covers = useRef(0), bar = Math.abs(away);
  // How many pixels of the bar numbers it covers, at the left or, below 0, at the right.
  useLayoutEffect(() => { covers.current = back.current ? (away < 0 ? 1 : -1) * back.current.offsetWidth : 0; }, [away]);
  const ruler = () => strip.current!, keeps = useKeeps(!!away, ruler);
  return (
    <div className="ruler-place" {...keeps}>
      <Strip {...p} strip={strip} covers={covers} />
      {away !== 0 && <div ref={back} className={"way-back" + (away < 0 ? " left" : "")}>
        <Button small label={`Follow the playhead, bar ${bar}`} title="Follow the playhead (F)" onPress={() => { line.follow(); ruler().focus({ preventScroll: true }); }}>Bar {bar}</Button>
      </div>}
    </div>
  );
}

/** Click a bar to go to its start, or use the keys: a bar, a beat with Shift, or a section at a time. */
function Strip({ song, now, act, line, strip, covers }: { song: Song; now: Now; act: Act; line: Timeline; strip: RefObject<HTMLDivElement | null>; covers: RefObject<number> }) {
  const last = useSeen(line, () => line.last);
  const shown = barAt(song, now.beat()) - 1, section = song.sections.findLast((s) => s.bar <= shown);
  useWide(strip, line);
  return (
    <div ref={strip} className="ruler-strip" role="slider" tabIndex={0} aria-label="Place in the song" aria-valuemin={1} aria-valuemax={last} aria-valuenow={shown + 1} aria-valuetext={`Bar ${shown + 1}${section ? `, ${section.name}` : ""}`}
      onClick={(e) => {
        if (e.detail > 1) return; // the first of these may have been on the way back, which is gone now
        const there = startOf(song, Math.min(line.last, barAt(song, line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left))));
        act.seek(there);
        line.reveal(there); // zoomed in far, the bar may start before what's shown
      }}
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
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
      <Drawing moves={() => [now.beat(), covers.current, ...line.moves()]} draw={(c, w, h) => drawRuler(c, w, h, song, line, now.beat(), covers.current, now.silent !== undefined)} />
    </div>
  );
}

function drawRuler(c: CanvasRenderingContext2D, w: number, h: number, song: Song, line: Timeline, beat: number, covers: number, dim: boolean) {
  c.font = `${letters.strong} 12px ${letters.font}`;
  song.sections.forEach((s, i) => {
    const l = line.x(startOf(song, s.bar + 1)), r = line.x(startOf(song, s.bar + s.bars + 1));
    c.fillStyle = i % 2 ? colours.raised : colours.lifted;
    c.fillRect(l, 0, r - l - 1, 19);
    c.fillStyle = colours.ink;
    if (r - Math.max(0, l) > c.measureText(s.name).width + 10) c.fillText(s.name, Math.max(6, l + 6), 14);
  });
  drawNumbers(c, w, line, 33, line.bars(), covers);
  // Out of view, it waits at the edge.
  drawPlayhead(c, covers > 0 ? 0 : covers < 0 ? w - 2 : line.x(beat), 0, h, dim);
}

/** The numbers of those bars, with their feet at `y`: as many as there's room for. */
export function drawNumbers(c: CanvasRenderingContext2D, w: number, line: Stretch, y: number, bars: readonly BarStart[], covers = 0) {
  c.font = `${letters.normal} 12px ${letters.font}`;
  c.fillStyle = colours.dim;
  // How many bars there's room for. One that's cut by the edge counts for the part that shows, so the numbers don't come and go while it scrolls.
  const [from, to] = line.view, many = bars.reduce((n, b) => n + (Math.min(to, b.at + b.length) - Math.max(from, b.at)) / b.length, 0);
  const every = [1, 2, 4, 8, 16, 32].find((n) => (n * w) / many > 34) ?? 64;
  // Numbers never touch each other, also where bars are short, and never the way back.
  let room = Math.max(0, covers);
  const end = w + Math.min(0, covers);
  bars.forEach((b, i) => {
    // Zoomed in close, the bar it starts partway through has its number at the edge, until the next one is there.
    const cut = b.at < from, x = Math.max(0, line.x(b.at)), number = String(b.bar), wide = c.measureText(number).width, next = bars[i + 1];
    if ((b.bar - 1) % every || x < room || x + 4 + wide > end) return;
    if (cut && (every > 1 || (next && line.x(next.at) < wide + 10))) return;
    c.fillText(number, x + 4, y);
    room = x + 30;
  });
}
