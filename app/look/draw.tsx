// Drawing shared by every view: notes, grid lines and the playhead. All of it takes plain numbers.
import { useRef } from "react";
import { useFrame } from "./clock.ts";
import { colours, type Paint } from "./tokens.ts";

export interface Note { at: number; long: number; pitch: number; loud: number }
export interface Area { x: number; y: number; w: number; h: number }

/** A canvas that fits its box and is drawn on every frame. */
export function Drawing({ draw, className, label }: {
  draw: (c: CanvasRenderingContext2D, w: number, h: number) => void;
  className?: string;
  label?: string; // leave it out when the words beside it already say it
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  useFrame(() => {
    const e = ref.current;
    if (!e) return;
    const w = e.clientWidth, h = e.clientHeight, d = devicePixelRatio || 1;
    if (e.width !== Math.round(w * d) || e.height !== Math.round(h * d)) {
      e.width = Math.round(w * d);
      e.height = Math.round(h * d);
    }
    const c = e.getContext("2d");
    if (!c || !w || !h) return;
    c.setTransform(d, 0, 0, d, 0, 0);
    c.clearRect(0, 0, w, h);
    draw(c, w, h);
  });
  return <canvas ref={ref} className={className} {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })} />;
}

/** Notes from beat `from` to beat `to`. `pitches`: lowest and highest to fit. Quieter notes are fainter. `tallest`: in pixels. */
export function drawNotes(c: CanvasRenderingContext2D, notes: Note[], a: Area, [from, to]: [number, number], [low, high]: [number, number], paint: Paint, tallest = 12) {
  const beat = a.w / (to - from), row = a.h / (high - low + 1), tall = Math.max(2, Math.min(row * 0.8, tallest));
  c.fillStyle = paint.note;
  for (const n of notes) {
    if (n.at + n.long <= from || n.at >= to) continue;
    c.globalAlpha = 0.6 + 0.4 * n.loud;
    c.fillRect(a.x + (n.at - from) * beat, a.y + (high - n.pitch) * row + (row - tall) / 2, Math.max(2, n.long * beat - 1), tall);
  }
  c.globalAlpha = 1;
}

/** The playhead: pale, with a dark edge so it shows on a sounding clip as well. */
export function drawPlayhead(c: CanvasRenderingContext2D, x: number, y: number, h: number) {
  c.fillStyle = colours.dark;
  c.fillRect(x - 1, y, 4, h);
  c.fillStyle = colours.ink;
  c.fillRect(x, y, 2, h);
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
