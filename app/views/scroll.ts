// Scrolling and zooming in Song and in the note editor: one rule for the page, what's along the bars, and every tab and lane.
import { useEffect, type RefObject } from "react";
import type { Zooming } from "./timeline.ts";

export const PAUSE = 300; // milliseconds. After that it's another scroll

type Way = "up" | "side" | "zoom"; // `up`: or down

/** Decides once who a scroll belongs to, from what was under the pointer when it began. Something inside keeps it for as long
 *  as it can go that way, or takes it with `preventDefault`. After that, and otherwise, up and down is the page's, and
 *  sideways and zooming (Cmd, or a pinch) `line`'s. Those two keep it until it ends, whatever passes under the pointer.
 *  Without a `line` it does nothing. */
export function useScrolling(ref: RefObject<HTMLElement | null>, line: Zooming | undefined, left: () => number, ready: boolean) {
  useEffect(() => {
    const page = ref.current;
    if (!page || !line) return;
    let way: Way = "up", last = -Infinity, owner: HTMLElement | "inside" | "line" | undefined, latched: HTMLElement | undefined, done: WheelEvent | undefined;

    const move = (e: WheelEvent) => {
      done = e;
      // Once nobody stopped one, the browser moves what that was on until the scroll ends, and it can't be stopped. So
      // while that can still go this way, nothing else moves.
      if (!e.cancelable && latched && canGo(latched, way, e)) return;
      if (owner === "line") {
        e.preventDefault();
        if (way === "side") line.scroll(e.deltaX / line.beat);
        // As fast as in a patch.
        else line.zoom(Math.exp(limit(e.deltaY, -40, 40) * 0.01), line.beatAt(limit(e.clientX - left(), 0, line.wide)));
      } else if (owner instanceof HTMLElement) {
        // The browser does it, and smoothly, unless it would move something else.
        if (e.cancelable && owner === inside(e.target as Element, e)) return;
        e.preventDefault();
        owner.scrollBy({ left: way === "side" ? e.deltaX : 0, top: way === "up" ? e.deltaY : 0, behavior: "instant" });
      }
    };
    /** The nearest that can still go that way. */
    const inside = (from: Element | null, e: WheelEvent, by: Way = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? "side" : "up") => {
      for (let x = from; x && page.contains(x); x = x.parentElement) if (x instanceof HTMLElement && canGo(x, by, e)) return x;
      return undefined;
    };

    const latch = (e: WheelEvent) => { if (e.cancelable) latched = e.defaultPrevented ? undefined : inside(e.target as Element, e); };

    // Before anything under the pointer hears of it.
    const first = (e: WheelEvent) => {
      const zooms = e.ctrlKey || e.metaKey;
      if (e.timeStamp - last > PAUSE || zooms !== (way === "zoom")) {
        way = zooms ? "zoom" : Math.abs(e.deltaX) > Math.abs(e.deltaY) ? "side" : "up";
        owner = latched = undefined;
      }
      last = e.timeStamp;
      if (owner !== page && owner !== "line") return;
      e.stopPropagation();
      move(e);
      latch(e);
    };
    // After everything under the pointer has.
    const then = (e: WheelEvent) => {
      if (done === e || (!e.deltaX && !e.deltaY)) return;
      const on = e.target as Element;
      if (e.defaultPrevented || on.closest(".popover")) {
        owner = "inside";
        if (way === "zoom") e.preventDefault(); // or the browser makes everything bigger
      }
      else if (!(owner instanceof HTMLElement && canGo(owner, way, e))) {
        owner = (way === "zoom" ? undefined : inside(owner instanceof HTMLElement ? owner.parentElement : on, e, way)) ?? (way === "up" ? page : "line");
        // A page that never scrolls up or down, as around the notes below Clips, keeps nothing: the next one looks again.
        if (owner === page && way === "up" && !scrolls(page, way)) {
          owner = undefined;
          if (e.cancelable) e.preventDefault(); // or the browser may move something outside
        }
      }
      if (owner !== "inside") move(e);
      latch(e);
    };
    page.addEventListener("wheel", first, { passive: false, capture: true });
    page.addEventListener("wheel", then, { passive: false });
    return () => {
      page.removeEventListener("wheel", first, { capture: true });
      page.removeEventListener("wheel", then);
    };
  }, [line, ready]);
}

/** Zooms or follows if that's what the key is for, and says so. Not when a menu is open. */
export function zoomKey(key: string, line: Zooming) {
  const does = ({ "+": () => line.zoom(0.7), "=": () => line.zoom(0.7), "-": () => line.zoom(1 / 0.7), "−": () => line.zoom(1 / 0.7), 0: () => line.whole(), f: () => line.follow() } as Record<string, () => void>)[key.toLowerCase()]; // caps lock may be on
  if (!does || document.querySelector(":popover-open:not(.key-hint)")) return false;
  does();
  return true;
}

const limit = (n: number, low: number, high: number) => Math.max(low, Math.min(high, n));

/** Whether it scrolls that way at all, wherever it is now. */
function scrolls(e: HTMLElement, way: "up" | "side") {
  const [end, flow] = way === "side" ? [e.scrollWidth - e.clientWidth, "overflowX" as const] : [e.scrollHeight - e.clientHeight, "overflowY" as const];
  return end > 0 && /auto|scroll/.test(getComputedStyle(e)[flow]);
}

function canGo(e: HTMLElement, way: Way, { deltaX, deltaY }: WheelEvent) {
  if (way === "zoom" || !scrolls(e, way)) return false;
  const [by, at, end] = way === "side" ? [deltaX, e.scrollLeft, e.scrollWidth - e.clientWidth] : [deltaY, e.scrollTop, e.scrollHeight - e.clientHeight];
  return by > 0 ? at < end - 1 : by < 0 && at > 0;
}
