// Notes, or Steps on drums: the clip's notes, and the tools that change them.
import { useState } from "react";
import { Blank } from "../../look/index.ts";
import { ToolButtons } from "../buttons.tsx";
import { GridMenu } from "../grid.tsx";
import { Roll } from "../roll.tsx";
import { mostRows, openHigh, rowsOf } from "../rows.ts";
import { tab, type TabPart } from "../slot.ts";

export default tab({
  order: 10,
  name: (t) => (t.rows ? "Steps" : "Notes"),
  ofClip: true,
  Show: (p) => (p.openTrack ? <InOpenTrack {...p} /> : p.track.noNotes || !p.inClip ? <None {...p} /> : <Roll {...p} />),
  Tools: (p) => <div className="tools"><ToolButtons {...p} clip={p.inClip?.clip} />{!p.openTrack && <><span className="gap" /><GridMenu grid={p.grid} onGrid={p.onGrid} line={(p.inClip ?? p.inSong).line} boxes={!!p.track.rows} /></>}</div>,
});

/** As high as the track's largest clip needs, and it stays so until the track is closed: whatever clip is in sight, and
 *  whatever anyone changes, the page below doesn't move. Only a first sound that plays notes makes it higher. */
function InOpenTrack(p: TabPart) {
  const { track } = p, [high, stay] = useState<number>();
  if (high === undefined && !track.noNotes) stay(openHigh(rowsOf(track.rows, []), mostRows(track)));
  return track.noNotes ? <None {...p} high={high} /> : <Roll {...p} high={high} />;
}

/** In place of the notes: nothing plays them, or below Clips and Sound, there's no clip. */
function None({ track, openTrack, high }: Pick<TabPart, "track" | "openTrack"> & { high?: number }) {
  const [title, more] = track.noNotes ? ["This track has nothing that plays notes.", "Add a sound from Sounds."] : ["No clip yet"];
  if (openTrack) return <div className="lane" style={{ height: high }}><p className="none inside">{title} {more}</p></div>;
  return <div className="lane"><Blank title={title!} action={more ? undefined : { name: "Add a clip", onPress: () => {} }}>{more}</Blank></div>;
}
