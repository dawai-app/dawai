// Connecting by hand: picking what a macro, a rack's knob, an LFO or an envelope should move ("Map to…", "+ Knob"), and the
// other way round, the macro that should move a knob ("Map to macro…"). Where a box's sound should go: "Change…" and
// "+ Add send…". And a track: the one a sidechain follows ("Sidechain…") and the one a device moves to ("Move to…").
// What picking looks like, whatever is picked, is in asking.tsx.
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { ActionsAt, type MenuItem, type Picked } from "../look/index.ts";
import { AskBar, type Asking, type Spot } from "./asking.tsx";
import type { AskFade } from "./fade.tsx";
import { boxesOf, holderOf, NAMES, trackHit, type ForTrack } from "./picktrack.ts";
import { followPull, useRings } from "./pulling.tsx";
import { channels, everyMacro, notYet, type Act, type MoveTarget, type MacroLink, type NewMacro, type Node, type Song, type SoundTo } from "./model.ts";
import type { Open } from "./slot.ts";
import { openAutomation } from "./tabs/automation.tsx";
import { openSound } from "./tabs/sound.tsx";

/** A macro's list to open at this row. `n`: each time counts. */
export interface ShowLink { macro: string; link: string; n: number }
export interface Connecting {
  picking?: string; // the macro, control or box that something is being picked for
  sending?: true; // it's a box's sound that's being sent
  onto?: true; // a macro is being picked for a knob
  takes: (box: string) => boolean; // whether that could be picked: something of this box to move, or the box to send sound into
  knob: (box: string, name: string) => Picked;
  mixer: (track: string) => "can" | undefined;
  send: (box: string, was?: string) => void; // `was`: the cable of the way that's changed
  pickTrack: (box: string, what: ForTrack) => void;
  tempo?: { can: boolean; hint: string }; // whether what's being picked for could move the tempo, and what its button then says
  menu: (target: MoveTarget, fixed?: boolean, at?: () => { x: number; y: number }) => MenuItem[]; // `at`: where a menu it opens stands, if it isn't at the press
  start: (from: string, stays?: boolean) => void; // `stays`: it goes on for more, without Shift
  disconnect: (of: readonly { link: string; name: string }[], at?: () => { x: number; y: number }) => MenuItem[];
}
const NOT_HERE: Connecting = { takes: () => false, knob: () => "cannot", mixer: () => undefined, send: () => {}, pickTrack: () => {}, menu: () => [], start: () => {}, disconnect: () => [] };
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
  if ("tempo" in target) return song.macros.flatMap((by) => by.links.flatMap((l) => (l.to === "song" ? [{ id: by.id, name: by.name, link: l.id, sound: false }] : [])));
  const to = "box" in target ? target.box : target.track;
  const setting = typeof target.setting === "number" ? nodesOf(song).find((n) => n.id === to)?.settings[target.setting]?.id : target.setting;
  const sounds = nodesOf(song).map((n) => ({ id: n.id, name: n.name, links: n.ways?.flatMap((w) => w.knob ?? []) }));
  // A rack's knob, pinned or not, has "Disconnect" instead.
  return [...song.macros.filter((m) => !rackOfKnob(song, m.id)), ...channels(song).flatMap((t) => t.controls), ...sounds].flatMap((by) => (by.links ?? []).flatMap((l) => (l.to === to && l.setting === setting ? [{ id: by.id, name: by.name, link: l.id, sound: sounds.some((s) => s.id === by.id && !!s.links?.length) }] : [])));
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
const GOES = ".topbar, .about-bar, .notices, [role=tablist], [role=menu], .track-name, .box-panel .back, .rack-fold";
const nodesOf = (song: Song) => channels(song).flatMap((t) => [...t.nodes, ...t.controls]);

/** The track a setting is on, or Master. A macro is on none, and every one shows its lane: the selected one, or the first. */
function trackFor(song: Song, to: MoveTarget, selected?: string) {
  if ("tempo" in to) return undefined;
  const on = "box" in to
    ? channels(song).find((t) => [...t.nodes, ...t.controls].some((n) => n.id === to.box) || t.goes?.some((g) => g.send?.node === to.box))
    : channels(song).find((t) => t.id === to.track);
  return (on ?? channels(song).find((t) => t.id === selected) ?? song.tracks[0])?.id;
}

