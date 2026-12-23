// The arranging mock-ups. Run `npx vite --config drafts/arranging/vite.config.ts` in app/, then open port 5313.
// ?state=usual, picked, drag, waiting, full or empty. ?open=bass or kick opens a track. ?view=Clips&open=bass shows the editor below Clips.
// With an open track: &notes selects two, &agent=waiting, landed or forward, &panel=Swing. &still stops the playhead, for pictures.
// &times opens the panel for tempo, signature and key, &nokey has none, &at=70 puts the playhead at a beat, &menu=bass opens a track's menu.
import { useCallback, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { Choices, trackVars, useFrame } from "../../look/index.ts";
import { moss, pico, you } from "../../gallery/song.ts";
import { TICKS_PER_QUARTER, TimeMap } from "../../time/map.ts";
import { AgentsPanel, Frame, Macros, Road, TopBar } from "../../views/frame.tsx";
import type { Act, Now, Song } from "../../views/model.ts";
import "../../views/views.css";
import "./draft.css";
import { ClipsView } from "../../views/views.tsx";
import { Keeping } from "../../views/kept.ts";
import { slots } from "../../views/slots.ts";
import { GridMenu, type Grid } from "../../views/grid.tsx";
import { Stretch } from "../../views/timeline.ts";
import { Automation, Fills } from "./lanes.tsx";
import { NoteEditor, withIds } from "./notes.tsx";
import { barAt, barsUntil, clips, key, sections, signatures, tempoAt, tempos, tracks, useTimes, type Bar } from "./song.ts";
import { Timeline } from "./timeline.tsx";
import { Times } from "./times.tsx";

const ask = new URLSearchParams(location.search), state = ask.get("state") ?? "usual", still = ask.has("still");

function Page() {
  const changed = useTimes(), all = useMemo(() => barsUntil(2000), [changed]); // eslint-disable-line
  const [about, setAbout] = useState<number>();
  const [playing, play] = useState(!still || state === "waiting"), [jump, setJump] = useState<Bar | undefined>(state === "waiting" ? all[16] : undefined);
  const place = useRef({ beat: Number(ask.get("at") ?? 18.3), since: performance.now() });
  const beat = useCallback(() => place.current.beat + (playing && !still ? ((performance.now() - place.current.since) / 1000) * (122 / 60) : 0), [playing]);
  const seek = useCallback((to: number) => { place.current = { beat: to, since: performance.now() }; }, []);
  const bar = useRef(0);
  useFrame(() => {
    const now = barAt(all, beat()).number;
    if (now !== bar.current && bar.current && jump && !still) { seek(jump.at); setJump(undefined); }
    bar.current = barAt(all, beat()).number;
  });
  const act = useMemo(() => new Proxy({}, { get: (_, name) => (name === "play" ? () => { const b = beat(); place.current = { beat: b, since: performance.now() }; play((p) => !p); } : name === "cancel" ? (id: string) => id === "jump" && setJump(undefined) : () => {}) }) as Act, [beat]);
  const now: Now = { playing, beat, clipAt: () => 0, meter: () => () => 0 };
  const agents = state === "empty" ? [] : [{ id: "c1", who: moss, text: "Lead: bring back “Bell line”", track: "lead", bar: 3 }];
  // What's true at the playhead, so the button counts up through a glide.
  const truth = () => { const s = signatures.findLast((x) => x.at <= beat() + 1e-6) ?? signatures[0]!; return { tempo: Math.round(tempoAt(beat())), metre: `${s.top}/${s.bottom}` }; }, [, look] = useState(""), heard = truth();
  useFrame(() => look(JSON.stringify(truth())));
  const time = useMemo(() => new TimeMap(signatures.map((s) => ({ ...s, at: s.at * TICKS_PER_QUARTER })), tempos.map((t) => ({ at: t.at * TICKS_PER_QUARTER, bpm: t.bpm, glides: t.then === "line" }))), [changed]); // eslint-disable-line
  const song: Song = {
    name: "Sevens", bars: 200, time, tempo: heard.tempo, metre: heard.metre, key: key ? `${key.note} ${key.mode}` : "No key", sections: sections.map((s) => ({ name: s.name, bar: barAt(all, s.at).number - 1, bars: 8 })),
    tracks: [{ id: "lead", name: "Lead", colour: 5, clips: [], placed: [], level: 0.7, levelText: "", nodes: [], controls: [], fills: [] }],
    macros: [["Energy", 0.35], ["Dirt", 0.2], ["Space", 0.3]].map(([name, value]) => ({ id: name as string, name: name as string, value: value as number, text: `${Math.round((value as number) * 100)} %`, moves: [], movesMacros: [] })),
    coming: [...(jump ? [{ id: "jump", who: you, text: `jump to bar ${jump.number}`, bar: 1 }] : []), ...agents], happened: [], players: [], people: [{ ...you, is: "working" }, { ...moss, is: "working" }, { ...pico, is: "here" }],
  };
  return (
    <><Frame top={<TopBar none={false} saveAsked={0} song={song} now={now} view="Song" act={act} onView={() => {}} saved="yes" unheard={false} changing={false} onChanging={() => {}} agents connecting={false} onConnecting={() => {}} />} macros={<Macros song={song} act={act} knobs={() => {}} />} road={<Road song={song} now={now} onOpen={() => {}} />} side={<AgentsPanel song={song} act={act} agents onConnect={() => {}} />} panel="Agents" onPanel={() => {}}>
      {ask.get("view") === "Clips" ? <Below all={all} beat={beat} song={song} now={now} act={act} /> : <Timeline time={time} beat={beat} playing={playing} seek={seek} waitingJump={jump} onSeek={setJump} onMark={setAbout} />}
    </Frame><Times beat={beat} playing={playing} bars={all} about={about} onAbout={setAbout} /></>
  );
}
const SONG_LINE = new Stretch(() => [], [0, 16]);
SONG_LINE.wide = 800;
const KEEPING = new Keeping();
function Below({ all, beat, song, now, act }: { all: Bar[]; beat: () => number; song: Song; now: Now; act: Act }) {
  const id = ask.get("open") ?? "bass", track = tracks.find((t) => t.id === id)!, [grid, setGrid] = useState<Grid>({ by: "zoom", triplets: false });
  // In the grid a clip starts at nought, and its bars are its own.
  const first = useMemo(() => { const c = clips.find((x) => x.track === id)!; return { clip: { ...c, at: 0, from: 0, long: c.loop }, notes: withIds(c.notes, track.rows ? 0 : 36) }; }, [id, track]);
  const own = useMemo(() => barsUntil(64, [{ at: 0, top: 4, bottom: 4 }]), []);
  const shown = { ...song, tracks: tracks.map((t) => ({ ...song.tracks[0]!, id: t.id, name: t.name, colour: t.colour, rows: t.rows?.map((name, i, all) => ({ name, note: all.length - 1 - i })), clips: clips.filter((c) => c.track === t.id).slice(0, 3).map((c) => ({ name: c.name, beats: c.loop, notes: c.notes })) })) };
  const names = [track.rows ? "Steps" : "Notes", "Sound", "Automation", "Fills"], [tab, setTab] = useState(ask.get("tab") ?? names[0]!);
  const extra = <><b className="track-name">{track.name}</b><Choices tabs label="What to edit" options={names} value={tab} onChoose={setTab} /></>;
  // The song's own bars, round the playhead.
  const near = (): [number, number] => { const from = Math.floor(beat() / 16) * 16; return [from, from + 16]; };
  const lane = { track, clip: first.clip, bars: own, range: (): [number, number] => [0, first.clip.long], beat: () => beat() % first.clip.long, grid, song: { bars: all, range: near, beat } };
  return (
    <>
      <ClipsView part={{ song: shown, now, act, grid, onGrid: setGrid, open: () => {} }} keeping={KEEPING} selected={id} onSelect={() => {}} tabs={slots.tabs} tab="notes" onTab={() => {}} openSlot={0} onSlot={() => {}} tall={{ onTall: () => {} }} />
      {tab === "Automation" || tab === "Fills" ? <section className="editor mine below" aria-label={`${track.name} editor`} style={trackVars(track.colour)}><div className="bar">{extra}<span>{tab === "Fills" ? "In the song" : first.clip.name}</span><span className="gap" /><GridMenu grid={grid} onGrid={setGrid} line={SONG_LINE} /></div>{tab === "Fills" ? <Fills {...lane} {...lane.song} /> : <Automation {...lane} />}</section> : <NoteEditor track={track} clip={first.clip} first={first.notes} bars={own} range={() => [0, first.clip.long]} beat={() => beat() % first.clip.long} grid={grid} setGrid={setGrid} pickFirst={ask.has("notes") ? 2 : 0} panel={ask.get("panel") ?? undefined} extra={extra} />}
    </>
  );
}
createRoot(document.getElementById("root")!).render(<Page />);
