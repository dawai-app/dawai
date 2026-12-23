// One clock for everything that moves, so meters and playheads step together and never go through React.
import { useEffect, useRef } from "react";

const steps = new Set<() => void>(), failing = new WeakSet<object>();
let running = false, after: (() => void)[] = [];
function tick() {
  steps.forEach((step) => attempt(step, step));
  const last = after;
  after = [];
  last.forEach((step) => attempt(step, step));
  running = steps.size > 0;
  if (running) requestAnimationFrame(tick);
}

/** Runs `step`, and says whether it worked, so that one that fails doesn't stop the rest. `who` it's for: the same each time. */
export function attempt(who: object, step: () => void) {
  try {
    step();
    failing.delete(who);
    return true;
  } catch (e) {
    reportOnce(who, e);
    return false;
  }
}

/** Reports an error once, not sixty times a second. Again only when `attempt` has worked in between. */
export function reportOnce(who: object, e: unknown) {
  if (!failing.has(who)) reportError(e);
  failing.add(who);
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

/** From inside a step: runs `step` once, when every other has had its turn in this frame. */
export function afterSteps(step: () => void) {
  after.push(step);
}

/** Runs `step` on every frame while the component is there. */
export function useFrame(step: () => void) {
  const latest = useRef(step);
  latest.current = step;
  useEffect(() => onFrame(() => latest.current()), []);
}
