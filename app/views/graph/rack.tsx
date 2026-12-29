// A rack in a graph: a frame with its name, its knobs and its devices, and folded one box with its knobs and the names of
// what's inside. Whether it's open isn't in the song: each window keeps it, as it does with open panels.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Button, Icon, Knob, Mark, Rename, failed, trackVars, useMenu, type MenuItem, type Point, type Waiting } from "../../look/index.ts";
import { useConnects } from "../connecting.tsx";
import { Ring } from "../pulling.tsx";
import { moves } from "./cuts.tsx";
import { useKept, type Kept } from "../kept.ts";
import { closes, typing, wayBack, type Act, type Node, type Rack, type RackDoes, type Song } from "../model.ts";
import "./rack.css";

/** Which racks of a track are open. They start folded. */
export function useOpenRacks(kept: Kept) {
  const [open, set] = useKept<Readonly<Record<string, boolean>>>(kept, "racks", NONE);
  return { open: (rack: string) => !!open[rack], fold: (rack: string, to: boolean) => set({ ...open, [rack]: to }) };
}
const NONE: Readonly<Record<string, boolean>> = {};

/** What a rack says of itself: that a device in it has failed, also while it's open. Folded, it also says what else is wrong
 *  inside, as that can't be seen then. */
export function rackState(rack: Rack, inside: readonly Node[], open: boolean): { state?: string; bad?: boolean } {
  const broke = inside.find((n) => /fail/i.test(n.state ?? "")) ?? (open ? undefined : inside.find((n) => n.lack?.wrong || failed(n.state)));
  if (broke) return { state: broke.state, bad: true };
  return rack.off ? { state: "Off" } : {};
}

/** "+ Knob": a new knob in a rack, and picking what it moves, which stays on for more. `add` opens the rack. */
export function useAddKnob(song: Song, act: Act, open: (rack: string) => void) {
  const connects = useConnects(), [added, set] = useState<string>();
  // Picking starts once the knob is in the song.
  useEffect(() => {
    if (!added || !song.racks?.some((r) => r.knobs.some((k) => k.id === added))) return;
    set(undefined);
    connects.start(added, true);
  }, [added, song.racks]);
  return (rack: string) => { open(rack); void Promise.resolve(act.addKnob(rack)).then((id) => { if (id) set(id); }); };
}

/** While one of its knobs is picked for, a rack is open, and the keyboard goes to the first thing that can be picked. */
export function usePickingRack(racks: readonly Rack[], open: (rack: string) => boolean, fold: (rack: string, to: boolean) => void) {
  const { picking } = useConnects(), rack = racks.find((r) => r.knobs.some((k) => k.id === picking)), is = !!rack && open(rack.id), went = useRef<string>(undefined);
  useEffect(() => { if (rack && !is) fold(rack.id, true); }, [picking]);
  useEffect(() => {
    if (!rack) went.current = undefined;
    if (!rack || !is || went.current === picking) return;
    went.current = picking;
    document.querySelector<HTMLElement>(`section[data-box-id="${CSS.escape(rack.id)}"] .rack-row .knob[data-pick="can"] [role=slider]`)?.focus();
  }, [picking, is]);
}

/** A cable from each knob of an open rack to each thing it moves, from under the knobs to the top of the device. One to a
 *  control, which stands lower, goes round by the left of its column. `within`: what the points are measured from. */
