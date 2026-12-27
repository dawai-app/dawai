// What's typed in About: it's kept while other tabs are shown, and never dropped without a word.
import { useEffect, useLayoutEffect, useState, useSyncExternalStore } from "react";
import { AboutText } from "../about-text.ts";
import type { Act, Said, Song, Trouble } from "../model.ts";

export function useAbout({ given, songs, live, trouble }: { given?: AboutText; songs: number; live: { song: Song; act: Act }; trouble?: Trouble }) {
  const [about] = useState(() => given ?? new AboutText());
  useSyncExternalStore(about.watch, about.version);
  const songAbout = live.song.about ?? "";
  // Also while another tab is shown, so a change by someone else is never sent over.
  useLayoutEffect(() => about.see(songs, songAbout, live.song.name, live.song.aboutBy, (text, group) => (trouble ? undefined : live.act.setAbout?.(text, group))));
  useEffect(() => { if (!trouble) about.save(); }, [!!trouble]); // what couldn't be asked for during it
  return about;
}

/** The notices about it, and what closing a notice does. `shown`: the About tab is. */
export function aboutNotices(about: AboutText, shown: boolean, onShow: () => void, onSaid: (id: string) => void) {
  const unsaid: Said[] = [
    ...(!shown && about.stuck && !about.hushed ? [{ id: "about unsaved", stays: true, text: "What you typed in About isn’t saved.", actions: [{ name: "Show it", onPress: onShow }] }] : []),
    ...(about.lost ? [{ id: "about lost", stays: true, text: `“${about.lost.song}” was closed, so what you typed in About wasn’t saved.`, actions: [{ name: "Copy it", onPress: () => void navigator.clipboard.writeText(about.lost!.text).then(() => about.closeLost()) }] }] : []),
  ];
  const closed = (id: string) => (id === "about unsaved" ? about.hush() : id === "about lost" ? about.closeLost() : onSaid(id));
  return { unsaid, closed };
}
