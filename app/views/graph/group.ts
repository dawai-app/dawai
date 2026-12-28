// Selecting devices of a track's graph and making a rack of them: Shift-click, "Select" in a device's menu, and Cmd G.
import { useEffect, useRef, useState, type MouseEvent, type RefObject } from "react";
import type { Racks } from "../boxmenu.ts";
import type { Act, Channel, Node } from "../model.ts";

const NONE: readonly string[] = [];
/** A device's name, which is what's clicked to select it. */
const NAME = "[data-box-id][data-part] > .node > [data-item]";

/** `chosen`: the one that's chosen by itself, which a first Shift-click adds to. `made`: there's a new rack. */
export function useGrouping(act: Act, track: Channel, chosen: string | undefined, within: RefObject<HTMLElement | null>, made: (rack: string) => void) {
  const all: readonly Node[] = [...track.nodes, ...track.controls], [some, pick] = useState(NONE);
  // Those that are still here, and in no rack since.
  const picked = some.filter((id) => all.some((n) => n.id === id));
  // One that's chosen by itself, and can be seen to be: a device in a rack may be folded away.
  const alone = all.some((n) => n.id === chosen && n.rack === undefined) ? [chosen!] : [];
  const toggle = (id: string) => pick(picked.includes(id) ? picked.filter((x) => x !== id) : [...new Set([...(picked.length ? picked : alone), id])]);
  /** What "Group into rack" takes. */
  const targets = picked.length ? picked : alone;
  const group = (ids = targets) => {
    if (!act.group) return;
    // A rack takes a Notes box whole.
    const whole = [...new Set(ids.map((id) => all.find((n) => n.id === id)?.inside ?? id))];
    void Promise.resolve(act.group(whole)).then((rack) => { if (rack) { pick(NONE); made(rack); } });
  };
  const latest = useRef({ group, picked, targets });
  latest.current = { group, picked, targets };
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const on = e.target as Element;
      if (e.key.toLowerCase() === "g" && (e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey) {
        if (e.defaultPrevented || on.matches("input, textarea, select")) return;
        e.preventDefault(); // a browser looks for the next match with it
        // Once: the menu of the device that has the keyboard shows these keys too, and would ask again.
        e.stopPropagation();
        const here = on.closest<HTMLElement>(NAME)?.closest<HTMLElement>("[data-box-id]")?.dataset.boxId;
        if (!e.repeat) latest.current.group(latest.current.picked.length || !here ? latest.current.targets : [here]);
      } else if (e.key === "Escape" && latest.current.picked.length && !on.matches("input, textarea") && !document.querySelector("[role=menu]:popover-open")) {
        // Before what's behind, such as the panel below, would shut.
        e.preventDefault();
        e.stopPropagation();
        pick(NONE);
      }
    };
    // A click anywhere else lets all go.
    const click = (e: Event) => {
      const on = e.target as Element;
      if (!(within.current?.contains(on) && on.closest(NAME)) && !on.closest("[role=menu], [data-groups]")) pick(NONE);
    };
    addEventListener("keydown", key, true);
    addEventListener("click", click, true);
    return () => { removeEventListener("keydown", key, true); removeEventListener("click", click, true); };
  }, []);
  return {
    picked,
    targets,
    group,
    /** On what holds the devices: a Shift-click on a name selects, and any other press goes on as ever. */
    click: (e: MouseEvent) => {
      const name = (e.target as Element).closest(NAME), id = name?.closest<HTMLElement>("[data-box-id]")?.dataset.boxId;
      if (id === undefined) return;
      if (!e.shiftKey) return pick(NONE);
      e.preventDefault();
      e.stopPropagation();
      toggle(id);
    },
    /** What a device's menu has for racks. */
    of: (n: Node): Racks => ({
      picked: picked.includes(n.id),
      pick: () => toggle(n.id),
      group: () => group(picked.includes(n.id) ? picked : [n.id]),
      cannot: n.rack !== undefined ? "It’s in a rack already." : undefined,
    }),
  };
}
