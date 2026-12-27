// What the person has chosen in this window, read in one place, so that dawai can tell an agent what "this" is. What the window
// picks by itself doesn't count: the track it opens with, or what's new after an edit.
import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { clipId, type Kept, type Keeping } from "./kept.ts";
import { channels, type Song, type Track, type View } from "./model.ts";
import { kept } from "./notes.ts";
import type { Picked } from "./picked.ts";
import type { AtBox } from "./tabs/sound.tsx";

/** All of one kind: notes, clips, tracks or a box. `from` and `to`: these bars of the tracks, in beats. */
export interface Choice { ids: readonly string[]; from?: number; to?: number }
/** `picked`: clips or bars in Song. `tile`: the clip that's open in Clips. */
type Kind = "notes" | "picked" | "tile" | "box" | "track";

interface Shown {
  song: Song; view: View;
  open: boolean; // the panel below shows: in Song and Clips while it's open, and in Sound always
  tab: string; selected?: string; slot: number; picked: Picked; keeping: Keeping;
}

const NARROWEST: readonly Kind[] = ["notes", "picked", "tile", "box"], NOTHING: Choice = { ids: [] };
const MOST = 201; // dawai keeps 200, and one more says that there are more

const boxIn = (sound: Kept) => sound.get<AtBox>("box", {});
/** Whether a press or a key is what runs now. What comes with an answer from dawai isn't. */
const byHand = () => { const e = window.event; return e instanceof MouseEvent || e instanceof KeyboardEvent; };
/** The same with something taken out, such as when an agent removed one of them. */
const less = (now: Choice, was: Choice) => now.from === was.from && now.to === was.to && now.ids.every((id) => was.ids.includes(id));

/** Gives what goes round the setters for the track and for the slot in Clips. */
export function useChosen(shown: Shown, tell?: (what: Choice) => void) {
  const latest = useRef({ ...shown, tell }), pressed = useRef(new Set<Kind>()), onTile = useRef(false), [presses, press] = useState(0);
  const was = useRef<Partial<Record<Kind, Choice>>>({}), mine = useRef(new Set<Kind>()), last = useRef<Kind>(undefined), said = useRef(JSON.stringify(NOTHING));
  const { song, view, open, tab, selected, slot, picked, keeping } = shown;

  const look = useCallback((touched: ReadonlySet<Kind>, hand: boolean) => {
    const { view, open, tab, selected, keeping, tell } = latest.current, all = sources(latest.current, onTile.current);
    for (const kind of [...NARROWEST, "track"] as const) {
      const now = all[kind], before = was.current[kind] ?? NOTHING, changed = JSON.stringify(now) !== JSON.stringify(before);
      was.current[kind] = now;
      if (!changed && !touched.has(kind)) continue;
      if (!now.ids.length) mine.current.delete(kind);
      // Another track brings its own box and notes with it. They count, but not as what was chosen last.
      else if (hand) { mine.current.add(kind); if (kind !== "track" && touched.has(kind)) last.current = kind; }
      else if (changed && !less(now, before)) mine.current.delete(kind);
    }
    const on = { notes: open && tab === "notes" && selected !== undefined && kept(keeping.of("notes", selected)).clip === keeping.shown, picked: view === "Song", tile: view === "Clips", box: view === "Sound" || (open && tab === "sound"), track: true };
    // The last one first: after a clip and then a box in it, it's the box, and the other way round.
    const kind = [...(last.current ? [last.current] : []), ...NARROWEST, "track" as const].find((k) => on[k] && mine.current.has(k));
    const what = kind ? all[kind] : NOTHING, says = JSON.stringify(what);
    if (says === said.current) return;
    said.current = says;
    tell?.(what);
  }, []);

  // What it opens with is only looked at.
  useLayoutEffect(() => {
    latest.current = { ...shown, tell };
    look(pressed.current, pressed.current.size > 0);
    pressed.current = new Set();
  }, [song, view, open, tab, selected, slot, presses]);
  useLayoutEffect(() => picked.watch(() => look(new Set(["picked"]), byHand())), [picked]);
  useLayoutEffect(() => {
    if (selected === undefined) return;
    const notes = keeping.of("notes", selected), sound = keeping.of("sound", selected);
    let [hadNotes, hadBox] = [kept(notes), boxIn(sound)];
    const offs = [notes.watch(() => {
      const now = kept(notes);
      if (now !== hadNotes) { hadNotes = now; look(new Set(["notes"]), byHand()); }
    }), sound.watch(() => {
      const now = boxIn(sound);
      // A box pressed in Sound gets here through the tab, a moment after the press.
      if (now !== hadBox) { hadBox = now; look(new Set(["box"]), byHand() || pressed.current.has("box")); }
    })];
    return () => offs.forEach((off) => off());
  }, [keeping, selected]);

  /** Goes round whatever chooses these, so that a press counts also when it was chosen already. */
  return useCallback((...kinds: Kind[]) => {
    onTile.current = kinds.includes("tile");
    if (!byHand()) return;
    kinds.forEach((kind) => pressed.current.add(kind));
    press((n) => n + 1);
  }, []);
}

function sources({ song, selected, slot, picked, keeping }: Shown, onTile: boolean): Record<Kind, Choice> {
  const track = channels(song).find((t) => t.id === selected) as Track | undefined, some = (ids: Iterable<string | undefined>): Choice => ({ ids: [...ids].filter((id) => id !== undefined && !id.startsWith("?")).slice(0, MOST) as string[] });
  const bars = picked.bars, clips = picked.clips.size ? some(picked.clips) : bars ? { ids: bars.tracks, from: bars.from, to: bars.to } : NOTHING;
  if (!track) return { notes: NOTHING, picked: clips, tile: NOTHING, box: NOTHING, track: NOTHING };
  const chosen = kept(keeping.of("notes", track.id));
  const clip = chosen.ids.size ? [...track.clips, ...track.placed.map((p) => p.clip)].find((c) => c && clipId(track, c) === chosen.clip) : undefined;
  const { box } = boxIn(keeping.of("sound", track.id));
  return {
    notes: clip ? some(clip.notes.filter((n) => n.id !== undefined && chosen.ids.has(n.id)).map((n) => n.id)) : NOTHING,
    picked: clips,
    tile: onTile ? some([track.clips[slot]?.id]) : NOTHING,
    box: [...track.nodes, ...track.controls].some((n) => n.id === box) ? some([box]) : NOTHING,
    track: some([track.id]),
  };
}
