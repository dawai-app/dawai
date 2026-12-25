// Dragging a track by its name to another place. Only a line moves until it's let go, and then one thing is asked. The list
// scrolls while the pointer is near the top or the bottom of it.
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import { follow } from "./drag.ts";

const EDGE = 40, FASTEST = 14; // pixels from the edge, and pixels a frame

/** `to`: before which of the tracks, as they are, the line is. After the last: how many there are. */
export interface Moving { id: string; to: number }

export function useReorder(page: RefObject<HTMLElement | null>, onPlace: (id: string, to: number) => void) {
  const [moving, set] = useState<Moving>(), stop = useRef<() => void>(undefined), was = useRef(false), place = useRef(onPlace);
  place.current = onPlace;
  useEffect(() => () => stop.current?.(), []);
  const press = (id: string, e: ReactPointerEvent) => {
    was.current = false;
    if (e.button !== 0 || e.ctrlKey) return;
    let y = e.clientY, to: number | undefined, frame = 0;
    const tracks = () => [...page.current!.querySelectorAll<HTMLElement>(".song-track:not(.leaving)")];
    const look = () => {
      to = tracks().filter((t) => { const r = t.getBoundingClientRect(); return r.top + r.height / 2 < y; }).length;
      set((m) => (m?.id === id && m.to === to ? m : { id, to: to! }));
    };
    const scroll = () => {
      const box = page.current!, r = box.getBoundingClientRect(), top = r.top + box.querySelector<HTMLElement>(".ruler")!.offsetHeight;
      const near = Math.min(0, (y - top - EDGE) / EDGE) || Math.max(0, (y - r.bottom + EDGE) / EDGE), was = box.scrollTop;
      if (near) { box.scrollTop += Math.round(Math.max(-1, Math.min(1, near)) * FASTEST); if (box.scrollTop !== was) look(); }
      frame = requestAnimationFrame(scroll);
    };
    stop.current = follow(e, {
      move: (m) => { y = m.clientY; frame ||= requestAnimationFrame(scroll); look(); },
      over: (how) => {
        cancelAnimationFrame(frame);
        was.current = how !== "click";
        set(undefined);
        if (how === "done" && to !== undefined) place.current(id, to);
      },
    });
  };
  return { moving, press, dragged: () => was.current };
}
