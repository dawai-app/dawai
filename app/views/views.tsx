// Clips and Sound: two more ways to draw the song. None of them keeps anything about it. Song is in song.tsx.
import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import {
  Amount, BackButton, Blank, Button, Level, Mute, Solo, Stop, trackVars,
} from "../look/index.ts";
import { ClipGrid, gridRows, RowHeads } from "./clipgrid.tsx";
import { useConnects } from "./connecting.tsx";
import { Editor, ShutPanel, useEscape } from "./editor.tsx";
import type { Keeping } from "./kept.ts";
import { useLow } from "./layout.ts";
import { Goes, saidLeaving, useLeavingMenu } from "./leaving.tsx";
import { drawn, listeners, notYet, reachesNothing, typing, wayBack, whyLeaving, type Act, type Channel, type Now, type Song, type Tall, type Track } from "./model.ts";
import type { Opened, Part, Slots } from "./slot.ts";
import { heardSays } from "./listens.tsx";
import { openSound } from "./tabs/sound.tsx";
import { GraphView } from "./graph/large.tsx";
import { WhereItGoes } from "./goes.tsx";
import { nameAloud, TrackName } from "./trackname.tsx";

/** What a view gets. `part`: all a tab gets that isn't about one track. `opened`: what a tab was asked to open, until it has. */
export interface ViewProps { part: Omit<Part, "track" | "kept">; keeping: Keeping; selected?: string; onSelect: (track: string) => void; opened?: Opened }
export interface WithEditor { tabs: Slots["tabs"]; tab: string; onTab: (tab: string) => void; tall: Tall;
  open: boolean; onOpen: (open: boolean) => void } // the panel below, in Song and Clips

export const NoTracks = ({ act }: { act: Act }) => (
  <Blank title="No tracks yet" action={[{ name: "Add a track", cannot: notYet(act, "addTrack"), onPress: () => void act.addTrack() }, { name: "Search sounds", cannot: notYet(act, "findSound"), onPress: act.findSound }]}>Add one, or ask an agent to start something.</Blank>
);

/* ---- Clips ---- */

/** What the grid needs for one row whole and half of the next: the names, those rows, "Stop all" and the mixer, as
 *  `.clips` in views.css has them, and a little for a scroll bar. */
const ROW_AND_A_HALF = 34 + 64 + 6 + 32 + 30 + 112 + 10;
/** In a low window the mixer gives way, and the panel begins low enough for every clip and the row of Stop buttons. */
const allClips = (rows: number) => 34 + rows * 64 + 32 + 30 + 10;

