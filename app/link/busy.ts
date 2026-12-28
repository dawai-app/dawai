// What the window says while the Mac can hardly keep up with the song. dawai decides when that is, and when it's over.
import { useLayoutEffect, useRef, type Dispatch, type SetStateAction } from "react";
import type { Said } from "../views/model.ts";
import type { Known } from "./dawai.ts";
import type { Busy } from "./messages.ts";

/** From weak to strong. */
const HOW: readonly Busy["how"][] = ["nearly", "not_the_song", "breaking"];
const ID = "busy", HELPS = "It helps to switch off an effect, or to close other apps.";

/** For a person: chief-designer-1 settled the words (#191). `names`: of the tracks that use the most. */
export function inWords({ how }: Busy, names: readonly string[]): string {
  if (how === "not_the_song") return "The sound is breaking up, but this song isn’t too much for your Mac. It can help to close other apps, or to try other headphones or speakers.";
  const all = names.map((name) => `“${name}”`), last = all.at(-1);
  const most = !last ? "" : all.length === 1 ? ` ${last} uses the most.` : ` ${all.slice(0, -1).join(", ")} and ${last} use the most.`;
  return `${how === "breaking" ? "The sound is breaking up, because your Mac can’t keep up." : "Your Mac can hardly keep up."}${most} ${HELPS}`;
}

/** One notice, for as long as it's so. Closed, it's only said again if it gets worse, or once it was over in between. */
export function useBusy({ busy: told, state, fault, music }: Known, setSaid: Dispatch<SetStateAction<Said[]>>) {
  const busy = state === "stopped" || fault ? undefined : told, was = useRef<Busy["how"]>(undefined);
  useLayoutEffect(() => {
    const isWorse = !!busy && (!was.current || HOW.indexOf(busy.how) > HOW.indexOf(was.current));
    was.current = busy?.how;
    if (!busy) return setSaid((all) => (all.some((m) => m.id === ID) ? all.filter((m) => m.id !== ID) : all));
    const there = [...(music?.tracks ?? []), ...(music?.master ? [music.master] : [])];
    const tracks = busy.tracks.flatMap((id) => there.find((t) => t.id === id) ?? []);
    const said: Said = { id: ID, text: inWords(busy, tracks.map((t) => t.name)), stays: true, ...(busy.how !== "nearly" ? { urgent: true } : { folds: true }), ...(tracks[0] && { track: tracks[0].id }) };
    setSaid((all) => (all.some((m) => m.id === ID) ? all.map((m) => (m.id === ID ? said : m)) : isWorse ? [...all, said] : all));
  }, [busy]);
}
