// Connecting by hand: "Map to macro…" in a knob's menu gives it to a macro. Picking what a macro should move, or an LFO or
// envelope that moves nothing: "Connect to…" in its box's menu. And where a box's sound should go: "Send it to…".
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { ActionsAt, PickBar, type MenuItem, type Picked } from "../look/index.ts";
import type { AskFade } from "./fade.tsx";
import { channels, everyMacro, notYet, type Act, type MoveTarget, type NewMacro, type Node, type Song, type SoundTo } from "./model.ts";
import type { Open } from "./slot.ts";
import { openAutomation } from "./tabs/automation.tsx";
import { openSound } from "./tabs/sound.tsx";

/** A macro's list to open at this row. `n`: each time counts. */
export interface ShowLink { macro: string; link: string; n: number }
export interface Connecting {
  picking?: string; // the macro, control or box that something is being picked for
  sending?: true; // it's a box's sound that's being sent
  takes: (box: string) => boolean; // whether that could be picked: something of this box to move, or the box to send sound into
  knob: (box: string, name: string) => Picked;
  mixer: (track: string) => "can" | undefined;
  send: (box: string, was?: string) => void; // `was`: the cable of the way that's changed
  tempo?: { can: boolean; hint: string }; // whether what's being picked for could move the tempo, and what its button then says
  menu: (target: MoveTarget, fixed?: boolean, at?: () => { x: number; y: number }) => MenuItem[]; // `at`: where a menu it opens stands, if it isn't at the press
  start: (from: string, stays?: boolean) => void; // `stays`: it goes on for more, without Shift
  disconnect: (of: readonly { link: string; name: string }[], at?: () => { x: number; y: number }) => MenuItem[];
}
const NOT_HERE: Connecting = { takes: () => false, knob: () => "cannot", mixer: () => undefined, send: () => {}, menu: () => [], start: () => {}, disconnect: () => [] };
export const Connects = createContext<Connecting>(NOT_HERE);
export const useConnects = () => useContext(Connects);

/** What the knobs of a box are while picking. */
export const pickable = (node: Node, connects: Connecting) => (knob: string): Picked => connects.knob(node.id, knob);

/** A control moves only what's on its own track: the boxes sound goes through, and the other controls. */
const reaches = (song: Song, from: string, box: string) => {
  // A macro moves anything, wherever it stands.
  const track = channels(song).find((t) => t.controls.some((k) => k.id === from && k.is !== "macro"));
  return box !== from && (!track || [...track.nodes, ...track.controls].some((n) => n.id === box));
};

const ONLY_RACK = "Only knobs in this rack.";
/** The rack whose own knob this is. */
const rackOfKnob = (song: Song, id: string) => song.racks?.find((r) => r.knobs.some((k) => k.id === id));

/** The racks' knobs that move a setting, each with its connection. */
function rackMovers(song: Song, target: MoveTarget) {
  if ("tempo" in target) return [];
  const to = "box" in target ? target.box : target.track;
  const setting = typeof target.setting === "number" ? nodesOf(song).find((n) => n.id === to)?.settings[target.setting]?.id : target.setting;
  return (song.racks ?? []).flatMap((r) => r.knobs).flatMap((k) => k.links.flatMap((l) => (l.to === to && l.setting === setting ? [{ link: l.id, name: k.name }] : [])));
}

/** The macros and controls that move a setting, each with its connection. */
function movers(song: Song, target: MoveTarget) {
  if ("tempo" in target) return song.macros.flatMap((by) => by.links.flatMap((l) => (l.to === "song" ? [{ id: by.id, name: by.name, link: l.id }] : [])));
  const to = "box" in target ? target.box : target.track;
  const setting = typeof target.setting === "number" ? nodesOf(song).find((n) => n.id === to)?.settings[target.setting]?.id : target.setting;
  const sounds = nodesOf(song).map((n) => ({ id: n.id, name: n.name, links: n.ways?.flatMap((w) => w.knob ?? []) }));
  // A rack's knob, pinned or not, has "Disconnect" instead.
  return [...song.macros.filter((m) => !rackOfKnob(song, m.id)), ...channels(song).flatMap((t) => t.controls), ...sounds].flatMap((by) => (by.links ?? []).flatMap((l) => (l.to === to && l.setting === setting ? [{ id: by.id, name: by.name, link: l.id }] : [])));
}

const ONLY_SLOW = "Only an LFO or envelope can move this.";
/** Where the sound of a box can go: into boxes in the same Notes box and out of that, or else into the boxes of its track
 *  that are in none, and the mixer. `near`: it's in the same place, so its fast knobs can be moved too. */
