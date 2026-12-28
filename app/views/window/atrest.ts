// The song and the time as the window draws them: at rest while there's trouble, and dim while nothing is heard.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { gone, useFrame } from "../../look/index.ts";
import { position } from "../bars.ts";
import type { Now, Song, Track, Trouble } from "../model.ts";
import type { Timeline } from "../timeline.ts";

export function useAtRest({ live, trouble, none, line }: { live: { song: Song; now: Now }; trouble?: Trouble; none: boolean; line: Timeline }) {
  const lastBeat = useRef(live.now.beat()); // so the position stays put
  // Most songs have loaded before anyone could read how far it is, so the notice waits half a second.
  const [long, setLong] = useState(false), loads = !!live.song.loading;
  useEffect(() => {
    if (!loads) return;
    const t = setTimeout(() => setLong(true), 500);
    return () => { clearTimeout(t); setLong(false); };
  }, [loads]);
  const left = long && !trouble && !none ? live.song.loading : undefined;
  const busy = left && { name: `Loading samples: ${left.done} of ${left.of}`, done: left.done / left.of, aloud: "Loading samples" };
  if (!trouble) lastBeat.current = live.now.beat();
  const silent = live.now.silent !== undefined; // bright means heard, so nothing lights up then
  const paused = !live.now.playing; // nor then, though the playhead stays bright
  const song = useMemo(() => {
    const { tracks, going } = live.song, all = (change: Partial<Track>) => ({ tracks: tracks.map((t) => ({ ...t, ...change })), ...(going && { going: going.map((t) => ({ ...t, ...change })) }) });
    return trouble ? { ...live.song, ...all({ hushed: true, launched: undefined, waiting: undefined }), ...(live.song.master && { master: { ...live.song.master, hushed: true } }), people: live.song.people.filter((p) => p.shape === 0) } : silent || paused ? { ...live.song, ...all({ silent, paused }) } : live.song;
  }, [live.song, trouble, silent, paused]);
  const now = useMemo<Now>(() => (trouble ? { ...live.now, playing: false, silent: undefined, agentsHeard: false, beat: () => lastBeat.current, loudness: undefined, meter: live.now.meter && (() => gone) } : silent ? { ...live.now, meter: live.now.meter && (() => gone) } : live.now), [live.now, trouble, silent]);

  useLayoutEffect(() => { line.song = song; }, [line, song]);
  useFrame(() => { if (!trouble) line.step(now.beat(), now.playing); });
  return { song, now, busy };
}

/** What's sounding can change at each beat, so the views look again then: at each of the bar's own beats, which in 7/8 are
 *  eighths, and at each quarter note. Everything that moves in between is drawn. Paused, they look at every change of place. */
export function useEachBeat(song: Song, now: Now) {
  const [, look] = useState(""), last = useRef("");
  useFrame(() => {
    const beat = now.beat(), here = `${position(song, beat)} ${now.playing ? Math.floor(beat) : beat}`;
    if (here !== last.current) look((last.current = here));
  });
}
