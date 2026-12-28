// The large graph: the list of tracks at the left, and beside it the chosen track's graph, or the whole song. It takes what
// the Sound view takes, so it can stand in its place.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Blank, Choices, cannotYet, trackVars, useArrows } from "../../look/index.ts";
import { useKept } from "../kept.ts";
import { cancelItem, saidLeaving } from "../leaving.tsx";
import { lettersOf } from "../mixer/letters.ts";
import { Lettered } from "../mixer/sends.tsx";
import { drawn, notYet, whyLeaving, type Channel, type Track } from "../model.ts";
import { Guard } from "../row.tsx";
import type { Opened, TabPart } from "../slot.ts";
import { Sound } from "../tabs/sound.tsx";
import { nameAloud, TrackName } from "../trackname.tsx";
import { useNameMenu } from "../trackselect.ts";
import { NoTracks, type ViewProps, type WithEditor } from "../views.tsx";
import { EndOfGraph, GraphEnd } from "./end.tsx";
import { heard } from "./wholeplaces.ts";
import { Pictured } from "./picture.tsx";
import { WholeSong } from "./whole.tsx";
import "./large.css";

const SHOWS = ["Track", "Whole song"] as const;
export function GraphView(p: ViewProps & WithEditor & { macroAt: (id: string) => HTMLElement | null | undefined }) {
  const { part, keeping, selected, onSelect, opened } = p, { song, act } = part;
  const [whole, setWhole] = useKept(keeping.of("graph", ""), "whole", false);
  // What a tab was asked to open is kept until the track's graph is there to take it. It may be asked from the whole song.
  const asked = useRef<Opened>(undefined);
  if (opened?.tab === "sound") asked.current = opened;
  const wanted = asked.current, showsWhole = whole && !wanted;
  useLayoutEffect(() => { if (whole && wanted) setWhole(false); }, [wanted]);
  useEffect(() => { if (!showsWhole) asked.current = undefined; });
  // Out of the whole song, what had the keyboard is gone. It goes to the track that's shown, unless the graph took it.
  const view = useRef<HTMLDivElement>(null), was = useRef(showsWhole);
  useEffect(() => {
    if (was.current && !showsWhole && document.activeElement === document.body) view.current?.querySelector<HTMLElement>(".graph-rail [aria-pressed=true]")?.focus();
    was.current = showsWhole;
  });
  const tracks = drawn(song);
  if (!tracks.length) return <NoTracks act={act} />;
  const track: Channel = (selected === "main" ? song.master : tracks.find((t) => t.id === selected)) ?? tracks[0]!;
  const quiet = !heard(song, track, p.part.now.beat());
  const show = (to: string) => { setWhole(false); onSelect(to); };
  return (
    <div ref={view} className="graph-view">
      {!showsWhole && <Rail {...p} tracks={tracks} chosen={track.id} onChoose={show} />}
      {/* A sound file dropped on a track with no sound makes it a sampler, on its graph as on its name. */}
      <div className="graph-main" data-drop-track={showsWhole || track.id === "main" ? undefined : track.id} data-quiet={quiet || undefined}>
        <Shown {...p} track={track} whole={showsWhole} opened={wanted?.track === track.id ? wanted : undefined}
          tracks={tracks} onGraph={show} onShow={(to) => setWhole(to === "Whole song")} />
      </div>
    </div>
  );
}

/** The line above, and what's chosen there. The line stays when something else is chosen, so the keyboard stays on it. */
function Shown(p: ViewProps & WithEditor & { macroAt: (id: string) => HTMLElement | null | undefined; track: Channel; whole: boolean; tracks: Track[]; onGraph: (track: string) => void; onShow: (to: (typeof SHOWS)[number]) => void }) {
  const { part, keeping, track, whole, onShow } = p, { song, now, act } = part;
  // Where the Sound tab puts "+ Add".
  const [barEnd, setBarEnd] = useState<Element | null>(null);
  const main = track.id === "main", t = track as Track;
  const tab: TabPart = {
    ...part, track: t, barEnd, kept: keeping.of("sound", track.id), alongSong: false, opened: p.opened, addClip: () => void act.addClip(track.id),
    inSong: { line: keeping.near(song, now.beat()), at: now.beat },
  };
  return (<>
    <div className={whole ? "graph-bar whole" : "graph-bar"}>
      <Choices tabs label="Show" options={SHOWS} value={whole ? "Whole song" : "Track"} onChoose={onShow} />
      {!whole && <b className="track-name" style={main ? undefined : trackVars(t.colour)}>{main ? track.name : <Lettered letter={lettersOf(song).get(t.id)} colour={t.colour}>{track.name}</Lettered>}</b>}
      {whole && <span className="dim">Thick: output. Thin: sends.</span>}
      <span className="bar-end" ref={setBarEnd} />
      <span className="gap" />
    </div>
    {whole ? <WholeSong {...p} selected={track.id} />
    : !main && t.leaving ? <Blank title={`${whyLeaving(t)!.slice(0, -1)}, so it can’t be changed.`} action={cancelItem(act, t.leaving)} />
    : (
      <EndOfGraph key={track.id} value={(pick) => <GraphEnd song={song} now={now} act={act} track={track} pick={pick} />}>
        <Pictured value><Guard name="Sound"><Sound {...tab} /></Guard></Pictured>
      </EndOfGraph>
    )}
  </>);
}

function Rail({ part: { song, act }, tracks, chosen, onChoose }: ViewProps & { tracks: Track[]; chosen: string; onChoose: (track: string) => void }) {
  const arrows = useArrows<HTMLElement>("list"), letters = lettersOf(song);
  const add = async () => { const made = await act.addTrack(); if (made) onChoose(made.id); };
  return (
    <nav className="graph-rail" aria-label="Tracks" {...arrows}>
      {tracks.map((t) => <RailTrack key={t.id} act={act} track={t} letter={letters.get(t.id)} chosen={chosen === t.id} onPress={() => onChoose(t.id)} />)}
      {/* "track-name": it's where a press still goes while something is being picked. */}
      <button type="button" className="track-name add" data-item {...cannotYet(notYet(act, "addTrack"), () => void add())}>+ Track</button>
      {song.master && <button type="button" className="track-name master" data-item data-track-name="main" data-chosen={chosen === "main"} aria-pressed={chosen === "main"} onClick={() => onChoose("main")}><span>Master{song.master.clipped ? <> <span className="clipped-word">clipped</span></> : null}</span></button>}
    </nav>
  );
}

function RailTrack({ act, track: t, letter, chosen, onPress }: { act: ViewProps["part"]["act"]; track: Track; letter?: string; chosen: boolean; onPress: () => void }) {
  const { props, menu, press } = useNameMenu(act, t);
  return (<>
    <button type="button" className={"track-name" + (t.leaving ? " leaving" : t.coming?.whole ? " coming" : "")} data-item data-chosen={chosen} data-track-name={t.id} data-drop-track={t.id} aria-pressed={chosen} aria-label={[letter, nameAloud(t), t.leaving && saidLeaving(t.leaving)].filter(Boolean).join(", ")} style={trackVars(t.colour)} onClick={(e) => press(e, onPress)} {...props}><Lettered letter={letter} colour={t.colour}>{t.changed ? <TrackName track={t} /> : <span className="cut">{t.name}</span>}</Lettered></button>
    {menu}
  </>);
}
