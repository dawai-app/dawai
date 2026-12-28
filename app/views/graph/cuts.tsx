// The cables of a graph can be pressed, and one that's pressed can be taken off. By keyboard it's "Disconnect" in a
// knob's menu, or "Remove" in a device's panel. Nothing is laid over the graph for it: a press beside the devices is held against where the lines run.
import { useEffect, useRef, useState } from "react";
import { ActionsAt, cablePath, cableRoute, type Point } from "../../look/index.ts";
import type { Act } from "../model.ts";
import "./cuts.css";

/** What a cable that's pressed offers: each thing it stands for, by the song's own cable, or why it can't be taken off. */
export interface Cut { title: string; items: readonly { link?: string; name: string; why?: string }[] }
interface Drawn { kind: "sound" | "control" | "trigger"; from: Point; by?: Point[]; to: Point; cut?: Cut }

/** A thin cable's: `by`'s settings `on` one device. */
export function moves(by: string, on: string, links: readonly { link: string; setting: string }[]): Cut {
  return { title: links.length === 1 ? `${by} → ${links[0]!.setting} on ${on}` : `${by} → ${on}`, items: links.map((l) => ({ link: l.link, name: links.length === 1 ? "Disconnect" : `Disconnect ${l.setting}` })) };
}

/** What has its own press, over which a cable isn't pressed. */
const TAKES = ".node, button, input, select, label, [role=slider], .knob, .graph-end, .pull-ring, .rack > header, .rack > .knobs";

export function CableCuts({ cables, act }: { cables: readonly Drawn[]; act: Act }) {
  const [asked, ask] = useState<{ x: number; y: number; cut: Cut }>();
  const lines = useRef<SVGSVGElement>(null), latest = useRef(cables);
  latest.current = cables;
  useEffect(() => {
    const svg = lines.current!, graph = svg.parentElement!;
    /** The line that's under the pointer. */
    const under = (e: MouseEvent) => {
      if ((e.target as Element).closest(TAKES)) return undefined;
      return [...svg.querySelectorAll("path")].find((p) => p.isPointInStroke(new DOMPoint(e.clientX, e.clientY).matrixTransform(p.getScreenCTM()!.inverse())));
    };
    // A press that began on a device or a ring isn't a cable's, though it ends over one: a cable that's pulled and let go.
    let beside = false;
    const down = (e: PointerEvent) => { beside = !(e.target as Element).closest(TAKES); };
    addEventListener("pointerdown", down, true);
    const press = (e: MouseEvent) => {
      if (!beside) return;
      const at = under(e)?.dataset.cable, cut = at === undefined ? undefined : latest.current[Number(at)]?.cut;
      if (cut) ask({ x: e.clientX, y: e.clientY, cut });
    };
    let lit: SVGPathElement | undefined;
    const light = (path?: SVGPathElement) => {
      lit?.classList.remove("near");
      lit = path;
      lit?.classList.add("near");
      graph.style.cursor = lit ? "pointer" : "";
    };
    const move = (e: PointerEvent) => light(e.buttons || graph.closest(".frame")?.querySelector(".about-bar.ask") ? undefined : under(e));
    const out = () => light();
    graph.addEventListener("click", press);
    graph.addEventListener("pointermove", move);
    graph.addEventListener("pointerleave", out);
    return () => { removeEventListener("pointerdown", down, true); graph.removeEventListener("click", press); graph.removeEventListener("pointermove", move); graph.removeEventListener("pointerleave", out); };
  }, []);
  const take = (link: string) => void Promise.resolve(act.unlink(link)).then((no) => no && act.cableSaid?.(no));
  return (<>
    <svg ref={lines} className="cable-cuts" aria-hidden>{cables.flatMap(({ kind, from, by, to, cut }, i) => (cut ? [<path key={i} data-cable={i} data-kind={kind} d={by ? cableRoute([from, ...by, to]) : cablePath(from, to, kind !== "sound")} />] : []))}</svg>
    {asked && <ActionsAt at={asked} label={asked.cut.title} onClose={() => ask(undefined)}
      items={asked.cut.items.map(({ link, name, why }, i) => ({ name, cannot: why, ...(!i && { heading: asked.cut.title }), onPress: () => link !== undefined && take(link) }))} />}
  </>);
}
