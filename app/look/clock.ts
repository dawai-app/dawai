// One clock for everything that moves, so meters and playheads step together and never go through React.
import { useEffect, useRef } from "react";

const steps = new Set<() => void>(), failing = new Set<() => void>();
let running = false;
function tick() {
  steps.forEach((step) => {
    try {
      step();
      failing.delete(step);
    } catch (e) {
      // The others keep moving. Reported once, not sixty times a second.
      if (!failing.has(step)) reportError(e);
      failing.add(step);
    }
  });
  running = steps.size > 0;
  if (running) requestAnimationFrame(tick);
}

/** Runs `step` on every frame until what it returns is called. In a component, use `useFrame`. */
export function onFrame(step: () => void) {
  steps.add(step);
  if (!running) {
    running = true;
    requestAnimationFrame(tick);
  }
  return () => {
    steps.delete(step);
    failing.delete(step);
  };
}

/** Runs `step` on every frame while the component is there. */
export function useFrame(step: () => void) {
  const latest = useRef(step);
  latest.current = step;
  useEffect(() => onFrame(() => latest.current()), []);
}
