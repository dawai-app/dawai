// What a window is told when dawai ended before it had a song. The words are dawai's own, from crates/dawai/cant-open.json, and
// link/socket.test.ts holds the two together.
import type { Ended, Stuck } from "../link/socket.ts";

/** Why a song can't be opened. */
export const CANT_OPEN: Record<string, string> = {
  "damaged": "“Rain song” is damaged, so dawai can't read it. Nothing in its folder was changed.",
  "no_file": "“Rain song” is damaged: its file song.jsonl is missing. Nothing in its folder was changed.",
  "not_there": "“Rain song” can't be found. It may have been moved or renamed, or its disk isn't connected.",
  "in_use": "“Rain song” is open in another dawai. Quit that one, then try again.",
  "newer": "“Rain song” was saved by a newer dawai, and this one can't read it. Start the newer one to open it. Nothing in its folder was changed.",
  "not_allowed": "The Mac doesn't let dawai read “Rain song”. Look in System Settings under Privacy & Security, and at who may read its folder. Then try again.",
  "only_online": "“Rain song” isn't all on this Mac: some of it is only in iCloud. Download it in Finder, then try again.",
  "unreadable": "“Rain song” couldn't be read from its disk. Nothing in its folder was changed.",
  "no_last": "dawai can't tell which song was open last. Your songs weren't changed."
};

/** By what's after `pretend=`. The last song: `last`, or `cant-newer` and the like. And something that isn't about a song. */
export const STUCK: Record<string, Stuck | Ended> = {
  last: { wrong: CANT_OPEN.damaged!, first: true, exactly: "the song /songs/Rain song.dawai can't be opened: song.jsonl can't be read. Line 14: expected `:` at column 9" },
  ended: "ended",
  ...Object.fromEntries(Object.entries(CANT_OPEN).map(([why, wrong]) => [`cant-${why}`, { wrong, first: true }])),
  asked: { wrong: CANT_OPEN.in_use!, first: false }, // one that was asked for by name
  nostart: { wrong: "Port 4180 is taken by another program. Quit that one first, or give another port, or 0 for any free one", first: false },
};
