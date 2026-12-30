// The low graph: a track's graph for the panel below, where there's little height. It takes what a tab takes, so it can
// stand where the Sound tab does: the host gives it `barEnd` for "+ Add", and says so itself when the track is leaving.
import { Sound } from "../tabs/sound.tsx";
import type { TabPart } from "../slot.ts";
import { EndOfGraph, GraphEnd } from "./end.tsx";
import { Pictured } from "./picture.tsx";
import { heard } from "./wholeplaces.ts";
import "./low.css";
import "./picture.css";

export function LowGraph(p: TabPart) {
  const { song, now, act, track } = p;
  return (
    <div className="graph-low" data-quiet={!heard(song, track, now.beat()) || undefined}>
      <EndOfGraph key={track.id} value={(pick) => <GraphEnd song={song} now={now} act={act} track={track} pick={pick} />}>
        <Pictured value><Sound {...p} /></Pictured>
      </EndOfGraph>
    </div>
  );
}
