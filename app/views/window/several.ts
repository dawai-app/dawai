// What the window knows of the settings and tracks that are selected, and what can be done with all of them.
import { useEffect, useState } from "react";
import { Several, useListening } from "../../look/index.ts";
import { notYet, type Act, type Song } from "../model.ts";

export function useSelecting({ song, act, picking, off }: { song: Song; act: Act; picking: boolean; off: boolean }) {
  const [store] = useState(() => new Several());
  useListening(store);
  // Presses are the picking's, and Escape too.
  store.off = picking;
  store.together = act.together ?? ((turns) => turns());
  // A drag of one of them moves them all.
  act.selects?.(() => store.keys);
  /** The pinned knobs that all of them are, or nothing if one is elsewhere. */
  const pinned = (keys: readonly string[]) => {
    const all = keys.map((key) => song.macros.find((m) => key === `knob:${m.id} value`));
    return all.some((m) => !m) ? undefined : all.map((m) => m!);
  };
  const rack = (id: string) => song.racks?.some((r) => r.knobs.some((k) => k.id === id));
  const tracks = (keys: readonly string[]) => {
    const ids = keys.map((k) => k.slice("track:".length)), all = song.tracks.filter((t) => ids.includes(t.id));
    const muted = all.every((t) => t.muted), soloed = all.every((t) => t.soloed);
    return {
      what: "tracks",
      also: [
        { name: muted ? "Unmute" : "Mute", onPress: () => act.muteTracks(ids, !muted) },
        { name: soloed ? "Unsolo" : "Solo", cannot: notYet(act, "solo"), onPress: () => act.soloTracks(ids, !soloed) },
      ],
      remove: () => {
        store.clear();
        void Promise.resolve(act.removeTracks(ids)).then(() => requestAnimationFrame(() => {
          // The keyboard was on one that's gone: it goes to a name that's left.
          if (document.activeElement === document.body) document.querySelector<HTMLElement>("main [data-track-name]")?.focus();
        }));
      },
    };
  };
  store.about = (keys) => {
    const sort = keys[0]!.slice(0, keys[0]!.indexOf(":")), here = pinned(keys);
    if (sort === "track") return tracks(keys);
    if (sort === "clip") return { what: "clips", ...(!off && { remove: () => {
      const ids = keys.map((key) => key.slice(5)), slot = document.querySelector(`.clips [data-select="${CSS.escape(keys[0]!)}"]`)?.closest("[data-slot]");
      store.clear();
      // The keyboard goes to a slot that was emptied.
      void Promise.resolve(act.removeSlots(ids)).then(() => requestAnimationFrame(() => { if (document.activeElement === document.body) slot?.querySelector<HTMLElement>("[data-item]")?.focus(); }));
    } }) };
    const macro = (key: string) => song.macros.some((m) => key === `knob:${m.id} value` && !rack(m.id));
    const what = sort === "knob" ? (keys.every(macro) ? "macros" : "knobs") : `${sort}s`;
    return { what, ...(here && !off && { remove: () => { store.clear(); const knobs = here.map((m) => ({ id: m.id, name: m.name, rack: !!rack(m.id) }));
      void Promise.resolve(act.removeSeveral?.(knobs)).then(() => requestAnimationFrame(() => {
        // The keyboard was on what's gone: it goes to what's left in the row.
        if (document.activeElement === document.body) document.querySelector<HTMLElement>(".pinned [role=slider], .pinned .add-macro button")?.focus();
      }));
    } }) };
  };
  useEffect(() => { if (off) store.clear(); }, [off]);
  return store;
}
