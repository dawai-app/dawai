// What every knob, level and amount does with the mouse and the keyboard. Values go from 0 to 1: whoever owns the
// setting turns them into Hz, dB or semitones, and gives back the words to show.
import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

export interface Setting {
  name: string;
  value: number; // where it was left, 0 to 1
  text: string; // how it reads now, such as "420 Hz"
  live?: number; // where other things have moved it to
  start?: number; // where Delete and double-click put it back
  movedBy?: string; // "Energy", or "3 things"
  disabled?: boolean;
  onTurn: (value: number) => void; // while it moves
  onDone?: (value: number) => void; // once, at the end: one step to undo
  onType?: (text: string) => string | undefined | void; // typed after Enter. Return what's wrong, if anything
}

const clamp = (v: number) => Math.max(0, Math.min(1, v));

/** `along`: which way a drag goes. `reach`: how many pixels from one end to the other. */
export function useDial(s: Setting, { along, reach }: { along: "up" | "right"; reach: number | "itself" }) {
  const [typing, setTyping] = useState(false);
  const [turning, setTurning] = useState(false);
  const drag = useRef<{ at: number; value: number; from: number; long: number } | null>(null);
  const last = useRef(s.value);
  last.current = s.value;

  const turn = (v: number) => {
    last.current = clamp(v);
    s.onTurn(last.current);
  };
  const jump = (v: number) => {
    turn(v);
    s.onDone?.(last.current);
  };

  const props = {
    role: "slider",
    tabIndex: 0,
    "aria-label": s.name,
    "aria-valuemin": 0,
    "aria-valuemax": 100,
    "aria-valuenow": Math.round(s.value * 100),
    "aria-valuetext": s.text + (s.movedBy ? `, moved by ${s.movedBy}` : ""),
    "aria-disabled": s.disabled || undefined,
    "aria-orientation": along === "right" ? ("horizontal" as const) : ("vertical" as const),
    onPointerDown(e: PointerEvent<HTMLElement>) {
      if (s.disabled || e.button !== 0) return;
      const box = e.currentTarget.getBoundingClientRect();
      const long = reach === "itself" ? (along === "right" ? box.width : box.height) : reach;
      e.currentTarget.setPointerCapture(e.pointerId);
      drag.current = { at: along === "right" ? e.clientX : e.clientY, value: s.value, from: s.value, long };
      setTurning(true);
    },
    onPointerMove(e: PointerEvent<HTMLElement>) {
      const d = drag.current;
      if (!d) return;
      const at = along === "right" ? e.clientX : e.clientY;
      const moved = ((along === "right" ? at - d.at : d.at - at) / d.long) * (e.shiftKey ? 0.1 : 1);
      d.at = at;
      d.value += moved; // kept unclamped, so the hand and the knob stay together past the ends
      turn(d.value);
    },
    onPointerUp() {
      const d = drag.current;
      drag.current = null;
      setTurning(false);
      if (d && last.current !== d.from) s.onDone?.(last.current);
    },
    onDoubleClick() {
      if (!s.disabled && s.start !== undefined) jump(s.start);
    },
    onKeyDown(e: KeyboardEvent<HTMLElement>) {
      if (s.disabled || e.metaKey || e.ctrlKey || e.altKey) return;
      const d = drag.current;
      if (e.key === "Escape" && d) {
        drag.current = null;
        setTurning(false);
        turn(d.from);
      } else if (e.key === "Enter" && s.onType) setTyping(true);
      else {
        const v = keyed(e.key, e.shiftKey, s.value, s.start);
        if (v === undefined) return;
        jump(v);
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