function places(song: Song, from: string) {
  const track = channels(song).find((t) => t.nodes.some((n) => n.id === from)), inside = track?.nodes.find((n) => n.id === from)?.inside;
  const all = track ? [...track.nodes, ...track.controls] : [], near = (id: string) => { const n = all.find((x) => x.id === id); return !!n && n.inside === inside; };
  return { track, near, into: (id: string) => (id === inside ? true : near(id) && !!all.find((x) => x.id === id)!.takes), mixer: inside === undefined };
}

const FIXED = "This can be set, but not moved.";
/** What a press still does while picking: it goes somewhere else to look, or answers the pick itself. */
const GOES = ".topbar, .pickbar, .notices, [role=tablist], [role=menu], .track-name, .box-panel .back, .rack-fold";
const nodesOf = (song: Song) => channels(song).flatMap((t) => [...t.nodes, ...t.controls]);

/** The track a setting is on, or Master. A macro is on none, and every one shows its lane: the selected one, or the first. */
function trackFor(song: Song, to: MoveTarget, selected?: string) {
  if ("tempo" in to) return undefined;
  const on = "box" in to
    ? channels(song).find((t) => [...t.nodes, ...t.controls].some((n) => n.id === to.box) || t.goes?.some((g) => g.send?.node === to.box))
    : channels(song).find((t) => t.id === to.track);
  return (on ?? channels(song).find((t) => t.id === selected) ?? song.tracks[0])?.id;
}

/** The top bar's button for tempo, signature and key, but not the way back beside it, nor its panel. */
const onTempo = (on: Element) => !!on.closest(".tempo > .button")?.querySelector(".facts");

type Hit = { target: MoveTarget; fixed?: boolean } | { box: string } | { into: string; setting?: number } | { no: string };
/** What a press on this would pick for a box's sound: the mixer, a box, or a knob of a box. */
function sendAt(song: Song, from: string, on: Element): Hit | undefined {
  const { track, near, into, mixer } = places(song, from), knob = on.closest(".knob");
  if (track && on.closest("[data-mixer]")) return mixer ? { into: track.id } : undefined;
  const id = on.closest<HTMLElement>("[data-box-id]")?.dataset.boxId, node = nodesOf(song).find((n) => n.id === id);
  if (!node) return undefined;
  if (!knob) return on.closest(".node > [data-item]") && into(node.id) ? { into: node.id } : undefined;
  if (!near(node.id)) return undefined;
  const name = knob.querySelector(".face")?.getAttribute("aria-label"), setting = node.settings.findIndex((s) => s.name === name), s = node.settings[setting];
  return s?.fast ? { into: node.id, setting } : { no: !s || s.fixed ? FIXED : ONLY_SLOW };
}

/** What a press on this would pick for a rack's knob, which only moves what's inside its rack. */
function rackAt(song: Song, rack: string, picking: string, on: Element): Hit | undefined {
  if (on.closest(`[data-rack-knob="${CSS.escape(picking)}"]`)) return undefined;
  const knob = on.closest(".knob"), id = on.closest<HTMLElement>("[data-box-id]")?.dataset.boxId, node = nodesOf(song).find((n) => n.id === id);
  if (node?.rack === rack) {
    if (!knob) return on.closest(".node > [data-item]") ? { box: node.id } : undefined;
    const name = knob.querySelector(".face")?.getAttribute("aria-label"), setting = node.settings.findIndex((s) => s.name === name);
    return { target: { box: node.id, setting }, fixed: setting < 0 || node.settings[setting]!.fixed };
  }
  return onTempo(on) || on.closest(".knob, .level, .amount, .node > [data-item], .rack-name") ? { no: ONLY_RACK } : undefined;
}

/** What a press on this would pick: a knob, or a box whose setting is then asked for. */
function hitAt(song: Song, picking: string, on: Element): Hit | undefined {
  const rack = rackOfKnob(song, picking);
  if (rack) return rackAt(song, rack.id, picking, on);
  if (onTempo(on)) return { target: { tempo: true } };
  const knob = on.closest(".knob"), macro = on.closest<HTMLElement>("[data-macro]")?.dataset.macro;
  if (macro) return knob && macro !== picking && !rackOfKnob(song, macro) && reaches(song, picking, macro) ? { target: { box: macro, setting: "value" } } : undefined;
  const box = on.closest<HTMLElement>("[data-box-id]")?.dataset.boxId, node = nodesOf(song).find((n) => n.id === box);
  if (!node || !reaches(song, picking, node.id)) return undefined;
  if (!knob) return on.closest(".node > [data-item]") ? { box: node.id } : undefined;
  const name = knob.querySelector(".face")?.getAttribute("aria-label"), setting = node.settings.findIndex((s) => s.name === name);
  return { target: { box: node.id, setting }, fixed: setting < 0 || node.settings[setting]!.fixed };
}

