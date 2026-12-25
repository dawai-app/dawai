// What every knob, level and amount does with the mouse and the keyboard. Values go from 0 to 1: whoever owns the
// setting turns them into Hz, dB or semitones, and gives back the words to show.
import { useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

export interface Setting {
  name: string;
  value: number; // where it was left, 0 to 1
  text: string; // how it reads now, such as "420 Hz"
  live?: number; // where other things have moved it to
  at?: () => number | undefined; // where a ramp or a curve has it at this moment, if that isn't `value`. A hand begins there, and it's drawn as `live` is, on every frame
  says?: (at: number) => string; // the words for a place on it, such as "820 Hz", so the number can follow `at`. With as many digits from one place to the next
  start?: number; // where Delete and double-click put it back
  movedBy?: string; // "Energy", or "3 things"
  disabled?: boolean;
  back?: Back; // a hand, a ramp or a player moved it, and there's a way back. Only ever what's told: never worked out here
  onTurn: (value: number) => void; // while it moves
  onDone?: (value: number) => void; // once, at the end of a drag or when the key comes up: one step to undo
  onType?: (text: string) => string | undefined | void; // typed after Enter. Return what's wrong, if anything
}

/** The way back for a setting something has moved. Without `held` its automation is off. With it, it has none, and `held` is
 *  what it was, such as "35 %". `since`: "Moss’s ramp", when someone else turned it off. */
export interface Back { held?: string; since?: string; onBack: () => void }
/** The line in its menu, and the words on its button where there's room for one. */
export const backLine = (b: Back) => (b.held === undefined ? "Turn automation back on" : `Back to ${b.held}`);
/** Its automation is off, so where there's no room for words an "A" stands for it. */
export const isOff = (s: { back?: Back }) => !!s.back && s.back.held === undefined;
/** What a person reads and hears of it: "1.6 kHz, automation off since Moss’s ramp". */
export const reads = (s: Setting) => s.text + (s.movedBy ? `, moved by ${s.movedBy}` : "") + (isOff(s) ? `, automation off${s.back!.since ? ` since ${s.back!.since}` : ""}` : "");

/** What's left unsaid of who moves a setting that something else has. The one place for its name, once dawai says it. */
const moves = () => "Something else is moving it.";
/** What a person reads and hears of it while something else moves it. It says nothing that changes from one step to the next. */
export const heardReads = (s: Setting) => `Left at ${reads(s)}. ${moves()}`;

const clamp = (v: number) => Math.max(0, Math.min(1, v));

/** `along`: which way a drag goes. `reach`: how many pixels from one end to the other, or the element it runs along. */
export function useDial(s: Setting, { along, reach }: { along: "up" | "right"; reach: number | "itself" | (() => Element) }) {
  const [typing, setTyping] = useState(false);
  const [turning, setTurning] = useState(false);
  const drag = useRef<{ at: number; value: number; from: number; long: number; begins: boolean; on: HTMLElement; pointer: number } | null>(null);
  const keying = useRef<number | null>(null); // the value before a key went down
  const last = useRef(s.value);
  last.current = s.value;

  // When boxes change places, the browser takes the pointer from what was moved. The hand is still on it, so it's taken back.
  useLayoutEffect(() => {
    const d = drag.current;
    if (d?.on.isConnected && !d.on.hasPointerCapture(d.pointer)) try { d.on.setPointerCapture(d.pointer); } catch { letGo(); } // or it was let go meanwhile
  });

  const turn = (v: number) => {
    last.current = clamp(v);
    s.onTurn(last.current);
  };
  const finish = (from: number | null | undefined) => {
    if (from != null && last.current !== from) s.onDone?.(last.current);
  };
  const letGo = () => {
    const from = drag.current?.from;
    drag.current = null;
    setTurning(false);
    finish(from);
  };
  const keyUp = () => {
    const from = keying.current;
    keying.current = null;
    finish(from);
  };

  const props = {
    role: "slider",
    tabIndex: 0,
    "aria-label": s.name,
    "aria-valuemin": 0,
    "aria-valuemax": 100,
    "aria-valuenow": Math.round(s.value * 100),
    "aria-valuetext": reads(s),
    "aria-disabled": s.disabled || undefined,
    "aria-orientation": along === "right" ? ("horizontal" as const) : ("vertical" as const),
    onPointerDown(e: PointerEvent<HTMLElement>) {
      if (s.disabled || e.button !== 0 || e.ctrlKey) return; // with Control it's a right-click on a Mac
      const box = (typeof reach === "function" ? reach() : e.currentTarget).getBoundingClientRect();
      const long = typeof reach === "number" ? reach : along === "right" ? box.width : box.height;
      e.currentTarget.setPointerCapture(e.pointerId);
      drag.current = { at: along === "right" ? e.clientX : e.clientY, value: s.value, from: s.value, long, begins: true, on: e.currentTarget, pointer: e.pointerId };
      setTurning(true);
    },
    onPointerMove(e: PointerEvent<HTMLElement>) {
      const d = drag.current;
      if (!d) return;
      const at = along === "right" ? e.clientX : e.clientY;
      const moved = ((along === "right" ? at - d.at : d.at - at) / d.long) * (e.shiftKey ? 0.1 : 1);
      d.at = at;
      // Only now, because it moves on while the button is down and the hand still.
      if (d.begins) d.value = d.from = s.at?.() ?? d.value;
      d.begins = false;
      d.value += moved; // kept unclamped, so the hand and the knob stay together past the ends
      turn(d.value);
    },
    onPointerUp: letGo,
    onPointerCancel: letGo, // the Mac took the mouse away
    onLostPointerCapture: (e: PointerEvent<HTMLElement>) => { if (!e.currentTarget.hasPointerCapture(e.pointerId)) letGo(); },
    onDoubleClick() {
      const from = last.current;
      if (s.disabled || s.start === undefined) return;
      turn(s.start);
      finish(from);
    },
    onKeyUp: keyUp,
    onBlur: keyUp,
    onKeyDown(e: KeyboardEvent<HTMLElement>) {
      if (s.disabled || e.metaKey || e.ctrlKey || e.altKey) return;
      const d = drag.current;
      if (e.key === "Escape" && d) {
        e.preventDefault(); // nothing round it takes it too
        drag.current = null;
        setTurning(false);
        if (!d.begins) turn(d.from); // nothing was turned yet, and what's stored can be far from what's heard
      } else if (e.key === "Enter" && s.onType) setTyping(true);
      else {
        const from = keying.current === null ? s.at?.() ?? last.current : last.current;
        const v = keyed(e.key, e.shiftKey, from, s.start);
        if (v === undefined) return;
        keying.current ??= from;
        turn(v);
      }
      e.preventDefault();
      e.stopPropagation();
    },
  };
  return { props, typing, turning, stopTyping: () => setTyping(false) };
}

/** Where a key moves a value to, or undefined when it isn't one of a dial's keys. */
export function keyed(key: string, fine: boolean, value: number, start?: number) {
  const step = fine ? 0.001 : 0.01;
  const to = ({
    ArrowUp: value + step, ArrowRight: value + step, ArrowDown: value - step, ArrowLeft: value - step,
    PageUp: value + 0.1, PageDown: value - 0.1, Home: 0, End: 1, Delete: start, Backspace: start,
  } as Record<string, number | undefined>)[key];
  return to === undefined ? undefined : clamp(to);
}
