// What can be done with a box in a track's sound: one menu, for its row in Sound and for the Sound tab.
import { useLayoutEffect, useState, type RefObject } from "react";
import { failed, type MenuItem } from "../look/index.ts";
import { notYet, type Act, type Channel, type Node, type Song } from "./model.ts";
import type { Taking } from "./taking.tsx";

type Does = Parameters<Act["box"]>[2];

/** `control`: it moves a setting and no sound goes through it. `connect`: picks what it should move. `run`: asks for it,
 *  and sees to where the keyboard goes then. `send`: picks where its sound should go. `change`: picks what takes its place. `take`: which bars become a sample, and what asks how it should end. */
export function boxMenu(act: Act, n: Node, { control, open, connect, send, change, rename, run, take, across, racks }: { take: Taking; across: MenuItem[]; racks?: Racks; control?: boolean; open?: () => void; connect?: () => void; send?: () => void; change?: () => void; rename: () => void; run: (does: Does) => void }): MenuItem[] {
  const move = (name: string, does: "earlier" | "later", why: string): MenuItem => ({ name, cannot: n.order![does] ? undefined : n.order![does] === null ? "Two sounds join there." : why, onPress: () => run(does) });
  return [
    ...(racks ? [{ name: racks.picked ? "Deselect" : "Select", onPress: racks.pick }] : []),
    ...(connect ? [{ name: n.is === "macro" ? "Map to…" : "Connect…", onPress: connect }] : []),
    ...(send ? [{ name: "Add send…", onPress: send }] : []),
    ...(failed(n.state) ? [{ name: "Restart", cannot: notYet(act, "restart"), onPress: () => run("restart") }] : []),
    ...(open ? [{ name: "Open", keys: "↩", onPress: open }] : []), { name: "Rename", keys: "⌘R", onPress: rename },
    ...(change && n.is !== "macro" ? [{ name: "Replace…", onPress: change }] : []),
    { name: n.off ? "Switch on" : "Switch off", keys: "0", disabled: failed(n.state), onPress: () => run("switch") },
    { name: "Duplicate", keys: "⌘D", cannot: control ? "A copy would move nothing yet." : notYet(act, "duplicate"), onPress: () => run("duplicate") },
    ...(racks && act.group ? [{ name: "Group into rack", keys: "⌘G", cannot: racks.cannot, onPress: racks.group }] : []),
    ...(n.order ? [move("Move earlier", "earlier", "It’s first already."), move("Move later", "later", "It’s last already.")] : []),
    ...across,
    ...(control ? [] : [sampled(act, n, take)]),
    { name: "Remove", keys: "⌫", cannot: notYet(act, "remove"), onPress: () => run("remove") },
  ];
}

/** What a device's menu has for racks. `picked`: it's one of several that are selected, and `pick` adds or takes it. */
export interface Racks { picked: boolean; pick: () => void; group: () => void; cannot?: string }

/** Into a Notes box of its track, or out of the one it's in. Greyed where that can't be, with why. */
export function acrossBoxes(act: Act, song: Song, track: Channel, n: Node, run: (does: Does) => void): MenuItem[] {
  const is = act.boxIs?.(n.id), module = song.modules?.find((m) => m.id === is?.is);
  if (!module) return [];
  const item = (name: string, does: Does, cannot?: string): MenuItem => ({ name, cannot, onPress: () => run(does) });
  const box = track.nodes.find((x) => x.id === is!.inside);
  if (box) return [item(`Move out of ${box.name}`, "out", !module.notes ? undefined : module.kind === "source" ? "It plays the notes, so it stays in a Notes box." : "It follows the notes, so it stays with them.")];
  return track.nodes.filter((x) => x.holds && !x.inside).map((x) => item(`Move into ${x.name}`, `into ${x.id}`, module.once ? `${n.name} works on the whole track, so not in a Notes box.` : undefined));
}

/** What comes out of the box becomes a sample. In a Notes box it plays once for each note, so there's no one sound to take. */
function sampled(act: Act, n: Node, take: Taking): MenuItem {
  const why = n.inside ? "It plays inside a Notes box. Bounce that box to a sample." : n.loose ? "It isn’t joined up, so nothing is heard from it." : "why" in take.bars ? take.bars.why : undefined;
  return { name: "Bounce to sample…", cannot: notYet(act, "sample") ?? why, onPress: () => take.ask(n.id) };
}

/** Asks for what a menu says, and then the keyboard goes where it should: to the copy, to the box before one that was removed,
 *  or back to the one that was moved. Each box in `within` has `data-box-id`. It stays put if the person has gone elsewhere. */
export function useBoxActs(act: Act, track: string, within: RefObject<HTMLElement | null>) {
  const [want, set] = useState<{ ids: string[] }>();
  useLayoutEffect(() => {
    const e = within.current, on = document.activeElement;
    if (!want || !e || (on && on !== document.body && !e.contains(on))) return;
    for (const id of want.ids) {
      const box = e.querySelector<HTMLElement>(`[data-box-id="${id}"]`);
      if (!box) continue;
      box.querySelector<HTMLElement>("[data-item]")?.focus();
      return;
    }
  }, [want]);
  /** `does`: what's in a box's menu, or in a rack's with "rack " before it. */
  return (box: string, does: Does | "rack duplicate" | "rack remove" | "rack ungroup") => {
    const all = [...(within.current?.querySelectorAll<HTMLElement>("[data-box-id]") ?? [])].map((x) => x.dataset.boxId!), at = all.indexOf(box);
    const asked = does === "rack duplicate" ? act.rack?.(box, "duplicate") : does === "rack remove" ? act.rack?.(box, "remove") : does === "rack ungroup" ? act.rack?.(box, "ungroup") : act.box(track, box, does);
    void Promise.resolve(asked).then((copy) => {
      if (does === "remove" || does === "rack remove") set({ ids: [...all.slice(0, at).reverse(), ...all.slice(at + 1)] });
      else if ((does === "duplicate" || does === "rack duplicate" || does === "rack ungroup") && copy) set({ ids: [copy] });
      else if (does !== "switch" && does !== "restart") set({ ids: [box] });
    });
  };
}
