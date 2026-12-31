// A track's patch: its boxes in their places and the cables between them.
import { Fragment, useContext, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Box, Button, Cable, Holds, Knob, PickIn, failed, type Point } from "../../look/index.ts";
import { AddPanel } from "../addnode.tsx";
import { pickable, useConnects } from "../connecting.tsx";
import { acrossBoxes, boxMenu, useBoxActs } from "../boxmenu.ts";
import { useTaking } from "../taking.tsx";
import type { Kept } from "../kept.ts";
import { useChangeTo } from "../changeto.tsx";
import { useFolds } from "../folded.ts";
import { closes, heardAt, listeners, typing, wayBack, whyLoose, withGone, withWhat, type Act, type Channel, type Control, type Node, type Song } from "../model.ts";
import { GoesBox } from "../leaving.tsx";
import { boxReading } from "../measured.tsx";
import { Listens } from "../listens.tsx";
import { EndOfGraph } from "./end.tsx";
import { Picture } from "./picture.tsx";
import { RackFrame, RackKnobs, knobCables, rackMenu, rackState, useAddKnob, useOpenRacks, usePickingRack, type Waits } from "./rack.tsx";
import { useGrouping } from "./group.ts";
import { Ring } from "../pulling.tsx";
import { CableCuts, moves as movesCut, type Cut } from "./cuts.tsx";
import { soundCut } from "./soundcuts.ts";
import { useMoves, type Placed } from "./move.tsx";
import { useFar, useWheelZoom, Zoom } from "./zoom.tsx";
import { usePointed } from "./pointed.ts";
import { useMore } from "./whole.tsx";
import "./patch.css";

