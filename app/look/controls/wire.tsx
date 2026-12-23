// Connecting two boxes of a patch by dragging from one's edge. It keeps only what's being dragged: what may be connected,
// and doing it, belongs to whoever shows the patch.
import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent, type RefObject } from "react";
import type { Point } from "./music.tsx";

export interface End { id: string; setting?: string } // a box, or one of the knobs on it
export interface Connect {
  /** True when it can. Words when someone may well try it and it can't: "would make a loop". They follow the pointer. */
  can: (from: string, to: End) => boolean | string;
  /** Once, when it's let go: one step to undo. A control can be let go on a box and not on a knob: then ask which setting,
   *  under `at`. */
  make: (from: string, to: End, at: HTMLElement) => void;
}
export interface Wire { from: string; at: Point; on: { left: number; top: number }; over?: End; why?: string } // `at`: in the patch. `on`: on the screen

const same = (a: Wire, b: Wire) => a.at.x === b.at.x && a.at.y === b.at.y && a.on.left === b.on.left && a.on.top === b.on.top && a.over?.id === b.over?.id && a.over?.setting === b.over?.setting && a.why === b.why;
const NEAR = 36, FAST = 0.9; // pixels from the edge of the window where it starts to scroll, and per millisecond at the very edge

export function useWire({ view, inner, connect, there, spot, onPress }: {
  view: RefObject<HTMLElement | null>; // what scrolls
  inner: RefObject<HTMLElement | null>; // what holds the boxes
  connect?: Connect;
  there: (id: string) => boolean;
  spot: (e: { clientX: number; clientY: number }) => Point;
  onPress: (id: string) => void; // it was only a click
}) {
  const [held, set] = useState<Wire>(), wire = held && there(held.from) ? held : undefined, stop = useRef<() => void>(undefined), latest = useRef({ connect, spot });
  latest.current = { connect, spot };
  const again = useRef<() => void>(undefined);

  /** What's under the pointer, asked again each time: someone may have changed it. */
  const look = (from: string, clientX: number, clientY: number): Wire => {
    const { connect, spot } = latest.current, e = document.elementFromPoint(clientX, clientY), at = spot({ clientX, clientY }), on = { left: clientX, top: clientY };
    const id = inner.current?.contains(e) ? e!.closest<HTMLElement>("[data-place]")?.dataset.place : undefined;
    if (!connect || id === undefined) return { from, at, on };
    const setting = e!.closest(".knob")?.querySelector("[role=slider]")?.getAttribute("aria-label") ?? undefined;
    let over: End = { id, setting }, can = setting !== undefined && connect.can(from, over);
    if (can === false && id !== from) can = connect.can(from, (over = { id }));
    return can === false ? { from, at, on } : { from, at, on, over, why: can === true ? undefined : can };
  };

  function start(e: PointerEvent<HTMLElement>, from: string) {
    const button = inner.current!.querySelector<HTMLElement>(`[data-place="${CSS.escape(from)}"] .node > [data-item]`), pointer = e.pointerId, began = { x: e.clientX, y: e.clientY };
    let last = began, moved = false, frame = 0, then = performance.now();
    e.preventDefault(); // or the keyboard goes nowhere
    button?.focus({ preventScroll: true, focusVisible: false } as FocusOptions);
    /** The pointer may be still while what's under it moves: it scrolled, or someone changed it. */
    const now = () => {
      const next = look(from, last.x, last.y);
      set((was) => (was && same(was, next) ? was : next));
    };
    const move = (m: globalThis.PointerEvent) => {
      if (m.pointerId === pointer && m.type === "pointermove" && !(m.buttons & 1)) return end(); // it was let go where that couldn't be seen
      if (m.pointerId !== pointer || (!moved && Math.hypot(m.clientX - began.x, m.clientY - began.y) < 4)) return;
      moved = true;
      last = { x: m.clientX, y: m.clientY };
      now();
    };
    // Near an edge of the window it scrolls that way, but only once it has been moved that way.
    const scroll = (time: number) => {
      const v = view.current!, r = v.getBoundingClientRect(), long = Math.min(50, time - then);
      const push = (at: number, from: number, low: number, high: number) => (at < low + NEAR && at < from ? -Math.min(1, (low + NEAR - at) / NEAR) : at > high - NEAR && at > from ? Math.min(1, (at - high + NEAR) / NEAR) : 0) * FAST * long;
      then = time;
      if (moved) v.scrollBy(push(last.x, began.x, r.left, r.right), push(last.y, began.y, r.top, r.bottom));
      frame = requestAnimationFrame(scroll);
    };
    const end = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", end);
      removeEventListener("keydown", escape, true);
      cancelAnimationFrame(frame);
      stop.current = again.current = undefined;
      set(undefined);
    };
    const up = (u: globalThis.PointerEvent) => {
      if (u.pointerId !== pointer) return;
      move(u);
      end();
      if (!moved) return onPress(from);
      const { over, why } = look(from, u.clientX, u.clientY);
      if (!over || why) return;
      const box = inner.current!.querySelector(`[data-place="${CSS.escape(over.id)}"]`)!;
      const under = box.querySelector<HTMLElement>(over.setting === undefined ? ".node > [data-item]" : `[role=slider][aria-label="${CSS.escape(over.setting)}"]`)!;
      setTimeout(() => latest.current.connect?.make(from, over, under)); // or letting go would close a panel that this opens
    };
    const escape = (k: KeyboardEvent) => {
      if (k.key !== "Escape") return;
      k.preventDefault();
      k.stopPropagation();
      end();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", end);
    addEventListener("keydown", escape, true);
    frame = requestAnimationFrame(scroll);
    stop.current = end;
    again.current = () => { if (moved) now(); };
  }
  useEffect(() => () => stop.current?.(), []);
  useLayoutEffect(() => {
    if (held && (!wire || (held.over && !there(held.over.id)))) stop.current?.(); // someone removed one of its ends
    else again.current?.();
  });

  /** How a box looks meanwhile, and each knob on it. A box with a knob that can be connected isn't outlined itself: the knob is. */
  const picks = (id: string) => {
    if (!wire || !connect) return {};
    const can = (setting: string) => connect.can(wire.from, { id, setting }) === true;
    const some = [...inner.current!.querySelectorAll(`[data-place="${CSS.escape(id)}"] .knob [role=slider]`)].some((e) => can(e.getAttribute("aria-label")!));
    const over = wire.over?.id === id && wire.over.setting === undefined && !wire.why, whole = connect.can(wire.from, { id }) === true;
    const box = over ? ("over" as const) : some || id === wire.from ? undefined : whole ? ("can" as const) : ("cannot" as const);
    return { box, knob: !some ? undefined : (setting: string) => (wire.over?.id === id && wire.over.setting === setting && !wire.why ? ("over" as const) : can(setting) ? ("can" as const) : ("cannot" as const)) };
  };
  return { wire, start, picks, again: () => again.current?.() };
}
