// The track's sound: its patch, or everything one box has. The graphs show it: graph/large.tsx in Sound, graph/low.tsx
// in the panel below.
import { useEffect, useLayoutEffect, useRef } from "react";
import { Button, Heading, Holds, Knob, PickIn, failed } from "../../look/index.ts";
import { Moves } from "../racks/moves.tsx";
import { SILENCE, silences } from "../graph/soundcuts.ts";
import { Ways } from "../ways.tsx";
import { boxReading, DeviceMeter } from "../measured.tsx";
import { pickable, useConnects } from "../connecting.tsx";
import { useKept, useOpened, type Kept } from "../kept.ts";
import { useFolds } from "../folded.ts";
import { Drums } from "../drums.tsx";
import { channels, typing, wayBack, type Act, type Channel, type Control, type Node, type Song, type Track } from "../model.ts";
import { Plays, Recordings } from "../recordings.tsx";
import { Listens, Taken } from "../listens.tsx";
import { tab, type Open, type TabPart } from "../slot.ts";
import { Patch } from "../graph/patch.tsx";
import type { Placed } from "../graph/move.tsx";
import { panels } from "../panel.ts";
import { LowGraph } from "../graph/low.tsx";

/** A box that's gone by then is ignored. `panel`: everything it has. `keys`: the keyboard goes to the box. `link`: in the
 *  panel of an LFO or envelope, the keyboard goes to this connection. */
export interface AtBox { box?: string; panel?: boolean; keys?: boolean; link?: string; unfold?: boolean }
export const openSound = (open: Open, track: string, at: AtBox = {}) => open({ tab: "sound", track, at });
/** The box that's chosen on a track, if any, and whether its panel shows. */
export const useBox = (kept: Kept) => useKept<AtBox>(kept, "box", NONE);
const NONE: AtBox = {};
const NOWHERE: Placed = {};

// In the panel below it's the low graph, which is this with the track's level at its end.
export default tab({ order: 20, name: () => "Sound", Show: (p) => <LowGraph {...p} /> });

export function Sound(p: TabPart) {
  const { song, track, act } = p, [{ box, panel }, choose] = useBox(p.kept), [, setFolded] = useFolds(song.name), moves = useRef(false); // whether the keyboard goes along to what's shown next. Not when it's only back after being away
  const chooses = useRef(false); // the panel was opened by Add, to choose its recording
  const takes = useRef(false), shows = useRef(0); // how often a box was chosen from outside, such as in Sound
  const [placed, setPlaced] = useKept<Placed>(p.kept, "placed", NOWHERE);
  const asked = useRef<{ link: string; n: number }>(undefined);
  useOpened<AtBox>(p, ({ keys, link, unfold, ...at }) => { if (unfold && at.box) setFolded({ [at.box]: false }); shows.current++; moves.current = !!at.panel; takes.current = !!keys; asked.current = link === undefined ? undefined : { link, n: shows.current }; choose(at); });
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
  return <div ref={shown} style={{ display: "contents" }}><Patch barEnd={p.barEnd} kept={p.kept} placed={placed} onPlaced={setPlaced} onMoved={(to, box) => openSound(p.open, to, { box, keys: true })} song={song} track={track} act={act} box={box} back={moves.current} shows={shows.current} take={takes} onBox={(box, panel, choosing) => { chooses.current = !!choosing; moves.current = !!panel; asked.current = undefined; choose({ box, panel }); }} /></div>;
}

/** Everything one box has, in place of the patch. Escape goes back. `take`: the keyboard. */
function BoxPanel({ song, track, node, act, take, chooses, first, onClose }: { song: Song; track: Channel; node: Node; act: Act; take: boolean; chooses: boolean; first?: { link: string; n: number }; onClose: () => void }) {
  const at = useRef<HTMLDivElement>(null), chained = track.nodes.indexOf(node), control = chained < 0, connects = useConnects();
  const n = control ? track.controls.findIndex((k) => k.id === node.id) : chained;
  const Panel = node.is === undefined ? undefined : panels[node.is];
  useEffect(() => {
    if (take && !first) (at.current!.querySelector<HTMLElement>(chooses ? ".plays select, .plays button, .recordings button" : "button") ?? at.current!.querySelector("button")!).focus({ preventScroll: true, focusVisible: true } as FocusOptions);
  }, [node.id, take]);
  const listens = node.hears && <div className="hears"><Listens key={node.id} song={song} node={node} act={act} always /><Taken song={song} node={node} act={act} /></div>;
  // A screen reader hears what it measures once, when the keyboard comes into the panel.
  const says = boxReading(node).reading?.says;
  const arrives = (e: React.FocusEvent) => { if (says && !e.currentTarget.contains(e.relatedTarget)) e.currentTarget.setAttribute("aria-description", says()); };
  return (
    <div ref={at} onFocus={arrives} className="lane box-panel" data-box-id={node.id} role="group" aria-label={node.name} onKeyDown={(e) => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); onClose(); } }}>
      <div className="top">
        <div className="back"><Button small kind="quiet" keys="Esc" onPress={onClose}>{`‹ ${track.name}’s sound`}</Button></div>
        <Heading>{node.name}</Heading>
      </div>
      {node.state && <p className={node.lack?.wrong || failed(node.state) ? "bad" : "dim"} data-hint={node.lack?.why} aria-label={node.lack && `${node.state}. ${node.lack.why}`}>{node.state}</p>}
      {node.measured && <DeviceMeter key={`measured ${node.id}`} node={node} />}
      {Panel && <Panel key={`panel ${node.id}`} colour={(track as Track).colour ?? 0} node={node} turn={(i, v, exact) => act.setting(track.id, n, i, v, control, exact)} together={(turns) => (act.held ? act.held(node.id, turns) : turns())} reset={(turns) => (act.reset ? act.reset(turns) : turns())} />}
      {node.settings.length ? <PickIn value={connects.picking === undefined ? undefined : pickable(node, connects)}><div className="all">{node.settings.map((s, i) => s.recording ? <Plays key={s.name} song={song} node={node} setting={s} act={act} /> : s.words ? <Holds key={s.name} name={s.name} text={s.text} /> : <Knob key={s.name} select={`knob:${node.id} ${s.id}`} name={s.name} value={s.value} start={s.start} round={s.round} at={s.at} cabled={s.cabled} says={s.says} mover={s.mover} coming={s.coming} live={s.live} notches={s.notches} steps={s.steps} text={s.text} movedBy={s.movedBy} changed={song.justSet?.get(`${node.id} ${s.id}`)} menu={connects.menu({ box: node.id, setting: i }, s.fixed)} back={wayBack(act, s.back)} onTurn={(v) => act.setting(track.id, n, i, v, control)} onType={typing(s.read, (v, exact) => act.setting(track.id, n, i, v, control, exact))} />)}</div></PickIn> : !listens && <p className="dim">Nothing to set here.</p>}
      {node.drums && act.addDrum && track.id !== "main" && <Drums key={`drums ${node.id}`} song={song} track={track as Track} node={node} act={act} />}
      {node.recordings && <Recordings key={`recordings ${node.id}`} song={song} node={node} act={act} />}
      {listens}
      {node.ways && act.sendSound && <Ways key={node.id} node={node} act={act} kept={(w) => (silences(track, w) ? SILENCE : undefined)} first={first} onSend={(was) => connects.send(node.id, was)} />}
      {control && <Moves key={node.id} source={node as Control} movers={[...song.macros, ...channels(song).flatMap((x) => x.controls)]} act={act} first={first} onPick={() => { onClose(); connects.start(node.id); }} />}
    </div>
  );
}
