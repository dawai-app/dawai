// The thin cables of a graph can be pressed, and one that's pressed can be taken off. By keyboard it's "Disconnect" in the
// knob's menu.
import { useEffect, useRef, useState } from "react";
import { ActionsAt, cablePath, cableRoute, type Point } from "../../look/index.ts";
import type { Act } from "../model.ts";
import "./cuts.css";

/** What a thin cable moves: `by`'s settings `on` one device. */
export interface Cut { by: string; on: string; links: readonly { link: string; setting: string }[] }
interface Drawn { from: Point; by?: Point[]; to: Point; cut?: Cut }

export function CableCuts({ cables, act }: { cables: readonly Drawn[]; act: Act }) {
  const [asked, ask] = useState<{ x: number; y: number; cut: Cut }>();
  const lines = useRef<SVGSVGElement>(null), latest = useRef(cables);
  latest.current = cables;
  useEffect(() => {
    const press = (e: MouseEvent) => {
      const at = (e.target as SVGElement).dataset.cable, cut = at === undefined ? undefined : latest.current[Number(at)]?.cut;
      if (cut) ask({ x: e.clientX, y: e.clientY, cut });
    };
    const svg = lines.current!;
    svg.addEventListener("click", press);
    return () => svg.removeEventListener("click", press);
  }, []);
  const title = ({ by, on, links }: Cut) => (links.length === 1 ? `${by} → ${links[0]!.setting} on ${on}` : `${by} → ${on}`);
  return (<>
    <svg ref={lines} className="cable-cuts" aria-hidden>{cables.flatMap(({ from, by, to, cut }, i) => (cut ? [<path key={i} data-cable={i} d={by ? cableRoute([from, ...by, to]) : cablePath(from, to, true)} />] : []))}</svg>
    {asked && <ActionsAt at={asked} label={title(asked.cut)} onClose={() => ask(undefined)}
      items={asked.cut.links.map((l, i) => ({ name: asked.cut.links.length === 1 ? "Disconnect" : `Disconnect ${l.setting}`, ...(!i && { heading: title(asked.cut) }), onPress: () => void act.unlink(l.link) }))} />}
  </>);
}
