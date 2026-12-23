// Scrolling in Song and in the editor: one rule for the page, the timeline, and every tab and lane.
import { useEffect, type RefObject } from "react";
import type { Timeline } from "./timeline.ts";

const PAUSE = 300; // milliseconds. After that it's another scroll

type Way = "up" | "side" | "zoom"; // `up`: or down

/** Decides once who a scroll belongs to, from what was under the pointer when it began. Something inside keeps it for as long
 *  as it can go that way, or takes it with `preventDefault`. After that, and otherwise, up and down is the page's, and
 *  sideways and zooming (Cmd, or a pinch) the timeline's. Those two keep it until it ends, whatever passes under the pointer. */
export function useScrolling(ref: RefObject<HTMLElement | null>, line?: Timeline, left?: () => number, ready = true) {
  useEffect(() => {
    const page = ref.current;
    if (!page) return;
    let way: Way = "up", last = -Infinity, owner: HTMLElement | "inside" | "line" | undefined, began: typeof owner, done: WheelEvent | undefined;

    const move = (e: WheelEvent) => {
      done = e;
      if (owner === "line") {
        if (way === "zoom" || line) e.preventDefault();
        if (!line) return;
        if (way === "side") line.scroll(e.deltaX / line.beat);
        // As fast as in a patch.
        else line.zoom(Math.exp(limit(e.deltaY, -40, 40) * 0.01), line.beatAt(limit(e.clientX - (left?.() ?? 0), 0, line.wide)));
      } else if (owner instanceof HTMLElement) {
        // The browser does it, and smoothly, unless it would move something else. It stays with what it began on once it can't be stopped.
        if (owner === (e.cancelable ? inside(e.target as Element, e) : began)) return;
        e.preventDefault();
        owner.scrollBy({ left: way === "side" ? e.deltaX : 0, top: way === "up" ? e.deltaY : 0, behavior: "instant" });
      }
    };
    /** The nearest that can still go that way. */
    const inside = (from: Element | null, e: WheelEvent, by: Way = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? "side" : "up") => {
      for (let x = from; x && page.contains(x); x = x.parentElement) if (x instanceof HTMLElement && canGo(x, by, e)) return x;
      return undefined;
    };

    // Before anything under the pointer hears of it.
    const first = (e: WheelEvent) => {
      const zooms = e.ctrlKey || e.metaKey;
      if (e.timeStamp - last > PAUSE || zooms !== (way === "zoom")) {
        way = zooms ? "zoom" : Math.abs(e.deltaX) > Math.abs(e.deltaY) ? "side" : "up";
        owner = began = undefined;
      }
      last = e.timeStamp;
      if (owner !== page && owner !== "line") return;
      e.stopPropagation();
      move(e);
    };
    // After everything under the pointer has.
    const then = (e: WheelEvent) => {
      if (done === e || (!e.deltaX && !e.deltaY)) return;
      const on = e.target as Element;
      if (e.defaultPrevented || on.closest(".popover")) owner = "inside";
      else if (!(owner instanceof HTMLElement && canGo(owner, way, e))) owner = (way === "zoom" ? undefined : inside(owner instanceof HTMLElement ? owner.parentElement : on, e, way)) ?? (way === "up" ? page : "line");
      began ??= owner;
      if (owner !== "inside") move(e);
    };
    page.addEventListener("wheel", first, { passive: false, capture: true });
    page.addEventListener("wheel", then, { passive: false });
    return () => {
      page.removeEventListener("wheel", first, { capture: true });
      page.removeEventListener("wheel", then);
    };
  }, [line, ready]);
}

const limit = (n: number, low: number, high: number) => Math.max(low, Math.min(high, n));

function canGo(e: HTMLElement, way: Way, { deltaX, deltaY }: WheelEvent) {
  if (way === "zoom") return false;
  const [by, at, end, flow] = way === "side" ? [deltaX, e.scrollLeft, e.scrollWidth - e.clientWidth, "overflowX" as const] : [deltaY, e.scrollTop, e.scrollHeight - e.clientHeight, "overflowY" as const];
  return end > 0 && (by > 0 ? at < end - 1 : by < 0 && at > 0) && /auto|scroll/.test(getComputedStyle(e)[flow]);
}