interface Asked { x: number; y: number; target: MoveTarget }
/** `onList`: show what was connected. `onNamed`: a new macro's name is to be typed. `over`: nothing can be changed. */
export function useConnecting({ song, act, over, open, selected, onList, onNamed, onFade }: { song: Song; act: Act; over: boolean; open: Open; selected?: string; onList: (macro: string, link: string) => void; onNamed: (made: NewMacro) => void; onFade: (asked: Omit<AskFade, "n">) => void }) {
  const [picking, pick] = useState<{ from: string; name: string; sound?: { was?: string }; stays?: boolean; done?: boolean }>(), [refused, refuse] = useState<string>();
  const [choosing, choose] = useState<Asked>(), [moving, listMovers] = useState<Asked>(), [boxAt, ask] = useState<{ x: number; y: number; box: string; more: boolean }>();
  const [cutting, listCuts] = useState<{ x: number; y: number; of: readonly { link: string; name: string }[] }>();
  const where = useRef({ x: 0, y: 0 }), asks = useRef(0);
  const under = useRef<HTMLElement>(undefined); // the control last right-clicked or given Enter, outside a menu
  const stop = () => { asks.current++; pick(undefined); refuse(undefined); ask(undefined); };
  const rack = picking && rackOfKnob(song, picking.from), racked = rack?.knobs.find((k) => k.id === picking!.from);
  const macro = racked ?? song.macros.find((m) => m.id === picking?.from), control = nodesOf(song).find((n) => n.id === picking?.from), source = macro ?? control;
  useEffect(() => {
    if (!picking) return;
    if (over) return stop();
    if (source) return void (picking.name = source.name);
    act.lostMacro(picking.from, picking.name); // for a control too: it's said if someone else removed it
    stop();
  }, [picking, source, over]);

  /** Picking goes on, and the bar's button says it's done. */
  const goOn = () => pick((p) => p && { ...p, done: true });

  /** One pick. It ends picking, unless Shift was held or it stays on by itself. */
  const connect = (target: MoveTarget, more: boolean) => {
    const from = picking!.from, mine = ++asks.current;
    refuse(undefined);
    void Promise.resolve(act.connectMacro(from, target, true)).then((is) => {
      if (!is || mine !== asks.current) return;
      if ("refused" in is) return refuse(is.refused);
      if (more || picking!.stays) return goOn();
      stop();
      toList(is.macro, is.link);
    });
  };
  /** One place picked for a box's sound. Then its panel shows the list, at that way. */
  const send = (to: SoundTo, more: boolean) => {
    const { from, sound } = picking!, mine = ++asks.current;
    refuse(undefined);
    void Promise.resolve(act.sendSound!(from, to, sound!.was)).then((is) => {
      if (!is || mine !== asks.current) return;
      if ("refused" in is) return refuse(is.refused);
      if (more && sound!.was === undefined) return goOn();
      stop();
      toList(from, is.link);
    });
  };
  /** A macro's list, or the panel of a control or a box, at that connection. */
  const toList = (by: string, link: string) => {
    if (rackOfKnob(song, by)) return; // its cable shows it, also when it's pinned
    if (song.macros.some((m) => m.id === by)) return onList(by, link);
    const track = channels(song).find((t) => [...t.controls, ...t.nodes].some((k) => k.id === by));
    if (track) openSound(open, track.id, { box: by, panel: true, link });
  };
  const hidePopovers = () => document.querySelectorAll<HTMLElement>(".popover:popover-open").forEach((p) => p.hidePopover());

  // Where a menu that's asked for next goes: at what was right-clicked, or had the keyboard.
  useEffect(() => {
    const on = (e: Event) => {
      const found = (e.target as Element).closest?.<HTMLElement>("[role=slider], button");
      if (found && !found.closest("[role=menu]")) under.current = found;
    };
    const at = (e: MouseEvent) => { where.current = { x: e.clientX, y: e.clientY }; on(e); };
    const key = (e: KeyboardEvent) => { const r = (e.target as Element).getBoundingClientRect?.(); if (e.key === "Enter" && r) { where.current = { x: r.left + r.width / 2, y: r.top + r.height / 2 }; on(e); } };
    addEventListener("contextmenu", at, true);
    addEventListener("keydown", key, true);
    return () => { removeEventListener("contextmenu", at, true); removeEventListener("keydown", key, true); };
  }, []);

  // While picking, no press turns, opens or launches anything. These come before whatever was pressed hears of it.
  const latest = useRef({ song, connect, send, stop, sound: !!picking?.sound });
  latest.current = { song, connect, send, stop, sound: !!picking?.sound };
  const from = picking?.from;
  useEffect(() => {
    if (from === undefined) return;
    const pressed = (e: Event) => {
      const on = e.target as HTMLElement, key = e instanceof KeyboardEvent ? e : undefined;
      if (!(on instanceof Element)) return;
      const take = () => { e.preventDefault(); e.stopPropagation(); };
      if (key) {
        if (key.key === "Escape" && e.type !== "keydown") return;
        // Escape closes an open menu alone, wherever the keyboard is, and picking goes on.
        const menu = document.querySelector<HTMLElement>("[role=menu]:popover-open");
        if (menu && key.key === "Escape") { take(); return menu.hidePopover(); }
        if (on.closest("[role=menu]")) return;
        if (key.key === "Escape") { take(); return latest.current.stop(); }
        if (on.matches("input, textarea")) return; // what's typed is the field's
        const command = key.metaKey || key.ctrlKey, turns = on.matches("[role=slider]") && /^(Arrow|Home|End|Page)/.test(key.key);
        const does = turns || key.key === "Backspace" || key.key === "Delete" || (command && ["Enter", "d", "r", "t"].includes(key.key)) || (key.key === "0" && !!on.closest(".node"));
        // Space is left to play and pause.
        const presses = key.key === "Enter" && on.matches("button, [role=slider], select, input, [tabindex]");
        if (!does && !presses) return;
        if (on.closest(GOES) && !does && !onTempo(on)) return;
        take();
        if (!presses || command || key.repeat || e.type !== "keydown") return;
      } else {
        // A part's own scrollbar is still dragged.
        if ((on.closest(GOES) && !onTempo(on)) || on.matches(".scrolls, .pins")) return;
        take();
        if (e.type !== "click") return;
      }
      const hit = (latest.current.sound ? sendAt : hitAt)(latest.current.song, from, on), more = (e as MouseEvent).shiftKey;
      if (!hit) return;
      if ("no" in hit) return refuse(hit.no);
      if ("into" in hit) return latest.current.send(hit, more);
      if ("box" in hit) { const r = on.getBoundingClientRect(); return ask({ x: r.left + r.width / 2, y: r.bottom, box: hit.box, more }); }
      if (hit.fixed) return refuse(FIXED);
      latest.current.connect(hit.target, more);
    };
    const all = ["pointerdown", "mousedown", "click", "dblclick", "contextmenu", "keydown", "keyup"];
    all.forEach((is) => addEventListener(is, pressed, true));
    return () => all.forEach((is) => removeEventListener(is, pressed, true));
  }, [from]);

  const show = (track: string, lane: string) => {
    openAutomation(open, track, lane);
    // A send's amount is in a list that stands over the view: it goes, so the lane is in sight.
    hidePopovers();
  };
  const shows = (target: MoveTarget): MenuItem[] => {
    const lane = act.laneOf?.(target), track = lane === undefined ? undefined : trackFor(song, target, selected);
    return track === undefined ? [] : [{ name: "Automation…", onPress: () => show(track, lane!) }];
  };
  /** A send's amount is in a list that stands over the view: it goes, and the panel stands where the amount was. */
  const ramps = (target: MoveTarget): MenuItem[] => (!act.rampOf?.(target) ? [] : [{ name: "Fade to…", cannot: notYet(act, "ramp"), onPress: () => {
    const on = under.current, r = (on?.closest(".macro") ?? on)?.getBoundingClientRect() /* a macro's knob has its name beside it */, { x, y } = where.current;
    hidePopovers();
    onFade({ target, on, at: r?.width ? { left: r.left, top: r.top, width: r.width, height: r.height } : { left: x, top: y, width: 1, height: 1 } });
  } }]);
  const to = picking?.sound ? places(song, picking.from) : undefined;
  const takes = (box: string) => !!picking && (to ? to.into(box) : rack ? nodesOf(song).find((n) => n.id === box)?.rack === rack.id : reaches(song, picking.from, box));
  const knob = (box: string, name: string): Picked => {
    const setting = nodesOf(song).find((n) => n.id === box)?.settings.find((s) => s.name === name);
    return (to ? to.near(box) && setting?.fast : takes(box) && !setting?.fixed) ? "can" : "cannot";
  };
  const connecting: Connecting = {
    picking: picking?.from,
    tempo: source && { can: !!macro && !rack, hint: rack ? ONLY_RACK : macro ? `Have ${macro.name} move the tempo` : "Only a macro can move the tempo." },
    ...(to && { sending: true as const }),
    takes,
    knob,
    mixer: (track) => (to?.mixer && to.track?.id === track ? "can" : undefined),
    send: (box, was) => {
      stop();
      const track = channels(song).find((t) => t.nodes.some((n) => n.id === box)), node = track?.nodes.find((n) => n.id === box);
      if (!track || !node) return;
      pick({ from: box, name: node.name, sound: { was } });
      openSound(open, track.id, { box });
    },
    menu: (target, fixed, at = () => where.current) => [{ name: "Map to macro…", cannot: fixed ? FIXED : undefined, onPress: () => choose({ ...at(), target }) },
      ...(movers(song, target).length ? [{ name: "Mappings", onPress: () => listMovers({ ...at(), target }) }] : []), ...connecting.disconnect(rackMovers(song, target), at), ...ramps(target), ...shows(target)],
    start: (id, stays) => {
      stop();
      const of = rackOfKnob(song, id), is = of?.knobs.find((k) => k.id === id) ?? song.macros.find((m) => m.id === id) ?? nodesOf(song).find((n) => n.id === id);
      if (!is) return;
      pick({ from: id, name: is.name, stays });
      // A pinned knob's rack may be out of sight: its track's graph is shown, where the rack then opens.
      if (of && !document.querySelector(`section[data-rack][data-box-id="${CSS.escape(of.id)}"]`)) openSound(open, of.track, { box: of.id });
    },
    disconnect: (of, at = () => where.current) => (of.length ? [{ name: "Disconnect", onPress: () => (of.length === 1 ? void act.unlink(of[0]!.link) : listCuts({ ...at(), of })) }] : []),
  };
  const moveWith = (from: string | undefined, target: MoveTarget) => void Promise.resolve(act.connectMacro(from, target)).then((is) => {
    if (!is || "refused" in is) return;
    if (is.group !== undefined) onNamed({ id: is.macro, group: is.group });
    else toList(is.macro, is.link); // a small device has its list in its own panel
  });
  /** A rack's knob is offered only once it's pinned, and only for what's in its own rack. */
  const offered = (macro: string, to: MoveTarget) => {
    const of = rackOfKnob(song, macro), box = "box" in to ? to.box : undefined;
    return !of || (song.macros.some((m) => m.id === macro) && nodesOf(song).find((n) => n.id === box)?.rack === of.id);
  };
  const box = boxAt && nodesOf(song).find((n) => n.id === boxAt.box);
  const menus = !over && (<>
    {choosing && <ActionsAt at={choosing} label="Map to macro" onClose={() => choose(undefined)}
      items={[
        ...everyMacro(song).filter((m) => !("box" in choosing.target) || m.id !== choosing.target.box).filter((m) => offered(m.id, choosing.target)).map((m) => ({ name: m.name, onPress: () => moveWith(m.id, choosing.target) })),
        { name: "A new macro", onPress: () => moveWith(undefined, choosing.target) },
      ]} />}
    {moving && <ActionsAt at={moving} label="Mappings" onClose={() => listMovers(undefined)}
      items={movers(song, moving.target).map((by) => ({ name: by.name, onPress: () => { hidePopovers(); toList(by.id, by.link); } }))} />}
    {cutting && <ActionsAt at={cutting} label="Disconnect" onClose={() => listCuts(undefined)}
      items={cutting.of.map((x) => ({ name: x.name, onPress: () => void act.unlink(x.link) }))} />}
    {box && source && <ActionsAt at={boxAt} label={`What ${source.name} should move on ${box.name}`} onClose={() => ask(undefined)}
      items={box.settings.length
        ? box.settings.map((s, i) => ({ name: s.name, cannot: s.fixed ? FIXED : undefined, onPress: () => connect({ box: box.id, setting: i }, boxAt.more) }))
        : [{ name: "Nothing to move here", disabled: true, onPress: () => {} }]} />}
  </>);
  const bar = source && <PickBar done={picking!.done} onStop={stop}>{picking!.sound ? `Pick where ${source.name}’s sound should go` : `Pick what ${source.name} should move`}{refused && <span className="refused">{refused}</span>}</PickBar>;
  return { connecting, bar, menus };
}
