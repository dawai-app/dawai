// What the window says of a box that failed while the song played, which dawai has switched off. dawai says which those are.
import { useCallback, useEffect, useRef, type Dispatch, type SetStateAction } from "react";
import { channels, type Act, type Said } from "../views/model.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref } from "./messages.ts";
import type { Id } from "./records.ts";

const ID = "failed";

/** One that failed. `box`: not for something that dawai added to a track by itself, or that's drawn as part of its strip.
 *  `makes`: the sound comes from it, so without it there's silence. A Notes box is one too. */
export interface Broke { id: Id; name: string; track?: { id: string; name: string }; box?: true; makes?: true }

/** What's known here of one that failed. Nothing if it isn't in the song any more, though it may still be heard. */
export function brokeOf(dawai: Pick<Dawai, "song" | "known">, id: Id): Broke | undefined {
  const { music, nodes } = dawai.known(), all = music ? channels(music) : [];
  for (const t of all) {
    const box = t.nodes.find((n) => n.id === id) ?? t.controls.find((n) => n.id === id);
    if (!box) continue;
    const is = nodes.find((x) => x.id === dawai.song.is(id, "node")?.is), makes = is?.gives === "sound" && (is.holds || !is.inputs.includes("sound"));
    return { id, name: box.name, track: t, box: true, ...(makes && { makes }) };
  }
  let at: Ref | undefined = id;
  for (let n = dawai.song.is(at, "node"); n; n = dawai.song.is(at, "node")) at = n.in;
  const track = all.find((t) => t.id === at);
  return track && { id, name: `Part of ${track.name}`, track };
}

/** For a person: chief-designer-1 settled the words (#106). The first part is in red. */
export function inWords([first, ...more]: readonly [Broke, ...Broke[]]): { failed: string; text: string } {
  const what = first.box && first.track ? `${first.name} on ${first.track.name}` : first.name;
  if (more.length) return { failed: `${what} and ${more.length} more failed.`, text: "They’re switched off, and the rest plays on." };
  return { failed: `${what} failed.`, text: first.makes ? "It’s switched off and makes no sound until it’s started again. The rest plays on." : "It’s switched off, and the rest plays on." };
}

/** In place of the notice, if there is one: nothing plays, so there's nothing to try it with yet. */
export const withPlay = (name: string): Said => ({ id: ID, text: `${name} starts again with the next Play.` });

/** One notice for all of them, for as long as any is off. Closed, it comes back once there's a newer failure than those it was about,
 *  also of the same box. It watches dawai itself, so that none is missed. Call what it gives when the notice is closed. */
export function useFailed(dawai: Dawai, act: Act, setSaid: Dispatch<SetStateAction<Said[]>>) {
  const last = useRef<{ run: string; newest: number; closed: number; told: string; act?: Act }>({ run: "", newest: 0, closed: 0, told: "" });
  useEffect(() => {
    const look = () => {
      const { failed, state, fault, run = "" } = dawai.known(), was = last.current;
      if (!failed.length && !was.told) return;
      if (state === "on" && run !== was.run) Object.assign(was, { run, newest: 0, closed: 0 }); // another song counts from 1
      const off = state === "on" && !fault ? failed.flatMap(({ node, nth }) => { const b = brokeOf(dawai, node); return b ? [{ ...b, nth }] : []; }) : [];
      const newest = Math.max(0, ...off.map((b) => b.nth)), [first, ...more] = newest > was.closed ? off : [], says = first ? JSON.stringify(off) : "";
      // The buttons go by what dawai takes, which a window hears only once it has connected.
      if (says === was.told && act === was.act) return;
      Object.assign(was, { told: says, act });
      if (!first) return setSaid((said) => said.filter((m) => m.id !== ID));
      const isNew = newest > was.newest, show = off.find((b) => b.box);
      was.newest = Math.max(newest, was.newest);
      const again = !more.length && !act.cannot?.has("restart") && { actions: [{ name: "Start it again", onPress: () => void act.box(first.track?.id ?? "", first.id, "restart") }] };
      const now: Said = { id: ID, ...inWords([first, ...more]), stays: true, ...(show?.track && { track: show.track.id, box: show.id }), ...again };
      setSaid((said) => {
        const there = said.find((m) => m.id === ID);
        if (!there || isNew) return [...said.filter((m) => m !== there), now];
        return there.stays ? said.map((m) => (m === there ? now : m)) : said; // not over "starts again with the next Play"
      });
    };
    look();
    return dawai.watch(look);
  }, [dawai, act]);
  return useCallback((id: string) => { if (id === ID) last.current.closed = last.current.newest; }, []);
}
