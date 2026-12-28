// Pulling a cable by the pointer: the small ring it leaves from, and what happens until it's let go. It's the same picking
// as "Map to…", begun another way (connecting.tsx), with the same cable and bar (asking.tsx).
import { useEffect, useRef } from "react";
import type { Spot } from "./asking.tsx";
import "./pulling.css";

/** The ring on top of an LFO or envelope, `below` a rack's knob, or at the right of a device for its `sound`. The keyboard
 *  has "Map to…", "Change…" and "+ Add send…" instead. */
export function Ring({ from, below, sound }: { from: string; below?: boolean; sound?: boolean }) {
  return <span className={"pull-ring" + (below ? " below" : sound ? " of-sound" : "")} data-pull={from} data-sound={sound || undefined} aria-hidden />;
}

/** A press on a ring begins a pull. `pull` hears whose ring, and where it was pressed. */
export function useRings(pull: (from: string, at: { x: number; y: number }, sound: boolean) => void) {
  const latest = useRef(pull);
  latest.current = pull;
  useEffect(() => {
    const press = (e: PointerEvent) => {
      const ring = (e.target as Element).closest?.<HTMLElement>("[data-pull]"), from = ring?.dataset.pull;
      if (from === undefined || e.button !== 0 || e.ctrlKey) return;
      e.preventDefault(); // or the pointer marks words as it goes
      e.stopPropagation();
      latest.current(from, { x: e.clientX, y: e.clientY }, ring!.dataset.sound !== undefined);
    };
    addEventListener("pointerdown", press, true);
    return () => removeEventListener("pointerdown", press, true);
  }, []);
}

/** Until the pointer is let go: what it's over that can't be picked is red, and `drop` hears where it was let go, or
 *  nothing for a press that never moved. It's heard once, and then the pointer moves as it likes: the picking may go on,
 *  in a menu that asks which setting. Gives back how to stop listening before that. */
export function followPull(from: { x: number; y: number }, { spot, drop }: { spot: (on: Element) => Spot | undefined; drop: (on?: Element) => void }) {
  let moved = false;
  const clear = () => document.querySelectorAll("[data-nogo]").forEach((e) => e.removeAttribute("data-nogo"));
  const under = (e: PointerEvent) => document.elementFromPoint(e.clientX, e.clientY) ?? undefined;
  const move = (e: PointerEvent) => {
    if (!(e.buttons & 1)) return end(); // it was let go where that couldn't be seen
    moved ||= Math.hypot(e.clientX - from.x, e.clientY - from.y) > 4;
    const on = under(e), here = on && spot(on);
    clear();
    if (here && !here.to) (on!.closest(".knob, .tempo > .button") ?? on!.closest(".node"))?.setAttribute("data-nogo", "");
  };
  const up = (e: PointerEvent) => end(moved ? under(e) : undefined);
  const gone = () => end();
  const off = () => {
    clear();
    removeEventListener("pointermove", move, true);
    removeEventListener("pointerup", up, true);
    removeEventListener("pointercancel", gone, true);
  };
  const end = (on?: Element) => { off(); drop(on); };
  addEventListener("pointermove", move, true);
  addEventListener("pointerup", up, true);
  addEventListener("pointercancel", gone, true);
  return off;
}
