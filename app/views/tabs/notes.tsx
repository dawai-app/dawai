// Notes, or Steps on drums: the clip's notes, and the tools that change them.
import { useState } from "react";
import { Blank, Button } from "../../look/index.ts";
import { ToolButtons } from "../buttons.tsx";
import { GridMenu, inWords } from "../grid.tsx";
import { Roll } from "../roll.tsx";
import { useKept } from "../kept.ts";
import { NAME, NOTHING, STRIP, reached, spanOf, type Chosen } from "../notes.ts";
import { mostRows, openHigh, rowsOf } from "../rows.ts";
import { tab, type TabPart } from "../slot.ts";
import { LoopLength } from "../typed.tsx";

export default tab({
  order: 10,
  name: (t) => (t.rows ? "Steps" : "Notes"),
  ofClip: true,
  Show: (p) => (p.openTrack ? <InOpenTrack {...p} /> : p.track.noNotes || !p.inClip ? <None {...p} /> : <Roll {...p} />),
  Tools: (p) => (<>
    {p.openTrack && <div className="loop">{p.inClip && <Loop {...p} />}</div>}
    <NoteTools {...p} />
    {p.openTrack && <CopyToClips {...p} />}
  </>),
});

/** The tools are told which notes are selected. */
function NoteTools(p: TabPart) {
  const [chosen] = useKept<Chosen>(p.kept, NAME, NOTHING), clip = p.inClip?.clip;
  const mine = clip && chosen.clip === p.inClip!.id ? reached(clip.notes, clip.beats).filter((n) => chosen.ids.has(n.id!)) : [];
  const line = (p.inClip ?? p.inSong).line;
  return <div className="tools"><ToolButtons {...p} step={() => inWords(p.grid, line.beat, !!p.track.rows)} clip={clip} {...(mine.length && { notes: mine.map((n) => n.id!), stretch: spanOf(mine) })} />{!p.openTrack && <><span className="gap" /><GridMenu grid={p.grid} onGrid={p.onGrid} line={(p.inClip ?? p.inSong).line} boxes={!!p.track.rows} /></>}</div>;
}

/** Above the tools of an open track. The bar is the song's where the clip starts, and a clip from the grid has its own. */
function Loop({ song, track, inClip, act }: TabPart) {
  const { clip, id, from } = inClip!;
  return <LoopLength key={id} song={song} clip={clip} at={track.placed.some((p) => p.clip === clip) ? from : undefined} act={act} />;
}

/** Under the tools of an open track. The clip there can be one from the grid, playing over the song. */
function CopyToClips({ track, inClip, act }: TabPart) {
  const id = inClip?.clip.id, inSong = id !== undefined && track.placed.some((p) => p.clip.id === id);
  return (
    <div className="with-tools apart">
      <Button small disabled={id === undefined} cannot={id !== undefined && !inSong ? "This clip is in Clips already." : undefined} onPress={() => void act.copyToClips([id!])}>Copy to Clips</Button>
    </div>
  );
}

/** As high as the track's largest clip needs, and it stays so until the track is closed: whatever clip is in sight, and
 *  whatever anyone changes, the page below doesn't move. Only a first sound that plays notes makes it higher. */
function InOpenTrack(p: TabPart) {
  const { track } = p, [sized, stay] = useState<{ high: number; most: number }>();
  if (!sized && !track.noNotes) { const most = mostRows(track); stay({ high: openHigh(rowsOf(track.rows, []), most), most }); }
  return track.noNotes ? <div className="lane" style={{ height: sized && sized.high + STRIP }}><p className="none inside">{says(p.track)}</p></div> : <Roll {...p} sized={sized} />;
}

const says = (t: Pick<TabPart["track"], "nodes">) => (t.nodes.length ? "This track has nothing that plays notes." : "No sound yet.");
/** Below Clips and Sound, in place of the notes: nothing plays them, or there's no clip. */
function None({ track, act }: Pick<TabPart, "track" | "act">) {
  return <div className="lane"><Blank title={track.noNotes ? says(track) : "No clip yet"} action={track.noNotes ? undefined : { name: "Add a clip", onPress: () => void act.addClip(track.id) }} /></div>;
}