/** Whether a device's sound goes there already. */
function connected(song: Song, from: Node, to: SoundTo) {
  const setting = typeof to.setting === "number" ? nodesOf(song).find((n) => n.id === to.into)?.settings[to.setting]?.id : to.setting;
  return (from.ways ?? []).some((w) => w.to === to.into && (setting === undefined ? !w.knob : w.knob?.setting === setting));
}

/** The top bar's button for tempo, signature and key, but not the way back beside it, nor its panel. */
const onTempo = (on: Element) => !!on.closest(".tempo > .button")?.querySelector(".facts");

/** A knob that a macro could be: in Pinned, in a rack, or a box in a graph. */
function macroAt(song: Song, on: Element) {
  if (!on.closest(".knob")) return undefined;
  const id = on.closest<HTMLElement>("[data-rack-knob]")?.dataset.rackKnob ?? on.closest<HTMLElement>("[data-macro]")?.dataset.macro ?? on.closest<HTMLElement>("[data-box-id]")?.dataset.boxId;
  return everyMacro(song).find((m) => m.id === id);
}

/** The setting's own name, and what it's on. */
function namesOf(song: Song, to: MoveTarget): { setting: string; on?: string } {
  if ("tempo" in to) return { setting: "Tempo" };
  if (!("box" in to)) return { setting: to.setting === "level" ? "Level" : "Pan", on: channels(song).find((t) => t.id === to.track)?.name };
  const macro = to.setting === "value" ? everyMacro(song).find((m) => m.id === to.box) : undefined;
  if (macro) return { setting: macro.name };
  const node = nodesOf(song).find((n) => n.id === to.box);
  if (node) return { setting: (typeof to.setting === "number" ? node.settings[to.setting] : node.settings.find((s) => s.id === to.setting))?.name ?? node.name, on: node.name };
  // A send's amount.
  for (const t of channels(song)) if (t.goes?.some((g) => g.send?.node === to.box)) return { setting: "Send", on: t.name };
  return { setting: "Setting" };
}
const named = (song: Song, to: MoveTarget) => { const { setting, on } = namesOf(song, to); return on === undefined ? setting : `${setting} on ${on}`; };

/** The connection by which one already moves that. */
function linkOf(song: Song, from: string, to: MoveTarget) {
  const by = [...song.macros, ...(song.racks ?? []).flatMap((r) => r.knobs), ...nodesOf(song)].find((x) => x.id === from) as { links?: readonly MacroLink[] } | undefined;
  if ("tempo" in to) return by?.links?.find((l) => l.to === "song")?.id;
  const box = "box" in to ? to.box : to.track;
  const setting = typeof to.setting === "number" ? nodesOf(song).find((n) => n.id === box)?.settings[to.setting]?.id : to.setting;
  return by?.links?.find((l) => l.to === box && l.setting === setting)?.id;
}

