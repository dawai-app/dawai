// Where a track’s sound goes, Master, and how loud it is here.
import type { Setting, Tap, Reads } from "./graph.ts";
import type { Track } from "./track.ts";
import type { Song } from "./song.ts";

/** What has a sound of its own: a track, or Master, which has no colour. */
export type Channel = Omit<Track, "colour"> & { colour?: number };

/** Master, the track "main". It isn't among the song's `tracks`: it has no clips, and it can't be removed, muted, soloed or sent anywhere. */
/** `limited`: a limiter comes after the place where an effect is added. `clipped`: it
 *  has been over 0 dB, and stays said until it's cleared. */
export type Master = Channel & { clipped?: boolean; limited?: boolean };

/** Every macro: those in Pinned, the racks' knobs, and those that stand on a track as a small device in its graph. */
export const everyMacro = (song: Pick<Song, "macros" | "racks" | "tracks" | "master">): readonly { id: string; name: string }[] => {
  const unpinned = (song.racks ?? []).flatMap((r) => r.knobs).filter((k) => !song.macros.some((m) => m.id === k.id));
  return [...song.macros, ...unpinned, ...channels(song).flatMap((t) => t.controls.filter((k) => k.is === "macro"))];
};

/** Every track, and then Master: for what goes by a box or by a track's sound. */
export const channels = ({ tracks, master }: Pick<Song, "tracks" | "master">): readonly Channel[] => (master ? [...tracks, master] : tracks);

/** One place a track's sound goes. `id`: the cable there, which is what's removed. `to`: a track, or "main" for Master.
 *  Without `send` it's a plain connection, so the track's own level is its amount. */
export interface Goes {
  id: string;
  to: string;
  send?: {
    node: string; // the `feed`
    level: Setting; // how much is sent. `movedBy`: whatever else moves it
    tap?: Tap; // where it leaves the track, and the cables that say so. Without it, it isn't from the track's own end
    cables: readonly string[];
    plain?: true; // fed straight from the track, with nothing between it and where it goes
  };
}

/** A sound cable that goes back, from this box to one before it or to itself. `id`: the cable, which is what's removed.
 *  `delays`: the Delays that the sound goes round through. With one of them off or failed, nothing goes round. */
export interface GoesBack { id: string; from: string; to: string; delays: readonly string[] }

/** Where it goes now, or why not. `who`: who else was quicker, if that's why and it's known. */
export type SentOn = { to: string } | { refused: "there" | "loop" | "other"; text: string; who?: string };

/** How loud it is here, in dB from the song's own level, 0. Never part of the song. `moved`: since dawai started. `noSound`:
 *  dawai has nothing to play on, and won't have. */
export interface Volume { db: number | "off"; moved?: boolean; muted?: boolean; noSound?: boolean }

/** No sound gets to its level, and no box of it sends any elsewhere. It's drawn as a muted one is. */
export const reachesNothing = ({ unreached, nodes }: Pick<Track, "unreached" | "nodes">) => !!unreached && !nodes.some((n) => n.sends);

/** It has a box of its own: the one on the way of a send, its `feed`, isn't one. */
export const hasBox = ({ nodes }: Pick<Track, "nodes">) => nodes.some((n) => n.is !== "feed");

/** What a track with no box of its own says when others play through it: "Drums and Hats play through this track." */
export function playedThrough({ tracks }: Pick<Song, "tracks">, t: Track) {
  if (hasBox(t) || t.unreached) return undefined;
  const [one, two, ...more] = tracks.filter((o) => o.goes?.some((g) => g.to === t.id)).map((o) => o.name);
  if (!one) return undefined;
  return `${!two ? `${one} plays` : `${one} and ${more.length ? `${more.length + 1} more` : two} play`} through this track.`;
}

/** Why a track can't be heard, whatever is playing on it. */
export const unheard = (t: Track) => (t.muted ? "muted" : reachesNothing(t) ? "not heard" : t.hushed ? "not soloed" : t.silent ? "sound off" : t.paused ? "paused" : undefined);

/** What a person does to levels, pans and sends. */
export interface MixerActs {
  level: (track: string, value: number, exact?: number) => void; // "main" is Master. `exact`: what was typed, see `Reads`
  pan: (track: string, value: number, exact?: number) => void;
  mute: (track: string) => void;
  solo: (track: string) => void;
  /** All of them muted, or heard again, as one change. */
  muteTracks: (tracks: readonly string[], muted: boolean) => void;
  soloTracks: (tracks: readonly string[], soloed: boolean) => void;
  clearSolo: () => void;
  clearClipped: () => void; // Master's
  sendLevel: (feed: string, value: number, called: string, exact?: number) => void; // `called`: "Bass to Room"
  /** How a send that isn't there reads: nothing is sent. */
  unsent: () => Pick<Setting, "value" | "text"> & { read?: Reads; round?: Setting["round"] };
  /** Turns the knob of a send that isn't there, which makes it. All that one hand does, the making too, is one undo. */
  sendNew: (track: string, to: string, value: number, called: string, exact?: number) => void;
  sendTap: (cables: readonly string[], tap: Tap, called: string) => void;
  stopSending: (cable: string, called: string) => void;
  /** A new way from a track to another, to `main`, which is Master, or to a `new` one, made in the same edit. Without `level`,
   *  Master gets the plain connection. `effect`: the new one is named after it and has it, all of its sound through it. Nothing
   *  if nobody knows what became of it: that's been said. */
  sendOn: (track: string, to: string, level?: number, effect?: "room" | "echo") => Promise<SentOn | void>;
  /** The track goes to another, or to a `new` one, in full and no longer straight to Master, in one edit. Its other sends
   *  stay. Nothing if nobody knows what became of it: that's been said. */
  moveOn: (track: string, to: string) => Promise<SentOn | void>;
  /** Who else removed a track, and the way to have it back. Nothing if it was you, or nobody knows. */
  whoRemoved: (track: string, name: string) => { who: string; undo?: () => void } | undefined;
  volume: (to: Volume["db"]) => void | Promise<unknown>; // a hand has it here now. No edit, and there's nothing to undo
}
