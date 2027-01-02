// The whole window: the frame, one of the three views in it, and the keys that work everywhere. What it keeps and does is
// in `window/`, a file for each part.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useRenamedFolds } from "./folded.ts";
import { flushSync } from "react-dom";
import { AboutPanel } from "./about.tsx";
import { AboutText } from "./about-text.ts";
import { AgentsPanel, changeRow, toHappened } from "./agents.tsx";
import { SoundsPanel } from "./browser/sounds.tsx";
import type { Listened } from "./browser/foot.tsx";
import { DropHere, MappedNames, Notices, SELECTED_SAID, SeveralIn } from "../look/index.ts";
import { Connects, useConnecting, type ShowLink } from "./connecting.tsx";
import { FadeBox } from "./fade.tsx";
import { Frame, type Panel } from "./frame.tsx";
import { Pinned } from "./racks/pinned.tsx";
import { Selected, Tools } from "./buttons.tsx";
import { useChosen, type Choice } from "./chosen.ts";
import { shownTab } from "./editor.tsx";
import { Export, NO_EXPORT } from "./export.tsx";
import { AskExport } from "./mixer/mastermenu.ts";
import { ClippedNote, LoudnessPanel, openLoudness, PressedLoudness } from "./loudness.tsx";
import { Mastering } from "./mastering.tsx";
import { Measure } from "./measure.tsx";
import { kept, NOTHING_MEASURED } from "./measured.ts";
import { KeepBox } from "./keep.tsx";
import { openSound, type AtBox } from "./tabs/sound.tsx";
import { useGoto } from "./goto.tsx";
import type { Grid } from "./grid.tsx";
import { useBelow, useMixer, usePinned, useSides, type Mixed, type Sides } from "./layout.ts";
import { Keeping } from "./kept.ts";
import { drawn, everyMacro, type InSong, type NewMacro, type Act, type Fault, type FoldersHere, type RacksAdding, type Importing, type Now, type Said, type Saved, type Song, type Trouble, type View, type Volume as VolumeNow } from "./model.ts";
import { Picked, type Put } from "./picked.ts";
import { PutBox } from "./put.tsx";
import type { Open, Opened, Slots } from "./slot.ts";
import { hasRoad, Road, useSteady } from "./upcoming.tsx";
import { Shortcuts } from "./shortcuts.tsx";
import { slots as ours } from "./slots.ts";
import { SongView } from "./song.tsx";
import { SoundTrouble } from "./soundtrouble.tsx";
import { Timeline } from "./timeline.ts";
import { TopBar } from "./topbar.tsx";
import { useOpenSlot } from "./clipgrid.tsx";
import { ClipsView, SoundView } from "./views.tsx";
import { aboutNotices, useAbout } from "./window/about.ts";
import { useAdding } from "./window/adding.ts";
import { useAtRest, useEachBeat } from "./window/atrest.ts";
import { useBoxes } from "./window/boxes.ts";
import { useDrop } from "./window/drop.ts";
import { useKeptFocus } from "./window/focus.ts";
import { useKeys } from "./window/keys.ts";
import { useSelecting } from "./window/several.ts";
import { noticeActions } from "./window/notices.ts";
import { useSearch } from "./window/search.ts";
import { useSelected } from "./window/selected.ts";
import { showing } from "./window/showing.ts";
import { useToMaster } from "./window/tomaster.ts";
import "./views.css";
import "./quiet.css";

const NOTHING = () => {};

