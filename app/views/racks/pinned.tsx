// The row under the top bar: a knob for each of the song's macros, and each rack's knob that's pinned, in its track's
// colour. It opens and shuts from "Pinned", and `K` goes there.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, Knob, Popover, off as switchedOff, trackVars, useSeveral } from "../../look/index.ts";
import { useConnects, type ShowLink } from "../connecting.tsx";
import { Moves } from "./moves.tsx";
import { closes, channels, typing, wayBack, type Act, type NewMacro, type Song } from "../model.ts";

/** `knobs`: each macro's place, for the cables in Sound. `added`: a macro was just made elsewhere, so its name is ready to
 *  type. `shows`: the list to open. Each is said once, so `onAdded` and `onShown` take them away. */
export function Pinned({ song, act, knobs, added, onAdded, shows, onShown, onRack, off }: { onRack: (track: string, rack: string) => void; song: Song; act: Act; knobs: (id: string, element: HTMLElement | null) => void; added?: NewMacro; onAdded: () => void; shows?: ShowLink; onShown: () => void; off?: boolean }) {
  const [renaming, rename] = useState<{ id: string; group?: string }>();
  const connects = useConnects(), several = useSeveral(), pins = useRef<HTMLDivElement>(null);
  useEffect(() => { if (added) { rename(added); onAdded(); } }, [added]);
  const one = (id: string, what: string) => pins.current!.querySelector<HTMLElement>(`[data-macro="${CSS.escape(id)}"] ${what}`);
  // A macro whose list is open and that someone else removes is told of. After Delete the keyboard goes to the next one.
  const opened = useRef<{ id: string; name: string }>(undefined), next = useRef<{ gone: string; to?: string }>(undefined);
  useLayoutEffect(() => {
    const open = opened.current, there = open && song.macros.find((m) => m.id === open.id);
    if (there) open.name = there.name;
    else if (open) { opened.current = undefined; act.lostMacro(open.id, open.name); }
    const was = next.current;
    if (!was || song.macros.some((m) => m.id === was.gone)) return;
    next.current = undefined;
    (was.to ? one(was.to, "[role=slider]") : pins.current!.parentElement!.querySelector<HTMLElement>(".add-macro button"))?.focus();
  }, [song.macros]);
  /** A rack's knob only leaves this row. A macro of the song is gone. */
  const remove = (id: string) => {
    const at = song.macros.findIndex((m) => m.id === id), m = song.macros[at]!;
    next.current = { gone: id, to: (song.macros[at + 1] ?? song.macros[at - 1])?.id };
    if (rackOf(id)) void act.pin?.(id, false);
    else void act.removeMacro(id, m.name, m.links.length);
  };
  const rackOf = (id: string) => song.racks?.find((r) => r.knobs.some((k) => k.id === id));
  // The list opens once the new row is in the song. It's asked for once.
  const showed = useRef(0);
  useEffect(() => {
    if (!shows || showed.current === shows.n || !song.macros.find((m) => m.id === shows.macro)?.links.some((l) => l.id === shows.link)) return;
    showed.current = shows.n;
    const button = one(shows.macro, "[popovertarget]");
    if (button && !document.getElementById(button.getAttribute("popovertarget")!)?.matches(":popover-open")) button.click();
  }, [shows, song.macros]);
  return (
    <section className="pinned" aria-label="Pinned" {...switchedOff(off)}>
      <div className="pins" ref={pins}>
        {song.macros.map((m) => {
          const moves = m.links.length ? `${m.links.length} ${m.links.length === 1 ? "mapping" : "mappings"}` : "Not mapped";
          // What moves it is in the same list as what it moves.
          const rack = rackOf(m.id), track = rack && (song.tracks.find((t) => t.id === rack.track) ?? song.master);
          const rest = connects.menu({ box: m.id, setting: "value" }).filter((item) => item.name !== "Mappings" && !(rack && (item.name === "Map to macro…" || item.name === "Disconnect")));
          const show = () => onRack(rack!.track, rack!.id);
          const rename_ = { name: "Rename", keys: "⌘R", onPress: () => rename({ id: m.id }) };
          const mappings = { name: "Mappings", onPress: () => one(m.id, "[popovertarget]")!.click() };
          // One of several that are selected takes all of them off the row.
          const all = several.keys.includes(`knob:${m.id} value`) && several.keys.length > 1 ? several.store!.about(several.keys) : undefined;
          const takes = all?.remove && { name: `Remove ${several.keys.length}`, onPress: all.remove };
          const menu = rack
            ? [takes ?? { name: "Unpin", onPress: () => remove(m.id) }, { name: "Show its rack", onPress: show }, rename_, ...rest, mappings]
            : [rename_, ...rest, mappings, takes ?? { name: "Remove", onPress: () => remove(m.id) }];
          return (
            <div key={m.id} className={rack ? "macro racked" : "macro"} data-macro={m.id} ref={(e) => knobs(m.id, e)}
              {...(rack && { role: "group", "aria-label": `${m.name}, ${rack.name} on ${track!.name}` })}
              style={track?.colour === undefined ? undefined : trackVars(track.colour)}>
              <Knob select={`knob:${m.id} value`} name={m.name} size="row" value={m.value} round={m.round} at={m.at} cabled={m.cabled} says={m.says} mover={m.mover} coming={m.coming} live={m.live} text={m.text} movedBy={m.movedBy} changed={song.justSet?.get(`${m.id} value`)} ramp={m.ramp} start={0} onTurn={(v) => act.macro(m.id, v)} onType={typing(m.read, (v, exact) => act.macro(m.id, v, exact))}
                back={wayBack(act, m.back)} pick={connects.picking !== undefined && connects.picking !== m.id ? (!rack && connects.takes(m.id) ? "can" : "cannot") : undefined}
                onRename={renaming?.id === m.id ? (name) => closes(name && name !== m.name ? act.renameMacro(m.id, name, renaming.group) : undefined, () => rename(undefined)) : undefined}
                menu={menu}
                naming={
                  <Popover kind="quiet" small button={m.name} hint={`${moves}: ${m.name}`} label={`Mappings of ${m.name}`}>
                    <Moves source={m} movers={[...song.macros, ...channels(song).flatMap((t) => t.controls)]} act={act} first={shows?.macro === m.id ? shows : undefined} onPick={() => connects.start(m.id)} onDelete={() => remove(m.id)}
                      {...(rack && { takes: "Unpin", also: <Button small onPress={() => { one(m.id, "[popovertarget]")!.click(); show(); }}>Show its rack</Button> })}
                      onOpen={(open) => { opened.current = open ? { id: m.id, name: m.name } : undefined; if (!open && shows?.macro === m.id) onShown(); }} />
                  </Popover>
                } />
            </div>
          );
        })}
        {!song.macros.length && <p className="none">Nothing pinned. Right-click a rack’s knob to pin it.</p>}
      </div>
      <span className="add-macro"><Button small label="Add a macro" onPress={() => void Promise.resolve(act.addMacro()).then((made) => { if (made) rename(made); })}>+ Macro</Button></span>
    </section>
  );
}
