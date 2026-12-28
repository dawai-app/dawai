// Drawing shared by every view: notes, grid lines and the playhead. All of it takes plain numbers.
import { useEffect, useRef } from "react";
import { useFrame } from "./clock.ts";
import { gpuLost, withNotes, type Notes, type Put } from "./many.ts";
import { colours, mix, type Paint } from "./tokens.ts";

export interface Note { id?: string; at: number; long: number; pitch: number; loud: number }
export interface Area { x: number; y: number; w: number; h: number }

let fonts = 0; // lettering drawn before its font had loaded is drawn again
document.fonts.addEventListener("loadingdone", () => fonts++);
/** Changes when a font loads: anything measured before then is out of date. */
export const fontsLoaded = () => fonts;

/** Every canvas's box, measured only when it changes. Asking on each frame makes the browser lay the page out again. */
const boxes = new WeakMap<Element, { w: number; h: number }>();
const measure = (e: Element) => boxes.set(e, { w: e.clientWidth, h: e.clientHeight });
const sizes = new ResizeObserver((all) => all.forEach(({ target }) => measure(target)));

const same = (a: readonly unknown[] | undefined, b: readonly unknown[]) => a?.length === b.length && b.every((v, i) => Object.is(v, a[i]));

/** A canvas that fits its box. On every frame it looks whether to draw again. Two lists tell it when:
 *  - `moves`: only what's read while drawing that React doesn't know about. The playhead and the timeline's view are, and so
 *    is all that's kept in a ref or an object: a drag under way, where the pointer is. Leave out what comes from a render,
 *    because a new `draw` or `over` counts as well. (One that's the same function each time doesn't: list what it reads.)
 *    With nothing that moves it's an empty list. Without a list it draws on every frame: slow, but never out of date.
 *  - `when`: everything `draw` reads, for a picture that's costly to draw. A render alone doesn't draw it again. What moves
 *    goes in `over`, on top of it, and `moves` is then for that.
 *  `notes` is for a lot of them: `put` in `draw` puts them there. */
export function Drawing({ draw, when, moves, over, notes, className, label }: {
  draw: (c: CanvasRenderingContext2D, w: number, h: number, put: Put) => void;
  when?: () => readonly unknown[];
  moves?: () => readonly unknown[];
  over?: (c: CanvasRenderingContext2D, w: number, h: number) => void;
  notes?: (w: number, h: number) => Notes;
  className?: string;
  label?: string; // leave it out when the words beside it already say it
}) {
  const ref = useRef<HTMLCanvasElement>(null), last = useRef<readonly unknown[]>(undefined), top = useRef<readonly unknown[]>(undefined), kept = useRef<HTMLCanvasElement>(undefined);
  const again = useRef(() => { last.current = top.current = undefined; }).current; // the GPU was taken away and came back, with the canvas empty
  useEffect(() => {
    const e = ref.current!;
    measure(e);
    sizes.observe(e);
    e.addEventListener("contextrestored", again);
    return () => {
      sizes.unobserve(e);
      e.removeEventListener("contextrestored", again);
    };
  }, []);
  useFrame(() => {
    const e = ref.current, box = e && boxes.get(e);
    if (!e || !box) return;
    const { w, h } = box, d = devicePixelRatio || 1;
    fit(e, w * d, h * d);
    const c = e.getContext("2d");
    if (!c || !w || !h) return again(); // hidden, and empty when it's back
    const finish = () => {
      if (!over) return;
      c.setTransform(1, 0, 0, 1, 0, 0);
      c.clearRect(0, 0, e.width, e.height);
      c.drawImage(kept.current!, 0, 0);
      c.setTransform(d, 0, 0, d, 0, 0);
      over(c, w, h);
    };
    const failed = () => { // it's drawn again on the next frame, without what it left half done, such as a clip
      again();
      c.reset();
      kept.current?.getContext("2d")?.reset();
    };
    try {
      const above = when && over && moves && [over, ...moves()];
      if (when || moves) {
        const now = [w, h, d, fonts, gpuLost(), !over, ...(when ? when() : [draw, over, notes, ...moves!()])];
        if (same(last.current, now)) {
          if (above ? same(top.current, above) : !when || !over) return;
          top.current = above;
          return finish();
        }
        last.current = now;
      }
      top.current = above;
      if (over && !kept.current) {
        kept.current = document.createElement("canvas");
        kept.current.addEventListener("contextrestored", again);
      }
      const on = over ? kept.current! : e, k = over ? on.getContext("2d")! : c;
      if (over) fit(on, w * d, h * d);
      const paint = (put: Put) => {
        k.setTransform(d, 0, 0, d, 0, 0);
        k.clearRect(0, 0, w, h);
        draw(k, w, h, put);
        finish();
      };
      if (notes) withNotes(on, notes(w, h), paint, failed);
      else paint(() => {});
    } catch (wrong) {
      failed();
      throw wrong; // the clock reports it
    }
  });
  return <canvas ref={ref} className={className} {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })} />;
}

