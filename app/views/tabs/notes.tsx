// Notes, or Steps on drums: the clip's notes, and the tools that change them.
import { Blank, Button } from "../../look/index.ts";
import { ToolButtons } from "../buttons.tsx";
import { OneRow } from "../onerow.tsx";
import { GridMenu, inWords } from "../grid.tsx";
import { Roll } from "../roll.tsx";
import { useKept } from "../kept.ts";
import { NAME, NOTHING, reached, spanOf, type Chosen } from "../notes.ts";
import { hasBox, playedThrough } from "../model.ts";
import { tab, type TabPart } from "../slot.ts";

export default tab({
  order: 10,
  name: (t) => (t.rows ? "Steps" : "Notes"),
  ofClip: true,
  Show: (p) => (p.track.noNotes || !p.inClip ? <None {...p} /> : <Roll {...p} inClip={p.inClip} />),
  Tools: NoteTools,
});

/** The tools are told which notes are selected. */
function NoteTools(p: TabPart) {
  const [chosen] = useKept<Chosen>(p.kept, NAME, NOTHING), clip = p.inClip?.clip;
  const mine = clip && chosen.clip === p.inClip!.id ? reached(clip.notes, clip.beats).filter((n) => chosen.ids.has(n.id!)) : [];
  const line = (p.inClip ?? p.inSong).line;
  return <OneRow end={<><span className="gap" /><GridMenu grid={p.grid} onGrid={p.onGrid} line={line} boxes={!!p.track.rows} /></>}><ToolButtons {...p} step={() => inWords(p.grid, line.beat, !!p.track.rows)} clip={clip} {...(mine.length && { notes: mine.map((n) => n.id!), stretch: spanOf(mine) })} /></OneRow>;
}

/** In Song. The clip shown there can be one from the grid, playing over the song. */
export function CopyToClips({ track, inClip, act }: TabPart) {
  const id = inClip?.clip.id, inSong = id !== undefined && track.placed.some((p) => p.clip.id === id);
  return <Button small disabled={id === undefined} cannot={id !== undefined && !inSong ? "This clip is in Clips already." : undefined} onPress={() => void act.copyToClips([id!])}>Copy to Clips</Button>;
}

const says = (song: TabPart["song"], t: TabPart["track"]) => (hasBox(t) ? "This track has nothing that plays notes." : playedThrough(song, t) ?? "No sound yet.");
/** In place of the notes: nothing plays them, or there's no clip. */
function None({ song, track, addClip }: Pick<TabPart, "song" | "track" | "addClip">) {
  return <div className="lane none-here"><Blank title={track.noNotes ? says(song, track) : "No clip yet"} action={track.noNotes ? undefined : { name: "Add a clip", onPress: addClip }} /></div>;
}
