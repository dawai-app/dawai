// The note that sounds while it's held: a key at the left, or a note under the pointer in the note editor. It's heard through
// its track at once and is never in the song. There's one at a time, and it can't hang: it ends when the pointer is up or
// lost, on Escape, when the app is left, and when the editor goes or shows another track. A key on the keyboard plays a short one.
import { useEffect, useRef, useState } from "react";
import type { Act } from "./model.ts";

const SHORT = 250; // ms: a note that a key on the keyboard plays

/** `sound`: begins a note, and gives back what ends it. `shows`: which note is down, to light its key. */
function trying(sound: (pitch: number, velocity: number) => (() => void) | undefined, shows: (pitch?: number) => void, short = SHORT) {
  let now: { pointer: number; pitch: number; velocity: number; eats: boolean; end?: () => void } | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const up = (e: PointerEvent) => { if (e.pointerId === now?.pointer) stop(); };
  // Let go where that couldn't be seen.
  const moved = (e: PointerEvent) => { if (!(e.buttons & 1)) up(e); };
  const key = (e: KeyboardEvent) => {
    if (e.key !== "Escape") return;
    if (now?.eats) { e.preventDefault(); e.stopPropagation(); } // or it would also close the panel
    stop();
  };
  const listen = (on: typeof addEventListener) => {
    on("pointerup", up);
    on("pointercancel", up);
    on("pointermove", moved);
    on("keydown", key, true);
    on("contextmenu", stop, true);
    on("blur", stop);
  };
  function stop() {
    if (!now) return;
    const { end } = now;
    now = undefined;
    clearTimeout(timer);
    listen(removeEventListener);
    shows(undefined);
    end?.();
  }
  /** Another note in the same hand. The same pitch again changes nothing, and neither does one after it was let go. */
  function to(pitch: number) {
    if (!now || pitch === now.pitch) return;
    now.end?.();
    now.pitch = pitch;
    now.end = sound(pitch, now.velocity);
    shows(pitch);
  }
  /** The pointer went down on a note. `eats`: Escape only ends the note, and does nothing else. */
  function press(pointer: number, pitch: number, velocity: number, eats = false) {
    stop();
    now = { pointer, pitch, velocity, eats, end: sound(pitch, velocity) };
    listen(addEventListener);
    shows(pitch);
  }
  /** A short note, for the keyboard. */
  function tap(pitch: number, velocity: number) {
    press(-1, pitch, velocity); // no pointer has this number
    timer = setTimeout(stop, short);
  }
  return { press, to, tap, stop };
}

const SLICE = 1500; // ms: a slice that a key on the keyboard plays

/** A slice that sounds while its Play is held, as a note does. The number is its place among the slices. */
export function useHeldSlice(sound: (slice: number) => (() => void) | undefined) {
  const [down, shows] = useState<number>(), latest = useRef(sound);
  latest.current = sound;
  const [held] = useState(() => trying((slice) => latest.current(slice), shows, SLICE));
  useEffect(() => held.stop, [held]);
  return { ...held, down };
}

export function useTried(track: string, act: () => Act) {
  const [down, shows] = useState<number>(), latest = useRef({ track, act });
  latest.current = { track, act };
  const [tried] = useState(() => trying((pitch, velocity) => latest.current.act().tryNote?.(latest.current.track, pitch, velocity), shows));
  useEffect(() => tried.stop, [tried, track]);
  return { ...tried, down };
}
export type Tried = ReturnType<typeof useTried>;