export function knobCables(within: HTMLElement, rack: Rack, devices: readonly Node[]) {
  const frame = within.querySelector<HTMLElement>(`section[data-rack].open[data-box-id="${CSS.escape(rack.id)}"]`), row = frame?.querySelector(".rack-row");
  if (!frame || !row) return [];
  const home = within.getBoundingClientRect(), under = frame.querySelector(".knobs")?.getBoundingClientRect(), top = row.getBoundingClientRect().top;
  return rack.knobs.flatMap((k) => {
    const knob = frame.querySelector(`[data-rack-knob="${CSS.escape(k.id)}"] .face`)?.getBoundingClientRect();
    if (!knob || !under) return [];
    return k.links.flatMap((l) => {
      if (l.to === undefined) return [];
      const node = row.querySelector<HTMLElement>(`[data-part][data-box-id="${CSS.escape(l.to)}"] .node`);
      if (!node) return [];
      // It comes in above the knob that's moved.
      const device = devices.find((n) => n.id === l.to), name = device?.settings.find((s) => s.id === l.setting)?.name;
      const box = node.getBoundingClientRect(), setting = name === undefined ? undefined : node.querySelector(`.knob .face[aria-label="${CSS.escape(name)}"]`)?.getBoundingClientRect();
      const x = (r: DOMRect) => r.left + r.width / 2 - home.left, from: Point = { x: x(knob), y: under.bottom - home.top }, to: Point = { x: x(setting ?? box), y: box.top - home.top };
      const bus = from.y + 6, low = box.top > top + 24, side = box.left - home.left - 8;
      const by = low ? [{ x: from.x, y: bus }, { x: side, y: bus }, { x: side, y: to.y - 10 }, { x: to.x, y: to.y - 10 }] : [{ x: from.x, y: bus }, { x: to.x, y: bus }];
      return [{ kind: "control" as const, from, by, to, ...(device && { cut: moves(k.name, device.name, [{ link: l.id, setting: name ?? device.name }]) }) }];
    });
  });
}

/** A rack's menu. `fold`: nothing where a rack has no frame to open, as in the whole song. */
export function rackMenu(rack: Rack, rename: () => void, run: (does: RackDoes) => void, fold?: { open: boolean; to: (open: boolean) => void; addKnob: () => void }, save?: () => void): MenuItem[] {
  return [
    ...(fold ? [{ name: fold.open ? "Fold" : "Open", keys: "↩", onPress: () => fold.to(!fold.open) }, { name: "Add a knob", onPress: fold.addKnob }] : []),
    { name: "Rename", keys: "⌘R", onPress: rename },
    { name: rack.off ? "Switch on" : "Switch off", keys: "0", onPress: () => run("switch") },
    { name: "Duplicate", keys: "⌘D", onPress: () => run("duplicate") },
    ...(save ? [{ name: "Save to browser", onPress: save }] : []),
    { name: "Ungroup", onPress: () => run("ungroup") },
    { name: "Remove", keys: "⌫", onPress: () => run("remove") },
  ];
}

/** A rack's own knobs. They turn as any macro does. */
export function RackKnobs({ rack, song, act }: { rack: Rack; song: Song; act: Act }) {
  const connects = useConnects(), [renaming, rename] = useState<string>(), home = useRef<HTMLSpanElement>(null);
  const pinned = (id: string) => song.macros.some((m) => m.id === id);
  // After Remove the keyboard goes to the next knob, or else the one before, or "+ Knob".
  const next = useRef<{ gone: string; to?: string }>(undefined);
  useLayoutEffect(() => {
    const was = next.current;
    if (!was || rack.knobs.some((k) => k.id === was.gone)) return;
    next.current = undefined;
    const all = home.current?.closest(".knobs");
    all?.querySelector<HTMLElement>(was.to ? `[data-rack-knob="${CSS.escape(was.to)}"] [role=slider]` : ".add-knob button")?.focus();
  }, [rack.knobs]);
  return (<>
    <span ref={home} hidden />
    {rack.knobs.map((m, i) => (
      <span key={m.id} className="rack-knob" data-rack-knob={m.id}>
        <Knob size="small" select={`knob:${m.id} value`} name={m.name} value={m.value} round={m.round} at={m.at} cabled={m.cabled} says={m.says} mover={m.mover} coming={m.coming} live={m.live} text={m.text} movedBy={m.movedBy} changed={song.justSet?.get(`${m.id} value`)} ramp={m.ramp} start={0}
          back={wayBack(act, m.back)} onTurn={(v) => act.macro(m.id, v)} onType={typing(m.read, (v, exact) => act.macro(m.id, v, exact))}
          pick={connects.picking !== undefined && connects.picking !== m.id ? "cannot" : undefined}
          onRename={renaming === m.id ? (name) => closes(name && name !== m.name ? act.renameMacro(m.id, name) : undefined, () => rename(undefined)) : undefined}
          menu={[
            pinned(m.id) ? { name: "Unpin", onPress: () => void act.pin?.(m.id, false) } : { name: "Pin", onPress: () => void act.pin?.(m.id, true) },
            { name: "Map to…", onPress: () => connects.start(m.id) },
            { name: "Rename", keys: "⌘R", onPress: () => rename(m.id) },
            ...connects.disconnect(m.links.map((l) => ({ link: l.id, name: l.says }))),
            ...connects.menu({ box: m.id, setting: "value" }).filter((item) => !["Map to macro…", "Mappings", "Disconnect"].includes(item.name)),
            { name: "Remove", onPress: () => { next.current = { gone: m.id, to: (rack.knobs[i + 1] ?? rack.knobs[i - 1])?.id }; void act.removeMacro(m.id, m.name, m.links.length); } },
          ]} />
        <Ring from={m.id} below />
      </span>
    ))}
  </>);
}

