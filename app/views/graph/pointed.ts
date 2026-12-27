// Pointing at a macro in Pinned, or reaching it by keyboard, while one track's graph is shown: the knobs it moves there get
// an outline and the rest of the graph fades. In the list of tracks, those where it moves nothing fade, so it's seen where
// else to look. Only marks on what's drawn change: nothing is drawn again.
import { useEffect, type RefObject } from "react";
import type { Channel, Song } from "../model.ts";
import "./pointed.css";

/** `off`: something is being picked, and nothing is to look as if it couldn't be. */
export function usePointed(graph: RefObject<HTMLElement | null>, song: Song, track: Channel, off: boolean) {
  useEffect(() => {
    if (off) return;
    // Its knob and buttons, not a list that's open over the graph from there.
    const macro = (at: EventTarget | Element | null) => ((at as Element | null)?.closest?.(".popover, [role=menu]") ? undefined : (at as Element | null)?.closest?.<HTMLElement>(".pins [data-macro]")?.dataset.macro);
    const rail = () => graph.current?.closest(".graph-view")?.querySelectorAll<HTMLElement>(".graph-rail [data-track-name]") ?? [];
    let under: string | undefined; // the pointer. Without one, the macro the keyboard is on.
    const clear = () => {
      const lane = graph.current;
      if (!lane) return;
      delete lane.dataset.pointed;
      for (const e of lane.querySelectorAll("[data-moved-here]")) e.removeAttribute("data-moved-here");
      for (const e of rail()) e.removeAttribute("data-unmoved");
    };
    const look = () => {
      clear();
      const lane = graph.current, moving = new Set([under ?? macro(document.querySelector(":focus-visible"))].filter((id) => id !== undefined));
      if (!lane || !moving.size) return;
      for (const id of moving) song.macros.find((m) => m.id === id)?.movesMacros.forEach((other) => moving.add(other));
      const macros = song.macros.filter((m) => moving.has(m.id)), links = macros.flatMap((m) => m.links);
      const tracks = new Set(macros.flatMap((m) => m.moves.map((v) => v.track)).concat(links.flatMap((l) => (l.to !== undefined && (l.setting === "level" || l.setting === "pan") ? [l.to] : []))));
      for (const e of rail()) e.toggleAttribute("data-unmoved", !tracks.has(e.dataset.trackName!));
      const lit: Element[] = [];
      const on = (e: Element | null | undefined) => { if (e) lit.push(e); };
      const drawn = (id: string) => lane.querySelector(`[data-part][data-box-id="${CSS.escape(id)}"]`);
      // What's in a folded rack shows as the rack.
      const part = (id: string) => drawn(id) ?? drawn([...track.nodes, ...track.controls].find((n) => n.id === id)?.rack ?? "");
      for (const m of macros) for (const to of m.moves) if (to.track === track.id && track.nodes[to.node]) on(part(track.nodes[to.node]!.id));
      for (const l of links) {
        if (l.to === track.id && (l.setting === "level" || l.setting === "pan")) {
          const end = lane.querySelector(".graph-end");
          on(end?.querySelector(`[aria-label="${CSS.escape(`${track.id === "main" ? "Master" : track.name} ${l.setting}`)}"]`)?.closest(".level, .amount"));
          on(end?.closest("[data-part]"));
          continue;
        }
        const node = [...track.nodes, ...track.controls].find((n) => n.id === l.to), name = node?.settings.find((s) => s.id === l.setting)?.name;
        const box = node && part(node.id);
        // A folded rack's knob of the same name isn't the one that's moved.
        const own = !!node && !!drawn(node.id);
        if (!box) continue;
        on(box);
        if (name !== undefined && own) on(box.querySelector(`.knob .face[aria-label="${CSS.escape(name)}"]`)?.closest(".knob"));
      }
      if (!lit.length) return;
      lane.dataset.pointed = "";
      lit.forEach((e) => e.setAttribute("data-moved-here", ""));
    };
    const over = (e: PointerEvent) => { const now = macro(e.target); if (now !== under) { under = now; look(); } };
    const out = (e: PointerEvent) => { if (!e.relatedTarget && under !== undefined) { under = undefined; look(); } }; // it left the window
    const focus = (e: FocusEvent) => { if (macro(e.target)) under = undefined; look(); };
    const blur = (e: FocusEvent) => { if (!e.relatedTarget) look(); };
    addEventListener("pointerover", over);
    addEventListener("pointerout", out);
    addEventListener("focusin", focus);
    addEventListener("focusout", blur);
    look();
    return () => {
      removeEventListener("pointerover", over);
      removeEventListener("pointerout", out);
      removeEventListener("focusin", focus);
      removeEventListener("focusout", blur);
      clear();
    };
  }, [song.macros, track, off]);
}
