// Clips and Sound: two more ways to draw the song. None of them keeps anything about it. Song is in song.tsx.
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { flushSync } from "react-dom";
import {
  Blank, Button, Stop, trackVars,
} from "../look/index.ts";
import { ClipGrid, gridRows, RowHeads } from "./clipgrid.tsx";
import { AROUND, Editor, heightIn, OPENS, ShutPanel, useEscape } from "./editor.tsx";
import type { Keeping } from "./kept.ts";
import { saidLeaving } from "./leaving.tsx";
import { drawn, notYet, type Act, type Song, type Tall, type Track } from "./model.ts";
import type { Opened, Part, Slots } from "./slot.ts";
import { openSound, useBox } from "./tabs/sound.tsx";
import { GraphView } from "./graph/large.tsx";
import { MixerPanel, ShutMixer } from "./mixer/below.tsx";
import { lettersOf } from "./mixer/letters.ts";
import { MasterStrip } from "./mixer/panel.tsx";
import { Lettered, usePointed } from "./mixer/sends.tsx";
import { Strip } from "./mixer/strip.tsx";
import { nameAloud, TrackName } from "./trackname.tsx";
import { useNameMenu } from "./trackselect.ts";

/** What a view gets. `part`: all a tab gets that isn't about one track. `opened`: what a tab was asked to open, until it has. */
export interface ViewProps { part: Omit<Part, "track" | "kept">; keeping: Keeping; selected?: string; onSelect: (track: string) => void; opened?: Opened }
export interface WithEditor { tabs: Slots["tabs"]; tab: string; onTab: (tab: string) => void; tall: Tall;
  open: boolean; onOpen: (open: boolean) => void; // the track's editors: in Song and Clips the panel below, while it shows them
  mixer?: MixerBelow } // a page of the gallery that's only a part of the window has none
/** The mixer in the panel below, in Song and in Sound. `shown`: it's there. `last`: "Show" brings it back. */
export interface MixerBelow { shown: boolean; last: boolean; show: () => void; hide: () => void; press: (track: string, device?: string) => void }

export const NoTracks = ({ act }: { act: Act }) => (
  <Blank title="No tracks yet" action={[{ name: "+ Track", label: "Add a track", cannot: notYet(act, "addTrack"), onPress: () => void act.addTrack() }, { name: "Search sounds", cannot: notYet(act, "findSound"), onPress: act.findSound }]}>Add one, or ask an agent to start something.</Blank>
);

/* ---- Clips ---- */

/** What the grid needs for one row whole and half of the next: the names, those rows, "Stop all" and the mixer (`foot`), as
 *  `.clips` in clips.css has them, and a little for a scroll bar. */
const rowAndAHalf = (foot: number) => 34 + 64 + 6 + 32 + 30 + foot + 10;
/** How high the mixer under the clips is: with something sent, the send knobs stand under each track's output. */
const FOOT = 138, FOOT_WITH_SENDS = 192;
/** What the next 8 bars take from the views: their row in `.frame`. */
const NEXT = 80;
/** Whether the mixer gives way to the panel below: with the panel as low as it opens, or as high as the person has dragged it,
 *  `need` pixels wouldn't be left above it. Only the room decides, never what the mixer holds or a value in it. The next 8
 *  bars give way first: `noNext`, they would take the room the mixer has. */
