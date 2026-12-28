// Says so when something loud goes on after the song has stopped or a key was let go, such as an echo that has run away.
import { useEffect, useRef } from "react";
import { useFrame } from "../look/index.ts";
import type { Act, Said } from "../views/model.ts";
import type { Dawai, Known } from "./dawai.ts";

/** How far from 0 a sound is, where 1 is full. These are guesses, to be changed once someone has listened. */
export const RINGING = {
  loud: 0.032, // −30 dB. An ordinary echo or room is quieter than this soon after a stop
  after: 2000, // so many ms after the stop, it gets a notice if it's louder
  quiet: 0.001, // −60 dB
  gone: 1000, // under `quiet` for so long, and the notice goes
  over: 4000, // under `quiet` for so long, and nothing rings any more from that stop. Longer: an echo can have gaps
};

/** It goes by Master, because that's what is really heard. */
export function useRinging(dawai: Dawai, { state, playback, songs }: Known, act: Act, say: (m: Said) => void, unsay: (id: string) => void) {
  // What's watched since the last stop, or since the last key was up while the song stood still: whether something goes on, or the notice that it did.
  const watch = useRef<{ since: number; said: boolean; quiet?: number }>(undefined);
  const last = useRef({ songs, heard: false }), newest = useRef(act), keysUp = useRef(0);
  newest.current = act;
  const there = state === "on", { playing, silent } = playback;
  useEffect(() => {
    const before = last.current;
    last.current = { songs, heard: there && playing && !silent };
    // It only begins where the person was hearing this song, and it has stopped.
    if (there && !playing && before.heard && before.songs === songs) watch.current = { since: performance.now(), said: false };
    else if (!there || playing || before.songs !== songs) { watch.current = undefined; unsay("ringing"); }
  }, [there, playing, silent, songs]);
  useFrame(() => {
    const now = performance.now(), { down, up } = dawai.keys(), isNew = up !== keysUp.current;
    keysUp.current = up;
    // A tried note is meant to sound for as long as its key is down. A notice that's there already stays.
    if (there && !playing && !watch.current?.said) {
      if (down && watch.current) watch.current.since = now;
      else if (!down && isNew) watch.current = { since: now, said: false };
    }
    const it = watch.current;
    if (!it) return;
    const loud = dawai.loud("main");
    it.quiet = loud < RINGING.quiet ? (it.quiet ?? now) : undefined;
    if (it.quiet !== undefined && now - it.quiet >= (it.said ? RINGING.gone : RINGING.over)) {
      watch.current = undefined;
      unsay("ringing");
      return;
    }
    if (it.said || loud <= RINGING.loud || now - it.since < RINGING.after) return;
    it.said = true; // once for each stop, also if it's closed
    const tracks = dawai.known().music?.tracks.map((t) => ({ name: t.name, loud: dawai.loud(t.id) })) ?? [];
    const loudest = tracks.filter((t) => t.loud > RINGING.loud).sort((a, b) => b.loud - a.loud)[0];
    say({ id: "ringing", stays: true, folds: true, text: `${loudest?.name ?? "Master"} is still ringing.`, actions: [{ name: "Silence it", onPress: () => newest.current.silence() }] });
  });
}
