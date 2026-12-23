// Notes, or Steps on drums: the clip's notes, and the tools that change them.
import { Blank } from "../../look/index.ts";
import { ToolButtons } from "../buttons.tsx";
import { GridMenu } from "../grid.tsx";
import { Roll } from "../roll.tsx";
import { notYet } from "../model.ts";
import { tab, type TabPart } from "../slot.ts";

export default tab({
  order: 10,
  name: (t) => (t.rows ? "Steps" : "Notes"),
  ofClip: true,
  Show: ({ inClip, ...p }) => (p.track.noNotes || !inClip ? <None {...p} /> : <Roll {...p} inClip={inClip} />),
  Tools: (p) => <div className="tools"><ToolButtons {...p} clip={p.inClip?.clip} />{!p.openTrack && <><span className="gap" /><GridMenu grid={p.grid} onGrid={p.onGrid} line={(p.inClip ?? p.inSong).line} boxes={!!p.track.rows} /></>}</div>,
});

/** In place of the notes: nothing plays them, or there's no clip. */
function None({ track, openTrack, act }: Pick<TabPart, "track" | "openTrack" | "act">) {
  const title = track.noNotes ? "This track has nothing that plays notes." : "No clip yet";
  if (openTrack) return <div className="lane"><p className="none inside">{track.noNotes ? title : "No clip here."}</p></div>;
  return <div className="lane"><Blank title={title} action={track.noNotes ? undefined : { name: "Add a clip", cannot: notYet(act, "addClip"), onPress: () => {} }} /></div>;
}
