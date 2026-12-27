// The track's sound: its patch, or everything one box has.
import { Fragment, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import { Box, Button, Cable, Heading, Holds, Knob, PickIn, failed, type Point } from "../../look/index.ts";
import { AddPanel } from "../addnode.tsx";
import { Moves } from "../moves.tsx";
import { Ways } from "../ways.tsx";
import { pickable, useConnects } from "../connecting.tsx";
import { useKept, useOpened, type Kept } from "../kept.ts";
import { acrossBoxes, boxMenu, useBoxActs } from "../boxmenu.ts";
import { useTaking } from "../taking.tsx";
import { useChangeTo } from "../changeto.tsx";
import { Drums } from "../drums.tsx";
import { channels, closes, heardAt, listeners, typing, wayBack, whyLoose, withGone, type Act, type Channel, type Control, type Node, type Song, type Track } from "../model.ts";
import { GoesBox } from "../leaving.tsx";
import { Plays, Recordings } from "../recordings.tsx";
import { Listens, Taken } from "../listens.tsx";
import { tab, type Open, type TabPart } from "../slot.ts";

/** A box that's gone by then is ignored. `panel`: everything it has. `keys`: the keyboard goes to the box. `link`: in the
 *  panel of an LFO or envelope, the keyboard goes to this connection. */
export interface AtBox { box?: string; panel?: boolean; keys?: boolean; link?: string }
export const openSound = (open: Open, track: string, at: AtBox = {}) => open({ tab: "sound", track, at });
/** The box that's chosen on a track, if any, and whether its panel shows. */
export const useBox = (kept: Kept) => useKept<AtBox>(kept, "box", NONE);
const NONE: AtBox = {};

export default tab({ order: 20, name: () => "Sound", Show: Sound });

function Sound(p: TabPart) {
  const { song, track, act } = p, [{ box, panel }, choose] = useBox(p.kept), moves = useRef(false); // whether the keyboard goes along to what's shown next. Not when it's only back after being away
  const chooses = useRef(false); // the panel was opened by Add, to choose its recording
  const takes = useRef(false), shows = useRef(0); // how often a box was chosen from outside, such as in Sound
  const asked = useRef<{ link: string; n: number }>(undefined);
  useOpened<AtBox>(p, ({ keys, link, ...at }) => { shows.current++; moves.current = !!at.panel; takes.current = !!keys; asked.current = link === undefined ? undefined : { link, n: shows.current }; choose(at); });
  const node = panel ? (track.nodes.find((n) => n.id === box) ?? track.controls.find((n) => n.id === box)) : undefined;
  // An LFO or envelope whose panel is open and that someone else removes is told of, as a macro is.
  const opened = useRef<{ track: string; id: string; name: string }>(undefined), lost = useRef(false), shown = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const was = opened.current;
    opened.current = node && track.controls.includes(node) ? { track: track.id, id: node.id, name: node.name } : undefined;
    if (!was || node || was.track !== track.id || was.id !== box || !panel) return;
    lost.current = true;
    act.lostMacro(was.id, was.name);
  });
  // The keyboard was in the panel that's gone: it goes to the patch.
  useLayoutEffect(() => {
    if (!lost.current || node) return;
    lost.current = false;
    if (document.activeElement === document.body) shown.current?.querySelector<HTMLElement>("[data-item]")?.focus();
  });
  if (node) return <BoxPanel song={song} track={track} node={node} act={act} take={moves.current} chooses={chooses.current} first={asked.current} onClose={() => { moves.current = true; asked.current = undefined; choose({ box }); }} />;
  return <div ref={shown} style={{ display: "contents" }}><Patch barEnd={p.barEnd} song={song} track={track} act={act} box={box} back={moves.current} shows={shows.current} take={takes} onBox={(box, panel, choosing) => { chooses.current = !!choosing; moves.current = !!panel; asked.current = undefined; choose({ box, panel }); }} /></div>;
}