function useGivesWay(view: RefObject<HTMLElement | null>, open: boolean, tall: number | undefined, need: number) {
  const [gives, setGives] = useState(false), [noNext, setNoNext] = useState(false);
  useLayoutEffect(() => {
    const around = view.current?.parentElement;
    if (!around || !open) { setGives(false); setNoNext(false); return; }
    const short = (high: number) => high - AROUND - heightIn(high, tall ?? OPENS) < need;
    const measure = () => {
      const next = around.closest(".frame")?.querySelector(":scope > .road.next");
      const without = around.clientHeight + (next?.checkVisibility() ? NEXT : 0);
      setGives(short(without));
      setNoNext(!short(without) && short(without - NEXT));
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(around);
    return () => watch.disconnect();
  }, [view, open, tall, need]);
  return [gives, noNext] as const;
}

/** Where the mixer has given way, the panel begins low enough for every clip and the row of Stop buttons, or else as low
 *  as it opens, and the clips scroll. */
const allClips = (rows: number) => 34 + rows * 64 + 32 + 32 + 10;

export function ClipsView(p: ViewProps & WithEditor & { openSlot: number; onSlot: (slot: number) => void }) {
  const { part: { song, now, act }, selected, onSelect, openSlot, open, onOpen } = p;
  // The device of Master's that's chosen.
  const [{ box }] = useBox(p.keeping.of("sound", "main"));
  const rows = gridRows(song), letters = lettersOf(song), foot = letters.size ? FOOT_WITH_SENDS : FOOT;
  const tracks = drawn(song), page = useRef<HTMLDivElement>(null);
  const [gave, noNext] = useGivesWay(page, open && !!tracks.length, p.tall.tall, rowAndAHalf(foot));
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
  /** A send's letter opens its track below, and never shuts the panel. */
  const openSend = (id: string) => {
    document.querySelector<HTMLElement>(".strip .popover:popover-open")?.hidePopover(); // a letter is pressed in one too
    flushSync(() => { onSelect(id); onOpen(true); });
    // In a low window the mixer has gone, with the letter that had the keyboard.
    if (!document.activeElement?.checkVisibility()) document.querySelector<HTMLElement>("button[data-panel=name]")?.focus();
  };
  /** Master's name does as a track's does. It opens on its sound, as its button says. */
  const pressMaster = (device?: string) => {
    if (device !== undefined) return openSound(p.part.open, "main", { box: device });
    // Notes and Stutter it hasn't got, so those stay chosen for the next track.
    if (!(open && selected === "main") && p.tab === "automation") p.onTab("sound");
    openOn("main");
  };
  /** A clip that's opened: its notes, if the panel was shut. */
  const openClip = () => { if (!open) p.onTab("notes"); onOpen(true); };
  const below = track ?? tracks[0]!;
  /** Its sound, with the keyboard on its sidechain. That's there a frame or two later. */
  const showTrigger = (t: Track, box: string) => {
    onSelect(t.id);
    openSound(p.part.open, t.id, { box });
    requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(`.editor [data-listens="${CSS.escape(box)}"] button`)?.focus()));
  };
  return (
    <>
      <div ref={page} className={"clips-area" + (noNext ? " no-next" : "")}>
        <div className={"clips scrolls" + (gave ? " gave" : "")} data-mixer-view style={{ "--rows": rows, "--tracks": tracks.length, "--foot": `${foot}px`, "--top": letters.size ? "78px" : "24px" } as Record<string, number | string>}>
          <div className="corner top" />
          <NamesRow {...{ song, act, letters, selected, open }} onPress={openOn} />
          <RowHeads song={song} act={act} />
          <ClipGrid song={song} now={now} act={act} selected={selected} openSlot={openSlot} onSelect={onSelect} onSlot={p.onSlot} onShow={openClip} />
          <div className="corner stop"><Button small cannot={notYet(act, "launchRow")} onPress={() => act.launchRow("stop")}>Stop all</Button></div>
          <div className="stops">{tracks.map((t) => <StopUnder key={t.id} track={t} act={act} chosen={selected === t.id} />)}</div>
          {/* What the mixer's rows are. Each button and knob says it itself to a screen reader. */}
          <div className="corner foot dim" aria-hidden><span>Output</span>{letters.size > 0 && <span>Sends</span>}</div>
          <div className="strips">{tracks.map((t) => <Strip key={t.id} {...{ song, now, act }} track={t} chosen={selected === t.id} onOpen={openSend} onListens={(box) => showTrigger(t, box)} />)}</div>
        </div>
        {/* Where the Stop buttons stick, for the notices. What sticks can't be anchored to: its place as if it didn't is given. */}
        <i className="stops-at" style={{ bottom: gave ? 32 : foot + 30 }} />
        {/* Beside what scrolls, so it's always in sight. */}
        {song.master && <div className="mx clips-master">
          <MasterStrip {...{ song, now, act }} master={song.master} selected={selected === "main"} open={open && selected === "main"} device={open && selected === "main" ? box : undefined} onPress={(_, device) => pressMaster(device)} />
        </div>}
      </div>
      {open ? <Editor {...p} track={track} clip={track?.clips[openSlot]} keeps={gave ? allClips(rows) : rowAndAHalf(foot)} panel={{ onHide: close, onName: () => onOpen(false), ...(gave && { onMixer: close }) }} />
        : <ShutPanel track={below} onOpen={() => { onSelect(below.id); onOpen(true); }} />}
    </>
  );
}

/** A column's Stop. */
function StopUnder({ track: t, act, chosen }: { track: Track; act: Act; chosen: boolean }) {
  const at = useRef<HTMLDivElement>(null);
  usePointed(at, t.id);
  return (
    <div ref={at} data-column={t.id} data-chosen={chosen || undefined} data-idle={typeof t.launched !== "number" || undefined}>
      <Stop track={t.name} waiting={t.waiting?.slot === "stop" ? t.waiting : undefined} stopped={t.launched === "stopped"} cannot={notYet(act, "launch")} onPress={() => act.launch(t.id, "stop")} />
    </div>
  );
}

const NamesRow = ({ song, act, letters, selected, open, onPress }: { song: Song; act: Act; letters: ReadonlyMap<string, string>; selected?: string; open: boolean; onPress: (track: string) => void }) => (
  <div className="names">{drawn(song).map((t) => <Name key={t.id} track={t} letter={letters.get(t.id)} act={act} selected={selected === t.id} open={open && selected === t.id} onPress={() => onPress(t.id)} />)}</div>
);

function Name({ track: t, letter, act, selected, open, onPress }: { track: Track; letter?: string; act: Act; selected: boolean; open: boolean; onPress: () => void }) {
  const { props, menu, press } = useNameMenu(act, t), said = `${letter ? `${letter}, ` : ""}${nameAloud(t)}`;
  return (<>
    <button type="button" className={"track-name" + (t.leaving ? " leaving" : t.coming?.whole ? " coming" : "")} data-drop-track={t.id} data-track-name={t.id} aria-expanded={open} aria-pressed={selected} aria-label={t.leaving ? `${said}, ${saidLeaving(t.leaving)}` : said} style={trackVars(t.colour)} onClick={(e) => press(e, onPress)} {...props}><Lettered letter={letter} colour={t.colour}><TrackName track={t} /></Lettered></button>
    {menu}
  </>);
}

/* ---- Sound ---- */

export function SoundView(p: ViewProps & WithEditor & { macroAt: (id: string) => HTMLElement | null | undefined }) {
  const { part: { song, act }, keeping, selected, mixer } = p;
  if (!drawn(song).length) return <NoTracks act={act} />;
  // The graph is the Sound tab. Below it there's only the mixer, or its bar: notes are edited in Song and Clips.
  return (<>
    <GraphView {...p} />
    {mixer && (mixer.shown ? <MixerPanel under="Sound" part={p.part} keeping={keeping} selected={selected} onPress={mixer.press} onHide={mixer.hide} />
      : <ShutMixer onShow={mixer.show} />)}
  </>);
}