export function ClipsView(p: ViewProps & WithEditor & { openSlot: number; onSlot: (slot: number) => void }) {
  const { part: { song, now, act }, selected, onSelect, openSlot, open, onOpen } = p;
  const connects = useConnects(), gave = useLow() && open;
  const rows = gridRows(song);
  const tracks = drawn(song), page = useRef<HTMLDivElement>(null);
  const nameOf = (track: string) => page.current?.querySelector<HTMLElement>(`[data-track-name="${CSS.escape(track)}"]`);
  const close = () => {
    flushSync(() => onOpen(false));
    if (selected) nameOf(selected)?.focus();
  };
  useEscape(open && !!tracks.length, close);
  // What's chosen stays in sight above the panel: its track, and the clip that's open.
  useEffect(() => {
    if (!open || !selected) return;
    const frame = requestAnimationFrame(() => [nameOf(selected), page.current?.querySelector<HTMLElement>(".tile.open")].forEach((e) => e?.scrollIntoView({ block: "nearest", inline: "nearest" })));
    return () => cancelAnimationFrame(frame);
  }, [open, selected, openSlot]);
  if (!tracks.length) return <NoTracks act={act} />;
  const track = selected === "main" ? song.master : tracks.find((t) => t.id === selected);
  /** A track's name opens the panel with that track, and the same name again shuts it. */
  const openOn = (id: string) => {
    onSelect(id); // also when it's the chosen one already: now the person has chosen it
    onOpen(!(open && selected === id));
  };
  const showMaster = () => {
    flushSync(() => { if (!(open && selected === "main")) p.onTab("sound"); openOn("main"); });
    // In a low window the mixer has gone, with the name that had the keyboard.
    if (!document.activeElement?.checkVisibility()) document.querySelector<HTMLElement>("button[data-panel=name]")?.focus();
  };
  /** A clip that's opened: its notes, if the panel was shut. */
  const openClip = () => { if (!open) p.onTab("notes"); onOpen(true); };
  const below = track ?? tracks[0]!;
  /** Its sound, with the keyboard on what it listens to. That's there a frame or two later. */
  const showTrigger = (t: Track, box: string) => {
    onSelect(t.id);
    openSound(p.part.open, t.id, { box });
    requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(`.editor [data-listens="${CSS.escape(box)}"] select`)?.focus()));
  };
  return (
    <>
      <div ref={page} className={"clips scrolls" + (gave ? " gave" : "")} style={{ "--rows": rows, "--tracks": tracks.length } as Record<string, number>}>
        <div className="corner top" />
        <NamesRow {...{ song, act, selected, open }} onPress={openOn} />
        <RowHeads song={song} act={act} />
        <ClipGrid song={song} now={now} act={act} selected={selected} openSlot={openSlot} onSelect={onSelect} onSlot={p.onSlot} onShow={openClip} />
        <div className="corner stop"><Button small cannot={notYet(act, "launchRow")} onPress={() => act.launchRow("stop")}>Stop all</Button></div>
        <div className="stops">{tracks.map((t) => <Stop key={t.id} track={t.name} waiting={t.waiting?.slot === "stop" ? t.waiting : undefined} stopped={t.launched === "stopped"} cannot={notYet(act, "launch")} onPress={() => act.launch(t.id, "stop")} />)}</div>
        <div className="corner foot">{song.master && <><button type="button" className="master-name" data-track-name="main" aria-expanded={open && selected === "main"} aria-pressed={selected === "main"} aria-label="Master: show its sound" onClick={showMaster}>Master</button><Level name="Master level" value={song.master.level} at={song.master.levelAt} says={song.master.levelSays} mover={song.master.levelMover} coming={song.master.levelComing} text={song.master.levelText} movedBy={song.master.levelBy} back={wayBack(act, song.master.levelBack)} meter={now.meter?.("main")} clipped={song.master.clipped} onSeen={act.clearClipped} onTurn={(v) => act.level("main", v)} onType={typing(song.master.levelRead, (v, exact) => act.level("main", v, exact))} menu={connects.menu({ track: "main", setting: "level" })} /></>}</div>
        <div className="strips">{tracks.map((t) => <Strip key={t.id} {...{ song, now, act }} track={t} onListens={(box) => showTrigger(t, box)} />)}</div>
      </div>
      {open ? <Editor {...p} track={track} clip={track?.clips[openSlot]} keeps={gave ? allClips(rows) : ROW_AND_A_HALF} panel={{ onHide: close, onName: () => onOpen(false), ...(gave && { onMixer: close }) }} />
        : <ShutPanel track={below} onOpen={() => { onSelect(below.id); onOpen(true); }} />}
    </>
  );
}

const NamesRow = ({ song, act, selected, open, onPress }: { song: Song; act: Act; selected?: string; open: boolean; onPress: (track: string) => void }) => (
  <div className="names">{drawn(song).map((t) => <Name key={t.id} track={t} act={act} selected={selected === t.id} open={open && selected === t.id} onPress={() => onPress(t.id)} />)}</div>
);

function Name({ track: t, act, selected, open, onPress }: { track: Track; act: Act; selected: boolean; open: boolean; onPress: () => void }) {
  const { props, menu } = useLeavingMenu(act, t);
  return (<>
    <button type="button" className={"track-name" + (t.leaving ? " leaving" : t.coming?.whole ? " coming" : "")} data-drop-track={t.id} data-track-name={t.id} aria-expanded={open} aria-pressed={selected} aria-label={t.leaving ? `${nameAloud(t)}, ${saidLeaving(t.leaving)}` : nameAloud(t)} style={trackVars(t.colour)} onClick={onPress} {...props}><TrackName track={t} /></button>
    {menu}
  </>);
}

