// Above the song: "Whole song" and the Grid, then the sections, the bar numbers and the playhead.
import { useLayoutEffect, useRef } from "react";
import { Button, Drawing, colours, drawPlayhead, letters } from "../look/index.ts";
import { barAt, beatFrom, startOf } from "./bars.ts";
import { GridMenu, type Snap } from "./grid.tsx";
import type { Act, Now, Song } from "./model.ts";
import { useSeen, useWide, type Timeline } from "./timeline.ts";

/** Beside the ruler. "Whole song" is there while there's more to see. */
export function Corner({ line, snap }: { line: Timeline; snap: Snap }) {
  const zoomed = useSeen(line, () => line.zoomed), corner = useRef<HTMLDivElement>(null), used = useRef(false);
  useLayoutEffect(() => { // it went while it had the keyboard
    if (used.current && document.activeElement === document.body) corner.current!.querySelector("button")!.focus({ preventScroll: true });
  }, [zoomed]);
  return (
    <div className="corner-tools" ref={corner} onFocus={() => { used.current = true; }} onBlur={(e) => { const was = e.target; setTimeout(() => { if (was.isConnected) used.current = false; }); }}>
      {zoomed && <Button small onPress={() => line.whole()}>Whole song</Button>}
      <GridMenu {...snap} line={line} />
    </div>
  );
}

/** Click a bar to go to its start, or use the keys: a bar, a beat with Shift, or a section at a time. */
export function Ruler({ song, now, act, line }: { song: Song; now: Now; act: Act; line: Timeline }) {
  const strip = useRef<HTMLDivElement>(null), last = useSeen(line, () => line.last);
  const shown = barAt(song, now.beat()) - 1, section = song.sections.findLast((s) => s.bar <= shown);
  useWide(strip, line);
  return (
    <div ref={strip} className="ruler-strip" role="slider" tabIndex={0} aria-label="Place in the song" aria-valuemin={1} aria-valuemax={last} aria-valuenow={shown + 1} aria-valuetext={`Bar ${shown + 1}${section ? `, ${section.name}` : ""}`}
      onClick={(e) => {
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
      <Drawing moves={() => [now.beat(), ...line.moves()]} draw={(c, w, h) => drawRuler(c, w, h, song, line, now.beat())} />
    </div>
  );
}

function drawRuler(c: CanvasRenderingContext2D, w: number, h: number, song: Song, line: Timeline, beat: number) {
  c.font = `${letters.strong} 12px ${letters.font}`;
  song.sections.forEach((s, i) => {
    const l = line.x(startOf(song, s.bar + 1)), r = line.x(startOf(song, s.bar + s.bars + 1));
    c.fillStyle = i % 2 ? colours.raised : colours.lifted;
    c.fillRect(l, 0, r - l - 1, 19);
    c.fillStyle = colours.ink;
    if (r - Math.max(0, l) > c.measureText(s.name).width + 10) c.fillText(s.name, Math.max(6, l + 6), 14);
  });
  c.font = `${letters.normal} 12px ${letters.font}`;
  c.fillStyle = colours.dim;
  // How many bars there's room for. One that's cut by the edge counts for the part that shows, so the numbers don't come and go while it scrolls.
  const [from, to] = line.view, bars = line.bars(), many = bars.reduce((n, b) => n + (Math.min(to, b.at + b.length) - Math.max(from, b.at)) / b.length, 0);
  const every = [1, 2, 4, 8, 16, 32].find((n) => (n * w) / many > 34) ?? 64;
  let room = -Infinity; // numbers never touch, also where bars are short
  for (const b of bars) {
    const x = line.x(b.at), number = String(b.bar);
    if ((b.bar - 1) % every || b.at < from || x < room || x + 4 + c.measureText(number).width > w) continue;
    c.fillText(number, x + 4, 33);
    room = x + 30;
  }
  drawPlayhead(c, line.x(beat), 0, h);
}
