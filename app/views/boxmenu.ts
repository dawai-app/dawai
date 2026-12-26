// What can be done with a box in a track's sound: one menu, for its row in Sound and for the Sound tab.
import { useLayoutEffect, useState, type RefObject } from "react";
import { failed, type MenuItem } from "../look/index.ts";
import { notYet, type Act, type Node } from "./model.ts";

type Does = Parameters<Act["box"]>[2];

/** `control`: it moves a setting and no sound goes through it. `connect`: picks what it should move. `run`: asks for it,
 *  and sees to where the keyboard goes then. `send`: picks where its sound should go. */
export function boxMenu(act: Act, n: Node, { control, open, connect, send, rename, run }: { control?: boolean; open?: () => void; connect?: () => void; send?: () => void; rename: () => void; run: (does: Does) => void }): MenuItem[] {
  const move = (name: string, does: "earlier" | "later", why: string): MenuItem => ({ name, cannot: n.order![does] ? undefined : n.order![does] === null ? "Two sounds join there." : why, onPress: () => run(does) });
  return [
    ...(connect ? [{ name: "Connect to…", onPress: connect }] : []),
    ...(send ? [{ name: "Send it to…", onPress: send }] : []),
    ...(failed(n.state) ? [{ name: "Start it again", cannot: notYet(act, "restart"), onPress: () => run("restart") }] : []),
    ...(open ? [{ name: "Open", keys: "↩", onPress: open }] : []), { name: "Rename", keys: "⌘R", onPress: rename },
    { name: n.off ? "Switch on" : "Switch off", keys: "0", disabled: failed(n.state), onPress: () => run("switch") },
    { name: "Duplicate", keys: "⌘D", cannot: control ? "A copy would move nothing yet." : notYet(act, "duplicate"), onPress: () => run("duplicate") },
    ...(n.order ? [move("Move earlier", "earlier", "It’s first already."), move("Move later", "later", "It’s last already.")] : []),
    ...(control ? [] : [{ name: "Turn into a sample…", cannot: notYet(act, "sample"), onPress: () => run("sample") }]),
    { name: "Remove", keys: "⌫", cannot: notYet(act, "remove"), onPress: () => run("remove") },
  ];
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
      else if (does === "earlier" || does === "later") set({ ids: [box] });
    });
  };
}