/** Everything one box has, in place of the patch. Escape goes back. `take`: the keyboard. */
function BoxPanel({ song, track, node, act, take, chooses, first, onClose }: { song: Song; track: Channel; node: Node; act: Act; take: boolean; chooses: boolean; first?: { link: string; n: number }; onClose: () => void }) {
  const at = useRef<HTMLDivElement>(null), chained = track.nodes.indexOf(node), control = chained < 0, connects = useConnects();
  const n = control ? track.controls.findIndex((k) => k.id === node.id) : chained;
  useEffect(() => {
    if (take && !first) (at.current!.querySelector<HTMLElement>(chooses ? ".plays select, .plays button, .recordings button" : "button") ?? at.current!.querySelector("button")!).focus({ preventScroll: true, focusVisible: true } as FocusOptions);
  }, [node.id, take]);
  const listens = node.hears && <div className="hears"><Listens key={node.id} song={song} track={track} node={node} act={act} /><Taken song={song} node={node} act={act} /></div>;
  return (
    <div ref={at} className="lane box-panel" data-box-id={node.id} role="group" aria-label={node.name} onKeyDown={(e) => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); onClose(); } }}>
      <div className="top">
        <div className="back"><Button small kind="quiet" keys="Esc" onPress={onClose}>{`‹ ${track.name}’s sound`}</Button></div>
        <Heading>{node.name}</Heading>
      </div>
      {node.state && <p className={node.lack?.wrong || failed(node.state) ? "bad" : "dim"} title={node.lack?.why} aria-label={node.lack && `${node.state}. ${node.lack.why}`}>{node.state}</p>}
      {node.settings.length ? <PickIn value={connects.picking === undefined ? undefined : pickable(node, connects)}><div className="all">{node.settings.map((s, i) => s.recording ? <Plays key={s.name} song={song} node={node} setting={s} act={act} /> : s.words ? <Holds key={s.name} name={s.name} text={s.text} /> : <Knob key={s.name} name={s.name} value={s.value} at={s.at} says={s.says} mover={s.mover} coming={s.coming} live={s.live} notches={s.notches} text={s.text} movedBy={s.movedBy} changed={song.justSet?.get(`${node.id} ${s.id}`)} menu={connects.menu({ box: node.id, setting: i }, s.fixed)} back={wayBack(act, s.back)} onTurn={(v) => act.setting(track.id, n, i, v, control)} onType={typing(s.read, (v, exact) => act.setting(track.id, n, i, v, control, exact))} />)}</div></PickIn> : !listens && <p className="dim">Nothing to set here.</p>}
      {node.drums && act.addDrum && track.id !== "main" && <Drums key={`drums ${node.id}`} song={song} track={track as Track} node={node} act={act} />}
      {node.recordings && <Recordings key={`recordings ${node.id}`} song={song} node={node} act={act} />}
      {listens}
      {node.ways && act.sendSound && <Ways key={node.id} node={node} act={act} first={first} onSend={(was) => connects.send(node.id, was)} />}
      {control && <Moves key={node.id} source={node as Control} movers={[...song.macros, ...channels(song).flatMap((x) => x.controls)]} act={act} first={first} onPick={() => { onClose(); connects.start(node.id); }} />}
    </div>
  );
}

/** A cable back has a line of its own above the boxes, this high. */
const LINE = 28;
/** `back`: the cable's id, for one that goes back. */
interface Wire { kind: "sound" | "control" | "trigger"; from: Point; by?: Point[]; to: Point; track?: number; back?: string }

/** The cables that go back, but as they were while a knob in `.current` is held: the boxes move down for a new one only once
 *  it's let go. `hold` goes on whatever has the knobs. */
function useUnheld<T>(now: T): [T, (e: PointerEvent) => void] {
  const held = useRef(false), was = useRef(now), [, again] = useState(0);
  if (!held.current) was.current = now;
  return [was.current, (e) => {
    if (e.button !== 0 || !(e.target as Element).closest("[role=slider]")) return;
    held.current = true;
    const letGo = () => { held.current = false; removeEventListener("pointerup", letGo, true); removeEventListener("pointercancel", letGo, true); again((n) => n + 1); };
    addEventListener("pointerup", letGo, true);
    addEventListener("pointercancel", letGo, true);
  }];
}

/** The patch: sound goes left to right, and what controls it sits underneath. A Notes box has only the knobs that something moves, as
 *  it has so many. The rest are in its panel. `back`: from a box's panel, so the keyboard goes back to the box.
 *  `shows`: another number each time the box was chosen from outside, so it may be out of sight. */