export interface Waits { id: string; name: string; who: Waiting }

/** `far`: from 60 %, where devices are only names. */
export function RackFrame({ far, rack, open, onFold, onSwitch, selected, state, bad, coming, waits, names, menu: items, onPress, renaming, onRename, track, knobs, onAddKnob, children }: {
  far?: boolean; rack: Rack; open: boolean; onFold: (open: boolean) => void; onSwitch: () => void; selected: boolean; state?: string; bad?: boolean; coming?: boolean;
  waits: readonly Waits[]; names: readonly string[]; menu: MenuItem[]; onPress: () => void; renaming: boolean; onRename: (name: string | undefined) => void | Promise<string | void> | string; track?: number; knobs: ReactNode; onAddKnob: () => void; children?: ReactNode;
}) {
  const { props, menu } = useMenu(rack.name, items);
  const inside = names.length ? names.join(", ") : "Nothing in it";
  return (<>
    <section className={"rack " + (open ? "open" : "folded node") + (rack.off ? " off" : "") + (selected ? " selected" : "") + (bad ? " failed" : "") + (coming ? " coming" : "")} aria-label={`${rack.name}, rack`}
      data-box-id={rack.id} data-rack {...(!open && { "data-part": "chain" })} style={track === undefined ? undefined : trackVars(track)}>
      <header>
        {renaming ? <Rename label={`Name of ${rack.name}`} name={rack.name} onDone={onRename} /> : (
          <button type="button" className="rack-name" data-item aria-pressed={selected} onClick={onPress} onDoubleClick={() => onFold(!open)} data-hint={far ? `${rack.name}, Rack` : undefined} {...props}
            aria-label={[rack.name, "rack", state, !open && `with ${inside}`].filter(Boolean).join(", ")}>
            <Icon name="rack" /><b>{rack.name}</b><span className="is-a">Rack</span>
          </button>
        )}
        {(bad || far) && state && <span className="state">{state}</span>}
        <button type="button" className="rack-fold" aria-expanded={open} aria-label={`${open ? "Fold" : "Open"} ${rack.name}`} onClick={() => onFold(!open)}><Icon name={open ? "down" : "right"} /></button>
        {!far && <button type="button" className="rack-switch" aria-pressed={!rack.off} aria-label={`${rack.name} on`} onClick={onSwitch}>{rack.off ? "Off" : "On"}</button>}
      </header>
      {!far && (open || rack.knobs.length > 0) && <div className="knobs">{knobs}{open && <span className="add-knob"><Button small label="Add a knob" onPress={onAddKnob}>+ Knob</Button></span>}</div>}
      {!far && !open && <p className="rack-inside">{inside}</p>}
      {waits.map((w) => <p key={w.id} className="rack-waits"><Mark who={w.who.who} />{`${w.name}: ${w.who.text}`}</p>)}
      {open && <div className="rack-row">{children}</div>}
    </section>
    {menu}
  </>);
}
