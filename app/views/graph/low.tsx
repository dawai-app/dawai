// The low graph: a track's graph for the panel below, where there's little height. It takes what a tab takes, so it can
// stand where the Sound tab does: the host gives it `barEnd` for "+ Add", and says so itself when the track is leaving.
import soundTab from "../tabs/sound.tsx";
import type { TabPart } from "../slot.ts";
import { EndOfGraph, GraphEnd } from "./end.tsx";
import "./low.css";

export function LowGraph(p: TabPart) {
  const { song, now, act, track } = p;
  return (
    <div className="graph-low">
      <EndOfGraph key={track.id} value={(pick) => <GraphEnd song={song} now={now} act={act} track={track} pick={pick} />}>
        <soundTab.Show {...p} />
      </EndOfGraph>
    </div>
  );
}
