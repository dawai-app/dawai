// The folders as a tree in the browser's list. Each opens in its place: its songs, the folders in it, then its sounds. What's
// open is one long list of rows, each ROW high. Only those near what's in sight are drawn, with empty room for the others,
// and only their pages are asked of dawai, so a folder with many thousands of sounds opens as quickly as a small one.
// A song that's opened up has its two groups under it, "Sounds" and "Versions", as rows of the same list.
import { useLayoutEffect, useMemo, useState, type RefObject } from "react";
import { fromKey, keyOf } from "../../link/folder-keys.ts";
import type { PickedFolder, SongInFolder, SoundInFolder, SoundInSong, Version } from "../../link/messages.ts";
import { insideKey, type FoldersHere } from "../model.ts";
import { endNotes } from "./folders.tsx";

/** How high a row is, as the CSS has it. */
const ROW = 28;
/** How many rows are drawn above and below those in sight, so that the keyboard and a quick scroll have somewhere to go. */
const SPARE = 40;
const PAGE = 200;
/** As many of a song's sounds, and of its versions, show before "Show 7 more". */
export const FIRST_SOUNDS = 10, FIRST_VERSIONS = 5;

/** `id`: of its `li`. `up`: the key of the folder it stands in, and `at` its place there. `parent`: that folder's row. */
type In = { up: string; at: number; parent: string; depth: number };
/** A row of what's inside a song. `parent`: the row it stands under. */
type Within = { parent: string; depth: number };
export type Inside =
  | ({ is: "group"; id: string; name: "Sounds" | "Versions"; open: boolean; holds: number } & Within)
  | ({ is: "in-sound"; id: string; place: string; sound: SoundInSong } & Within)
  | ({ is: "in-version"; id: string; version: Version; song: SongInFolder } & Within)
  | ({ is: "in-more"; id: string; key: string; many: number; first: string } & Within);
export type Entry =
  | { is: "picked"; id: string; key: string; folder: PickedFolder; open: boolean }
  | ({ is: "inner"; id: string; key: string; name: string; sounds: number; songs?: number; open: boolean } & In)
  | ({ is: "song"; id: string; file: SongInFolder } & In)
  | ({ is: "sound"; id: string; file: SoundInFolder } & In)
  | ({ is: "gap"; many: number } & In) // not asked for yet
  | Inside
  | { is: "note"; id: string; parent: string; depth: number; text: string };
/** What's drawn, in order: a row, or the room of those that aren't. */
export type Drawn = Exclude<Entry, { is: "gap" }> | { is: "room"; key: string; many: number };

const rowsOf = (e: Entry) => (e.is === "gap" ? e.many : 1);

/** The rows under a song that's opened up, once it's been read. `at`: its own row. */
function insideRows(folders: Pick<FoldersHere, "unfolded" | "inside">, song: SongInFolder, at: string, depth: number): Entry[] {
  const got = folders.unfolded.has(at) ? folders.inside.get(insideKey(song.song)) : undefined, all: Entry[] = [];
  const group = (name: "Sounds" | "Versions", holds: number) => {
    const id = `in-${at}-${name.toLowerCase()}`, open = folders.unfolded.has(id);
    all.push({ is: "group", id, name, open, holds, parent: at, depth });
    return open ? id : undefined;
  };
  const note = (id: string, text: string, parent: string) => all.push({ is: "note", id: `${parent}-${id}`, parent, depth: depth + 1, text });
  /** The first of a list, and what shows the rest. */
  const first = <T,>(list: readonly T[], many: number, id: string, named: (t: T) => string, each: (t: T) => Entry) => {
    const every = folders.unfolded.has(`${id}-all`), shown = every ? list : list.slice(0, many);
    for (const t of shown) all.push(each(t));
    if (shown.length < list.length) all.push({ is: "in-more", id: `${id}-more`, key: `${id}-all`, many: list.length - shown.length, first: named(list[many]!), parent: id, depth: depth + 1 });
  };
  if (got?.sounds) {
    const id = group("Sounds", got.sounds.length);
    if (id) {
      first(got.sounds, FIRST_SOUNDS, id, (s) => `sound-file-${s.sound}@${at}`, (s) => ({ is: "in-sound", id: `sound-file-${s.sound}@${at}`, place: at, sound: s, parent: id, depth: depth + 1 }));
      if (!got.sounds.length) note("none", "No sounds", id);
    }
  }
  if (got?.versions) {
    const id = group("Versions", got.versions.length);
    if (id) {
      first(got.versions, FIRST_VERSIONS, id, (v) => `${id}-${v.version}`, (v) => ({ is: "in-version", id: `${id}-${v.version}`, version: v, song, parent: id, depth: depth + 1 }));
      if (!got.versions.length) note("none", "No versions yet", id);
    }
  }
  return all;
}

