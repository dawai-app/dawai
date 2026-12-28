// Listening to a sound or a recording before using it. It's never in the song. How loud it is, is dawai's to say: as loud
// as it would be once added, then the person's Volume. So the window says nothing about loudness, and holds one sound at
// a time.
import { reason } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Silent } from "./messages.ts";
import type { Id } from "./records.ts";
import { nextNote } from "./notes.ts";
import type { Heard } from "../views/model.ts";

/** dawai lets go of it by itself after this long. */
const LASTS = 30_000;

const UNHEARD: Readonly<Record<Silent, string>> = {
  "muted": "Master is muted",
  "not soloed": "Another track is soloed",
  "no instrument": "It can’t play notes",
  "not loaded": "Still loading",
};

/** What ends the one that's playing, for each dawai. */
const playing = new WeakMap<Dawai, () => void>();

/** A pause, or "Silence it", has ended it. */
export const quiet = (dawai: Dawai) => playing.get(dawai)?.();

/** dawai's waveform of what was heard. `since`: when its sound began, by `performance.now()`. */
export interface Wave { seconds: number; parts: number[]; since: number }

/** `over` is called when it ends by anything but what this gives back, which stops it. `said`: why nothing is heard, in a
 *  few words. `wrong`: why dawai wouldn't play it. `heard`: how long it's heard, in ms, if that's shorter than it's held:
 *  `over` is then called at that time too, and the note is left to ring until something else ends it.
 *  `shaped` is called with its waveform, which comes a moment later, also if it has been stopped by then. Once another sound
 *  is pressed, this one's is left out. */
export function listening(dawai: Dawai, ask: Dawai["ask"]) {
  return (what: Heard, over: (said?: string, wrong?: string) => void, heard?: number, shaped?: (wave: Wave) => void): (() => void) => {
    quiet(dawai);
    const note = nextNote();
    let since = performance.now();
    // A saved rack's note ends by itself, and only its waveform says how long it's heard.
    dawai.waveform = (m) => {
      if (m.note !== note) return;
      shaped?.({ seconds: m.seconds, parts: m.parts, since });
      if ("saved" in what && !done) gone = setTimeout(() => over(), since + m.seconds * 1000 - performance.now());
    };
    // One from a folder or a saved rack is made ready first.
    const readied = "in_folder" in what || "saved" in what;
    let { turn, playing: was } = dawai.known().playback, done = false;
    const stop = () => {
      if (done) return;
      done = true;
      clearTimeout(ends);
      clearTimeout(gone);
      unwatch();
      playing.delete(dawai);
      void ask("let_go_note", { note });
    };
    const ended = (said?: string, wrong?: string) => {
      if (done) return;
      stop();
      over(said, wrong);
    };
    const ends = setTimeout(() => ended(), LASTS);
    const short = heard !== undefined && heard < LASTS;
    // For one that's made ready first, how long it's heard counts from when it's answered.
    let gone = short && !readied ? setTimeout(() => over(), heard) : undefined;
    const unwatch = dawai.watch(() => {
      const { state, playback: now } = dawai.known();
      // A pause ends it, and so does an agent's Play with the sound off.
      const paused = !now.playing && (was || now.turn !== turn);
      ({ turn, playing: was } = now);
      if (state !== "on" || paused || (now.playing && now.silent)) ended();
    });
    playing.set(dawai, () => ended());
    const sound = "sound" in what ? { sound: what.sound } : "in_folder" in what ? { in_folder: what.in_folder } : "saved" in what ? { saved: what.saved } : { sample: what.sample as Id };
    void ask("try_sound", { ...sound, velocity: 100, note }).then((o) => {
      if (readied) since = performance.now(); // it begins about now
      if (o.is === "refused") ended(undefined, `You didn’t hear it: ${reason(o.why)}`);
      else if (o.is !== "done") ended();
      else if (o.silent) ended(UNHEARD[o.silent]);
      else if (short && "in_folder" in what && !done) gone = setTimeout(() => over(), heard);
    });
    return stop;
  };
}