function Strip({ song, now, act, track: t, onListens }: { song: Song; now: Now; act: Act; track: Track; onListens: (box: string) => void }) {
  const connects = useConnects(), why = whyLeaving(t);
  // Each thing it listens to once, with the first box that does.
  const heard = new Map<string, string>();
  for (const { node, hears } of listeners(t)) if (hears.from.length) { const name = heardSays(song, hears.from); if (!heard.has(name)) heard.set(name, node.id); }
  /** Why one of them can't be turned. It's said to whoever points at it, and to a screen reader. */
  const stays = (still: boolean | undefined, what: "level" | "pan") => {
    const says = still ? `Something else had this ${what}, so it can’t be turned before ${t.name} goes.` : undefined;
    return says ? { className: "still", title: says, role: "group", "aria-label": says } : { className: "stands" };
  };
  return (
    <div className={"strip" + (why ? " leaving" : t.coming?.whole ? " coming" : "")} data-drop-track={t.id} style={trackVars(t.colour)}>
      {/* What's still heard can be turned down and panned, unless something else has had it: see `Strip` in going.ts. */}
      <div {...stays(t.levelStill, "level")}><div className="stands" inert={t.levelStill}><Level name={`${t.name} level`} value={t.level} at={t.levelAt} says={t.levelSays} mover={t.levelMover} coming={t.levelComing} text={t.levelText} movedBy={t.levelBy} back={wayBack(act, t.levelBack)} noMark meter={now.meter?.(t.id)} muted={t.muted || t.hushed || reachesNothing(t)} peaks={now.peaks?.(t.id)} peaksUnsaid={now.playing} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "level" })} /></div></div>
      <div>
        <span className="two"><Mute track={t.name} on={!!t.muted} back={wayBack(act, t.muteBack)} coming={t.muteComing} cannot={why} onPress={() => act.mute(t.id)} /><Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} /></span>
        <div {...stays(t.panStill, "pan")}><div className="stands" inert={t.panStill}><Amount name={`${t.name} pan`} value={t.pan ?? 0.5} at={t.panAt} says={t.panSays} mover={t.panMover} coming={t.panComing} text={t.panText ?? "Centre"} movedBy={t.panBy} back={wayBack(act, t.panBack)} start={0.5} showText={false} onTurn={(v) => act.pan(t.id, v)} onType={typing(t.panRead, (v, exact) => act.pan(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "pan" })} /></div></div>
        {why ? <Goes track={t} act={act} /> : <WhereItGoes song={song} act={act} track={t} />}
        {/* The fourth line: "Held, go back" has it until it's pressed. */}
        {!why && !t.levelBack && [...heard].map(([name, box]) => <Button key={name} small kind="quiet" label={`Sidechain: ${name}, ${t.name}. Show where`} onPress={() => onListens(box)}>Sidechain: {name}</Button>)}
        {t.levelBack && <BackButton name={`Overridden, go back: ${t.name} level, ${t.levelBack.held === undefined ? "automation off" : `to ${t.levelBack.held}`}`} words="Overridden, go back" back={wayBack(act, t.levelBack)!} home=".strip" />}
        {!why && t.levelBy && !heard.size && !t.levelBack && <span className="dim by" aria-hidden>{t.levelBy === "automation" ? "Automated" : `${song.macros.some((m) => m.name === t.levelBy) ? "Mapped" : "Moved"}: ${t.levelBy}`}</span>}
      </div>
    </div>
  );
}

/* ---- Sound ---- */

export function SoundView(p: ViewProps & WithEditor & { macroAt: (id: string) => HTMLElement | null | undefined }) {
  const { part: { song, act }, selected, tabs } = p;
  const tracks = drawn(song);
  if (!tracks.length) return <NoTracks act={act} />;
  const track = (selected === "main" ? song.master : tracks.find((t) => t.id === selected)) ?? tracks[0]!;
  // The graph is the Sound tab, so the editor below has the others. It goes once the mixer is here.
  return (<>
    <GraphView {...p} />
    <Editor {...p} tabs={tabs.filter((t) => t.id !== "sound")} track={track} keeps={GRAPH} />
  </>);
}

/** What the graph wants to be, in pixels: in a low window the editor under it begins lower. */
const GRAPH = 360;
