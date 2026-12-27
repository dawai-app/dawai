// The row under the top bar: a knob for each of the song's macros. It opens and shuts from "Pinned", and `K` goes there.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, Knob, Popover, off as switchedOff } from "../../look/index.ts";
import { useConnects, type ShowLink } from "../connecting.tsx";
import { Moves } from "./moves.tsx";
import { closes, channels, typing, wayBack, type Act, type NewMacro, type Song } from "../model.ts";

/** `knobs`: each macro's place, for the cables in Sound. `added`: a macro was just made elsewhere, so its name is ready to
 *  type. `shows`: the list to open. Each is said once, so `onAdded` and `onShown` take them away. */
export function Pinned({ song, act, knobs, added, onAdded, shows, onShown, off }: { song: Song; act: Act; knobs: (id: string, element: HTMLElement | null) => void; added?: NewMacro; onAdded: () => void; shows?: ShowLink; onShown: () => void; off?: boolean }) {
  const [renaming, rename] = useState<{ id: string; group?: string }>();
  const connects = useConnects(), pins = useRef<HTMLDivElement>(null);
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
  const remove = (id: string) => {
    const at = song.macros.findIndex((m) => m.id === id), m = song.macros[at]!;
    next.current = { gone: id, to: (song.macros[at + 1] ?? song.macros[at - 1])?.id };
    void act.removeMacro(id, m.name, m.links.length);
  };
  // The list opens once the new row is in the song. It's asked for once.
  useEffect(() => {
    if (!shows || !song.macros.find((m) => m.id === shows.macro)?.links.some((l) => l.id === shows.link)) return;
    const button = one(shows.macro, "[popovertarget]");
    if (button && !document.getElementById(button.getAttribute("popovertarget")!)?.matches(":popover-open")) button.click();
  }, [shows, song.macros]);
  return (
    <section className="pinned" aria-label="Pinned" {...switchedOff(off)}>
      <div className="pins" ref={pins}>
        {song.macros.map((m) => {
          const moves = m.links.length ? `${m.links.length} ${m.links.length === 1 ? "mapping" : "mappings"}` : "Not mapped";
          // What moves it is in the same list as what it moves.
          const rest = connects.menu({ box: m.id, setting: "value" }).filter((item) => item.name !== "Mappings");
          return (
            <div key={m.id} className="macro" data-macro={m.id} ref={(e) => knobs(m.id, e)}>
              <Knob name={m.name} size="row" value={m.value} at={m.at} says={m.says} mover={m.mover} coming={m.coming} live={m.live} text={m.text} movedBy={m.movedBy} changed={song.justSet?.get(`${m.id} value`)} ramp={m.ramp} start={0} onTurn={(v) => act.macro(m.id, v)} onType={typing(m.read, (v, exact) => act.macro(m.id, v, exact))}
                back={wayBack(act, m.back)} pick={connects.picking !== undefined && connects.picking !== m.id ? (connects.takes(m.id) ? "can" : "cannot") : undefined}
                onRename={renaming?.id === m.id ? (name) => closes(name && name !== m.name ? act.renameMacro(m.id, name, renaming.group) : undefined, () => rename(undefined)) : undefined}
                menu={[{ name: "Rename", keys: "⌘R", onPress: () => rename({ id: m.id }) }, ...rest, { name: "Mappings", onPress: () => one(m.id, "[popovertarget]")!.click() }, { name: "Remove", onPress: () => remove(m.id) }]}
                naming={
                  <Popover kind="quiet" small button={m.name} hint={`${moves}: ${m.name}`} label={`Mappings of ${m.name}`}>
                    <Moves source={m} movers={[...song.macros, ...channels(song).flatMap((t) => t.controls)]} act={act} first={shows?.macro === m.id ? shows : undefined} onPick={() => connects.start(m.id)} onDelete={() => remove(m.id)}
                      onOpen={(open) => { opened.current = open ? { id: m.id, name: m.name } : undefined; if (!open && shows?.macro === m.id) onShown(); }} />
                  </Popover>
                } />
            </div>
          );
        })}
        {!song.macros.length && <p className="none">Nothing pinned.</p>}
      </div>
      <span className="add-macro"><Button small label="Add a macro" onPress={() => void Promise.resolve(act.addMacro()).then((made) => { if (made) rename(made); })}>+ Macro</Button></span>
    </section>
  );
}