function fit(e: HTMLCanvasElement, w: number, h: number) {
  if (e.width !== Math.round(w)) e.width = Math.round(w);
  if (e.height !== Math.round(h)) e.height = Math.round(h);
}

/** Notes from beat `from` to beat `to`. `pitches`: lowest and highest to fit. Quieter notes are fainter. `tallest`: in pixels. */
export function drawNotes(c: CanvasRenderingContext2D, notes: Note[], a: Area, [from, to]: readonly [number, number], [low, high]: [number, number], paint: Paint, tallest = 12) {
  const beat = a.w / (to - from), row = a.h / (high - low + 1), tall = Math.max(2, Math.min(row * 0.8, tallest));
  c.fillStyle = paint.note;
  for (const n of notes) {
    if (n.at + n.long <= from || n.at >= to) continue;
    c.globalAlpha = 0.6 + 0.4 * n.loud;
    c.fillRect(a.x + (n.at - from) * beat, a.y + (high - n.pitch) * row + (row - tall) / 2, Math.max(2, n.long * beat - 1), tall);
  }
  c.globalAlpha = 1;
}

/** A line that can be moved: automation, an envelope, a filter. `points` and `floor` in pixels: the colour goes down (or up)
 *  to the floor. `faint`: where it was left. */
export function drawLine(c: CanvasRenderingContext2D, points: { x: number; y: number }[], { paint, floor, faint }: { paint: { colour: string; tint: string }; floor?: number; faint?: boolean }) {
  if (!points.length) return;
  c.beginPath();
  points.forEach((p, i) => (i ? c.lineTo(p.x, p.y) : c.moveTo(p.x, p.y)));
  c.lineJoin = "round";
  c.strokeStyle = mix(paint.colour, colours.well, faint ? 0.4 : 0.75);
  c.lineWidth = faint ? 1.5 : 2;
  c.stroke();
  if (floor === undefined) return;
  c.lineTo(points.at(-1)!.x, floor);
  c.lineTo(points[0]!.x, floor);
  c.fillStyle = paint.tint;
  c.globalAlpha = 0.6;
  c.fill();
  c.globalAlpha = 1;
}

/** A point on it. Selected, it has a ring. */
export function drawPoint(c: CanvasRenderingContext2D, x: number, y: number, selected?: boolean) {
  const dot = (r: number, colour: string) => { c.fillStyle = colour; c.beginPath(); c.arc(x, y, r, 0, 7); c.fill(); };
  if (selected) dot(8, colours.ink), dot(6, colours.dark);
  dot(3.5, colours.ink);
}

/** The playhead: pale, with a dark edge so it shows on a sounding clip as well.
 *  `dim`: the song plays with the sound off. */
export function drawPlayhead(c: CanvasRenderingContext2D, x: number, y: number, h: number, dim = false, words: readonly Area[] = []) {
  const piece = (from: number, until: number) => {
    if (until <= from) return;
    c.fillStyle = colours.dark;
    c.fillRect(x - 1, from, 4, until - from);
    c.fillStyle = dim ? colours.dim : colours.ink;
    c.fillRect(x, from, 2, until - from);
  };
  // It passes behind the words: it breaks off above one it would cross, and goes on below.
  let top = y;
  for (const a of words.filter((a) => x + 3 > a.x && x - 1 < a.x + a.w).sort((a, b) => a.y - b.y)) {
    piece(top, Math.min(a.y, y + h));
    top = Math.max(top, a.y + a.h);
  }
  piece(top, y + h);
}

/** Round something drawn that's selected. Solid, so it can't be taken for waiting. */
export function drawSelected(c: CanvasRenderingContext2D, a: Area) {
  c.lineWidth = 4;
  c.strokeStyle = colours.dark;
  c.strokeRect(a.x + 1, a.y + 1, a.w - 2, a.h - 2);
  c.lineWidth = 2;
  c.strokeStyle = colours.ink;
  c.strokeRect(a.x + 1, a.y + 1, a.w - 2, a.h - 2);
}

/** The keyboard's place in a timeline or a note grid: four corners round one step of one row. */
export function drawPlace(c: CanvasRenderingContext2D, a: Area) {
  const arm = Math.max(3, Math.min(6, a.w / 3, a.h / 3)), [l, t, r, b] = [a.x - 2, a.y - 2, a.x + a.w + 2, a.y + a.h + 2];
  c.beginPath();
  for (const [x, y, dx, dy] of [[l, t, 1, 1], [r, t, -1, 1], [r, b, -1, -1], [l, b, 1, -1]] as const) {
    c.moveTo(x + dx * arm, y);
    c.lineTo(x, y);
    c.lineTo(x, y + dy * arm);
  }
  c.lineCap = "square";
  c.lineWidth = 5; // a dark edge, so it shows on a sounding clip
  c.strokeStyle = colours.dark;
  c.stroke();
  c.lineWidth = 2;
  c.strokeStyle = colours.ink;
  c.stroke();
  c.lineCap = "butt";
}
