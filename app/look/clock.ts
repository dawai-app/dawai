// One clock for everything that moves, so meters and playheads step together and never go through React.
import { useEffect, useRef } from "react";

const steps = new Set<() => void>();
let running = false;
function tick() {
  steps.forEach((step) => step());
  running = steps.size > 0;
  if (running) requestAnimationFrame(tick);
}

/** Runs `step` on every frame while the component is there. */
export function useFrame(step: () => void) {
  const latest = useRef(step);
  latest.current = step;
  useEffect(() => {
    const run = () => latest.current();
    steps.add(run);
    if (!running) {
      running = true;
      requestAnimationFrame(tick);
    }
    return () => void steps.delete(run);
  }, []);
}
