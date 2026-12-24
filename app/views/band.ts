// The band over the bar numbers: the bars that go round. Drag along the numbers to choose them, or drag one of its ends.
import { useEffect, useLayoutEffect, useRef, type PointerEvent as Press } from "react";
import { colours } from "../look/index.ts";
import { barAt, startOf } from "./bars.ts";
import { bandOf, barsOf, nearestLine } from "./loop.ts";
import { notYet, type Act, type Band, type Song } from "./model.ts";
import type { Timeline } from "./timeline.ts";

export const SECTIONS = 24; // pixels, for the sections' own row. The bar numbers are below it, and the band is only there
const CLICK = 6; // moved less than this, it's a click
const GRAB = 24, OUTSIDE = 18; // how much of an end can be grabbed, and how much of that is outside the band
const ANSWER = 500; // milliseconds until what was asked for isn't shown any more, if dawai says nothing

/** `draft`: what's being dragged, or was asked for a moment ago. `dragged`: so the click after it goes nowhere. */
export function useBand(line: Timeline, song: Song, act: Act) {
  const draft = useRef<Band>(undefined), dragged = useRef(false), stop = useRef<() => void>(undefined), latest = useRef({ song, act });
  latest.current = { song, act };
  useLayoutEffect(() => { if (!stop.current) draft.current = undefined; }, [song.loop]); // dawai has said what became of it
  useEffect(() => () => stop.current?.(), []);
  const ask = (band: Band) => {
    draft.current = band;
    latest.current.act.loop(band.from, band.to);
    setTimeout(() => { if (draft.current === band) draft.current = undefined; }, ANSWER);
  };

  /** The end that a press there takes, so many pixels from the left. At the edge of the window all of it is inside. */
  const endAt = (x: number) => {
    const { loop } = latest.current.song;
    for (const band of [loop?.waiting, loop?.now]) {
      if (!band) continue;
      const l = line.x(band.from), r = line.x(band.to), third = (r - l) / 3, left = Math.min(OUTSIDE, Math.max(0, l)), right = Math.min(OUTSIDE, Math.max(0, line.wide - r));
      if (x >= l - left && x < l + Math.min(GRAB - left, third)) return { band, end: "from" as const };
      if (x < r + right && x >= r - Math.min(GRAB - right, third)) return { band, end: "to" as const };
    }
    return undefined;
  };
  const place = (e: { clientX: number; clientY: number }, strip: Element) => { const box = strip.getBoundingClientRect(); return { x: e.clientX - box.left, y: e.clientY - box.top }; };

  function start(e: Press<HTMLElement>) {
    dragged.current = false;
    const strip = e.currentTarget, { x: from, y } = place(e, strip), pointer = e.pointerId;
    if (e.button || y < SECTIONS || notYet(act, "loop") || stop.current) return;
    const taken = endAt(from), first = line.beatAt(from), before = draft.current; // an end stays taken, whoever moves it meanwhile
    let band: Band | undefined;
    const move = (m: PointerEvent) => {
      if (m.pointerId !== pointer) return;
      if (m.type === "pointermove" && !(m.buttons & 1)) return drop(); // it was let go where that couldn't be seen
      const { x } = place(m, strip), { song } = latest.current, last = line.last, bar = (beat: number) => Math.min(last, barAt(song, Math.max(0, beat)));
      if (!band && Math.abs(x - from) < CLICK) return;
      dragged.current = true;
      const beat = line.beatAt(x);
      if (taken) {
        const [a, z] = barsOf(song, taken.band), at = nearestLine(song, beat);
        band = taken.end === "from" ? bandOf(song, Math.min(z, at), z) : bandOf(song, a, Math.min(last, Math.max(a, at - 1)));
      } else band = bandOf(song, bar(Math.min(first, beat)), bar(Math.max(first, beat)));
      draft.current = band;
    };
    const end = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", drop);
      removeEventListener("keydown", escape, true);
      stop.current = undefined;
    };
    const drop = () => { end(); draft.current = before; };
    const up = (u: PointerEvent) => {
      if (u.pointerId !== pointer) return;
      move(u);
      end();
      if (band) ask(band);
    };
    const escape = (k: KeyboardEvent) => {
      if (k.key !== "Escape" || !band) return;
      k.preventDefault();
      k.stopPropagation();
      drop();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", drop);
    addEventListener("keydown", escape, true);
    stop.current = drop;
  }

  /** By keyboard: the whole band, or only its end. */
  const step = (way: 1 | -1, onlyEnd: boolean) => {
    const { song, act } = latest.current, band = draft.current ?? song.loop?.waiting ?? song.loop?.now;
    if (!band || notYet(act, "loop") || stop.current) return;
    const [a, z] = barsOf(song, band), first = onlyEnd ? a : a + way, last = z + way;
    if (first < 1 || last < first) return;
    ask(bandOf(song, first, last));
    line.reveal(startOf(song, onlyEnd ? last : first));
  };
  /** The pointer says where an end can be taken. */
  const point = (e: Press<HTMLElement>) => {
    const { x, y } = place(e, e.currentTarget);
    e.currentTarget.style.cursor = stop.current ? e.currentTarget.style.cursor : y >= SECTIONS && !notYet(act, "loop") && endAt(x) ? "ew-resize" : "";
  };
  return { draft, dragged, start, step, point };
}

/** On, it's a little lighter than the ruler, with a bright line at its foot. Off, it's dim and thin. Waiting to start, it's dashed. */
export function drawBand(c: CanvasRenderingContext2D, h: number, line: Timeline, { from, to }: Band, is: "on" | "off" | "waiting") {
  const l = line.x(from), r = line.x(to) - 1, on = is === "on", foot = on ? 2 : 1, end = Math.min(on ? 4 : 2, (r - l) / 4);
  if (r < 0 || l > line.wide) return;
  c.save();
  c.fillStyle = c.strokeStyle = is === "off" ? colours.dim : colours.ink;
  if (is === "waiting") {
    c.lineWidth = 1.5;
    c.setLineDash([4, 3]);
    c.strokeRect(l + 0.75, SECTIONS + 0.75, r - l - 1.5, h - SECTIONS - 1.5);
  } else {
    if (on) {
      c.globalAlpha = 0.2;
      c.fillRect(l, SECTIONS, r - l, h - SECTIONS);
      c.globalAlpha = 1;
    }
    c.fillRect(l, h - foot, r - l, foot);
    c.fillRect(l, SECTIONS, end, h - SECTIONS);
    c.fillRect(r - end, SECTIONS, end, h - SECTIONS);
  }
  c.restore();
}
