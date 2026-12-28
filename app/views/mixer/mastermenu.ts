// The menu of Master's name, where its column or its row has the loudness button too: what that button opens, and "Export…".
import { createContext, useContext } from "react";
import { useMenu } from "../../look/index.ts";
import type { Song } from "../model.ts";

/** What "Export…" does, as in the song's menu. */
export const AskExport = createContext<() => void>(() => {});

export function useMasterMenu(song: Pick<Song, "exports">) {
  const exports = useContext(AskExport);
  // The button beside the name opens the panel, and is where the keyboard comes back to.
  const loudness = () => document.querySelector<HTMLElement>(":is(.mx-master, .master-row) .lufs")?.click();
  return useMenu("Master", [{ name: "Loudness…", onPress: loudness }, ...(song.exports ? [{ name: "Export…", onPress: exports }] : [])]);
}
