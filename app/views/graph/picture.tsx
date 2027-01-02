// The small picture on a device: what its knobs do, from their values as they're heard. A device with
// nothing to show has none.
import { useLayoutEffect, useRef } from "react";
import { useFrame, useMeter } from "../../look/index.ts";
import type { Node } from "../model.ts";
import { HIGH, SHAPES, WIDE } from "./shapes.ts";
import { isOff, shareOf } from "../measured.tsx";
import "./picture.css";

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
  const drawing = (
    <svg className={node.measured ? undefined : "device-picture"} data-off={isOff(node) || undefined} viewBox={`0 0 ${WIDE} ${HIGH}`} preserveAspectRatio="none" aria-hidden>
      <path ref={path} />
    </svg>
  );
  // With a bar along its top, the two stand in one box.
  if (!node.measured) return drawing;
  return <span className="device-picture" data-off={isOff(node) || undefined} data-watch={isOff(node) ? undefined : node.id}>{drawing}{!isOff(node) && <Bar node={node} />}</span>;
}

/** What it measures: what it takes away from the right, and what it adds from the left. */
function Bar({ node }: { node: Node }) {
  const ref = useRef<HTMLElement>(null);
  useMeter(ref, () => shareOf(node));
  return <i ref={ref} className="measured-bar" data-from={node.measured!.id === "distortion" ? "left" : "right"} aria-hidden />;
}
