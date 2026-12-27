// Going to a clip or a track that something is about.
import type { Act, Now, Song, Trouble, View } from "../model.ts";
import type { Picked } from "../picked.ts";
import type { Timeline } from "../timeline.ts";

export function showing({ song, now, act, trouble, line, picked, setView, select, setBelow, pick }: { song: Song; now: Now; act: Act; trouble?: Trouble; line: Timeline; picked: Picked; setView: (view: View) => void; select: (track: string) => void; setBelow: (view: "Song", open: boolean) => void; pick: (track: string) => void }) {
  // A clip in Song that a notice can show: picked, and in sight.
  const toClip = (id: string) => {
    const track = trouble ? undefined : song.tracks.find((t) => t.placed.some((p) => p.clip.id === id)), there = track?.placed.find((p) => p.clip.id === id);
    if (!track || !there) return;
    setView("Song");
    select(track.id);
    picked.choose([id], { track: track.id, at: there.from });
    line.reveal(there.from);
    if (!line.shows(now.beat())) line.following = false;
    intoSight(track.id);
  };
  const intoSight = (track: string) => requestAnimationFrame(() => document.querySelector(`[data-track-name="${CSS.escape(track)}"]`)?.scrollIntoView({ block: "nearest" }));
  /** "Show in the song": a clip on the timeline as above, and otherwise its track, opened as by pressing its name. */
  const inTheSong = ({ track, clip }: { track: string; clip?: string }) => {
    if (clip !== undefined) return toClip(clip);
    setView("Song");
    select(track);
    setBelow("Song", true);
    intoSight(track);
  };
  /** "Show" in Measurements: that track, and while nothing plays, the song goes to that beat. */
  const showMeasured = (track: string, beat?: number) => {
    pick(track);
    intoSight(track);
    if (beat === undefined || now.playing || act.cannot?.has("seek")) return;
    act.seek(beat);
    line.reveal(beat);
    if (!line.shows(beat)) line.following = false;
  };
  return { toClip, intoSight, inTheSong, showMeasured };
}