/** `openSong`: the number of the song that's open, which doesn't open up in its folder. */
export function entriesOf(folders: Pick<FoldersHere, "list" | "tree" | "unfolded" | "inside">, inside: readonly string[], openSong?: number): Entry[] {
  const open = new Set(inside), all: Entry[] = [];
  const walk = (key: string, parent: string, depth: number) => {
    const node = folders.tree.get(key), { folder, names } = fromKey(key);
    if (!node) return;
    // While a folder is first read, two pages may have the same row. It stands once.
    const had = new Set<string>();
    let from: number | undefined;
    const gap = (to: number) => {
      if (from !== undefined) all.push({ is: "gap", up: key, at: from, many: to - from, parent, depth });
      from = undefined;
    };
    for (let at = 0; at < node.all; at++) {
      const r = node.rows[at];
      // A song can be in two picked folders, so its row is named by the folder it stands in too.
      const id = r && ("inner" in r ? `inner-${r.inner}` : "song" in r ? `song-${parent}-${r.song}` : `sound-file-${r.sound}`);
      if (!r || had.has(id!)) { from ??= at; continue; }
      gap(at);
      had.add(id!);
      if ("sound" in r) all.push({ is: "sound", id: id!, file: r, up: key, at, parent, depth });
      else if ("song" in r) {
        all.push({ is: "song", id: id!, file: r, up: key, at, parent, depth });
        if (r.song !== openSong) for (const e of insideRows(folders, r, id!, depth + 1)) all.push(e);
      }
      else {
        const its = keyOf(folder, [...names, r.name]), opened = open.has(its);
        all.push({ is: "inner", id: id!, key: its, name: r.name, sounds: r.sounds, songs: r.songs, open: opened, up: key, at, parent, depth });
        if (opened) walk(its, id!, depth + 1);
      }
    }
    gap(node.all);
  };
  for (const f of folders.list ?? []) {
    const key = keyOf(f.folder, []), opened = open.has(key), id = `folder-${f.folder}`;
    all.push({ is: "picked", id, key, folder: f, open: opened });
    if (!opened) continue;
    walk(key, id, 1);
    endNotes(f).forEach((text, n) => all.push({ is: "note", id: `note-${f.folder}-${n}`, parent: id, depth: 1, text }));
  }
  return all;
}

/** The rows to draw of those from `lo` to `hi`, and the ones that stay drawn wherever they are: the picked folders, and what
 *  `pinned` names with the folders they stand in. `pages`: of the rows in that stretch, by folder. */
export function drawnOf(entries: readonly Entry[], lo: number, hi: number, pinned: ReadonlySet<string>) {
  const keep = new Set(pinned);
  for (const e of entries) if (e.is !== "gap" && e.is !== "picked" && pinned.has(e.id)) keep.add(e.parent);
  const drawn: Drawn[] = [], pages = new Map<string, [string, number]>();
  let from = 0, room = 0;
  const empty = () => {
    if (room) drawn.push({ is: "room", key: `room-${from}`, many: room });
    room = 0;
  };
  for (const e of entries) {
    const many = rowsOf(e), seen = from + many > lo && from < hi;
    if (seen && "at" in e) {
      const first = e.at + Math.max(0, lo - from), last = e.at + Math.min(many, hi - from) - 1;
      for (let p = Math.floor(first / PAGE); p <= Math.floor(last / PAGE); p++) pages.set(`${e.up} ${p}`, [e.up, p]);
    }
    if (e.is !== "gap" && (seen || e.is === "picked" || keep.has(e.id))) { empty(); drawn.push(e); }
    else room += many;
    from += many;
  }
  empty();
  return { drawn, pages: [...pages.values()] };
}

/** `within`: what holds the list. `shown`: the tree is what the browser shows now. */
export function useTree(folders: FoldersHere | undefined, inside: readonly string[], within: RefObject<HTMLElement | null>, shown: boolean, pinned: ReadonlySet<string>, openSong?: number) {
  const [stretch, setStretch] = useState({ lo: 0, hi: 2 * SPARE });
  const entries = useMemo(() => (folders && shown ? entriesOf(folders, inside, openSong) : []), [folders?.list, folders?.tree, folders?.unfolded, folders?.inside, inside, shown, openSong]);
  const look = () => {
    const scroller = within.current?.closest(".scrolls"), first = within.current?.querySelector("li.tree");
    if (!scroller || !first) return;
    // In steps, so that a little scrolling draws nothing anew.
    const passed = Math.floor((scroller.getBoundingClientRect().top - first.getBoundingClientRect().top) / ROW / 10) * 10;
    const lo = passed - SPARE, hi = passed + Math.ceil(scroller.clientHeight / ROW) + 10 + SPARE;
    setStretch((s) => (s.lo === lo && s.hi === hi ? s : { lo, hi }));
  };
  useLayoutEffect(look);
  useLayoutEffect(() => {
    const scroller = within.current?.closest(".scrolls");
    if (!scroller || !shown) return;
    const resized = new ResizeObserver(() => look());
    resized.observe(scroller);
    scroller.addEventListener("scroll", look, { passive: true });
    return () => { resized.disconnect(); scroller.removeEventListener("scroll", look); };
  }, [shown]);
  return { entries, ...drawnOf(entries, stretch.lo, stretch.hi, pinned) };
}

export const roomHeight = (many: number) => many * ROW;