type Hit = { target: MoveTarget; fixed?: boolean } | { box: string } | { into: string; setting?: number } | { no: string };
/** What a press on this would pick for a box's sound: the mixer, a box, or a knob of a box. */
function sendAt(song: Song, from: string, on: Element): Hit | undefined {
  const { track, near, into, mixer } = places(song, from), knob = on.closest(".knob");
  if (track && on.closest("[data-mixer]")) return mixer ? { into: track.id } : undefined;
  const id = on.closest<HTMLElement>("[data-box-id]")?.dataset.boxId, node = nodesOf(song).find((n) => n.id === id);
  if (!node || node.id === from) return undefined;
  if (!knob) return on.closest(".node") && into(node.id) ? { into: node.id } : undefined;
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

/** Whether a macro could be given that knob: not itself, and a rack's knob only what's in its own rack. */
function offers(song: Song, to: MoveTarget, macro: string) {
  if ("box" in to && to.box === macro) return false;
  const of = rackOfKnob(song, macro);
  return !of || ("box" in to && nodesOf(song).find((n) => n.id === to.box)?.rack === of.id);
}
/** Whether what a knob is on is still in the song. */
const there = (song: Song, to: MoveTarget) => "tempo" in to || ("track" in to ? channels(song).some((t) => t.id === to.track)
  : nodesOf(song).some((n) => n.id === to.box) || everyMacro(song).some((m) => m.id === to.box) || channels(song).some((t) => t.goes?.some((g) => g.send?.node === to.box)));

interface Asked { x: number; y: number; target: MoveTarget }
/** `from`: whose box, macro or knob something is picked for. `onto`: the other way round, a macro is picked for a knob:
 *  `on` is that knob, `opened`: Pinned was opened for this. */
interface Picking {
  n: number; keys: boolean; from: string; name: string; sound?: { was?: string }; track?: ForTrack; stays?: boolean; done?: boolean;
  pulled?: { x: number; y: number }; // where the press was that pulls the cable
  onto?: { target: MoveTarget; on?: HTMLElement; opened: boolean; connected?: boolean };
}
/** `onList`: show what was connected. `onNamed`: a new macro's name is to be typed. `over`: nothing can be changed. */
export function useConnecting({ song, act, over, open, selected, onList, onNamed, onFade, pinned, onPinned }: { song: Song; act: Act; over: boolean; open: Open; selected?: string; onList: (macro: string, link: string) => void; onNamed: (made: NewMacro) => void; onFade: (asked: Omit<AskFade, "n">) => void; pinned?: boolean; onPinned?: (open: boolean) => void }) {
  const [picking, pick] = useState<Picking>(), [refused, refuse] = useState<string>();
  const [moving, listMovers] = useState<Asked>(), [whichBox, askWhich] = useState<{ x: number; y: number; track: string }>(), [boxAt, ask] = useState<{ x: number; y: number; box: string; more: boolean }>();
  const [replacing, askOutput] = useState<{ x: number; y: number; to: SoundTo }>();
  const [cutting, listCuts] = useState<{ x: number; y: number; of: readonly { link: string; name: string }[] }>();
  const where = useRef({ x: 0, y: 0 }), asks = useRef(0);
  const under = useRef<HTMLElement>(undefined); // the control last right-clicked or given Enter, outside a menu
  const times = useRef(0), keys = useRef(false); // another number for each picking, and whether the keyboard was used last
  const stop = () => {
    asks.current++; pick(undefined); refuse(undefined); ask(undefined); askWhich(undefined); askOutput(undefined);
    // The keyboard goes back to the device that a track was picked for.
    if (picking?.track && keys.current) setTimeout(() => document.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(picking.from)}"] > .node > [data-item]`)?.focus());
    const was = picking?.onto;
    if (!was || was.connected) return;
    if (was.opened) onPinned?.(false);
    if (keys.current) setTimeout(() => (was.on?.matches("[role=slider], button") ? was.on : was.on?.querySelector<HTMLElement>("[role=slider], button"))?.focus());
  };
  const rack = picking && rackOfKnob(song, picking.from), racked = rack?.knobs.find((k) => k.id === picking!.from);
  const macro = racked ?? song.macros.find((m) => m.id === picking?.from), control = nodesOf(song).find((n) => n.id === picking?.from), source = macro ?? control;
  useEffect(() => {
    if (!picking) return;
    if (over) return stop();
    if (picking.onto) return void (!there(song, picking.onto.target) && stop());
    if (source) return void (picking.name = source.name);
    act.lostMacro(picking.from, picking.name); // for a control too: it's said if someone else removed it
    stop();
  }, [picking, source, over, song]);

  /** Picking goes on, and the bar's button says it's done. */
  const goOn = () => pick((p) => p && { ...p, done: true });

  /** The macro that's to move a knob. Without one, a new macro, and its name is typed next. */
  const mapTo = (macro: string | undefined, more: boolean) => {
    const { target } = picking!.onto!, mine = ++asks.current;
    refuse(undefined);
    void Promise.resolve(act.connectMacro(macro, target, true)).then((is) => {
      if (!is || mine !== asks.current) return;
      if ("refused" in is) return refuse(is.refused);
      picking!.onto!.connected = true;
      if (is.group !== undefined) onNamed({ id: is.macro, group: is.group });
      else if (more) return goOn();
      stop();
    });
  };
  /** Takes one mapping off. */
  const unmap = (link: string, more: boolean) => {
    const mine = ++asks.current;
    refuse(undefined);
    void Promise.resolve(act.unlink(link)).then((no) => {
      if (mine !== asks.current) return;
      if (no) return refuse(no);
      if (more || picking!.stays) return goOn();
      stop();
    });
  };

  /** One pick. It ends picking, unless Shift was held or it stays on by itself. */
  const connect = (target: MoveTarget, more: boolean) => {
    const from = picking!.from, mine = ++asks.current, link = linkOf(song, from, target);
    // A cable pulled to where one is already takes nothing off.
    if (link !== undefined) return picking!.pulled ? (act.cableSaid?.("Already connected."), stop()) : unmap(link, more);
    refuse(undefined);
    void Promise.resolve(act.connectMacro(from, target, true)).then((is) => {
      if (!is || mine !== asks.current) return;
      if ("refused" in is) return refuse(is.refused);
      if (more || picking!.stays) return goOn();
      const { pulled } = picking!;
      stop();
      // A cable that was pulled stays in sight where it is.
      if (!pulled) toList(is.macro, is.link);
    });
  };
  /** One place picked for a box's sound. Then its panel shows the list, at that way. */
  const send = (to: SoundTo, more: boolean, was = picking!.sound!.was) => {
    const { from, sound, pulled } = picking!, mine = ++asks.current;
    refuse(undefined);
    void Promise.resolve(act.sendSound!(from, to, was)).then((is) => {
      if (!is || mine !== asks.current) return;
      if ("refused" in is) return refuse(is.refused);
      if (more && sound!.was === undefined) return goOn();
      stop();
      // A cable that was pulled stays in sight where it is.
      if (!pulled) toList(from, is.link);
    });
  };
  /** A device's cable let go on a place: it's where the output goes now. On a knob it's added. With several outputs, a menu
   *  asks which it's instead of. */
  const dropSound = (to: SoundTo, on: Element) => {
    const node = nodesOf(song).find((n) => n.id === picking!.from);
    if (!node) return;
    if (connected(song, node, to)) { act.cableSaid?.("Already connected."); return stop(); }
    // One that's after Master's level can't be changed.
    const outputs = (node.ways ?? []).filter((w) => !w.knob && !w.stays);
    if (to.setting !== undefined || outputs.length < 2) return send(to, false, to.setting === undefined ? outputs[0]?.id : undefined);
    const r = on.getBoundingClientRect();
    askOutput({ x: r.left + r.width / 2, y: r.bottom, to });
  };
  /** A macro's list, or the panel of a control or a box, at that connection. */
  const toList = (by: string, link: string) => {
    if (rackOfKnob(song, by)) return; // its cable shows it, also when it's pinned
    if (song.macros.some((m) => m.id === by)) return onList(by, link);
    const track = channels(song).find((t) => [...t.controls, ...t.nodes].some((k) => k.id === by));
    if (track) openSound(open, track.id, { box: by, panel: true, link });
  };
  /** The track is picked, or for a sidechain one of its Notes boxes. */
  const takeTrack = (id: string) => {
    const { from, track } = picking!, mine = ++asks.current;
    refuse(undefined);
    if (track === "sidechain") return void Promise.resolve(act.listen(from, id)).then((no) => {
      if (mine !== asks.current) return;
      if (no) return refuse(no);
      stop();
    });
    // A move that isn't made says why itself. One that is goes along to where the device now is, as a drag does.
    pick(undefined);
    const byKeys = keys.current;
    void act.moveBox!(from, { on: id }).then((moved) => moved && openSound(open, id, { box: from, keys: byKeys }));
  };
  const hidePopovers = () => document.querySelectorAll<HTMLElement>(".popover:popover-open").forEach((p) => p.hidePopover());

  // Where a menu that's asked for next goes: at what was right-clicked, or had the keyboard.
  useEffect(() => {
    const on = (e: Event) => {
      const found = (e.target as Element).closest?.<HTMLElement>("[role=slider], button");
      if (found && !found.closest("[role=menu]")) under.current = found;
    };
    const at = (e: MouseEvent) => { where.current = { x: e.clientX, y: e.clientY }; on(e); };
    const pointer = () => { keys.current = false; };
    const key = (e: KeyboardEvent) => { keys.current = true; const r = (e.target as Element).getBoundingClientRect?.(); if (e.key === "Enter" && r) { where.current = { x: r.left + r.width / 2, y: r.top + r.height / 2 }; on(e); } };
    addEventListener("contextmenu", at, true);
    addEventListener("keydown", key, true);
    addEventListener("pointerdown", pointer, true);
    return () => { removeEventListener("contextmenu", at, true); removeEventListener("keydown", key, true); removeEventListener("pointerdown", pointer, true); };
  }, []);

  // While picking, no press turns, opens or launches anything. These come before whatever was pressed hears of it.
  const spotting = useRef<(on: Element) => Spot | undefined>(() => undefined);
  const spot = (on: Element) => spotting.current(on);
  const latest = useRef({ song, connect, send, takeTrack, dropSound, mapTo, unmap, stop, picking, spot });
  latest.current = { song, connect, send, takeTrack, dropSound, mapTo, unmap, stop, picking, spot };
  const n = picking?.n;
  useEffect(() => {
    if (n === undefined) return;
    const pressed = (e: Event) => {
      const on = e.target as HTMLElement, key = e instanceof KeyboardEvent ? e : undefined;
      // What the window presses by itself, such as a list it opens, picks nothing.
      if (!(on instanceof Element) || !e.isTrusted) return;
      const take = () => { e.preventDefault(); e.stopPropagation(); };
      // A track name that can be picked is picked, not gone to.
      const goes = latest.current.picking?.track ? `${GOES}, ${NAMES}` : GOES;
      const now = latest.current.picking, found = now?.track ? trackHit(latest.current.song, now.track, now.from, on) : undefined;
      const track = found && "id" in found ? found.id : undefined;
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
        if (on.closest(goes) && !track && !does && !onTempo(on)) return;
        take();
        if (!presses || command || key.repeat || e.type !== "keydown") return;
      } else {
        // A part's own scrollbar is still dragged.
        if ((on.closest(goes) && !track && !onTempo(on)) || on.matches(".scrolls, .pins")) return;
        take();
        if (e.type !== "click") return;
      }
      picks(on, (e as MouseEvent).shiftKey);
    };
    /** What a press on this picks, or letting a cable go there. */
    const picks = (on: Element, more: boolean) => {
      const { song, picking } = latest.current;
      if (!picking) return;
      if (picking.track) {
        const found = trackHit(song, picking.track, picking.from, on), track = found && "id" in found ? found.id : undefined;
        if (track === undefined) return;
        if (picking.track === "move" || !boxesOf(song, track).length) return latest.current.takeTrack(track);
        const r = on.getBoundingClientRect();
        return askWhich({ x: r.left, y: r.bottom + 4, track });
      }
      if (picking.onto) {
        const { target } = picking.onto;
        if (on.closest(".add-macro button")) return latest.current.mapTo(undefined, false);
        const macro = macroAt(song, on);
        if (!macro || !offers(song, target, macro.id)) return;
        const link = linkOf(song, macro.id, target);
        return link === undefined ? latest.current.mapTo(macro.id, more) : latest.current.unmap(link, more);
      }
      const hit = (picking.sound ? sendAt : hitAt)(song, picking.from, on);
      if (!hit) return;
      if ("no" in hit) return refuse(hit.no);
      if ("into" in hit) return picking.pulled ? latest.current.dropSound(hit, on) : latest.current.send(hit, more);
      if ("box" in hit) { const r = on.getBoundingClientRect(); return ask({ x: r.left + r.width / 2, y: r.bottom, box: hit.box, more }); }
      if (hit.fixed) return refuse(FIXED);
      latest.current.connect(hit.target, more);
    };
    const pulled = latest.current.picking?.pulled;
    const unpull = pulled && followPull(pulled, {
      spot: (on) => latest.current.spot(on),
      drop: (on) => {
        const spot = on && latest.current.spot(on);
        // Let go on nothing that could be picked: the cable is gone.
        if (!spot?.to) return latest.current.stop();
        setTimeout(() => picks(on!.closest(".knob") ? on! : (on!.closest(".node")?.querySelector(":scope > [data-item]") ?? on!), false));
      },
    });
    const all = ["pointerdown", "mousedown", "click", "dblclick", "contextmenu", "keydown", "keyup"];
    all.forEach((is) => addEventListener(is, pressed, true));
    return () => { all.forEach((is) => removeEventListener(is, pressed, true)); unpull?.(); };
  }, [n]);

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
  const takes = (box: string) => !!picking && !picking.track && (to ? box !== picking.from && to.into(box) : rack ? nodesOf(song).find((n) => n.id === box)?.rack === rack.id : reaches(song, picking.from, box));
  const knob = (box: string, name: string): Picked => {
    const setting = nodesOf(song).find((n) => n.id === box)?.settings.find((s) => s.name === name);
    return (to ? box !== picking!.from && to.near(box) && setting?.fast : takes(box) && !setting?.fixed) ? "can" : "cannot";
  };
  const connecting: Connecting = {
    picking: picking?.onto || picking?.track ? undefined : picking?.from,
    tempo: source && !picking?.track ? { can: !!macro && !rack, hint: rack ? ONLY_RACK : macro ? `Have ${macro.name} move the tempo` : "Only a macro can move the tempo." } : undefined,
    ...(to && { sending: true as const }),
    ...(picking?.onto && { onto: true as const }),
    takes,
    knob,
    mixer: (track) => (to?.mixer && to.track?.id === track ? "can" : undefined),
    send: (box, was) => {
      stop();
      const track = channels(song).find((t) => t.nodes.some((n) => n.id === box)), node = track?.nodes.find((n) => n.id === box);
      if (!track || !node) return;
      pick({ n: ++times.current, keys: keys.current, from: box, name: node.name, sound: { was } });
      openSound(open, track.id, { box });
    },
    pickTrack: (box, what) => {
      stop();
      const track = holderOf(song, box), node = nodesOf(song).find((n) => n.id === box);
      if (!track || !node) return;
      hidePopovers();
      pick({ n: ++times.current, keys: keys.current, from: box, name: node.name, track: what });
      // Asked from the device's panel, where it isn't drawn: its graph is shown.
      if (!document.querySelector(`[data-box-id="${CSS.escape(box)}"] > .node`)) openSound(open, track.id, { box });
    },
    menu: (target, fixed, at = () => where.current) => [{ name: "Map to macro…", cannot: fixed ? FIXED : undefined, onPress: () => {
      const on = "tempo" in target ? document.querySelector<HTMLElement>(".tempo > .button") : under.current?.closest<HTMLElement>(".knob, .level, .amount, .round-knob") ?? under.current;
      stop();
      hidePopovers();
      if (!pinned) onPinned?.(true);
      pick({ n: ++times.current, keys: keys.current, from: "", name: namesOf(song, target).setting, onto: { target, on: on ?? undefined, opened: !pinned } });
    } },
      ...(movers(song, target).length ? [{ name: "Mappings", onPress: () => listMovers({ ...at(), target }) }] : []), ...connecting.disconnect([...movers(song, target).filter((by) => !by.sound), ...rackMovers(song, target)], at), ...ramps(target), ...shows(target)],
    start: (id, stays) => {
      stop();
      const of = rackOfKnob(song, id), is = of?.knobs.find((k) => k.id === id) ?? song.macros.find((m) => m.id === id) ?? nodesOf(song).find((n) => n.id === id);
      if (!is) return;
      pick({ n: ++times.current, keys: keys.current, from: id, name: is.name, stays });
      // A pinned knob's rack may be out of sight: its track's graph is shown, where the rack then opens.
      if (of && !document.querySelector(`section[data-rack][data-box-id="${CSS.escape(of.id)}"]`)) openSound(open, of.track, { box: of.id });
    },
    disconnect: (of, at = () => where.current) => (of.length ? [{ name: "Disconnect", onPress: () => (of.length === 1 ? void act.unlink(of[0]!.link) : listCuts({ ...at(), of })) }] : []),
  };
  useRings((from, at, sound) => {
    if (!sound) {
      connecting.start(from);
      return pick((p) => p && { ...p, pulled: at });
    }
    stop();
    const node = nodesOf(song).find((n) => n.id === from);
    if (node) pick({ n: ++times.current, keys: false, from, name: node.name, sound: {}, pulled: at });
  });
  const box = boxAt && nodesOf(song).find((n) => n.id === boxAt.box);
  const which = whichBox && channels(song).find((t) => t.id === whichBox.track);
  /** What a way of the source's goes to, as the menu says it. */
  const goesTo = (id: string) => nodesOf(song).find((n) => n.id === id)?.name ?? "Level";
  const menus = !over && (<>
    {which && picking?.track && <ActionsAt at={whichBox} label={`${picking.name} sidechain`} onClose={() => askWhich(undefined)} items={[
      // A track doesn't follow the whole of itself.
      ...(which === holderOf(song, picking.from) ? [] : [{ name: `All of ${which.name}`, onPress: () => takeTrack(which.id) }]),
      ...boxesOf(song, which.id).map((n) => ({ name: n.name, onPress: () => takeTrack(n.id) })),
    ].map((item, i) => (i ? item : { ...item, heading: `${picking.name} sidechain` }))} />}
    {moving && <ActionsAt at={moving} label="Mappings" onClose={() => listMovers(undefined)}
      items={movers(song, moving.target).map((by) => ({ name: by.name, onPress: () => { hidePopovers(); toList(by.id, by.link); } }))} />}
    {cutting && <ActionsAt at={cutting} label="Disconnect" onClose={() => listCuts(undefined)}
      items={cutting.of.map((x) => ({ name: x.name, onPress: () => void act.unlink(x.link) }))} />}
    {replacing && control && <ActionsAt at={replacing} label={`${control.name} → ${goesTo(replacing.to.into)}`} onClose={() => askOutput(undefined)}
      items={[...(control.ways ?? []).flatMap((w) => (w.knob || w.stays ? [] : [{ name: `Instead of ${goesTo(w.to)}`, onPress: () => send(replacing.to, false, w.id) }])), { name: "Add send", onPress: () => send(replacing.to, false, undefined) }]
        .map((item, i) => ({ ...item, ...(!i && { heading: `${control.name} → ${goesTo(replacing.to.into)}` }) }))} />}
    {box && source && <ActionsAt at={boxAt} label={`${source.name} → ${box.name}`} onClose={() => ask(undefined)}
      items={box.settings.length
        // One it already moves says so: choosing it takes the mapping off, as a click on its knob does.
        ? box.settings.map((s, i) => ({ name: picking && linkOf(song, picking.from, { box: box.id, setting: i }) !== undefined ? `Disconnect ${s.name}` : s.name, cannot: s.fixed ? FIXED : undefined, onPress: () => connect({ box: box.id, setting: i }, boxAt.more) }))
        : [{ name: "Nothing to move here", disabled: true, onPress: () => {} }]} />}
  </>);
  /** What to outline for one who's picking, and what a click on it does. */
  const forward = (on: Element): Spot | undefined => {
    // A cable let go anywhere on a device asks which setting, as a press on its name does.
    const { from, name, pulled } = picking!, knob = on.closest(".knob");
    if (pulled && !knob) on = on.closest(".node")?.querySelector(":scope > [data-item]") ?? on;
    const hit = hitAt(song, from, on);
    if (!hit) {
      // A device's knob that's out of reach says why.
      const box = knob && !knob.closest("[data-macro], [data-rack-knob]") ? knob.closest<HTMLElement>("[data-box-id]")?.dataset.boxId : undefined;
      return box !== undefined && nodesOf(song).some((x) => x.id === box) && !reaches(song, from, box) && box !== from ? { say: "Only on its own track." } : undefined;
    }
    if ("no" in hit) return { say: hit.no };
    if ("box" in hit) return { to: on.closest(".node") ?? on, say: `${name} → ${nodesOf(song).find((x) => x.id === hit.box)!.name}` };
    if (!("target" in hit)) return undefined;
    if (hit.fixed) return { say: FIXED };
    const to = knob ?? on.closest(".tempo > .button") ?? on;
    if ("tempo" in hit.target && !(macro && !rack)) return { say: connecting.tempo!.hint };
    if (linkOf(song, from, hit.target) === undefined) return { to, say: `${name} → ${named(song, hit.target)}` };
    return { to, say: pulled ? "Already connected." : `Disconnect ${name} from ${named(song, hit.target)}` };
  };
  spotting.current = (on) => (picking?.pulled && source ? (picking.sound ? sounds : forward)(on) : undefined);
  const backward = (on: Element): Spot | undefined => {
    const { target } = picking!.onto!, plus = on.closest(".add-macro button");
    if (plus) return { to: plus, say: `New macro → ${named(song, target)}` };
    const by = macroAt(song, on);
    if (!by || !offers(song, target, by.id)) return undefined;
    return { to: on.closest(".knob")!, say: linkOf(song, by.id, target) === undefined ? `${by.name} → ${named(song, target)}` : `Disconnect ${by.name} from ${named(song, target)}` };
  };
  /** The same for a box's sound: a device, a fast knob, or the level. */
  const sounds = (on: Element): Spot | undefined => {
    const { from, name, sound } = picking!, hit = sendAt(song, from, on);
    if (!hit) return undefined;
    if ("no" in hit) return { say: hit.no };
    if (!("into" in hit)) return undefined;
    const node = nodesOf(song).find((n) => n.id === hit.into);
    const to = on.closest(!node ? ".graph-end, .node" : hit.setting === undefined ? ".node" : ".knob") ?? on;
    const what = !node ? "Level" : hit.setting === undefined ? node.name : named(song, { box: node.id, setting: hit.setting });
    const { pulled } = picking!, device = nodesOf(song).find((n) => n.id === from);
    if (pulled && device && connected(song, device, hit)) return { to, say: "Already connected." };
    // Pulled to a device it changes the output, and to a knob it's added.
    return { to, say: `${(pulled ? hit.setting !== undefined : sound!.was === undefined) ? "Send: " : ""}${name} → ${what}` };
  };
  /** And for a track: what its name says. */
  const tracked = (on: Element): Spot | undefined => {
    const { from, name, track } = picking!, hit = trackHit(song, track!, from, on);
    if (!hit) return undefined;
    return "no" in hit ? { say: hit.no } : { to: hit.to, say: track === "move" ? `${name} → ${hit.name}` : `${name} sidechain: ${hit.name}` };
  };
  const asking = (): Asking | undefined => {
    if (!picking) return undefined;
    const shared = { key: String(picking.n), keys: picking.keys, done: picking.done, refused, onStop: stop };
    const { onto, from, name, stays } = picking;
    if (onto) {
      const macros = everyMacro(song).filter((m) => offers(song, onto.target, m.id)), inRack = macros.some((m) => rackOfKnob(song, m.id));
      const what = !macros.length ? "click + Macro" : inRack ? "click a macro or a rack knob" : "click a macro";
      return { ...shared, words: `Map ${name}: ${what}.`, more: macros.length ? "⇧-click for several." : undefined, at: backward, first: ".pinned .macro .knob[data-to] [role=slider], .add-macro button[data-to]", from: () => onto.on };
    }
    if (!source) return undefined;
    const f = CSS.escape(from);
    if (picking.track) {
      return { ...shared, words: `${picking.track === "move" ? "Move" : "Sidechain of"} ${name}: click a track.`, at: tracked, tracks: "all", cable: "track",
        from: () => document.querySelector(`[data-box-id="${f}"] > .node`) };
    }
    if (picking.sound) {
      // There's only one output, so changing it ends after one pick.
      const added = picking.sound.was === undefined;
      // In a Notes box, sound doesn't go to the level.
      const { mixer } = places(song, from);
      const words = picking.pulled ? `Output of ${name}: drop on a device${mixer ? ", Level" : ""} or a knob.` : `${added ? "Send from" : "Output of"} ${name}: click a device${mixer ? " or Level" : ""}.`;
      return { ...shared, words, more: added && !picking.pulled ? "⇧-click for several." : undefined, at: sounds, cable: "sound",
        from: () => document.querySelector(`[data-box-id="${f}"] .node`) };
    }
    return { ...shared, words: `Map ${name}: ${picking.pulled ? "drop on" : "click"} a knob.`, more: stays || picking.pulled ? undefined : "⇧-click for several.", at: forward, up: !!control, tracks: !!macro && !rack,
      from: () => document.querySelector(`.pinned [data-macro="${f}"] .face, [data-rack-knob="${f}"] .face`) ?? document.querySelector(`[data-box-id="${f}"] .node`) };
  };
  const asked = asking();
  const lit = asked && <AskBar asking={asked} />;
  return { connecting, ask: lit, menus };
}