/** A cable back has a line of its own above the boxes, this high. */
const LINE = 28;
/** `back`: the cable's id, for one that goes back. */
interface Wire { state?: "faded"; kind: "sound" | "control" | "trigger"; from: Point; by?: Point[]; to: Point; track?: number; back?: string; cut?: Cut }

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
export function Patch({ song, track, act, box: chosen, back, shows, take, onBox, barEnd, placed, onPlaced, onMoved, kept }: { kept: Kept; placed: Placed; onPlaced: (to: Placed) => void; onMoved: (to: string, box: string) => void; barEnd?: Element | null; song: Song; track: Channel; act: Act; box?: string; back: boolean; shows: number; take: { current: boolean }; onBox: (box: string, panel?: boolean, choosing?: boolean) => void }) {
  const connects = useConnects(), end = useContext(EndOfGraph), [folded, setFolded] = useFolds(song.name);
  // To pick a knob of a folded device, its knobs have to be there.
  const unfolded = (n: Node) => !folded[n.id] || connects.picking !== undefined;
  /** A device with settings can be folded, but not a Notes box, and none while zoomed out to names. */
  const folding = (n: Node) => n.settings.length > 0 && !n.holds;
  // To pick a knob, the knobs have to be there.
  const far = useFar() && connects.picking === undefined && !connects.sending, lane = useRef<HTMLDivElement>(null);
  useWheelZoom(lane);
  usePointed(lane, song, track, connects.picking !== undefined || !!connects.sending || !!connects.onto);
  const box = useRef<HTMLDivElement>(null), frame = useMore(box), run = useBoxActs(act, track.id, box), [renaming, rename] = useState<string>(), [cables, setCables] = useState<Wire[]>([]), [spots, setSpots] = useState<Record<string, { left: number; top: number }>>({}), [pointed, point] = useState<string>(), [grounds, setGrounds] = useState<{ id: string; left: number; top: number; width: number; height: number }[]>([]);
  // What isn't joined up stands after the mixer. `place`: where one of the nodes is in the row, with the mixer among them.
  const first = track.nodes.findIndex((n) => n.loose && !n.inside), mixer = track.late ?? (first < 0 ? track.nodes.length : first), place = (i: number) => (i < mixer ? i : i + 1), mixes = track.mixes ?? mixer - 1;
  // The track's racks. A device in one that's folded isn't drawn by itself: the rack stands where it would.
  const racks = new Map((song.racks ?? []).filter((r) => r.track === track.id).map((r) => [r.id, r])), opens = useOpenRacks(song.name);
  const [renamingRack, renameRack] = useState<string>(), addKnob = useAddKnob(song, act, (id) => opens.fold(id, true));
  usePickingRack([...racks.values()], opens.open, opens.fold);
  const foldedIn = (n?: Node) => (n?.rack !== undefined && racks.has(n.rack) && !opens.open(n.rack) ? n.rack : undefined);
  const folds = [...racks].map(([id, rack]) => `${id} ${opens.open(id)} ${rack.off}`).join() + [...track.nodes, ...track.controls].filter((n) => !unfolded(n)).map((n) => n.id).join(); // the cables are drawn by these
  // Devices selected to be grouped into a rack. A new rack is open and chosen, and the keyboard goes to it.
  const grouping = useGrouping(act, track, chosen, box, (rack) => { opens.fold(rack, true); onBox(rack); setGrouped(rack); }), [grouped, setGrouped] = useState<string>();
  useLayoutEffect(() => {
    if (grouped === undefined || !racks.has(grouped)) return;
    setGrouped(undefined);
    const name = box.current!.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(grouped)}"] [data-item]`);
    name?.focus({ preventScroll: true });
    name?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [grouped, song.racks]);
  const selected = (id: string) => (grouping.picked.length ? grouping.picked.includes(id) : chosen === id);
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
    box.current!.querySelector<HTMLElement>(`[data-part="chain"][data-box-id="${CSS.escape(foldedIn(to) ?? to.id)}"] [aria-pressed]`)?.focus();
    act.stopSending(cable, `${from.name} back to ${to.name}`);
  };
  useEffect(() => { if (back) box.current!.querySelector<HTMLElement>("[data-item][aria-pressed=true]")?.focus(); }, []);
  useLayoutEffect(() => {
    const measure = () => {
      const e = box.current;
      if (!e) return;
      // How far the ground behind a Notes box reaches beyond it and all that's in it.
      const BEYOND = 10, drawn = (id: string) => e.querySelector<HTMLElement>(`[data-part="chain"][data-box-id="${CSS.escape(id)}"]`)!;
      // What each place in the row is drawn as, in the order the sound goes, which a rack may not stand in.
      const links: HTMLElement[] = [];
      track.nodes.forEach((n, i) => { links[place(i)] = drawn(foldedIn(n) ?? n.id); });
      links[mixer] = e.querySelector<HTMLElement>("[data-mixer]")!;
      const home = e.getBoundingClientRect();
      const chain = links.map((x) => x.getBoundingClientRect()), out: typeof cables = [];
      const under = [...e.querySelectorAll<HTMLElement>('[data-part="control"]')].map((x) => ({ id: x.dataset.boxId, rect: x.getBoundingClientRect() }));
      const at = (r: DOMRect, x: number, y: number) => ({ x: r.left - home.left + r.width * x, y: r.top - home.top + (y < 0 ? 18 : r.height * y) });
      // Two that play side by side, such as Notes boxes, have no cable between them. One that isn't joined up is passed over, along the top.
      // The device at a place, or nothing for the level.
      const there = (p: number) => (p === mixer ? undefined : track.nodes[p < mixer ? p : p - 1]);
      const join = (i: number, j: number) => {
        if (links[i] === links[j]) return; // both in one folded rack
        const from = at(chain[i]!, 1, -1), to = at(chain[j]!, 0, -1), aside = 12;
        // Past a ground, it runs clear of the ground's top line.
        const top = at(chain[j]!, 0, 0).y - (links.slice(i + 1, j + 1).some((x) => x.closest("[data-in]")) ? BEYOND + 4 : 8);
        const cut = soundCut(track, there(i), there(j)), wire = { kind: "sound" as const, track: track.colour };
        // Into an open rack from outside it, the cable bends before the frame and goes in level, never along its edge.
        const frame = links[j]!.closest("section.rack.open"), enters = frame && !frame.contains(links[i]!);
        const door = enters ? { x: frame.getBoundingClientRect().left - home.left - 4, y: to.y } : undefined;
        const inX = door ? door.x - 4 : to.x - aside, state = frame?.matches(".off") && !enters ? "faded" as const : undefined;
        if (j !== i + 1) return void out.push({ ...wire, from, to, state, ...(cut && { cut }), by: [{ x: from.x + aside, y: from.y }, { x: from.x + aside, y: top }, { x: inX, y: top }, { x: inX, y: to.y }] });
        out.push({ ...wire, from, to: door ?? to, state, ...(cut && { cut }) });
        if (door) out.push({ ...wire, from: door, to, state: frame!.matches(".off") ? "faded" : undefined });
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
        const cut = soundCut(track, n, track.nodes.find((x) => x.id === id), true);
        out.push({ kind: "control", from, to, by: [{ x: from.x, y: low }, { x: to.x, y: low }], ...(cut && { cut }) });
      }
      for (const k of track.controls) {
        const own = k.moves && under.find((x) => x.id === k.id)?.rect;
        if (own) for (const n of [k.moves!.node, ...(k.also ?? [])]) {
          const node = track.nodes[n]!, links = (k.links ?? []).filter((l) => l.to === node.id).map((l) => ({ link: l.id, setting: node.settings.find((s) => s.id === l.setting)?.name ?? node.name }));
          out.push({ kind: "control", from: at(own, 0.5, 0), to: at(chain[place(n)]!, 0.4, 1), ...(links.length && { cut: movesCut(k.name, node.name, links) }) });
        }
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
        const rack = foldedIn(node);
        out.push({ kind: "trigger", from: at(from, control ? 0.5 : 0.7, 0), to: control ? at(control, 0.5, 1) : at(rack ? drawn(rack).getBoundingClientRect() : chain[place(n)]!, 0.7, 1), track: heardAt(song, heard).track?.colour });
      }
      const to: typeof spots = {};
      rounds.filter((g) => links[place(g.from)] !== links[place(g.to)]).forEach((g, i) => {
        const from = at(chain[place(g.from)]!, 1, -1), into = at(chain[place(g.to)]!, 0, -1), line = at(chain[place(g.to)]!, 0, 0).y - LINE * (i + 1), aside = 12;
        const names = [track.nodes[g.from]!.name, track.nodes[g.to]!.name];
        out.push({ kind: "sound", from, to: into, track: track.colour, back: g.id, cut: { title: `${names[0]} → ${names[1]}`, items: [{ link: g.id, name: "Disconnect" }] }, by: [{ x: from.x + aside, y: from.y }, { x: from.x + aside, y: line }, { x: into.x - aside, y: line }, { x: into.x - aside, y: into.y }] });
        to[g.id] = { left: into.x - 4, top: line };
      });
      for (const rack of racks.values()) out.push(...knobCables(e, rack, [...track.nodes, ...track.controls]).map((k) => ({ ...k, ...(rack.off && { state: "faded" as const }) })));
      setSpots(to);
      setCables(out);
      // Behind each Notes box and all that's in it.
      setGrounds(track.nodes.filter((n) => n.holds).flatMap((n) => {
        const all = [...e.querySelectorAll(`[data-in="${CSS.escape(n.id)}"], [data-in="${CSS.escape(n.id)}"] > [data-part]`)].map((x) => x.getBoundingClientRect());
        if (!all.length) return [];
        const left = Math.min(...all.map((r) => r.left)) - home.left - BEYOND, top = Math.min(...all.map((r) => r.top)) - home.top - BEYOND;
        return [{ id: n.id, left, top, width: Math.max(...all.map((r) => r.right)) - home.left + BEYOND - left, height: Math.max(...all.map((r) => r.bottom)) - home.top + BEYOND - top }];
      }));
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [track, song.tracks, song.racks, goesBack, folds, renamingRack, far, placed]);
  // An LFO or envelope stays within the graph: what's to the left of it or above it can't be scrolled to.
  const putAt = (id: string, by: { x: number; y: number }) => {
    const at = box.current!.querySelector<HTMLElement>(`[data-part="control"][data-box-id="${CSS.escape(id)}"]`)!.getBoundingClientRect(), home = box.current!.getBoundingClientRect(), was = placed[id] ?? { x: 0, y: 0 };
    onPlaced({ ...placed, [id]: { x: was.x + Math.max(by.x, home.left - at.left), y: was.y + Math.max(by.y, home.top - at.top) } });
  };
  const moves = useMoves(box, { song, track, act, onMoved, place: putAt, open: opens.open });
  const tidies = track.controls.some((k) => placed[k.id]);
  // "+ Add" and what it made. That's chosen once it's here, the keyboard goes to it, and for a control, picking starts.
  const [adding, setAdding] = useState<HTMLElement>(), [added, setAdded] = useState<{ id: string; control: boolean }>(), plus = useRef<HTMLSpanElement>(null);
  const adds = !!act.addNode && !!song.modules?.length, add = () => setAdding(plus.current!.querySelector("button")!);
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
  const plusKey = (e: KeyboardEvent) => {
    if (!adds || e.defaultPrevented || e.repeat || e.metaKey || e.ctrlKey || e.altKey || e.key.toLowerCase() !== "a" || (e.target as Element).matches("input, textarea, select")) return;
    e.preventDefault();
    add();
  };
  const plusButton = adds && <span ref={plus}><Button small keys="A" onPress={add}>+ Add</Button></span>;
  // "Fold all" for the track's devices, racks left as they are. With one device there's nothing it adds to its own arrow.
  const foldable = [...track.nodes, ...track.controls].filter(folding), allFolded = foldable.length > 0 && foldable.every((n) => folded[n.id]);
  const foldAll = !far && foldable.length > 1 && <Button small onPress={() => setFolded(Object.fromEntries(foldable.map((n) => [n.id, !allFolded])))}>{allFolded ? "Unfold all" : "Fold all"}</Button>;
  const target = [...track.nodes, ...track.controls].find((n) => n.id === chosen), hidden = foldedIn(target), showed = useRef(0);
  // What was chosen from outside is in a folded rack: that opens, and then it's shown.
  useLayoutEffect(() => { if (shows && hidden) opens.fold(hidden, true); }, [shows]);
  useLayoutEffect(() => {
    if (!shows || hidden || showed.current === shows) return;
    showed.current = shows;
    if (chosen !== undefined && racks.has(chosen)) {
      const name = box.current!.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(chosen)}"] [data-item]`);
      if (take.current) name?.focus({ preventScroll: true });
      take.current = false;
      // Nothing goes back from here: a browser may answer with a promise, which React would call when the graph goes.
      name?.scrollIntoView({ block: "nearest", inline: "nearest" });
      return;
    }
    const at = track.nodes.findIndex((n) => n.id === chosen);
    if (at < 0) return;
    if (take.current) box.current!.querySelector<HTMLElement>('[data-part="chain"] [data-item][aria-pressed=true]')?.focus({ preventScroll: true });
    take.current = false;
    // Sideways, and no further than it takes. A Notes box with all that's in it, from its left when that's too wide.
    const of = (i: number) => box.current!.querySelector(`[data-part="chain"][data-box-id="${CSS.escape(track.nodes[i]!.id)}"]`)!, last = track.nodes.findLastIndex((n) => n.id === chosen || n.inside === chosen);
    const lane = box.current!.parentElement!, all = lane.getBoundingClientRect(), room = 20;
    const left = of(at).getBoundingClientRect().left - room - all.left, right = of(last).getBoundingClientRect().right + room - all.left - lane.clientWidth;
    if (left < 0) lane.scrollLeft += left;
    else if (right > 0) lane.scrollLeft += Math.min(left, right);
  }, [shows, hidden]);
  const macroMenu = (k: Control) => [
    { name: "Rename", keys: "⌘R", onPress: () => rename(k.id) },
    { name: "Map to…", onPress: () => connects.start(k.id) },
    ...connects.menu({ box: k.id, setting: "value" }),
    { name: "Remove", keys: "⌫", onPress: () => run(k.id, "remove") },
  ];
  // `i` is its place among all of the box's settings, also when some aren't here.
  const knobs = (n: number, control: boolean) => { const node = (control ? track.controls : track.nodes)[n]!, { id, settings, holds } = node; return settings.flatMap((s, i) => (holds && !s.moved ? [] : [
    s.words ? <Holds key={s.name} size="small" name={s.name} text={s.text} /> : <Knob key={s.name} size="small" select={`knob:${id} ${s.id}`} name={s.name} value={s.value} start={s.start} round={s.round} at={s.at} cabled={s.cabled} says={s.says} mover={s.mover} coming={s.coming} live={s.live} notches={s.notches} steps={s.steps} text={s.text} changed={song.justSet?.get(`${id} ${s.id}`)} menu={node.is === "macro" ? macroMenu(node as Control) : connects.menu({ box: id, setting: i }, s.fixed)} back={wayBack(act, s.back)} onTurn={(v) => act.setting(track.id, n, i, v, control)} onType={typing(s.read, (v, exact) => act.setting(track.id, n, i, v, control, exact))} />])); };
  const marked = (node: Node, here: ReturnType<typeof knobs>) => !far && unfolded(node) && here.length > 0 && <PickIn value={connects.picking === undefined ? undefined : pickable(node, connects)}>{here}</PickIn>;
  const pictured = (node: Node, here: ReturnType<typeof knobs>) => !far && here.length > 0 && <Picture node={node} />;
  const swaps = useChangeTo(song, track, act, box, (id) => onBox(id)), taking = useTaking(song, track.id, act, box);
  /** A node's menu, and its name's field while that's being typed. */
  const does = (n: Node, more: { control?: boolean; open?: () => void; connect?: () => void }) => ({
    menu: boxMenu(act, n, { ...more, ...(!far && folding(n) && { fold: { open: unfolded(n), to: () => setFolded({ [n.id]: unfolded(n) }) } }), racks: grouping.of(n), take: taking.take, across: acrossBoxes(act, song, track, n, (what) => run(n.id, what)), ...(n.ways && act.sendSound && { send: () => connects.send(n.id) }), change: swaps.of(n), pickTrack: (what) => connects.pickTrack(n.id, what), rename: () => rename(n.id), run: (what) => run(n.id, what) }),
    onRename: renaming === n.id ? (name: string | undefined) => closes(name && name !== n.name ? act.renameBox(track.id, n.id, name) : undefined, () => rename(undefined)) : undefined,
  });
  /** The name of the Notes box that a box is in. */
  const boxName = (id?: string) => track.nodes.find((n) => n.id === id)?.name;
  /** The On switch at a device's top. Zoomed out there's none, as on a rack, and a failed one is restarted, not switched. */
  const switches = (n: Node) => (far || failed(n.state) ? {} : { on: !n.off, onSwitch: () => run(n.id, "switch") });
  const arrow = (n: Node) => (far || !folding(n) ? {} : { open: unfolded(n), onFold: () => setFolded({ [n.id]: unfolded(n) }) });
  const control = (k: Control, c: number) => <Fragment key={k.id}><div data-part="control" data-box-id={k.id} style={placed[k.id] && { translate: `${placed[k.id]!.x}px ${placed[k.id]!.y}px` }}>{!far && <Ring from={k.id} />}<Box {...does(k, { control: true, open: () => onBox(k.id, true), connect: () => connects.start(k.id) })} name={k.name} what={k.what} hint={far ? withWhat(k) : undefined} within={boxName(k.inside ?? (k.moves && track.nodes[k.moves.node]?.inside))} coming={track.coming?.boxes.get(k.id)} state={k.moves ? undefined : k.state} selected={selected(k.id)} onPress={() => onBox(k.id)} onOpen={() => onBox(k.id, true)} {...switches(k)} {...arrow(k)} knobs={k.settings.length} picture={pictured(k, knobs(c, true))}>{marked(k, knobs(c, true))}</Box></div>{k.hears && <Listens song={song} node={k} act={act} />}</Fragment>;
  /** The labels of the cables that go back into one of the nodes, but for those from its own folded rack. */
  const returns = (n: Node, i: number) => rounds.filter((g) => g.to === i && (foldedIn(n) === undefined || foldedIn(track.nodes[g.from]) !== foldedIn(n))).map((g) => { const from = track.nodes[g.from]!; return (
    <span key={g.id} className="back-label" style={spots[g.id]} data-hint={g.stopped} onPointerEnter={() => point(g.id)} onPointerLeave={() => point(undefined)} onFocus={() => point(g.id)} onBlur={() => point(undefined)}>
      <span className={g.stopped ? "dim" : undefined}>Return from {from.name}</span>
      <Button small kind="quiet" title={g.stopped} label={`Remove: ${from.name} back into ${n.name}`} onPress={() => remove(g.id, from, n)}>Remove</Button>
    </span>
  ); });
  const listens = (n: Node) => n.hears && <Listens key={n.id} song={song} node={n} act={act} />;
  // One that moves nothing has a place of its own: after its Notes box's boxes, or else at the end of the row.
  // A control under a node of a rack that it isn't in stands under the rack.
  const outside = (k: Control) => { const under = k.moves && track.nodes[k.moves.node]; return !!under && under.rack !== undefined && racks.has(under.rack) && k.rack !== under.rack; };
  /** `aside`: it isn't joined up, so no rack's frame reaches to it. */
  type Item = { id: string; rack?: string; aside?: boolean; el: ReactNode };
  /** The rack of one that isn't joined up, if others of the rack are: it stands outside the frame, after the level. */
  const outOf = (n: Node) => (n.loose && track.nodes.some((o) => o.rack === n.rack && !o.loose) ? racks.get(n.rack!)?.name : undefined);
  const row: Item[] = track.nodes.map((n, i) => {
    // One of a rack that isn't joined up says which rack: the bar at the bottom has its name, then this.
    const here = knobs(i, false), out = outOf(n), loose = out && !n.lack && !failed(n.state) ? `In ${out}. ${whyLoose(n)}` : undefined, short = far && renaming !== n.id ? n.short : undefined, why = n.lack?.why ?? loose ?? whyLoose(n);
    return { id: n.id, rack: n.rack, aside: !!n.loose, el: (
    <div key={n.id} data-in={n.holds ? n.id : n.inside} className={"stack" + ((n.holds && i) || (n.loose && (n.apart || !i)) ? " beside" : "")}>
      {returns(n, i)}
      <div data-part="chain" data-box-id={n.id}>{!far && n.ways && act.sendSound && <Ring from={n.id} sound />}<Box {...does(n, { open: () => onBox(n.id, true) })} {...boxReading(n)} name={short ?? n.name} what={n.what} within={boxName(n.inside)} hint={far ? [withWhat(n), why].filter(Boolean).join(". ") : why || undefined} label={n.lack ? `${withWhat(n)}, ${n.state}. ${n.lack.why}` : loose ? `${withWhat(n)}, ${loose}` : short && [withWhat(n), n.state].filter(Boolean).join(", ")} bad={n.lack?.wrong} selected={selected(n.id)} onPress={() => onBox(n.id)} track={track.colour} coming={track.coming?.boxes.get(n.id)} state={n.state} progress={n.progress} more={far ? 0 : n.settings.length - here.length} onOpen={() => onBox(n.id, true)} {...switches(n)} {...arrow(n)} knobs={here.length} picture={pictured(n, here)}>{marked(n, here)}</Box></div>
      {track.controls.map((k, c) => k.moves?.node === i && !outside(k) && control(k, c))}
      {listens(n)}
    </div>
  ) }; });
  row.splice(mixer, 0, { id: "mixer", el: <div key="mixer" data-part="chain" data-mixer>{end ? end(connects.mixer(track.id)) : <Box name="Mixer" pick={connects.mixer(track.id)} />}</div> });
  track.controls.forEach((k, c) => {
    if (k.moves) return;
    const last = row.findLastIndex((x) => x.id === k.inside || track.nodes.some((n) => n.id === x.id && n.inside === k.inside));
    let at = k.inside && last >= 0 ? last + 1 : row.length;
    while (at < row.length && track.controls.some((o) => o.id === row[at]!.id)) at++;
    row.splice(at, 0, { id: k.id, rack: k.rack, aside: !k.inside, el: <div key={k.id} data-in={k.inside} className="stack alone">{control(k, c)}</div> });
  });
  const all = withGone(row.map((x) => ({ id: x.id, is: x })), track.lingeringBoxes ?? [], (b): Item => ({ id: b.node.id, rack: b.node.rack, aside: !!b.node.loose, el: <div key={b.node.id} className="stack"><GoesBox box={b} track={track.colour} act={act} /></div> }));
  /** A rack with what's in it: `items` are its places in the row, which show while it's open. */
  const rackStack = (id: string, items: Item[]) => {
    const rack = racks.get(id)!, open = opens.open(id), coming = track.coming?.boxes;
    const inside: Node[] = [...track.nodes, ...track.controls].filter((n) => n.rack === id), isNew = inside.length > 0 && inside.every((n) => coming?.has(n.id));
    const waits: Waits[] = open ? [] : [
      ...(isNew ? inside.slice(0, 1) : inside).flatMap((n) => { const who = coming?.get(n.id); return who ? [{ id: n.id, name: isNew ? rack.name : n.name, who }] : []; }),
      ...(track.lingeringBoxes ?? []).filter((b) => b.node.rack === id).map((b) => ({ id: b.node.id, name: b.node.name, who: { who: b.leaving.who, text: b.leaving.words } })),
    ];
    return (
      <div key={id} className="rack-stack">
        <RackFrame far={far} rack={rack} open={open} onFold={(to) => opens.fold(id, to)} selected={chosen === id} {...rackState(rack, inside, open)} coming={isNew} waits={waits} track={track.colour}
          names={inside.filter((n) => !track.nodes.some((box) => box.id === n.inside)).map((n) => n.name)}
          menu={rackMenu(rack, () => renameRack(id), (what) => run(id, `rack ${what}`), { open, to: (to) => opens.fold(id, to), addKnob: () => addKnob(id) }, act.saveRack && (() => act.saveRack!(id)))} onPress={() => onBox(id)}
          onSwitch={() => run(id, "rack switch")} onAddKnob={() => addKnob(id)}
          renaming={renamingRack === id} onRename={(name) => closes(name && name !== rack.name ? act.renameRack?.(id, name) : undefined, () => renameRack(undefined))}
          knobs={<RackKnobs rack={rack} song={song} act={act} />}>
          {items.map((x) => x.el)}
        </RackFrame>
        {track.controls.map((k, c) => outside(k) && track.nodes[k.moves!.node]!.rack === id && control(k, c))}
        {!open && track.nodes.map((n, i) => n.rack === id && <Fragment key={n.id}>{returns(n, i)}{listens(n)}</Fragment>)}
        {!open && track.controls.map((k) => k.rack === id && listens(k))}
      </div>
    );
  };
  const boxes: ReactNode[] = [], done = new Set<Item>(), seen = new Set<string>();
  all.forEach((x, i) => {
    if (done.has(x)) return;
    if (x.rack === undefined || !racks.has(x.rack)) return void boxes.push(x.el);
    // What isn't joined up, past the frame: drawn by itself while the rack is open.
    if (seen.has(x.rack)) return void (opens.open(x.rack) && boxes.push(x.el));
    // All from its first place to its last that's joined up, if any is, but for what's in another rack.
    const joined = all.findLastIndex((y) => y.rack === x.rack && !y.aside), end = joined < 0 ? all.findLastIndex((y) => y.rack === x.rack) : joined;
    const items = all.slice(i, end + 1).filter((y) => y.rack === x.rack || y.rack === undefined);
    items.forEach((y) => done.add(y));
    seen.add(x.rack);
    boxes.push(rackStack(x.rack, items));
  });
  // One with no device left may still have knobs.
  for (const id of racks.keys()) if (!seen.has(id)) boxes.push(rackStack(id, []));
  return (
    <div ref={frame} className="patch-frame">
    <div ref={lane} className="lane patch" data-far={far || undefined} onKeyDown={plusKey}>
      {track.free && <p className="no-sound">This track has no sound yet. <Button small onPress={act.findSound}>Search sounds</Button> {plusButton}</p>}
      {barEnd && createPortal(<>
        {!track.free && plusButton}
        {!track.free && foldAll}
        {!track.free && act.group && <span data-groups><Button small kind={grouping.targets.length ? undefined : "quiet"} keys="⌘G" title="Shift-click neighbouring devices to select them." onPress={() => grouping.group()}>Group into rack</Button></span>}
        <span className="graph-tools">{tidies && <Button small title="Lines the devices up again." onPress={() => onPlaced({})}>Tidy</Button>}<Zoom /></span>
      </>, barEnd)}
      {moves.drawn}
      {swaps.panel}
      {taking.menu}
      {adding && <AddPanel under={adding} song={song} track={track} act={act} chosen={chosen} onClose={() => setAdding(undefined)} onAdded={(id, control) => { setAdding(undefined); setAdded({ id, control }); }} />}
      <div className="inner" ref={box} data-graph={track.id} {...moves.on} onClickCapture={(e) => { moves.on.onClickCapture(e); if (!e.isPropagationStopped()) grouping.click(e); }} onPointerDownCapture={(e) => { hold(e); moves.on.onPointerDownCapture(e); }} style={rounds.length ? { paddingTop: 16 + LINE * rounds.length } : undefined}>
        {grounds.map(({ id, ...at }) => <i key={id} className="notes-ground" data-ground={id} style={at} aria-hidden />)}
        <svg className="cables" aria-hidden>{cables.map(({ back: id, cut: _, state, ...k }, i) => { const g = rounds.find((x) => x.id === id); return <Cable key={i} {...k} state={g ? (g.stopped ? (pointed === id ? "silent high" : "silent") : pointed === id ? "high" : undefined) : state} />; })}</svg>
        <CableCuts cables={cables} act={act} />
        <div className="chain">
          {boxes}
        </div>
      </div>
    </div>
    <i className="song-shade left" aria-hidden />
    <i className="song-shade right" aria-hidden />
    </div>
  );
}
