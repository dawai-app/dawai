// The small picture on a device in the large graph: what its knobs do, from their values as they're heard. A device with
// nothing to show has none.
import { createContext, useLayoutEffect, useRef } from "react";
import { failed, useFrame } from "../../look/index.ts";
import type { Node } from "../model.ts";
import { HIGH, SHAPES, WIDE } from "./shapes.ts";
import "./picture.css";

/** Whether the devices in a graph have pictures. The low graph has none. */
export const Pictured = createContext(false);

export function Picture({ node }: { node: Node }) {
  const path = useRef<SVGPathElement>(null), drawn = useRef(""), shape = node.is === undefined ? undefined : SHAPES[node.is];
  // On every frame, and never through React: an LFO, a ramp or a curve may have a knob elsewhere than it was left.
  const draw = () => {
    if (!shape || !path.current) return;
    const at = (id: string) => { const s = node.settings.find((x) => x.id === id); return s ? s.at?.() ?? s.live ?? s.value : 0; };
    const now = `${node.is} ${node.settings.map((s) => at(s.id!).toFixed(3)).join()}`;
    if (now === drawn.current) return;
    drawn.current = now;
    path.current.setAttribute("d", shape(at));
  };
  useFrame(draw);
  useLayoutEffect(draw);
  if (!shape) return null;
  return (
    <svg className="device-picture" data-off={node.off || failed(node.state) || undefined} viewBox={`0 0 ${WIDE} ${HIGH}`} preserveAspectRatio="none" aria-hidden>
      <path ref={path} />
    </svg>
  );
}
