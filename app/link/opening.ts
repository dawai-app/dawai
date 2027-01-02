// Opening and making songs: the one way to it, for the menu under the song's name, the Mac's menu and whatever lists songs.
import type { Act, Chosen, NotOpened, Picking, WhichSong } from "../views/model.ts";
import type { Dawai, Outcome } from "./dawai.ts";
import type { PickFor } from "./messages.ts";

/** "New song", or "New song 2" if there's one already. A name is taken whatever its capitals. */
export function freeName(names: readonly string[], base = "New song") {
  for (let n = 1; ; n++) { const name = n > 1 ? `${base} ${n}` : base; if (!names.some((o) => o.toLowerCase() === name.toLowerCase())) return name; }
}

type Opening = Pick<Act, "songs" | "openSong" | "newSong" | "freeName" | "recentSongs" | "otherSongs" | "chooseSong" | "chooseFolder" | "broughtSong">;

/** `here`: whether the song these are about is still the open one. `reason`: what's wrong and what to do, in words. */
export function openingActs({ dawai, ask, here, reason, pick }: { dawai: Dawai; ask: Dawai["ask"]; here: () => boolean; reason: (why: { wrong: string; fix?: string }) => string; pick?: (what: PickFor) => Promise<Picking> }): Opening & { another: (is: "open_song" | "new_song" | "copy_song", more: object) => Promise<NotOpened | undefined> } {
  const anywhere = dawai.known().takes.has("songs_anywhere");
  /** When it works, the answer is the other song: what was asked in this one is gone with it. */
  const another = (is: "open_song" | "new_song" | "copy_song", more: object) => ask(is, more as never).then((o: Outcome): NotOpened | undefined =>
    o.is === "refused" ? { wrong: reason(o.why), ...(o.why.field === "name" && { field: true }), ...(o.why.why && { why: o.why.why }) }
    : o.is !== "gone" ? { wrong: "The connection to dawai broke, so that may not have happened." }
    : here() ? { wrong: "dawai restarted, so that may not have happened." } : undefined);
  const refused = (o: Outcome) => (o.is === "refused" ? { wrong: reason(o.why) } : undefined);
  const songs = () => ask("songs", {}).then((o) => (o.is === "done" ? o.songs : refused(o)));
  /** What the Mac app got for a folder that it brought to dawai. Nothing chosen: nothing. */
  const chosen = <K extends "song" | "folder">(got: Picking, key: K): Chosen<K> => {
    if (got.wrong) return { wrong: reason({ wrong: got.wrong, fix: got.fix }) };
    const number = got[key];
    return number === undefined || got.name === undefined ? undefined : ({ name: got.name, [key]: number } as Chosen<K>);
  };
  /** The Mac's own dialog. Nothing was chosen, or it's open already: nothing. */
  const choose = async <K extends "song" | "folder">(what: PickFor, key: K) =>
    chosen(await pick!(what).catch((): Picking => ({ wrong: "dawai couldn't open the Mac's dialog", fix: "Try again" })), key);
  return {
    another,
    songs,
    openSong: (which: WhichSong) => another("open_song", typeof which === "string" ? { name: which } : which),
    newSong: (name, at) => another("new_song", { name, ...(at && { at }) }),
    freeName: anywhere
      ? (at) => ask("free_name", { for: "new", ...(at && { at }) }).then((o) => (o.is === "done" ? o.free_name : refused(o)))
      : () => songs().then((got) => (!got || "wrong" in got ? got : { name: freeName(got.map((s) => s.name)), in: "" })),
    // A dawai from before songs could be anywhere has no such list: then it's the songs there are, by name.
    recentSongs: anywhere
      ? () => ask("recent_songs", {}).then((o) => (o.is === "done" ? o.recent_songs?.songs.filter((s) => s.song !== dawai.known().song) : refused(o)))
      : () => songs().then((got) => (!got || "wrong" in got ? got : got.filter((s) => !s.open).map((s) => ({ name: s.name })))),
    // Until Files shows songs (#2271), Open Recent has the rest of the songs folder too. That folder is number 1, and a free
    // name in it says what it's called. A dawai from before songs could be anywhere already lists them all above.
    ...(anywhere && {
      otherSongs: () => Promise.all([songs(), ask("free_name", { for: "new", at: { save_in: 1 } })]).then(([got, free]) => (!got || "wrong" in got ? got
        : got.filter((s) => !s.open).sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }))
          .map((s) => ({ name: s.name, ...(free.is === "done" && free.free_name && { in: free.free_name.in }) })))),
    }),
    // A song from Finder, which the Mac app has brought already. The one that's open: nothing to do.
    ...(anywhere && { broughtSong: (got: Picking) => (got.song !== undefined && got.song === dawai.known().song ? undefined : chosen(got, "song")) }),
    ...(pick && anywhere && {
      chooseSong: () => choose("song", "song"),
      chooseFolder: () => choose("save_in", "folder"),
    }),
  };
}
