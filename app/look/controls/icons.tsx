import type { ReactNode } from "react";
import { cannotYet } from "./basic.tsx";
import { hinted } from "../hinted.ts";

/** Each icon's lines, on a 16 px square, as drawn in the design. */
const ICONS = {
  macros: <><circle cx="8" cy="8" r="5.5" /><path d="M8 8l3-3.2" /></>,
  browser: <><path d="M2.5 3h11M2.5 8h5M2.5 13h5" /><circle cx="11" cy="10" r="2.6" /><path d="M13 12l2 2" /></>,
  agents: <path d="M2.5 3h11v8h-6l-3 2.5V11h-2z" />,
  stop: <><path d="M8 2.5l5.5 10h-11z" /><path d="M2 2.5l12 11.5" /></>,
  connect: <><path d="M6.5 3.5L11 8l-4.5 4.5L2 8z" /><path d="M14 5v6M11 8h6" /></>,
  automation: <><path d="M2 12.5C5 12.5 5 5 8 5s3 4 6 4" /><circle cx="8" cy="5" r="1.6" /></>,
  automationOff: <><path d="M2 12.5C5 12.5 5 5 8 5s3 4 6 4" /><path d="M3 2.5l11 12" /></>,
  capture: <path d="M3 9.5V13h10V9.5M8 2v7M5 6.5L8 9.5l3-3" />,
  record: <circle cx="8" cy="8" r="5" />,
  play: <path d="M4.5 3l8 5-8 5z" />,
  halt: <path d="M4 4h8v8H4z" />,
  instrument: <path d="M2.5 3h11v10h-11zM6.2 3v6M9.8 3v6" />,
  effect: <path d="M2.5 5h11v6h-11z" />,
  folder: <path d="M2 3.8h4l1.5 1.7H14v6.7H2z" />,
  song: <><path d="M6 12V3.5L13 2v8.5" /><circle cx="4.5" cy="12" r="1.5" /><circle cx="11.5" cy="10.5" r="1.5" /></>,
  sample: <path d="M2 8h1.5M5 5v6M7.5 3v10M10 6v4M12.5 7v2" />,
  rack: <><path d="M2.5 3h11v10h-11zM2.5 6.5h11" /><path d="M5 9.8h1M7.5 9.8h1M10 9.8h1" /></>,
  down: <path d="M4 6l4 4 4-4" />,
  right: <path d="M6 4l4 4-4 4" />,
  volume: <path d="M2.5 6.2v3.6H5L8.5 13V3L5 6.2zM11 5.8c1.3 1.3 1.3 3.1 0 4.4" />,
};
export type IconName = keyof typeof ICONS;

export const Icon = ({ name }: { name: IconName }) => <svg className="icon" viewBox="0 0 16 16" aria-hidden>{ICONS[name]}</svg>;

/** A button with an icon. `label`: its name, read aloud. `hint`: what the bar at the bottom says of it.
 *  `word`: beside the icon while there's room. `count`: a number beside it, and `counted`: what a screen reader says of it.
 *  `pressed`: makes it an on/off button, which looks pressed rather than bright. `tone`: `lit` asks to be pressed, `rest` has
 *  nothing to do just now but still answers, and `record` is red while it's on. */
export function IconButton({ icon, label, hint, word, count, counted, pressed, tone, cannot, onPress }: { icon: IconName; label: string; hint: string; word?: ReactNode; count?: number; counted?: string; pressed?: boolean; tone?: "lit" | "rest" | "record"; cannot?: string; onPress: () => void }) {
  return (
    <button type="button" className={"button icon-button" + (tone ? ` ${tone}` : "")} aria-label={label} aria-pressed={pressed} {...hinted(hint, label)} {...(counted && { "aria-description": counted })} {...cannotYet(cannot, onPress)}>
      <Icon name={icon} />
      {word && <span className="word">{word}</span>}
      {!!count && <span className="count" aria-hidden>{count}</span>}
    </button>
  );
}
