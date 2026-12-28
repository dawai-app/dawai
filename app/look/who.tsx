// Shape says who. You are the circle, and each agent gets the next shape when it first connects.
import type { ReactNode } from "react";
import { hintOn } from "./hinted.ts";
import { colours, letters } from "./tokens.ts";

export interface Person { name: string; shape: number; is?: "working" | "here" | "quiet" }

const SHAPES = [
  "M6 1a5 5 0 1 0 .01 0Z", // circle
  "M6 .8 11.3 10.6H.7Z", // triangle
  "M1.4 1.4h9.2v9.2H1.4Z", // square
  "M6 .3 11.7 6 6 11.7.3 6Z", // diamond
  "M4.2.9h3.6v3.3h3.3v3.6H7.8v3.3H4.2V7.8H.9V4.2h3.3Z", // cross
  "M.7 1.4h10.6L6 11.2Z", // triangle pointing down
  "M1 9.6a5 7 0 0 1 10 0Z", // half circle
  "M.8 1h10.4L7.4 6l3.8 5H.8L4.6 6Z", // hourglass
];

const shapeOf = (who: Person) => SHAPES[who.shape === 0 ? 0 : 1 + ((who.shape - 1) % (SHAPES.length - 1))]!;

/** Who, on a canvas: the shape in a dark disc, so it shows on any colour. A number instead, when several land together. */
export function drawWho(c: CanvasRenderingContext2D, who: Person | number, x: number, y: number) {
  c.fillStyle = colours.dark;
  c.beginPath();
  c.arc(x, y, 8.5, 0, 7);
  c.fill();
  c.fillStyle = colours.ink;
  if (typeof who === "number") {
    c.font = `${letters.strong} 12px ${letters.font}`;
    c.fillText(String(who), x - c.measureText(String(who)).width / 2, y + 4);
    return;
  }
  c.save();
  c.translate(x - 5, y - 5);
  c.scale(10 / 12, 10 / 12);
  c.fill(new Path2D(shapeOf(who)));
  c.restore();
}

/** The shape alone. Only use it where the name is right beside it, or in the label. It's filled, unless `presence` asks it to say
 *  whether they're working now, which only the top bar's names do: there someone who isn't is hollow. */
export function Mark({ who, presence }: { who: Person; presence?: boolean }) {
  return (
    <svg className={"mark" + (presence ? " " + (who.is ?? "working") : "")} viewBox="-1 -1 14 14" aria-hidden>
      <path d={shapeOf(who)} />
    </svg>
  );
}

/** Who changed something just now, right after its name. It's not read aloud, so what it's on has to say it. `what`: pointed at. */
export const JustChanged = ({ by, what }: { by: Person; what: string }) => <span className="just-changed" data-hint={what} aria-hidden><Mark who={by} /></span>;

export function Who({ who, presence, children }: { who: Person; presence?: boolean; children?: ReactNode }) {
  return (
    <span className="who">
      <Mark who={who} presence={presence} />
      {/* Where there's no room for it, it ends in "…", and pointing at it tells it whole. */}
      <b onPointerEnter={(e) => hintOn(e.currentTarget, e.currentTarget.scrollWidth > e.currentTarget.clientWidth ? who.name : undefined)}>{who.name}</b>
      {who.is === "quiet" && <span className="dim">quiet</span>}
      {children}
    </span>
  );
}
