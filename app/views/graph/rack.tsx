// A rack in a graph: a frame with its name, its knobs and its devices, and folded one box with its knobs and the names of
// what's inside. Whether it's open isn't in the song: each window keeps it, as it does with open panels.
import type { ReactNode } from "react";
import { Icon, Knob, Mark, Rename, failed, trackVars, useMenu, type MenuItem, type Waiting } from "../../look/index.ts";
import { useConnects } from "../connecting.tsx";
import { useKept, type Kept } from "../kept.ts";
import { typing, wayBack, type Act, type Node, type Rack, type RackDoes, type Song } from "../model.ts";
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

/** A rack's menu. `fold`: nothing where a rack has no frame to open, as in the whole song. */
export function rackMenu(rack: Rack, rename: () => void, run: (does: RackDoes) => void, fold?: { open: boolean; to: (open: boolean) => void }): MenuItem[] {
  return [
    ...(fold ? [{ name: fold.open ? "Fold" : "Open", keys: "↩", onPress: () => fold.to(!fold.open) }] : []),
    { name: "Rename", keys: "⌘R", onPress: rename },
    { name: rack.off ? "Switch on" : "Switch off", keys: "0", onPress: () => run("switch") },
    { name: "Duplicate", keys: "⌘D", onPress: () => run("duplicate") },
    { name: "Ungroup", onPress: () => run("ungroup") },
    { name: "Remove", keys: "⌫", onPress: () => run("remove") },
  ];
}

/** A rack's own knobs. They turn as any macro does. */
export function RackKnobs({ rack, song, act }: { rack: Rack; song: Song; act: Act }) {
  const connects = useConnects();
  return (<>
    {rack.knobs.map((m) => (
      <Knob key={m.id} size="small" name={m.name} value={m.value} at={m.at} says={m.says} mover={m.mover} coming={m.coming} live={m.live} text={m.text} movedBy={m.movedBy} changed={song.justSet?.get(`${m.id} value`)} ramp={m.ramp} start={0}
        back={wayBack(act, m.back)} onTurn={(v) => act.macro(m.id, v)} onType={typing(m.read, (v, exact) => act.macro(m.id, v, exact))}
        // What it moves is a later thing to change here.
        menu={connects.menu({ box: m.id, setting: "value" }).filter((item) => item.name !== "Map to macro…" && item.name !== "Mappings")} />
    ))}
  </>);
}

export interface Waits { id: string; name: string; who: Waiting }

/** `far`: from 60 %, where devices are only names. */
export function RackFrame({ far, rack, open, onFold, onSwitch, selected, state, bad, coming, waits, names, menu: items, onPress, renaming, onRename, track, knobs, children }: {
  far?: boolean; rack: Rack; open: boolean; onFold: (open: boolean) => void; onSwitch: () => void; selected: boolean; state?: string; bad?: boolean; coming?: boolean;
  waits: readonly Waits[]; names: readonly string[]; menu: MenuItem[]; onPress: () => void; renaming: boolean; onRename: (name: string | undefined) => void | Promise<string | void> | string; track?: number; knobs: ReactNode; children?: ReactNode;
}) {
  const { props, menu } = useMenu(rack.name, items);
  const inside = names.length ? names.join(", ") : "Nothing in it";
  return (<>
    <section className={"rack " + (open ? "open" : "folded node") + (selected ? " selected" : "") + (bad ? " failed" : "") + (coming ? " coming" : "")} aria-label={`${rack.name}, rack`}
      data-box-id={rack.id} data-rack {...(!open && { "data-part": "chain" })} style={track === undefined ? undefined : trackVars(track)}>
      <header>
        {renaming ? <Rename label={`Name of ${rack.name}`} name={rack.name} onDone={onRename} /> : (
          <button type="button" className="rack-name" data-item aria-pressed={selected} onClick={onPress} onDoubleClick={() => onFold(!open)} {...props}
            aria-label={[rack.name, "rack", state, !open && `with ${inside}`].filter(Boolean).join(", ")}>
            <Icon name="rack" /><b>{rack.name}</b>
          </button>
        )}
        {(bad || far) && state && <span className="state">{state}</span>}
        <button type="button" className="rack-fold" aria-expanded={open} aria-label={`${open ? "Fold" : "Open"} ${rack.name}`} title={open ? "Fold" : "Open"} onClick={() => onFold(!open)}><Icon name={open ? "down" : "right"} /></button>
        {!far && <button type="button" className="rack-switch" aria-pressed={!rack.off} aria-label={`${rack.name} on`} onClick={onSwitch}>{rack.off ? "Off" : "On"}</button>}
      </header>
      {!far && rack.knobs.length > 0 && <div className="knobs">{knobs}</div>}
      {!far && !open && <p className="rack-inside">{inside}</p>}
      {waits.map((w) => <p key={w.id} className="rack-waits"><Mark who={w.who.who} />{`${w.name}: ${w.who.text}`}</p>)}
      {open && <div className="rack-row">{children}</div>}
    </section>
    {menu}
  </>);
}
