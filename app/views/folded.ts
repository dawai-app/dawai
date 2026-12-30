// Which devices are folded and which racks are open: for each song, remembered in this computer's browser storage, never in
// the song. A song is told by its name, and its devices and racks by their ids. A song with no name of its own yet keeps
// them only while it's open, or a new one would begin as the last was left.
import { useLayoutEffect, useRef, useSyncExternalStore } from "react";

const KEPT = "dawai.folds";
/** By id: `true` for a device that's folded, and for a rack that's open. */
export type Folds = Readonly<Record<string, boolean>>;
const NONE: Folds = {};
/** What a song is called until someone names it: see crates/song/src/records.rs. */
const unnamed = (song: string) => !song || song === "Untitled";

const watching = new Set<() => void>();
const watch = (look: () => void) => {
  watching.add(look);
  return () => { watching.delete(look); };
};

/** What's stored, read once for each time the storage says something else: a test clears it between songs. */
let read: { text: string | null; songs: Record<string, Folds> } = { text: null, songs: {} };
function songs() {
  let text: string | null = null;
  try {
    text = localStorage.getItem(KEPT);
  } catch {
    return read.songs; // the browser has none: it's forgotten when the window closes
  }
  if (text !== read.text) {
    try {
      read = { text, songs: { ...(JSON.parse(text ?? "{}") as Record<string, Folds>) } };
    } catch {
      read = { text, songs: {} }; // it's not ours
    }
  }
  return read.songs;
}

function write(all: Record<string, Folds>) {
  read = { text: read.text, songs: all };
  try {
    const text = JSON.stringify(Object.fromEntries(Object.entries(all).filter(([song]) => !unnamed(song))));
    localStorage.setItem(KEPT, text);
    read.text = text;
  } catch {}
  watching.forEach((look) => look());
}

/** A song's folds, and a way to change some of them. */
export function useFolds(song: string): [Folds, (by: Folds) => void] {
  const folds = useSyncExternalStore(watch, () => songs()[song] ?? NONE);
  return [folds, (by) => write({ ...songs(), [song]: { ...songs()[song], ...by } })];
}

/** For the window, which begins afresh with each song: a song that's given another name while it's open keeps its folds, and
 *  one without a name starts with none. While the connection is lost the window has no song, and no name: nothing is moved. */
export function useRenamedFolds(song: string) {
  const was = useRef(song);
  useLayoutEffect(() => {
    if (!unnamed(was.current)) return;
    const { [was.current]: before, ...others } = songs();
    if (before) write(others);
  }, []);
  useLayoutEffect(() => {
    const all = songs(), kept = all[was.current];
    if (song && was.current !== song && kept) {
      const { [was.current]: _, ...others } = all;
      write({ ...others, [song]: kept });
    }
    was.current = song;
  }, [song]);
}