function Patch({ song, track, act, box: chosen, back, shows, take, onBox, barEnd }: { barEnd?: Element | null; song: Song; track: Channel; act: Act; box?: string; back: boolean; shows: number; take: { current: boolean }; onBox: (box: string, panel?: boolean, choosing?: boolean) => void }) {
  const connects = useConnects();
  const box = useRef<HTMLDivElement>(null), run = useBoxActs(act, track.id, box), [renaming, rename] = useState<string>(), [cables, setCables] = useState<Wire[]>([]), [spots, setSpots] = useState<Record<string, { left: number; top: number }>>({}), [pointed, point] = useState<string>(), [grounds, setGrounds] = useState<{ id: string; left: number; top: number; width: number; height: number }[]>([]);
  // What isn't joined up stands after the mixer. `place`: where one of the nodes is in the row, with the mixer among them.
  const first = track.nodes.findIndex((n) => n.loose && !n.inside), mixer = track.late ?? (first < 0 ? track.nodes.length : first), place = (i: number) => (i < mixer ? i : i + 1), mixes = track.mixes ?? mixer - 1;
  // Each cable back, the shortest nearest the boxes. `stopped`: why nothing goes round just now.
  const [goesBack, hold] = useUnheld(track.goesBack);
  const rounds = (goesBack ?? []).flatMap((g) => {
    const from = track.nodes.findIndex((n) => n.id === g.from), to = track.nodes.findIndex((n) => n.id === g.to);
    if (from < 0 || to < 0) return [];
    const delays = track.nodes.filter((n) => g.delays.includes(n.id)), broke = delays.find((n) => failed(n.state)), off = delays.find((n) => n.off);
    const stopped = broke ? `${broke.name} isn’t working, so nothing goes back.` : off ? `${off.name} is off, so nothing goes back.` : undefined;
    return [{ id: g.id, from, to, stopped }];
  }).sort((a, b) => place(a.from) - place(a.to) - (place(b.from) - place(b.to)));
  /** It takes the cable away at once, and the keyboard goes to the box it went into. */
  const remove = (cable: string, from: Node, to: Node) => {
    box.current!.querySelector<HTMLElement>(`[data-part="chain"][data-box-id="${CSS.escape(to.id)}"] [aria-pressed]`)?.focus();
    act.stopSending(cable, `${from.name} back to ${to.name}`);
  };
  useEffect(() => { if (back) box.current!.querySelector<HTMLElement>("[aria-pressed=true]")?.focus(); }, []);
  useLayoutEffect(() => {
    const measure = () => {
      const e = box.current;
      if (!e) return;
      // How far the ground behind a Notes box reaches beyond it and all that's in it.
      const BEYOND = 10, links = [...e.querySelectorAll<HTMLElement>('[data-part="chain"]')];
      const home = e.getBoundingClientRect(), of = (part: string) => [...e.querySelectorAll(`[data-part="${part}"]`)].map((x) => x.getBoundingClientRect());
      const chain = of("chain"), out: typeof cables = [];
      const under = [...e.querySelectorAll<HTMLElement>('[data-part="control"]')].map((x) => ({ id: x.dataset.boxId, rect: x.getBoundingClientRect() }));
      const at = (r: DOMRect, x: number, y: number) => ({ x: r.left - home.left + r.width * x, y: r.top - home.top + (y < 0 ? 18 : r.height * y) });
      // Two that play side by side, such as Notes boxes, have no cable between them. One that isn't joined up is passed over, along the top.
      const join = (i: number, j: number) => {
        const from = at(chain[i]!, 1, -1), to = at(chain[j]!, 0, -1), aside = 12;
        // Past a ground, it runs clear of the ground's top line.
        const top = at(chain[j]!, 0, 0).y - (links.slice(i + 1, j + 1).some((x) => x.closest("[data-in]")) ? BEYOND + 4 : 8);
        out.push({ kind: "sound", from, to, track: track.colour, ...(j !== i + 1 && { by: [{ x: from.x + aside, y: from.y }, { x: from.x + aside, y: top }, { x: to.x - aside, y: top }, { x: to.x - aside, y: to.y }] }) });
      };
      track.nodes.forEach((n, i) => { if (i === track.late) join(mixer, place(i)); else if (i && !n.apart) join(place(n.after ?? i - 1), place(i)); });
      if (mixes >= 0) join(place(mixes), mixer);
      const placeOf = (id: string) => place(track.nodes.findIndex((n) => n.id === id));
      track.nodes.forEach((n, i) => n.fed?.forEach((id) => join(placeOf(id), place(i))));
      track.alsoMixes?.forEach((id) => join(placeOf(id), mixer));
      // A sound that moves a setting is drawn as a control's cable, under the boxes.
      const rectOf = (id: string) => e.querySelector(`[data-box-id="${CSS.escape(id)}"][data-part] .node`)?.getBoundingClientRect();
      for (const n of track.nodes) for (const id of n.moving ?? []) {
        const source = rectOf(n.id), target = rectOf(id);
        if (!source || !target) continue;
        const from = at(source, 0.6, 1), to = at(target, 0.4, 1), low = Math.max(from.y, to.y) + 14;
        out.push({ kind: "control", from, to, by: [{ x: from.x, y: low }, { x: to.x, y: low }] });
      }
      for (const k of track.controls) {
        const own = k.moves && under.find((x) => x.id === k.id)?.rect;
        if (own) for (const n of [k.moves!.node, ...(k.also ?? [])]) out.push({ kind: "control", from: at(own, 0.5, 0), to: at(chain[place(n)]!, 0.4, 1) });
      }
      // One that moves nothing stands in line with the highest of those that move something. With none of those, it's as low as
      // one under the tallest box would be, so it isn't read as a box in the row.
      const tops = track.controls.flatMap((k) => { const own = k.moves && under.find((x) => x.id === k.id)?.rect; return own ? [own.top - chain[0]!.top] : []; });
      e.style.setProperty("--row", `${tops.length ? Math.min(...tops) : Math.max(0, ...chain.map((r) => r.height)) + 30}px`);
      // Up to the box it's of: beside the controls' cables under a box that sound goes through, and in the middle under a control.
      for (const { node, at: n } of listeners(track)) {
        const heard = node.hears!.from[0], from = e.querySelector(`[data-listens="${CSS.escape(node.id)}"]`)?.getBoundingClientRect();
        if (heard === undefined || !from) continue;
        const control = e.querySelector(`[data-part="control"][data-box-id="${CSS.escape(node.id)}"]`)?.getBoundingClientRect();
        out.push({ kind: "trigger", from: at(from, control ? 0.5 : 0.7, 0), to: control ? at(control, 0.5, 1) : at(chain[place(n)]!, 0.7, 1), track: heardAt(song, heard).track?.colour });
      }
      const to: typeof spots = {};
      rounds.forEach((g, i) => {
        const from = at(chain[place(g.from)]!, 1, -1), into = at(chain[place(g.to)]!, 0, -1), line = at(chain[place(g.to)]!, 0, 0).y - LINE * (i + 1), aside = 12;
        out.push({ kind: "sound", from, to: into, track: track.colour, back: g.id, by: [{ x: from.x + aside, y: from.y }, { x: from.x + aside, y: line }, { x: into.x - aside, y: line }, { x: into.x - aside, y: into.y }] });
        to[g.id] = { left: into.x - 4, top: line };
      });
      setSpots(to);
      setCables(out);
      // Behind each Notes box and all that's in it.
      setGrounds(track.nodes.filter((n) => n.holds).flatMap((n) => {
        const all = [...e.querySelectorAll(`[data-in="${CSS.escape(n.id)}"]`)].map((x) => x.getBoundingClientRect());
        if (!all.length) return [];
        const left = Math.min(...all.map((r) => r.left)) - home.left - BEYOND, top = Math.min(...all.map((r) => r.top)) - home.top - BEYOND;
        return [{ id: n.id, left, top, width: Math.max(...all.map((r) => r.right)) - home.left + BEYOND - left, height: Math.max(...all.map((r) => r.bottom)) - home.top + BEYOND - top }];
      }));
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [track, song.tracks, goesBack]);
  // "+ Add" and what it made. That's chosen once it's here, the keyboard goes to it, and for a control, picking starts.
  const [adding, setAdding] = useState<HTMLElement>(), [added, setAdded] = useState<{ id: string; control: boolean }>(), plus = useRef<HTMLSpanElement>(null);
  // Not on Master: its effects are added from the Sounds tab.
  const adds = track.id !== "main" && !!act.addNode && !!song.modules?.length, add = () => setAdding(plus.current!.querySelector("button")!);
  useEffect(() => {
    const made = added && [...track.nodes, ...track.controls].find((n) => n.id === added.id);
    if (!added || !made) return;
    setAdded(undefined);
    // One that's silent until it has a recording opens where that's chosen.
    if (made.recordings || made.settings.some((s) => s.recording)) return onBox(made.id, true, true);
    onBox(added.id);
    const at = box.current!.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(added.id)}"] [aria-pressed]`);
    at?.focus({ preventScroll: true, focusVisible: true } as FocusOptions);
    at?.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (added.control) connects.start(added.id);
  }, [added, track]);
  // While sound is being sent, the keyboard starts at the first place it can go.
  useEffect(() => { if (connects.sending) box.current!.querySelector<HTMLElement>('[data-pick="can"] > [data-item], [data-pick="can"] [role=slider]')?.focus(); }, [connects.sending]);
  const plusKey = (e: KeyboardEvent) => {
    if (!adds || e.defaultPrevented || e.repeat || e.metaKey || e.ctrlKey || e.altKey || e.key.toLowerCase() !== "a" || (e.target as Element).matches("input, textarea, select")) return;
    e.preventDefault();
    add();
  };
  const plusButton = adds && <span ref={plus}><Button small keys="A" onPress={add}>+ Add</Button></span>;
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
    s.words ? <Holds key={s.name} size="small" name={s.name} text={s.text} /> : <Knob key={s.name} size="small" name={s.name} value={s.value} at={s.at} says={s.says} mover={s.mover} coming={s.coming} live={s.live} notches={s.notches} text={s.text} changed={song.justSet?.get(`${id} ${s.id}`)} menu={connects.menu({ box: id, setting: i }, s.fixed)} back={wayBack(act, s.back)} onTurn={(v) => act.setting(track.id, n, i, v, control)} onType={typing(s.read, (v, exact) => act.setting(track.id, n, i, v, control, exact))} />])); };
  const marked = (node: Node, control: boolean, here: ReturnType<typeof knobs>) => here.length > 0 && <PickIn value={connects.picking === undefined ? undefined : pickable(node, connects)}>{here}</PickIn>;
  const swaps = useChangeTo(song, track, act, box, (id) => onBox(id)), taking = useTaking(song, track.id, act, box);
  /** A node's menu, and its name's field while that's being typed. */
  const does = (n: Node, more: { control?: boolean; open?: () => void; connect?: () => void }) => ({
    menu: boxMenu(act, n, { ...more, take: taking.take, across: acrossBoxes(act, song, track, n, (what) => run(n.id, what)), ...(n.ways && act.sendSound && { send: () => connects.send(n.id) }), change: swaps.of(n), rename: () => rename(n.id), run: (what) => run(n.id, what) }),
    onRename: renaming === n.id ? (name: string | undefined) => closes(name && name !== n.name ? act.renameBox(track.id, n.id, name) : undefined, () => rename(undefined)) : undefined,
  });
  /** The name of the Notes box that a box is in. */
  const boxName = (id?: string) => track.nodes.find((n) => n.id === id)?.name;
  const control = (k: Control, c: number) => <Fragment key={k.id}><div data-part="control" data-box-id={k.id}><Box {...does(k, { control: true, open: () => onBox(k.id, true), connect: () => connects.start(k.id) })} pick={connects.sending && connects.takes(k.id) ? "can" : undefined} name={k.name} within={boxName(k.inside ?? (k.moves && track.nodes[k.moves.node]?.inside))} coming={track.coming?.boxes.get(k.id)} state={k.moves ? undefined : k.state} selected={chosen === k.id} onPress={() => onBox(k.id)} onOpen={() => onBox(k.id, true)}>{marked(k, true, knobs(c, true))}</Box></div>{k.hears && <Listens song={song} track={track} node={k} act={act} />}</Fragment>;
  // One that moves nothing has a place of its own: after its Notes box's boxes, or else at the end of the row.
  const row = track.nodes.map((n, i) => { const here = knobs(i, false); return { id: n.id, is: (
    <div key={n.id} data-in={n.holds ? n.id : n.inside} className={"stack" + ((n.holds && i) || (n.loose && (n.apart || !i)) ? " beside" : "")}>
      {rounds.filter((g) => g.to === i).map((g) => { const from = track.nodes[g.from]!; return (
        <span key={g.id} className="back-label" style={spots[g.id]} title={g.stopped} onPointerEnter={() => point(g.id)} onPointerLeave={() => point(undefined)} onFocus={() => point(g.id)} onBlur={() => point(undefined)}>
          <span className={g.stopped ? "dim" : undefined}>Return from {from.name}</span>
          <Button small kind="quiet" title={g.stopped} label={`Remove: ${from.name} back into ${n.name}`} onPress={() => remove(g.id, from, n)}>Remove</Button>
        </span>
      ); })}
      <div data-part="chain" data-box-id={n.id}><Box {...does(n, { open: () => onBox(n.id, true) })} pick={connects.sending && connects.takes(n.id) ? "can" : undefined} name={n.name} within={boxName(n.inside)} hint={n.lack?.why ?? whyLoose(n)} label={n.lack && `${n.name}, ${n.state}. ${n.lack.why}`} bad={n.lack?.wrong} selected={chosen === n.id} onPress={() => onBox(n.id)} track={track.colour} coming={track.coming?.boxes.get(n.id)} state={n.state} progress={n.progress} more={n.settings.length - here.length} onOpen={() => onBox(n.id, true)}>{marked(n, false, here)}</Box></div>
      {track.controls.map((k, c) => k.moves?.node === i && control(k, c))}
      {n.hears && <Listens song={song} track={track} node={n} act={act} />}
    </div>
  ) }; }).toSpliced(mixer, 0, { id: "mixer", is: <div key="mixer" data-part="chain" data-mixer><Box name="Mixer" pick={connects.mixer(track.id)} /></div> });
  track.controls.forEach((k, c) => {
    if (k.moves) return;
    const last = row.findLastIndex((x) => x.id === k.inside || track.nodes.some((n) => n.id === x.id && n.inside === k.inside));
    let at = k.inside && last >= 0 ? last + 1 : row.length;
    while (at < row.length && track.controls.some((o) => o.id === row[at]!.id)) at++;
    row.splice(at, 0, { id: k.id, is: <div key={k.id} data-in={k.inside} className="stack alone">{control(k, c)}</div> });
  });
  return (
    <div className={"lane patch" + (connects.sending ? " sending" : "")} onKeyDown={plusKey}>
      {track.free ? <p className="no-sound">This track has no sound yet. <Button small onPress={act.findSound}>Find a sound</Button> {plusButton}</p> : plusButton && barEnd && createPortal(plusButton, barEnd)}
      {swaps.panel}
      {taking.menu}
      {adding && <AddPanel under={adding} song={song} track={track} act={act} chosen={chosen} onClose={() => setAdding(undefined)} onAdded={(id, control) => { setAdding(undefined); setAdded({ id, control }); }} />}
      <div className="inner" ref={box} onPointerDownCapture={hold} style={rounds.length ? { paddingTop: 16 + LINE * rounds.length } : undefined}>
        {grounds.map(({ id, ...at }) => <i key={id} className="notes-ground" data-ground={id} style={at} aria-hidden />)}
        <svg className="cables" aria-hidden>{cables.map(({ back: id, ...k }, i) => { const g = rounds.find((x) => x.id === id); return <Cable key={i} {...k} state={g && (g.stopped ? (pointed === id ? "silent high" : "silent") : pointed === id ? "high" : undefined)} />; })}</svg>
        <div className="chain">
          {withGone(row, track.lingeringBoxes ?? [], (b) => <div key={b.node.id} className="stack"><GoesBox box={b} track={track.colour} act={act} /></div>)}
        </div>
      </div>
    </div>
  );
}
