// The track's sound: its patch, or everything one box has.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Box, Button, Cable, Heading, Knob, failed, type Point } from "../../look/index.ts";
import { useKept, useOpened, type Kept } from "../kept.ts";
import type { Act, Node, Song, Track } from "../model.ts";
import { tab, type Open, type TabPart } from "../slot.ts";

/** A box that's gone by then is ignored. `panel`: everything it has. */
export interface AtBox { box?: string; panel?: boolean }
export const openSound = (open: Open, track: string, at: AtBox = {}) => open({ tab: "sound", track, at });
/** The box that's chosen on a track, if any, and whether its panel shows. */
export const useBox = (kept: Kept) => useKept<AtBox>(kept, "box", NONE);
const NONE: AtBox = {};

export default tab({ order: 20, row: { order: 40 }, name: () => "Sound", Show: Sound });

function Sound(p: TabPart) {
  const { song, track, act } = p, [{ box, panel }, choose] = useBox(p.kept), moves = useRef(false); // whether the keyboard goes along to what's shown next. Not when it's only back after being away
  const shows = useRef(0); // how often a box was chosen from outside, such as in Sound
  useOpened<AtBox>(p, (at) => { shows.current++; moves.current = !!at.panel; choose(at); });
  const node = panel ? track.nodes.find((n) => n.id === box) : undefined;
  if (node) return <BoxPanel track={track} node={node} act={act} take={moves.current} onClose={() => { moves.current = true; choose({ box }); }} />;
  return <Patch song={song} track={track} act={act} box={box} back={moves.current} shows={shows.current} onBox={(box, panel) => { moves.current = !!panel; choose({ box, panel }); }} />;
}

/** Everything one box has, in place of the patch. Escape goes back. `take`: the keyboard. */
function BoxPanel({ track, node, act, take, onClose }: { track: Track; node: Node; act: Act; take: boolean; onClose: () => void }) {
  const at = useRef<HTMLDivElement>(null), n = track.nodes.indexOf(node);
  useEffect(() => { if (take) at.current!.querySelector("button")!.focus({ preventScroll: true }); }, [node.id, take]);
  return (
    <div ref={at} className="lane box-panel" role="group" aria-label={node.name} onKeyDown={(e) => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); onClose(); } }}>
      <div className="back"><Button small kind="quiet" keys="Esc" onPress={onClose}>{`‹ ${track.name}’s sound`}</Button></div>
      <Heading>{node.name}</Heading>
      {node.state && <p className={failed(node.state) ? "bad" : "dim"}>{node.state}</p>}
      {node.settings.length ? <div className="all">{node.settings.map((s, i) => <Knob key={s.name} name={s.name} value={s.value} live={s.live} text={s.text} movedBy={s.movedBy} onTurn={(v) => act.setting(track.id, n, i, v)} />)}</div> : <p className="dim">Nothing to set here.</p>}
    </div>
  );
}

/** The patch: sound goes left to right, and what controls it sits underneath. A Notes box has only the knobs that something moves, as
 *  it has so many. The rest are in its panel. `back`: from a box's panel, so the keyboard goes back to the box.
 *  `shows`: another number each time the box was chosen from outside, so it may be out of sight. */
function Patch({ song, track, act, box: chosen, back, shows, onBox }: { song: Song; track: Track; act: Act; box?: string; back: boolean; shows: number; onBox: (box: string, panel?: boolean) => void }) {
  const box = useRef<HTMLDivElement>(null), [cables, setCables] = useState<{ kind: "sound" | "control" | "trigger"; from: Point; to: Point; track?: number }[]>([]);
  const trigger = song.tracks.find((t) => t.id === track.trigger), listener = track.listens ?? track.nodes.length - 1;
  useEffect(() => { if (back) box.current!.querySelector<HTMLElement>("[aria-pressed=true]")?.focus(); }, []);
  useLayoutEffect(() => {
    const measure = () => {
      const e = box.current;
      if (!e) return;
      const home = e.getBoundingClientRect(), of = (part: string) => [...e.querySelectorAll(`[data-part="${part}"]`)].map((x) => x.getBoundingClientRect());
      const chain = of("chain"), under = of("control"), out: typeof cables = [];
      const at = (r: DOMRect, x: number, y: number) => ({ x: r.left - home.left + r.width * x, y: r.top - home.top + (y < 0 ? 18 : r.height * y) });
      // Two that play side by side, such as Notes boxes, have no cable between them.
      chain.slice(1).forEach((r, i) => track.nodes[i + 1]?.apart || out.push({ kind: "sound", from: at(chain[i]!, 1, -1), to: at(r, 0, -1), track: track.colour }));
      track.controls.forEach((k, i) => under[i] && out.push({ kind: "control", from: at(under[i], 0.5, 0), to: at(chain[k.moves.node]!, 0.4, 1) }));
      const listens = of("trigger")[0];
      if (listens && trigger) out.push({ kind: "trigger", from: at(listens, 0.5, 0), to: at(chain[listener]!, 0.7, 1), track: trigger.colour });
      setCables(out);
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [track, trigger, listener]);
  useLayoutEffect(() => {
    const at = shows ? track.nodes.findIndex((n) => n.id === chosen) : -1;
    if (at < 0) return;
    // Sideways, and no further than it takes. A Notes box with all that's in it, from its left when that's too wide.
    const chain = box.current!.querySelectorAll('[data-part="chain"]'), last = track.nodes.findLastIndex((n) => n.id === chosen || n.inside === chosen);
    const lane = box.current!.parentElement!, all = lane.getBoundingClientRect(), room = 20;
    const left = chain[at]!.getBoundingClientRect().left - room - all.left, right = chain[last]!.getBoundingClientRect().right + room - all.left - lane.clientWidth;
    if (left < 0) lane.scrollLeft += left;
    else if (right > 0) lane.scrollLeft += Math.min(left, right);
  }, [shows]);
  // `i` is its place among all of the box's settings, also when some aren't here.
  const knobs = (n: number, control: boolean) => { const { settings, holds } = (control ? track.controls : track.nodes)[n]!; return settings.flatMap((s, i) => (holds && !s.moved ? [] : [
    <Knob key={s.name} size="small" name={s.name} value={s.value} live={s.live} text={s.text} onTurn={(v) => act.setting(track.id, n, i, v, control)} />])); };
  return (
    <div className="lane patch">
      <div className="inner" ref={box}>
        <svg className="cables" aria-hidden>{cables.map((k, i) => <Cable key={i} {...k} />)}</svg>
        <div className="chain">
          {track.nodes.map((n, i) => { const here = knobs(i, false); return (
            <div key={n.id} className={"stack" + (n.holds && i ? " beside" : "")}>
              <div data-part="chain"><Box name={n.name} selected={chosen === n.id} onPress={() => onBox(n.id)} track={track.colour} state={n.state} progress={n.progress} more={n.settings.length - here.length} onOpen={() => onBox(n.id, true)}>{here.length > 0 && here}</Box></div>
              {track.controls.map((k, c) => k.moves.node === i && <div key={k.id} data-part="control"><Box name={k.name}>{knobs(c, true)}</Box></div>)}
              {trigger && i === listener && <div data-part="trigger"><Box name={`Listens to ${trigger.name}`} /></div>}
            </div>
          ); })}
          <div data-part="chain"><Box name="Mixer" /></div>
        </div>
      </div>
    </div>
  );
}
