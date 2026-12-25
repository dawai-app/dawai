// The track's sound: its patch, or everything one box has.
import { Fragment, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Box, Button, Cable, Heading, Holds, Knob, PickIn, failed, type Point } from "../../look/index.ts";
import { pickable, useConnects } from "../connecting.tsx";
import { useKept, useOpened, type Kept } from "../kept.ts";
import { boxMenu, useBoxActs } from "../boxmenu.ts";
import { closes, heardAt, listeners, wayBack, whyLoose, type Act, type Node, type Song, type Track } from "../model.ts";
import { Listens, Taken } from "../listens.tsx";
import { tab, type Open, type TabPart } from "../slot.ts";

/** A box that's gone by then is ignored. `panel`: everything it has. `keys`: the keyboard goes to the box. */
export interface AtBox { box?: string; panel?: boolean; keys?: boolean }
export const openSound = (open: Open, track: string, at: AtBox = {}) => open({ tab: "sound", track, at });
/** The box that's chosen on a track, if any, and whether its panel shows. */
export const useBox = (kept: Kept) => useKept<AtBox>(kept, "box", NONE);
const NONE: AtBox = {};

export default tab({ order: 20, row: { order: 40 }, name: () => "Sound", Show: Sound });

function Sound(p: TabPart) {
  const { song, track, act } = p, [{ box, panel }, choose] = useBox(p.kept), moves = useRef(false); // whether the keyboard goes along to what's shown next. Not when it's only back after being away
  const takes = useRef(false), shows = useRef(0); // how often a box was chosen from outside, such as in Sound
  useOpened<AtBox>(p, ({ keys, ...at }) => { shows.current++; moves.current = !!at.panel; takes.current = !!keys; choose(at); });
  const node = panel ? track.nodes.find((n) => n.id === box) : undefined;
  if (node) return <BoxPanel song={song} track={track} node={node} act={act} take={moves.current} onClose={() => { moves.current = true; choose({ box }); }} />;
  return <Patch song={song} track={track} act={act} box={box} back={moves.current} shows={shows.current} take={takes} onBox={(box, panel) => { moves.current = !!panel; choose({ box, panel }); }} />;
}

/** Everything one box has, in place of the patch. Escape goes back. `take`: the keyboard. */
function BoxPanel({ song, track, node, act, take, onClose }: { song: Song; track: Track; node: Node; act: Act; take: boolean; onClose: () => void }) {
  const at = useRef<HTMLDivElement>(null), n = track.nodes.indexOf(node), connects = useConnects();
  useEffect(() => { if (take) at.current!.querySelector("button")!.focus({ preventScroll: true }); }, [node.id, take]);
  const listens = node.hears && <div className="hears"><Listens song={song} track={track} node={node} act={act} /><Taken song={song} node={node} act={act} /></div>;
  return (
    <div ref={at} className="lane box-panel" data-box-id={node.id} role="group" aria-label={node.name} onKeyDown={(e) => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); onClose(); } }}>
      <div className="back"><Button small kind="quiet" keys="Esc" onPress={onClose}>{`‹ ${track.name}’s sound`}</Button></div>
      <Heading>{node.name}</Heading>
      {node.state && <p className={failed(node.state) ? "bad" : "dim"}>{node.state}</p>}
      {node.settings.length ? <PickIn value={connects.picking === undefined ? undefined : pickable(node)}><div className="all">{node.settings.map((s, i) => s.words ? <Holds key={s.name} name={s.name} text={s.text} /> : <Knob key={s.name} name={s.name} value={s.value} at={s.at} says={s.says} mover={s.mover} live={s.live} text={s.text} movedBy={s.movedBy} menu={connects.menu({ box: node.id, setting: i }, s.fixed)} back={wayBack(act, s.back)} onTurn={(v) => act.setting(track.id, n, i, v)} />)}</div></PickIn> : !listens && <p className="dim">Nothing to set here.</p>}
      {listens}
    </div>
  );
}

/** The patch: sound goes left to right, and what controls it sits underneath. A Notes box has only the knobs that something moves, as
 *  it has so many. The rest are in its panel. `back`: from a box's panel, so the keyboard goes back to the box.
 *  `shows`: another number each time the box was chosen from outside, so it may be out of sight. */
