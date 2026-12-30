// What each track plays in place of its timeline, and what's waiting to change that: from what dawai says to what the views draw.
import type { Person } from "../look/index.ts";
import type { Change, Changed, Clip, Track } from "../views/model.ts";
import type { Dawai, Known } from "./dawai.ts";
import type { Plays, Waiting } from "./messages.ts";
import type { Id } from "./records.ts";

/** The place of the clip in the track's grid. One that isn't there any more leaves the track silent. */
function launched(t: Track, plays?: Plays): Track["launched"] {
  if (!plays) return undefined;
  if (!("clip" in plays) || plays.gone) return "stopped";
  const slot = t.clips.findIndex((c) => c?.id === plays.clip);
  return slot < 0 ? "stopped" : slot;
}

/** The launch or stop that's waiting for a track: the soonest. Of two at one moment the person's wins, and otherwise the latest. */
function nextOf(t: Track, waiting: readonly Waiting[], you: string) {
  let found: { slot: number | "stop"; by: Waiting } | undefined;
  for (const w of waiting) for (const does of w.does ?? []) {
    let slot: number | "stop";
    if ("stop" in does && does.stop === t.id) slot = "stop";
    else if ("launch" in does) slot = t.clips.findIndex((c) => c?.id === does.launch);
    else continue;
    if (slot === -1) continue;
    if (!found || (w.lands?.running === found.by.lands?.running && (w.who === you || found.by.who !== you))) found = { slot, by: w };
  }
  return found;
}

/** When it happens, in the words on the button: "Next bar", "Stops in 4 bars", "On Play". `change`: the same one, counted in
 *  bars. `before`: what it does, as "Stops". One that's held for a recording waits for that, also while nothing plays. */
function when(w: Waiting, change: Change | undefined, playing: boolean, before?: "Stops" | "Back") {
  const words = w.held && w.loading.length ? "when loaded" : w.after_the_end ? "after the end marker" : !playing ? "on Play" : w.not_while_looping ? "not while looping" : change?.loading ? "when loaded" : change?.when ? change.when
    : w.asked === "now" || w.asked === "beat" ? "next beat" : (change?.bar ?? 1) <= 1 ? "next bar" : `in ${Math.ceil(change!.bar)} bars`;
  if (before) return `${before} ${words}`;
  return words === "on Play" ? "On Play" : words[0]!.toUpperCase() + words.slice(1);
}

/** What "Back to the song" says while every track's way back is waiting: the soonest. */
export function backOf({ waiting, playback }: Pick<Known, "waiting" | "playback">, coming: readonly Change[]) {
  const w = waiting.find((x) => x.does?.some((d) => "back" in d && d.back === "all"));
  return w && when(w, coming.find((c) => c.id === String(w.number)), playback.playing, "Back");
}

// So a track that's the same as last time is the same object, and isn't drawn again.
const made = new WeakMap<Track, { says: string; track: Track }>();

/** The tracks with what dawai says each one plays, what's waiting and who asked. */
export function playingOf(tracks: Track[], { plays, waiting, you, playback, solo }: Pick<Known, "plays" | "waiting" | "you" | "playback" | "solo">, coming: readonly Change[], who: ReadonlyMap<string, Person>, marks?: ReadonlyMap<string, Changed>): Track[] {
  const now = new Map(plays.map((p) => [p.track as string, p]));
  const soloed = new Map(solo?.tracks.map((s) => [s.track as string, s.by])), shut = new Set<string>(solo?.unheard);
  return tracks.map((t) => {
    const is = launched(t, now.get(t.id)), next = nextOf(t, waiting, you);
    const changed = marks?.get(t.id), by = soloed.get(t.id), hushed = shut.has(t.id), soloedBy = by === undefined ? undefined : who.get(by) ?? { name: "Someone", shape: 1 as const };
    if (is === undefined && !next && !soloedBy && !hushed && !changed) return t;
    let asked: Track["waiting"];
    if (next) {
      const change = coming.find((c) => c.id === String(next.by.number));
      asked = { slot: next.slot, who: who.get(next.by.who) ?? { name: "Someone", shape: 1 }, text: when(next.by, change, playback.playing, next.slot === "stop" ? "Stops" : undefined) };
    }
    const says = JSON.stringify([is, asked, soloedBy, hushed, changed]), was = made.get(t);
    if (was?.says === says) return was.track;
    const track = { ...t, ...(is !== undefined && { launched: is }), ...(asked && { waiting: asked }), ...(soloedBy && { soloed: true, soloedBy }), ...(hushed && { hushed }), ...(changed && { changed }) };
    made.set(t, { says, track });
    return track;
  });
}

/** How far through a launched clip is, 0 to 1. It started at its own `from`, when `since` had been played in all. */
export function launchedAt(plays: readonly Plays[], track: string, clip: Clip, dawai: Pick<Dawai, "song" | "running">) {
  const p = plays.find((x) => x.track === track);
  if (!p || !("clip" in p)) return 0;
  const beats = (dawai.song.is(p.clip as Id, "clip")?.from ?? 0) + dawai.running() - p.since;
  return (((beats % clip.beats) + clip.beats) % clip.beats) / clip.beats;
}
