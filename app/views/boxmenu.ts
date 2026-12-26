// What can be done with a box in a track's sound: one menu, for its row in Sound and for the Sound tab.
import { useLayoutEffect, useState, type RefObject } from "react";
import { failed, type MenuItem } from "../look/index.ts";
import { useSelectedBars } from "./buttons.tsx";
import { notYet, type Act, type Channel, type Node, type Song } from "./model.ts";
import { barsToTake, type ToTake } from "./totake.ts";

type Does = Parameters<Act["box"]>[2];

/** `control`: it moves a setting and no sound goes through it. `connect`: picks what it should move. `run`: asks for it,
 *  and sees to where the keyboard goes then. `send`: picks where its sound should go. `change`: picks what takes its place. `take`: which bars become a sample. */
export function boxMenu(act: Act, n: Node, { control, open, connect, send, change, rename, run, take, across }: { take: ToTake; across: MenuItem[]; control?: boolean; open?: () => void; connect?: () => void; send?: () => void; change?: () => void; rename: () => void; run: (does: Does) => void }): MenuItem[] {
  const move = (name: string, does: "earlier" | "later", why: string): MenuItem => ({ name, cannot: n.order![does] ? undefined : n.order![does] === null ? "Two sounds join there." : why, onPress: () => run(does) });
  return [
    ...(connect ? [{ name: "Connect to…", onPress: connect }] : []),
    ...(send ? [{ name: "Send it to…", onPress: send }] : []),
    ...(failed(n.state) ? [{ name: "Start it again", cannot: notYet(act, "restart"), onPress: () => run("restart") }] : []),
    ...(open ? [{ name: "Open", keys: "↩", onPress: open }] : []), { name: "Rename", keys: "⌘R", onPress: rename },
    ...(change ? [{ name: "Change to…", onPress: change }] : []),
    { name: n.off ? "Switch on" : "Switch off", keys: "0", disabled: failed(n.state), onPress: () => run("switch") },
    { name: "Duplicate", keys: "⌘D", cannot: control ? "A copy would move nothing yet." : notYet(act, "duplicate"), onPress: () => run("duplicate") },
    ...(n.order ? [move("Move earlier", "earlier", "It’s first already."), move("Move later", "later", "It’s last already.")] : []),
    ...across,
    ...(control ? [] : [sampled(act, n, take)]),
    { name: "Remove", keys: "⌫", cannot: notYet(act, "remove"), onPress: () => run("remove") },
  ];
}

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
function sampled(act: Act, n: Node, take: ToTake): MenuItem {
  const why = n.inside ? "It plays inside a Notes box. Turn that box into a sample." : n.loose ? "It isn’t joined up, so nothing is heard from it." : "why" in take ? take.why : undefined;
  return { name: "Turn into a sample", cannot: notYet(act, "sample") ?? why, onPress: () => { if ("from" in take) act.sample(n.id, take.from, take.to); } };
}

/** Which bars of a box become a sample: the selected ones, or else the loop. */
export const useToTake = (song: Song, track: string) => barsToTake(song, useSelectedBars(track));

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
      // One that has no room is in “3 more”.
      (box.inert ? e.querySelector<HTMLElement>(":scope > [data-nodes] button") : box.querySelector<HTMLElement>("[data-item]"))?.focus();
      return;
    }
  }, [want]);
  return (box: string, does: Does) => {
    const all = [...(within.current?.querySelectorAll<HTMLElement>("[data-box-id]") ?? [])].map((x) => x.dataset.boxId!), at = all.indexOf(box);
    void Promise.resolve(act.box(track, box, does)).then((copy) => {
      if (does === "remove") set({ ids: [...all.slice(0, at).reverse(), ...all.slice(at + 1)] });
      else if (does === "duplicate" && copy) set({ ids: [copy] });
      else if (does !== "switch" && does !== "restart") set({ ids: [box] });
    });
  };
}