export function Window({ trouble, none = false, fault, quit, saved = "yes", saveAsked = 0, onWhyNotSaved, volume, unheard = false, said = [], onSaid = NOTHING, onDrop, importing, folders, rackAdds, onChosen, slots = ours, first = {}, about: given, songs = 0, ...live }: {
  song: Song;
  now: Now;
  act: Act;
  trouble?: Trouble; // the song stays, to look at, as if at rest
  none?: boolean; // there's no song to show, and nothing says that it's an empty one
  quit?: string; // how to quit dawai, in a sentence. Closing this window doesn't
  fault?: Fault; // what dawai says about it, with that trouble
  saved?: Saved; // the song, when dawai stops
  saveAsked?: number; // one more each time "Not saved" is to say why
  onWhyNotSaved?: () => void; // it has said so
  volume?: VolumeNow; // nothing from a dawai that has none
  unheard?: boolean; // something was changed that's only heard from the next Play
  said?: Said[]; // the notices at the bottom, oldest first
  onSaid?: (id: string) => void; // it's over: take that one away
  onDrop?: (e: DragEvent) => void; // something was dropped, and what's under it didn't take it, nor is it a file to import
  importing?: Importing; // only from a dawai that takes sound files from a window
  folders?: FoldersHere; // only from a dawai that has folders of sounds
  rackAdds?: RacksAdding; // only from a dawai that saves racks
  about?: AboutText; // what's typed in About, kept by whoever also sees another song open
  songs?: number; // and another number for each song that's opened
  onChosen?: (what: Choice) => void; // the person has chosen something else, for agents to know what "this" is
  slots?: Slots; // the lanes, tabs, drawings and note tools. A test adds its own
  first?: { view?: View; selected?: string; tab?: string; open?: string; line?: Timeline }; // where it starts. `line`: to zoom and scroll Song from outside
}) {
  const [view, setView] = useState<View>(first.view ?? "Song"), [tab, setTab] = useState(first.tab ?? "notes");
  // `below`: the panel below, in Song and in Clips. It shows the selected track. `open`: it shows in this view.
  const [selected, select] = useState(first.open ?? first.selected), [below, setBelow] = useBelow(first.open !== undefined), [slot, setSlot] = useOpenSlot(live.song.rows);
  // Whether the panel below has the mixer, in Song and in Sound. `open`: it shows the track's editors.
  const [mixer, setMixer] = useMixer(), mixed = view !== "Clips" && mixer[view] && (view === "Sound" || below.Song);
  const open = view !== "Sound" && !mixed && below[view];
  const [opened, setOpened] = useState<Opened>(), [tall, setTall] = useState<number>();
  const [naming, setNaming] = useState<{ id: string; group?: string }>(); // the track whose name is being typed, in Song
  // Kept here, so Song is as it was after a visit to Clips, and so is every tab.
  const [keeping] = useState(() => new Keeping());
  useRenamedFolds(live.song.name);
  const [picked] = useState(() => new Picked());
  const [line] = useState(() => first.line ?? new Timeline(live.song, live.now.beat()));
  const [grid, setGrid] = useState<Grid>({ by: "zoom", triplets: false });
  const showsTab = shownTab(slots.tabs, live.song, selected, tab); // not the chosen one on a track that hasn't got it
  const chose = useChosen({ song: live.song, view, open, tab: showsTab, selected, slot, picked, keeping }, onChosen);
  const pick = useCallback((track: string) => { chose("track"); select(track); }, [chose]);
  const openTab = useCallback<Open>((what) => {
    chose("track", ...(what.tab === "sound" && (what.at as AtBox | undefined)?.box ? ["box" as const] : []));
    select(what.track);
    // In Sound the sound is the graph. What a panel below shows, such as automation, is in Song's.
    const at = view === "Sound" && what.tab !== "sound" ? "Song" : view;
    if (at !== view) setView(at);
    if (at !== "Sound") { setTab(what.tab); setBelow(at, true); }
    if (at === "Song") setMixer(at, false);
    setOpened({ ...what });
  }, [view]);
  useEffect(() => { if (opened) setOpened(undefined); }, [opened]); // the tab has shown it by now, and doesn't again when it's back
  const [panel, setPanel] = useState<Panel>("Agents"), [wanted, want] = useState<{ change?: string; line?: string }>();
  const [sides, setSide] = useSides(none ? undefined : live.song.tracks.length);
  /** That tab of the panel at the right, opening the panel if it's shut. */
  const showPanel = useCallback((tab: Panel) => { setPanel(tab); setSide("agents", true); }, []);
  const onSide = (side: keyof Sides, open: boolean) => (side === "agents" && open ? showPanel("Agents") : setSide(side, open));
  // About has no tab. It takes the panel, and "Hide" puts back what was there.
  const before = useRef<{ panel: Panel } & Sides>({ panel: "Agents", agents: false, browser: false });
  const [sent, send] = useState<object>(); // the keyboard goes to About once it's drawn
  const loudness = useRef<HTMLDivElement>(null), loudnessFrom = useRef<HTMLElement>(undefined), loudnessTo = useRef<string>(undefined);
  const pressedLoudness = useCallback((button: HTMLElement) => { loudnessFrom.current = button; }, []);
  const hideLoudness = () => loudness.current?.hidePopover();
  useEffect(hideLoudness, [view, trouble]);
  const showAbout = () => {
    if (panel !== "About" || !sides.agents) before.current = { panel: panel === "About" ? "Agents" : panel, ...sides };
    showPanel("About");
    send({});
  };
  const hideAbout = () => {
    const name = document.querySelector<HTMLElement>(".topbar .song-name > .button");
    name?.focus({ focusVisible: true } as FocusOptions);
    if (!name || document.activeElement !== name) document.querySelector<HTMLElement>('.sides [aria-label="Agents"]')?.focus({ focusVisible: true } as FocusOptions); // the name isn't there in a full bar
    const back = before.current;
    setPanel(back.panel);
    if (back.agents) return;
    setSide("agents", false);
    if (back.browser) setSide("browser", true); // a narrow window shut it
  };
  /** "Export…" in the song's menu: the panel, by Master's button if one is in sight, and by the song's name if not. */
  const showExport = () => {
    const from = [...document.querySelectorAll<HTMLElement>(".button.lufs")].find((e) => e.checkVisibility()) ?? document.querySelector<HTMLElement>(".topbar .song-name > .button");
    if (!from) return;
    loudnessFrom.current = from;
    loudnessTo.current = ".export :is(.open-export button, .export-form select)";
    openLoudness(loudness.current!, from);
  };
  useEffect(() => {
    if (sent) document.querySelector<HTMLElement>(".about-head button")?.focus({ focusVisible: true } as FocusOptions);
  }, [sent]);
  const { searched, findSound, back } = useSearch(setSide);
  const listened = useState<Listened>(); // the browser's foot, also while the browser is shut
  const used = useState<ReadonlySet<string>>(() => new Set()); // each "Use" that dawai hasn't answered yet
  // "Show it" after saving a rack: the browser opens, with that row chosen.
  const [shownRack, setShownRack] = useState<number>();
  const showRack = (saved: number) => { setSide("browser", true); setShownRack(saved); };
  // An effect's new box is the chosen one, in Sound and in the Sound tab. If the tab shows it, it's also brought into sight.
  const effectAdded = (track: string, box: string) => {
    if (view === "Sound" || (showsTab === "sound" && open && (view !== "Song" || selected === track))) openSound(openTab, track, { box });
    else keeping.of("sound", track).set("box", { box });
  };
  // Runs once the Agents panel is showing.
  useEffect(() => {
    if (wanted?.change !== undefined) document.getElementById(changeRow(wanted.change))?.focus({ focusVisible: true } as FocusOptions);
    if (wanted?.line !== undefined) toHappened(wanted.line);
  }, [wanted]);
  const [connecting, connect] = useState(false); // the steps for an agent are open
  const [listing, list] = useState(false); // "Keyboard shortcuts" is open
  useEffect(() => {
    // Help, "Keyboard shortcuts" in the Mac's menu. Taking the event says that it's been heard.
    const asked = (e: Event) => { e.preventDefault(); list(true); };
    addEventListener("dawai-shortcuts", asked);
    return () => removeEventListener("dawai-shortcuts", asked);
  }, []);
  const agents = live.song.people.some((p) => p.shape !== 0);
  const { keepBox, keepAt, openKeep, closeBeside, putBox, setPutBox, putAt, openPut, fading, setFading, openFade } = useBoxes(trouble);
  const [exporting, setExporting] = useState(NO_EXPORT); // the export form, also while the panel is shut
  const [measured, setMeasured] = useState(NOTHING_MEASURED); // the same, and earlier measurements for "was"
  if (kept(measured, live.song.measuring) !== measured) setMeasured(kept(measured, live.song.measuring));
  const about = useAbout({ given, songs, live, trouble });
  const macros = useRef(new Map<string, HTMLElement | null>());
  const macroAt = useCallback((id: string) => macros.current.get(id), []);

  const [pinned, setPinned] = usePinned();
  const [addedMacro, setAddedMacro] = useState<NewMacro>(), [showLink, setShowLink] = useState<ShowLink>();
  const macroNames = useMemo(() => new Set(everyMacro(live.song).map((m) => m.name)), [live.song.macros, live.song.racks, live.song.tracks, live.song.master]);

  const { song, now, busy } = useAtRest({ live, trouble, none, line });
  const road = useSteady(hasRoad(song), view !== "Sound");
  const { addTrack, addClip } = useAdding({ act: live.act, view, select, setSlot, setNaming });

  // Nothing reaches the song meanwhile, not even from a drag that was already under way.
  const showChange = useCallback((change: string) => { showPanel("Agents"); want({ change }); }, []);
  // "Show in the song", in an opened line. It's read when it's pressed, so it goes by the song as it is then.
  const shown = useRef<(at: InSong) => void>(undefined);
  const showInSong = useCallback((at: InSong) => shown.current!(at), []);
  const act = useMemo<Act>(() => (trouble ? { ...(Object.fromEntries(Object.keys(live.act).map((k) => [k, NOTHING])) as unknown as Act), startSound: live.act.startSound, stopSound: live.act.stopSound, cannot: live.act.cannot, laneOf: live.act.laneOf, unsent: live.act.unsent } : { ...live.act, addTrack, addClip, findSound, showChange, showInSong }), [live.act, trouble, addTrack, addClip, findSound, showChange, showInSong]);

  const { connecting: connects, ask: askBar, menus } = useConnecting({ song, act, pinned, onPinned: setPinned, over: !!trouble, open: openTab, selected, onNamed: (made) => { setPinned(true); setAddedMacro(made); }, onFade: openFade, onList: (macro, link) => { setPinned(true); setShowLink((was) => ({ macro, link, n: (was?.n ?? 0) + 1 })); } });

  const openClip = useSelected({ song, act, view, open, selected, select, keeping });
  useKeptFocus(trouble);
  useEachBeat(song, now);

  const goto = useGoto(song, now, act, line);
  const showMixer = (at: Mixed) => {
    setMixer(at, true);
    if (at === "Song") setBelow(at, true);
  };
  /** Shuts it: in Song the panel, and in Sound the editor comes back. Had the keyboard been in it, "Mixer" gets it. */
  const hideMixer = (at: Mixed) => {
    const had = document.activeElement?.closest(".mx-panel");
    flushSync(() => (at === "Song" ? setBelow(at, false) : setMixer(at, false)));
    if (had) document.querySelector<HTMLElement>("button[data-panel=mixer]")?.focus();
  };
  /** `X`. Under Clips the mixer is there already, unless the panel has taken its room in a low window. */
  const toggleMixer = () => {
    if (none || !song.tracks.length) return;
    // In Clips the mixer is in sight, unless it has given way to the panel.
    if (view === "Clips") { if (document.querySelector(".clips.gave")) setBelow(view, false); }
    else if (mixed) hideMixer(view);
    else showMixer(view);
  };
  const toggleMaster = useToMaster({
    view, selected, tab, open, below: view !== "Sound" && below[view], mixer: view !== "Clips" && mixer[view], showsSound: showsTab === "sound", box: keeping.of("sound", "main"), graph: keeping.of("graph", ""),
    openTab, setTab, setBelow, setMixer, select, pick,
  });
  /** `Shift M`. With no tracks there's no panel to show it in. */
  const toMaster = useRef(NOTHING);
  toMaster.current = () => { if (!none && song.tracks.length && song.master) toggleMaster(); };
  useEffect(() => {
    // View, "Show Master" in the Mac's menu. Taking the event says that it's been heard.
    const asked = (e: Event) => {
      e.preventDefault();
      document.querySelector<HTMLDialogElement>("dialog.shortcuts")?.close();
      toMaster.current();
    };
    addEventListener("dawai-master", asked);
    return () => removeEventListener("dawai-master", asked);
  }, []);
  const several = useSelecting({ song, act, picking: connects.picking !== undefined || !!connects.onto, off: !!trouble || none });
  useKeys({ go: goto.go, act, selected, trouble, fault, view, line, song, now, picked, setView, list, findSound, setPinned, mixer: toggleMixer, master: () => toMaster.current() });
  const held = useDrop({ song, importing, onDrop, trouble, setSide });

  const { toClip, intoSight, inTheSong, showMeasured } = showing({ song, now, act, trouble, line, picked, setView, select, setBelow: (at, to) => { setMixer(at, false); setBelow(at, to); }, pick });
  shown.current = inTheSong;
  /** A copy has another id each time, and what was picked goes over to it. */
  const changePut = async (put: Put, from: number, bars: number) => {
    const old = put.copies.map((c) => c.id), had = old.map((id) => picked.clips.has(id)), done = (await act.changePut(put, from, bars)) || undefined;
    if (had.includes(true) && done && "ids" in done) picked.choose([...[...picked.clips].filter((c) => !old.includes(c)), ...done.ids.filter((_, i) => had[i])], picked.place);
    return done;
  };
  const actions = noticeActions({ song, act, trouble, line, selected, onSaid, openTab, chose, select, setTab, setOpened, setView, setSlot, toClip, intoSight, showPanel, want, openPut, openKeep, showRack });
  const part = { song, now, act, open: openTab, grid, onGrid: setGrid };
  /** A track was pressed in the mixer, or with `device` one of its devices. Under Song the panel then shows that track. Under
   *  Sound the mixer stays, and what's above shows it. */
  const pressed = (track: string, device?: string) => {
    document.querySelector<HTMLElement>(".mx .popover:popover-open")?.hidePopover(); // "Sidechain" is pressed in one
    pick(track);
    if (view === "Sound") {
      if (device !== undefined) keeping.of("sound", track).set("box", { box: device });
    } else if (device !== undefined) openSound(openTab, track, { box: device });
    else {
      setMixer("Song", false);
    }
  };
  const mixerBelow = { shown: mixed, last: view === "Song" && mixer.Song, show: () => { if (view !== "Clips") showMixer(view); }, hide: () => { if (view !== "Clips") hideMixer(view); }, press: pressed };
  const shared = { part, keeping, selected, onSelect: pick, opened }, editor = { tabs: slots.tabs, tab, onTab: setTab, tall: { tall, onTall: setTall }, open, onOpen: (to: boolean) => {
    if (view === "Sound") return;
    if (view === "Song" && to) setMixer(view, false);
    setBelow(view, to);
  }, mixer: mixerBelow };
  // What's typed in About is never dropped without a word.
  const { unsaid, closed } = aboutNotices(about, panel === "About" && sides.agents, showAbout, onSaid);
  return (
    <PressedLoudness value={pressedLoudness}><AskExport value={showExport}><MappedNames value={macroNames}><Selected value={picked}><Tools value={slots.tools}><Connects value={connects}><SeveralIn value={several}><span id={SELECTED_SAID} hidden>Selected</span><Frame
      foot={askBar}
      clips={!none && view === "Clips" && drawn(song).length > 0}
      top={<TopBar song={song} last={trouble ? live.song : undefined} now={now} view={view} act={act} goto={goto} trouble={trouble} none={none} saved={saved} quit={quit} saveAsked={saveAsked} onWhyNotSaved={onWhyNotSaved} unheard={unheard} volume={volume} onView={setView} keepAt={keepAt} keeping={keepBox?.beside ? undefined : keepBox} onKeeping={openKeep} agents={agents} connecting={connecting} onConnecting={connect} sides={{ ...sides, agents: sides.agents && panel !== "About" }} onSide={onSide} onExport={showExport} onAbout={showAbout} pinned={pinned} onPinned={setPinned} />}
      pinned={!none && pinned && <Pinned song={song} act={act} off={!!trouble} knobs={(id, e) => macros.current.set(id, e)} added={addedMacro} onAdded={() => setAddedMacro(undefined)} shows={showLink} onShown={() => setShowLink(undefined)} onRack={(track, rack) => openSound(openTab, track, { box: rack, keys: true })} />}
      road={trouble ? <SoundTrouble trouble={trouble} none={none} act={act} saved={saved} fault={fault} quit={quit} /> : view !== "Sound" && road && <Road song={song} now={now} onOpen={showChange} />}
      side={!none && <AgentsPanel openClip={trouble ? undefined : openClip} song={song} playing={live.now.playing} act={act} agents={agents} onConnect={() => connect(true)} onChangeKeep={trouble ? undefined : (of, bars, newest) => openKeep({ of, bars, newest })} />}
      browser={!none && sides.browser && <SoundsPanel song={song} playing={live.now.playing} selected={selected} act={act} search={searched} listened={listened} used={used} onBack={back} onAdded={select} onEffect={effectAdded} importing={importing} folders={folders} rackAdds={rackAdds} shown={shownRack} onShown={() => setShownRack(undefined)} />}
      notices={<>
        <Notices busy={busy} onGone={closed} messages={[...unsaid, ...said].map((m) => ({ ...m, actions: actions(m) }))} />
        <span ref={putAt} className="put-at" />
        {keepBox?.beside && putAt.current && <KeepBox key={keepBox.n} now={now} asked={keepBox} under={putAt.current} song={song} act={act} onClose={closeBeside} />}
        {menus}
        {fading && <FadeBox key={fading.n} asked={fading} song={song} act={act} onClose={() => setFading(undefined)} />}
        {putBox && putAt.current && <PutBox key={putBox.n} put={putBox} under={putAt.current} change={changePut} onClose={() => setPutBox(undefined)} />}
      </>}
      panel={panel}
      open={!none && sides.agents}
      about={!none && <AboutPanel about={about} onHide={hideAbout} />}
      onHideAbout={hideAbout}
      off={!!trouble}
    >
      {!none && view === "Song" && <SongView {...shared} {...editor} slots={slots} line={line} picked={picked} naming={naming} onNaming={setNaming} />}
      {!none && view === "Clips" && <ClipsView {...shared} {...editor} openSlot={slot} onSlot={(to) => { chose("track", "tile"); setSlot(to); }} />}
      {!none && view === "Sound" && <SoundView {...shared} {...editor} macroAt={macroAt} />}
    </Frame>
      <LoudnessPanel at={loudness} from={loudnessFrom} to={loudnessTo}>{() => !none && <>
        <Mastering song={song} act={act} measured={measured.latest.song} at={measured.songAt?.measuring === measured.latest.song?.measuring ? measured.songAt?.at : undefined} note={song.master?.clipped ? <ClippedNote onSeen={act.clearClipped} /> : undefined} />
        {song.exports && <Export song={song} act={act} state={exporting} set={setExporting} />}
        {song.measuring && <Measure song={song} act={act} state={measured} set={setMeasured} selected={selected} onShow={(track, beat) => { hideLoudness(); showMeasured(track, beat); }} />}
      </>}</LoudnessPanel>
      {listing && <Shortcuts view={view} soundTab={view === "Sound" || (showsTab === "sound" && open)} onClose={() => list(false)} />}
      {held && <div className={"drop-over" + (held.box ? " on-track" : "")} style={held.box}><DropHere text={held.text} /></div>}
    </SeveralIn></Connects></Tools></Selected></MappedNames></AskExport></PressedLoudness>
  );
}