function Patch({ song, track, act, box: chosen, back, shows, take, onBox }: { song: Song; track: Track; act: Act; box?: string; back: boolean; shows: number; take: { current: boolean }; onBox: (box: string, panel?: boolean) => void }) {
  const connects = useConnects();
  const box = useRef<HTMLDivElement>(null), run = useBoxActs(act, track.id, box), [renaming, rename] = useState<string>(), [cables, setCables] = useState<{ kind: "sound" | "control" | "trigger"; from: Point; by?: Point[]; to: Point; track?: number }[]>([]);
  // What isn't joined up stands after the mixer. `place`: where one of the nodes is in the row, with the mixer among them.
  const first = track.nodes.findIndex((n) => n.loose && !n.inside), mixer = first < 0 ? track.nodes.length : first, place = (i: number) => (i < mixer ? i : i + 1), mixes = track.mixes ?? mixer - 1;
  useEffect(() => { if (back) box.current!.querySelector<HTMLElement>("[aria-pressed=true]")?.focus(); }, []);
  useLayoutEffect(() => {
    const measure = () => {
      const e = box.current;
      if (!e) return;
      const home = e.getBoundingClientRect(), of = (part: string) => [...e.querySelectorAll(`[data-part="${part}"]`)].map((x) => x.getBoundingClientRect());
      const chain = of("chain"), under = of("control"), out: typeof cables = [];
      const at = (r: DOMRect, x: number, y: number) => ({ x: r.left - home.left + r.width * x, y: r.top - home.top + (y < 0 ? 18 : r.height * y) });
      // Two that play side by side, such as Notes boxes, have no cable between them. One that isn't joined up is passed over, along the top.
      const join = (i: number, j: number) => {
        const from = at(chain[i]!, 1, -1), to = at(chain[j]!, 0, -1), top = at(chain[j]!, 0, 0).y - 8, aside = 12;
        out.push({ kind: "sound", from, to, track: track.colour, ...(j > i + 1 && { by: [{ x: from.x + aside, y: from.y }, { x: from.x + aside, y: top }, { x: to.x - aside, y: top }, { x: to.x - aside, y: to.y }] }) });
      };
      track.nodes.forEach((n, i) => { if (i && !n.apart) join(place(n.after ?? i - 1), place(i)); });
      if (mixes >= 0) join(place(mixes), mixer);
      track.controls.forEach((k, i) => under[i] && out.push({ kind: "control", from: at(under[i], 0.5, 0), to: at(chain[place(k.moves.node)]!, 0.4, 1) }));
      // Up to the box it's of: beside the controls' cables under a box that sound goes through, and in the middle under a control.
      for (const { node, at: n } of listeners(track)) {
        const heard = node.hears!.from[0], from = e.querySelector(`[data-listens="${CSS.escape(node.id)}"]`)?.getBoundingClientRect();
        if (heard === undefined || !from) continue;
        const control = e.querySelector(`[data-part="control"][data-box-id="${CSS.escape(node.id)}"]`)?.getBoundingClientRect();
        out.push({ kind: "trigger", from: at(from, control ? 0.5 : 0.7, 0), to: control ? at(control, 0.5, 1) : at(chain[place(n)]!, 0.7, 1), track: heardAt(song, heard).track?.colour });
      }
      setCables(out);
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [track, song.tracks]);
  useLayoutEffect(() => {
    const at = shows ? track.nodes.findIndex((n) => n.id === chosen) : -1;
    if (at < 0) return;
    if (take.current) box.current!.querySelector<HTMLElement>('[data-part="chain"] [aria-pressed=true]')?.focus({ preventScroll: true });
    take.current = false;
    // Sideways, and no further than it takes. A Notes box with all that's in it, from its left when that's too wide.
    const chain = box.current!.querySelectorAll('[data-part="chain"]'), last = track.nodes.findLastIndex((n) => n.id === chosen || n.inside === chosen);
    const lane = box.current!.parentElement!, all = lane.getBoundingClientRect(), room = 20;
    const left = chain[place(at)]!.getBoundingClientRect().left - room - all.left, right = chain[place(last)]!.getBoundingClientRect().right + room - all.left - lane.clientWidth;
    if (left < 0) lane.scrollLeft += left;
    else if (right > 0) lane.scrollLeft += Math.min(left, right);
  }, [shows]);
  // `i` is its place among all of the box's settings, also when some aren't here.
  const knobs = (n: number, control: boolean) => { const node = (control ? track.controls : track.nodes)[n]!, { id, settings, holds } = node; return settings.flatMap((s, i) => (holds && !s.moved ? [] : [
    s.words ? <Holds key={s.name} size="small" name={s.name} text={s.text} /> : <Knob key={s.name} size="small" name={s.name} value={s.value} at={s.at} says={s.says} mover={s.mover} live={s.live} text={s.text} menu={connects.menu({ box: id, setting: i }, s.fixed)} back={wayBack(act, s.back)} onTurn={(v) => act.setting(track.id, n, i, v, control)} />])); };
  const marked = (node: Node, control: boolean, here: ReturnType<typeof knobs>) => here.length > 0 && <PickIn value={connects.picking === undefined ? undefined : pickable(node)}>{here}</PickIn>;
  /** A node's menu, and its name's field while that's being typed. */
  const does = (n: Node, more: { control?: boolean; open?: () => void }) => ({
    menu: boxMenu(act, n, { ...more, rename: () => rename(n.id), run: (what) => run(n.id, what) }),
    onRename: renaming === n.id ? (name: string | undefined) => closes(name && name !== n.name ? act.renameBox(track.id, n.id, name) : undefined, () => rename(undefined)) : undefined,
  });
  return (
    <div className="lane patch">
      {track.free && <p className="no-sound">This track has no sound yet. <Button small onPress={act.findSound}>Find a sound</Button></p>}
      <div className="inner" ref={box}>
        <svg className="cables" aria-hidden>{cables.map((k, i) => <Cable key={i} {...k} />)}</svg>
        <div className="chain">
          {track.nodes.map((n, i) => { const here = knobs(i, false); return (
            <div key={n.id} className={"stack" + ((n.holds && i) || (n.loose && (n.apart || !i)) ? " beside" : "")}>
              <div data-part="chain" data-box-id={n.id}><Box {...does(n, { open: () => onBox(n.id, true) })} name={n.name} hint={whyLoose(n)} selected={chosen === n.id} onPress={() => onBox(n.id)} track={track.colour} state={n.state} progress={n.progress} more={n.settings.length - here.length} onOpen={() => onBox(n.id, true)}>{marked(n, false, here)}</Box></div>
              {track.controls.map((k, c) => k.moves.node === i && <Fragment key={k.id}><div data-part="control" data-box-id={k.id}><Box {...does(k, { control: true })} name={k.name}>{marked(k, true, knobs(c, true))}</Box></div>{k.hears && <Listens song={song} track={track} node={k} act={act} />}</Fragment>)}
              {n.hears && <Listens song={song} track={track} node={n} act={act} />}
            </div>
          ); }).toSpliced(mixer, 0, <div key="mixer" data-part="chain"><Box name="Mixer" /></div>)}
        </div>
      </div>
    </div>
  );
}
