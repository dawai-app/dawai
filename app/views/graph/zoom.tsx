// The graph's zoom, 100 % or 60 %: its buttons, a pinch, and Cmd with the wheel. It's the same on every track, for as long
// as the window is open.
import { useEffect, useSyncExternalStore, type RefObject } from "react";
import { Button } from "../../look/index.ts";

let far = false;
const watching = new Set<() => void>();
const set = (to: boolean) => { if (to === far) return; far = to; watching.forEach((look) => look()); };
const watch = (look: () => void) => { watching.add(look); return () => { watching.delete(look); }; };
export const useFar = () => useSyncExternalStore(watch, () => far);

const ENOUGH = 12; // of a wheel's way, so a finger that only rests doesn't change it

/** A pinch comes as the wheel with Control held. */
export function useWheelZoom(over: RefObject<HTMLElement | null>) {
  useEffect(() => {
    let gone = 0;
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      gone = Math.sign(e.deltaY) === Math.sign(gone) ? gone + e.deltaY : e.deltaY;
      if (Math.abs(gone) < ENOUGH) return;
      set(gone > 0);
      gone = 0;
    };
    const at = over.current!;
    at.addEventListener("wheel", wheel, { passive: false });
    return () => at.removeEventListener("wheel", wheel);
  }, []);
}

export function Zoom() {
  const isFar = useFar();
  return (
    <span className="graph-zoom" role="group" aria-label="Zoom">
      <Button small label="Zoom out" cannot={isFar ? "It’s as far out as it goes." : undefined} onPress={() => set(true)}>−</Button>
      <span>{isFar ? "60 %" : "100 %"}</span>
      <Button small label="Zoom in" cannot={isFar ? undefined : "It’s as close as it goes."} onPress={() => set(false)}>+</Button>
    </span>
  );
}
