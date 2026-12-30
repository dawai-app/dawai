// Which devices are folded and which racks are open: for each song, remembered in this computer's browser storage, never in
// the song. A song is told by its name, and its devices and racks by their ids.
import { useLayoutEffect, useRef, useSyncExternalStore } from "react";

const KEPT = "dawai.folds";
/** By id: `true` for a device that's folded, and for a rack that's open. */
export type Folds = Readonly<Record<string, boolean>>;
const NONE: Folds = {};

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
    localStorage.setItem(KEPT, (read.text = JSON.stringify(all)));
  } catch {}
  watching.forEach((look) => look());
}

/** A song's folds, and a way to change some of them. */
export function useFolds(song: string): [Folds, (by: Folds) => void] {
  const folds = useSyncExternalStore(watch, () => songs()[song] ?? NONE);
  return [folds, (by) => write({ ...songs(), [song]: { ...songs()[song], ...by } })];
}

/** A song that's given another name while it's open keeps its folds. */
export function useRenamedFolds(song: string) {
  const was = useRef(song);
  useLayoutEffect(() => {
    const all = songs(), kept = all[was.current];
    if (was.current !== song && kept) {
      const { [was.current]: _, ...others } = all;
      write({ ...others, [song]: kept });
    }
    was.current = song;
  }, [song]);
}
