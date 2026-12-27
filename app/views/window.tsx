// The whole window: the frame, one of the three views in it, and the keys that work everywhere.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { AboutPanel } from "./about.tsx";
import { AboutText } from "./about-text.ts";
import { DropHere, gone, MappedNames, Notices, useFrame } from "../look/index.ts";
import { position } from "./bars.ts";
import { Connects, useConnecting, type ShowLink } from "./connecting.tsx";
import { openAutomation } from "./tabs/automation.tsx";
import { AgentsPanel, Frame, Road, SoundTrouble, TopBar, changeRow, goingTo, toHappened, type Panel } from "./frame.tsx";
import { FadeBox, type AskFade } from "./fade.tsx";
import { Pinned } from "./pinned.tsx";
import { Selected, Tools } from "./buttons.tsx";
import { useChosen, type Choice } from "./chosen.ts";
import { Export, NO_EXPORT } from "./export.tsx";
import { Mastering } from "./mastering.tsx";
import { Measure } from "./measure.tsx";
import { kept, NOTHING_MEASURED } from "./measured.ts";
import { KeepBox, type KeepAsked } from "./keep.tsx";
import { SoundsPanel, type Search } from "./sounds.tsx";
import { openSound, type AtBox } from "./tabs/sound.tsx";
import { useGoto } from "./goto.tsx";
import type { Grid } from "./grid.tsx";
import { useBelow, usePinned, useSides, type Sides } from "./layout.ts";
import { pressLoop } from "./loop.ts";
import { clipId, Keeping } from "./kept.ts";
import { type InSong, type NewMacro, canSilence, drawn, type Act, type Fault, type Importing, type Now, type Said, type Saved, type Song, type Track, type Trouble, type View, type Volume as VolumeNow } from "./model.ts";
import { Picked, type Put } from "./picked.ts";
import { PutBox } from "./put.tsx";
import { zoomKey } from "./scroll.ts";
import type { Open, Opened, Slots } from "./slot.ts";
import { Shortcuts } from "./shortcuts.tsx";
import { slots as ours } from "./slots.ts";
import { SongView } from "./song.tsx";
import { Timeline } from "./timeline.ts";
import { useOpenSlot } from "./clipgrid.tsx";
import { ClipsView, SoundView } from "./views.tsx";
import "./views.css";

const NOTHING = () => {};

/** What's said while a file is held over the window. `box`: the track it would go on. Without it, into the song. */
interface Held { text: string; box?: { left: number; top: number; width: number; height: number } }
const hasFiles = (e: DragEvent) => !!e.dataTransfer?.types.includes("Files");
/** Read at once: after the drop the browser has let go of them. */
const filesOf = (data: DataTransfer) => [...data.items].flatMap((item) => {
  if (item.kind !== "file") return [];
  const folder = item.webkitGetAsEntry?.()?.isDirectory, file = item.getAsFile();
  return file ? [{ file, ...(folder && { folder }) }] : [];
});

export function Window({ trouble, none = false, fault, quit, saved = "yes", saveAsked = 0, onWhyNotSaved, volume, unheard = false, said = [], onSaid = NOTHING, onDrop, importing, onChosen, slots = ours, first = {}, about: given, songs = 0, ...live }: {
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
  about?: AboutText; // what's typed in About, kept by whoever also sees another song open
  songs?: number; // and another number for each song that's opened
  onChosen?: (what: Choice) => void; // the person has chosen something else, for agents to know what "this" is
  slots?: Slots; // the lanes, tabs, drawings and note tools. A test adds its own
  first?: { view?: View; selected?: string; tab?: string; open?: string; line?: Timeline }; // where it starts. `line`: to zoom and scroll Song from outside
}) {
  const [view, setView] = useState<View>(first.view ?? "Song"), [tab, setTab] = useState(first.tab ?? "notes");
  // `below`: the panel below, in Song and in Clips. It shows the selected track. `open`: it shows in this view.
  const [selected, select] = useState(first.open ?? first.selected), [below, setBelow] = useBelow(first.open !== undefined), [slot, setSlot] = useOpenSlot(live.song.rows);
  const open = view === "Sound" || below[view];
  const [opened, setOpened] = useState<Opened>(), [tall, setTall] = useState<number>();
  const [naming, setNaming] = useState<{ id: string; group?: string }>(); // the track whose name is being typed, in Song
  // Kept here, so Song is as it was after a visit to Clips, and so is every tab.
  const [keeping] = useState(() => new Keeping());
  const [picked] = useState(() => new Picked());
  const [line] = useState(() => first.line ?? new Timeline(live.song, live.now.beat()));
  const [grid, setGrid] = useState<Grid>({ by: "zoom", triplets: false });
  const chose = useChosen({ song: live.song, view, open, tab, selected, slot, picked, keeping }, onChosen);
  const pick = useCallback((track: string) => { chose("track"); select(track); }, [chose]);
  const openTab = useCallback<Open>((what) => {
    chose("track", ...(what.tab === "sound" && (what.at as AtBox | undefined)?.box ? ["box" as const] : []));
    select(what.track);
    setTab(what.tab);
    if (view !== "Sound") setBelow(view, true);
    setOpened({ ...what });
  }, [view]);
  useEffect(() => { if (opened) setOpened(undefined); }, [opened]); // the tab has shown it by now, and doesn't again when it's back
  const [panel, setPanel] = useState<Panel>("Agents"), [wanted, want] = useState<{ change?: string; line?: string }>();
  const [sides, setSide] = useSides(none ? undefined : live.song.tracks.length);
  /** That tab of the panel at the right, opening the panel if it's shut. */
  const showPanel = useCallback((tab: Panel) => { setPanel(tab); setSide("agents", true); }, []);
  const onSide = (side: keyof Sides, open: boolean) => (side === "agents" && open ? showPanel("Agents") : setSide(side, open));
  // "/" and "Search sounds": the browser, with the keyboard in its search field, or on its first row where there's none.
  // Escape there takes it back. What's searched for stays while the browser is shut.
  const searched = useState<Search>({ text: "", only: "All" });
  const [finding, find] = useState(0), cameFrom = useRef<HTMLElement>(null);
  const findSound = useCallback(() => {
    const at = document.activeElement as HTMLElement | null;
    if (!at?.closest(".sounds")) cameFrom.current = at;
    setSide("browser", true);
    find((n) => n + 1);
  }, []);
  useEffect(() => {
    if (!finding) return;
    const at = document.querySelector<HTMLElement>(".sounds input") ?? document.querySelector<HTMLElement>(".sounds [data-item]");
    at?.focus({ focusVisible: true } as FocusOptions);
    if (at instanceof HTMLInputElement) at.select();
  }, [finding]);
  // An effect's new box is the chosen one, in Sound and in the Sound tab. If the tab shows it, it's also brought into sight.
  const effectAdded = (track: string, box: string) => {
    if (tab === "sound" && open && (view !== "Song" || selected === track)) openSound(openTab, track, { box });
    else keeping.of("sound", track).set("box", { box });
  };
  const back = () => {
    const at = cameFrom.current;
    if (at?.isConnected && at !== document.body) at.focus({ focusVisible: true } as FocusOptions);
    else (document.activeElement as HTMLElement | null)?.blur();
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
  // The box under "Keep what I'm hearing". The keyboard goes to that button first, so it's there once the box is closed.
  const [keepBox, setKeepBox] = useState<KeepAsked>(), keepAt = useRef<HTMLSpanElement>(null), boxes = useRef(0);
  const openKeep = (asked?: Omit<KeepAsked, "n">) => {
    if (asked) keepAt.current?.querySelector("button")!.focus();
    setKeepBox(asked && { ...asked, n: ++boxes.current });
  };
  // The box beside a notice has no button of its own to give the keyboard back to, so it goes to Keep's. Not if it's gone
  // elsewhere, as by a click there.
  const closeBeside = () => {
    const at = document.activeElement;
    if (at === document.body || at?.closest("[popover]")) keepAt.current?.querySelector("button")!.focus();
    openKeep();
  };
  // The form under "Change" after "Put in the song". It takes that notice's place, at the bottom, and so does the box
  // above from a notice.
  const [putBox, setPutBox] = useState<Put & { n: number }>(), putAt = useRef<HTMLSpanElement>(null);
  const [exporting, setExporting] = useState(NO_EXPORT); // the Master tab's form, also while another tab is shown
  const [measured, setMeasured] = useState(NOTHING_MEASURED); // the same, and earlier measurements for "was"
  if (kept(measured, live.song.measuring) !== measured) setMeasured(kept(measured, live.song.measuring));
  const [waited, wait] = useState(false); // something has been in the next 8 bars since the window opened
  if (!waited && live.song.coming.some((c) => !c.when)) wait(true);
  useEffect(() => { if (trouble) { setKeepBox(undefined); setPutBox(undefined); setFading(undefined); } }, [trouble]); // nothing can be changed, and Keep's button is gone
  const [about] = useState(() => given ?? new AboutText());
  useSyncExternalStore(about.watch, about.version);
  const songAbout = live.song.about ?? "";
  // Also while another tab is shown, so a change by someone else is never sent over.
  useLayoutEffect(() => about.see(songs, songAbout, live.song.name, live.song.aboutBy, (text, group) => (trouble ? undefined : live.act.setAbout?.(text, group))));
  useEffect(() => { if (!trouble) about.save(); }, [!!trouble]); // what couldn't be asked for during it
  const macros = useRef(new Map<string, HTMLElement | null>());
  const macroAt = useCallback((id: string) => macros.current.get(id), []);

  const [pinned, setPinned] = usePinned();
  const [addedMacro, setAddedMacro] = useState<NewMacro>(), [showLink, setShowLink] = useState<ShowLink>(), [fading, setFading] = useState<AskFade>(), fades = useRef(0);
  const macroNames = useMemo(() => new Set(live.song.macros.map((m) => m.name)), [live.song.macros]);

  const lastBeat = useRef(live.now.beat()); // so the position stays put
  // Most songs have loaded before anyone could read how far it is, so the notice waits half a second.
  const [long, setLong] = useState(false), loads = !!live.song.loading;
  useEffect(() => {
    if (!loads) return;
    const t = setTimeout(() => setLong(true), 500);
    return () => { clearTimeout(t); setLong(false); };
  }, [loads]);
  const left = long && !trouble && !none ? live.song.loading : undefined;
  const busy = left && { name: `Loading samples: ${left.done} of ${left.of}`, done: left.done / left.of, aloud: "Loading samples" };
  if (!trouble) lastBeat.current = live.now.beat();
  const silent = live.now.silent !== undefined; // bright means heard, so nothing lights up then
  const paused = !live.now.playing; // nor then, though the playhead stays bright
  const song = useMemo(() => {
    const { tracks, going } = live.song, all = (change: Partial<Track>) => ({ tracks: tracks.map((t) => ({ ...t, ...change })), ...(going && { going: going.map((t) => ({ ...t, ...change })) }) });
    return trouble ? { ...live.song, ...all({ hushed: true, launched: undefined, waiting: undefined }), people: live.song.people.filter((p) => p.shape === 0) } : silent || paused ? { ...live.song, ...all({ silent, paused }) } : live.song;
  }, [live.song, trouble, silent, paused]);
  const now = useMemo<Now>(() => (trouble ? { ...live.now, playing: false, silent: undefined, agentsHeard: false, beat: () => lastBeat.current, meter: live.now.meter && (() => gone) } : silent ? { ...live.now, meter: live.now.meter && (() => gone) } : live.now), [live.now, trouble, silent]);

  useLayoutEffect(() => { line.song = song; }, [line, song]);
  useFrame(() => { if (!trouble) line.step(now.beat(), now.playing); });

  // A new track is selected, and in Song its name is ready to type.
  const viewNow = useRef(view);
  viewNow.current = view;
  const addTrack = useCallback(async (after?: string) => {
    const made = await live.act.addTrack(after);
    if (!made) return;
    select(made.id);
    if (viewNow.current !== "Song") return;
    (document.activeElement as HTMLElement | null)?.blur?.(); // so the field gives the keyboard to the new name, not back to what added it
    setNaming(made);
  }, [live.act]);

  // To the tile that's open in Clips, which is there a frame or two later. That also scrolls it into view.
  const toTile = () => requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(".clips .tile.open")?.focus()));
  // A new clip is selected and open. Enter that's held down asks for one, not one after another.
  const adding = useRef(false);
  const addClip = useCallback(async (track: string, at?: number) => {
    if (adding.current) return;
    adding.current = true;
    const made = await live.act.addClip(track, at);
    adding.current = false;
    if (!made) return;
    select(track);
    setSlot(made.slot);
    toTile();
    return made;
  }, [live.act]);

  // Nothing reaches the song meanwhile, not even from a drag that was already under way.
  const showChange = useCallback((change: string) => { showPanel("Agents"); want({ change }); }, []);
  // "Show in the song", in an opened line. It's read when it's pressed, so it goes by the song as it is then.
  const shown = useRef<(at: InSong) => void>(undefined);
  const showInSong = useCallback((at: InSong) => shown.current!(at), []);
  const act = useMemo<Act>(() => (trouble ? { ...(Object.fromEntries(Object.keys(live.act).map((k) => [k, NOTHING])) as unknown as Act), startSound: live.act.startSound, silence: live.act.silence, cannot: live.act.cannot, laneOf: live.act.laneOf } : { ...live.act, addTrack, addClip, findSound, showChange, showInSong }), [live.act, trouble, addTrack, addClip, findSound, showChange, showInSong]);

  const { connecting: connects, bar, menus } = useConnecting({ song, act, over: !!trouble, open: openTab, selected, onNamed: (made) => { setPinned(true); setAddedMacro(made); }, onFade: (asked) => setFading({ ...asked, n: ++fades.current }), onList: (macro, link) => { setPinned(true); setShowLink((was) => ({ macro, link, n: (was?.n ?? 0) + 1 })); } });

  // The panel below shows a track also before the person has selected one: the first, and when the selected one is removed,
  // the one after it, or the one before. The window picks it, so agents aren't told of it. A new track that's selected
  // before the song has it is waited for.
  const listed = drawn(song).map((t) => t.id), [order, setOrder] = useState<string[]>([]);
  if (selected && listed.includes(selected)) {
    if (order.join() !== listed.join()) setOrder(listed);
  } else if ((view !== "Song" || open) && listed.length && (!selected || order.includes(selected))) {
    const at = order.indexOf(selected ?? ""), stays = (id: string) => listed.includes(id);
    select(order.slice(at + 1).find(stays) ?? order.slice(0, Math.max(0, at)).reverse().find(stays) ?? listed[0]);
  }

  // The selected track goes while the panel below shows it. Of one that was still heard it's been said all along.
  const watched = view !== "Song" || open ? selected : undefined, there = drawn(song).find((t) => t.id === watched), had = useRef<{ id: string; name: string; leaving: boolean }>(undefined);
  /** The clip that the editor shows, for "Add player". Read when it's asked for, since the editor alone knows which. */
  const openClip = () => {
    const t = open ? drawn(song).find((t) => t.id === watched) : undefined; // a shut panel shows no clip
    const clip = t && [...t.clips, ...t.placed.map((p) => p.clip)].find((c) => c && clipId(t, c) === keeping.shown);
    return t && clip?.id !== undefined ? { id: clip.id, name: clip.name, track: t.name } : undefined;
  };
  useEffect(() => {
    const was = had.current;
    had.current = there && { id: there.id, name: there.name, leaving: !!there.leaving };
    if (was && !was.leaving && !drawn(song).some((t) => t.id === was.id)) act.lostTrack(was.id, was.name);
  }, [there, watched]);

  // Switching a part off takes the keyboard out of it, and so does a button of the top bar going away. It goes back when the
  // part or the button does, unless it's been used elsewhere. A button comes back as a new one, so it's found by its words.
  const wasAt = useRef<() => HTMLElement | null | undefined>(undefined);
  // Read while drawing: by the time the page has changed, a button that went has lost the keyboard.
  const onButton = useMemo(() => (trouble ? document.activeElement?.closest<HTMLElement>(".topbar button") : null), [!!trouble]);
  useLayoutEffect(() => {
    const at = document.activeElement as HTMLElement | null;
    if (trouble) {
      if (at?.closest("[inert]")) wasAt.current = () => at;
      else if (onButton && (!onButton.isConnected || onButton.matches(":disabled"))) { // Play stays, and is disabled
        const words = onButton.textContent;
        wasAt.current = () => (onButton.isConnected ? onButton : [...document.querySelectorAll<HTMLElement>(".topbar button")].find((b) => b.textContent === words));
      }
      return;
    }
    const back = wasAt.current?.();
    wasAt.current = undefined;
    if (back?.isConnected && at === document.body) back.focus({ focusVisible: true } as FocusOptions);
  }, [trouble]);

  // What's sounding can change at each beat, so the views look again then: at each of the bar's own beats, which in 7/8 are
  // eighths, and at each quarter note. Everything that moves in between is drawn. Paused, they look at every change of place.
  const [, look] = useState(""), last = useRef("");
  useFrame(() => {
    const beat = now.beat(), here = `${position(song, beat)} ${now.playing ? Math.floor(beat) : beat}`;
    if (here !== last.current) look((last.current = here));
  });

  const goto = useGoto(song, now, act, line);
  const goes = useRef(goto.go);
  goes.current = goto.go;

  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return; // what has the keyboard took it
      if ((e.target as HTMLElement).matches("input, textarea, select") || e.altKey || e.metaKey || e.ctrlKey) return;
      const key = e.key.toLowerCase(), to = ({ 1: "Song", 2: "Clips", 3: "Sound" } as Record<string, View>)[key]; // caps lock may be on
      if (to) setView(to);
      else if (view === "Song" && zoomKey(key, line)) {}
      else if (key === "?") list(true);
      else if (trouble) return; // the rest changes something
      else if (e.repeat && [" ", "m", "s", "l"].includes(key)) {} // held down: once is enough
      // Shift with the comma key gives another sign on some keyboards, so it goes by the key too.
      else if (key === "." || key === "," || (e.shiftKey && (e.code === "Comma" || key === "<" || key === ";"))) { if (!e.repeat) goes.current(key === "." ? "on" : e.shiftKey ? "start" : "back"); }
      else if (key === " ") act.play();
      else if ((key === "m" || key === "s") && selected === "main") {} // Master can't be muted or soloed
      else if (key === "m" && selected) { if (!song.going?.some((t) => t.id === selected)) act.mute(selected); }
      else if (key === "s" && selected) act.solo(selected);
      else if (key === "/") findSound();
      else if (key === "l") pressLoop(song, act, now.beat(), view === "Song" ? picked.bars : undefined);
      else if (key === "k") {
        setPinned(true);
        // It's there a frame or two later.
        requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(".pinned [role=slider], .pinned .add-macro button")?.focus({ focusVisible: true } as FocusOptions)));
      }
      else return;
      e.preventDefault();
    };
    // Space would also press the focused button when it comes back up.
    const release = (e: KeyboardEvent) => e.key === " " && !(e.target as HTMLElement).matches("input, textarea, select") && e.preventDefault();
    // The emergency stop comes before anything else, also in a field that keeps its own keys.
    const stop = (e: KeyboardEvent) => {
      if (e.key !== "." || !(e.metaKey || e.ctrlKey) || trouble) return;
      e.preventDefault();
      if (!e.repeat) act.stopAgents();
    };
    const add = (e: KeyboardEvent) => {
      if (e.defaultPrevented || trouble || e.altKey || e.shiftKey || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== "t" || act.cannot?.has("addTrack")) return;
      e.preventDefault();
      if (!e.repeat) void act.addTrack();
    };
    const back = (e: KeyboardEvent) => {
      if (e.defaultPrevented || trouble || !act.back || e.altKey || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== "z" || (e.target as HTMLElement).matches("input, textarea")) return; // a field has its own
      e.preventDefault();
      act.back(e.shiftKey ? "redo" : "undo");
    };
    // Shift Space silences what rings, whatever has the keyboard, except where a space is being typed. So it too comes before
    // what has the keyboard, and it's asked whatever trouble there is. In a fault Space alone does it too, while music may go on.
    const stops = canSilence(act, trouble, fault);
    const silence = (e: KeyboardEvent) => {
      if (e.key !== " " || !(e.shiftKey || stops) || e.altKey || e.metaKey || e.ctrlKey || (e.target as HTMLElement).matches("input, textarea, [contenteditable=true]")) return;
      e.preventDefault();
      e.stopPropagation(); // or what has the keyboard would take it for a Space
      if (!e.repeat) act.silence();
    };
    addEventListener("keydown", stop, true);
    addEventListener("keydown", silence, true);
    addEventListener("keydown", press);
    addEventListener("keydown", back);
    addEventListener("keydown", add);
    addEventListener("keyup", release);
    return () => {
      removeEventListener("keydown", stop, true);
      removeEventListener("keydown", silence, true);
      removeEventListener("keydown", press);
      removeEventListener("keydown", back);
      removeEventListener("keydown", add);
      removeEventListener("keyup", release);
    };
  }, [act, selected, trouble, fault, view, line, song, now, picked]);

  // What's dropped where nothing takes it. Without this the browser would leave dawai and open the file. A sound file is
  // imported, and while it's held over the window that's said where it would go.
  const [held, hold] = useState<Held>();
  const dropped = useRef({ song, importing, onDrop });
  dropped.current = { song, importing, onDrop };
  useEffect(() => {
    // Words dragged into a field are the field's. A file isn't: the browser would open that too.
    const takes = (e: DragEvent) => !e.defaultPrevented && (hasFiles(e) || !(e.target as HTMLElement).matches?.("input, textarea"));
    /** The track under the pointer, if it has no sound. */
    const free = (e: DragEvent) => {
      const at = (e.target as Partial<Element>).closest?.("[data-drop-track]"), id = at?.getAttribute("data-drop-track");
      return dropped.current.song.tracks.some((t) => t.id === id && t.free) ? { track: id!, box: at!.getBoundingClientRect() } : undefined;
    };
    const imports = (e: DragEvent) => !trouble && !!dropped.current.importing && hasFiles(e);
    const over = (e: DragEvent) => {
      if (!takes(e)) return void hold(undefined);
      e.preventDefault();
      e.dataTransfer!.dropEffect = imports(e) || (!trouble && dropped.current.onDrop) ? "copy" : "none";
      if (!imports(e)) return void hold(undefined);
      const on = free(e), { left, top, width, height } = on?.box ?? {};
      const next: Held = on ? { text: "Add a Sampler with it", box: { left: left!, top: top!, width: width!, height: height! } } : { text: "Import" };
      hold((was) => (JSON.stringify(was) === JSON.stringify(next) ? was : next)); // it's said again and again
    };
    const drop = (e: DragEvent) => {
      hold(undefined);
      if (!takes(e)) return;
      e.preventDefault();
      if (trouble) return;
      const files = imports(e) ? filesOf(e.dataTransfer!) : [];
      if (!files.length) return dropped.current.onDrop?.(e);
      setSide("browser", true);
      dropped.current.importing!.add(files, free(e)?.track);
    };
    const leave = (e: DragEvent) => { if (!e.relatedTarget) hold(undefined); }; // it has left the window
    addEventListener("dragover", over);
    addEventListener("drop", drop);
    addEventListener("dragleave", leave);
    return () => {
      hold(undefined);
      removeEventListener("dragover", over);
      removeEventListener("drop", drop);
      removeEventListener("dragleave", leave);
    };
  }, [trouble]);

  // A notice about a Capture has Change for as long as that Capture's line does. One about a clip that's in the grid has Show it for
  // as long as that's there.
  const shows = (m: Said) => {
    const track = trouble || m.clip === undefined ? undefined : song.tracks.find((t) => t.clips.some((c) => c?.id === m.clip));
    if (!track) return [];
    return [{ name: "Show it", onPress: () => { onSaid(m.id); setView("Clips"); select(track.id); setSlot(track.clips.findIndex((c) => c?.id === m.clip)); toTile(); } }];
  };
  // A clip in Song that a notice can show: picked, and in sight.
  const toClip = (id: string) => {
    const track = trouble ? undefined : song.tracks.find((t) => t.placed.some((p) => p.clip.id === id)), there = track?.placed.find((p) => p.clip.id === id);
    if (!track || !there) return;
    setView("Song");
    select(track.id);
    picked.choose([id], { track: track.id, at: there.from });
    line.reveal(there.from);
    if (!line.shows(now.beat())) line.following = false;
    intoSight(track.id);
  };
  const intoSight = (track: string) => requestAnimationFrame(() => document.querySelector(`[data-track-name="${CSS.escape(track)}"]`)?.scrollIntoView({ block: "nearest" }));
  // A clip on the timeline as above, and otherwise its track, opened as by pressing its name.
  shown.current = ({ track, clip }) => {
    if (clip !== undefined) return toClip(clip);
    setView("Song");
    select(track);
    setBelow("Song", true);
    intoSight(track);
  };
  /** "Show" in Measurements: that track, and while nothing plays, the song goes to that beat. */
  const showMeasured = (track: string, beat?: number) => {
    pick(track);
    intoSight(track);
    if (beat === undefined || now.playing || act.cannot?.has("seek")) return;
    act.seek(beat);
    line.reveal(beat);
    if (!line.shows(beat)) line.following = false;
  };
  /** A copy has another id each time, and what was picked goes over to it. */
  const changePut = async (put: Put, from: number, bars: number) => {
    const old = put.copies.map((c) => c.id), had = old.map((id) => picked.clips.has(id)), done = (await act.changePut(put, from, bars)) || undefined;
    if (had.includes(true) && done && "ids" in done) picked.choose([...[...picked.clips].filter((c) => !old.includes(c)), ...done.ids.filter((_, i) => had[i])], picked.place);
    return done;
  };
  const inSong = (m: Said) => (trouble || m.show === undefined ? [] : [{ name: "Show it", onPress: () => { onSaid(m.id); toClip(m.show!); } }]);
  // "Show it" on the notice after recording. A macro and Master are on no track, and every track shows their lanes.
  const inLane = (m: Said) => (trouble || !m.lane ? [] : [{ name: "Show it", onPress: () => {
    const { id, track } = m.lane!, on = song.tracks.find((t) => t.id === track) ?? song.tracks.find((t) => t.id === selected) ?? song.tracks[0];
    onSaid(m.id);
    if (on) openAutomation(openTab, on.id, id);
  } }]);
  // The sound of a track that a notice is about, in the view that's shown.
  const toSound = (m: Said) => {
    const track = trouble || m.track === undefined ? undefined : [...song.tracks, ...(song.master ? [song.master] : [])].find((t) => t.id === m.track);
    if (track && m.box !== undefined) return [{ name: "Show it", onPress: () => { chose("track", "box"); select(track.id); setTab("sound"); setOpened({ tab: "sound", track: track.id, at: { box: m.box } }); setView("Sound"); intoSight(track.id); } }];
    // A long name would leave no room for the words beside it.
    return track ? [{ ...(track.name.length > 16 ? { name: "Show it", label: `Show it: ${track.name}` } : { name: `Show ${track.name}` }), onPress: () => { openSound(openTab, track.id); intoSight(track.id); } }] : [];
  };
  // "Hear it" on the notice after a Keep or "Put in the song": Song with those bars in sight, and it plays from the first.
  const hear = (from: number, to: number) => {
    setView("Song");
    line.reveal(to - 0.001); // the last of them first, so that the first is what's sure to be seen
    line.reveal(from);
    void act.hearIt!(from).then((done) => { if (done) line.following = true; });
  };
  /** Where what a notice is about is now, while it's still there. */
  const heard = (m: Said) => {
    if (m.put) {
      const ids = new Set(m.put.copies.map((c) => c.id)), there = song.tracks.flatMap((t) => t.placed.filter((p) => ids.has(p.clip.id!)));
      return there.length ? { from: Math.min(...there.map((p) => p.from)), to: Math.max(...there.map((p) => p.from + p.beats)) } : undefined;
    }
    const line = song.happened.find((e) => e.id === m.kept);
    return line && line.keep !== undefined && !line.undone ? m.bars : undefined;
  };
  const hears = (m: Said) => {
    const at = trouble || !act.hearIt || act.cannot?.has("seek") || act.cannot?.has("play") ? undefined : heard(m);
    return at ? [{ name: "Hear it", label: m.put ? "Hear it: what was added to Song" : "Hear it: what was captured", onPress: () => hear(at.from, at.to) }] : [];
  };
  // To what's in the way of an undo that was refused. A line is in the Agents panel, which may not be the one shown.
  const inWay = (m: Said) => {
    const go = !trouble && m.way && goingTo(song, act, m.way, (line) => { showPanel("Agents"); want({ line }); });
    return go ? [{ name: "Show it", label: `Show it: ${m.way!.text}`, onPress: () => { onSaid(m.id); go(); } }] : [];
  };
  const changes = (m: Said) => {
    const put = !trouble && m.put;
    if (put) return [{ name: "Change", label: "Change where it goes", onPress: () => { onSaid(m.id); setPutBox({ ...put, n: ++boxes.current }); } }];
    const line = !trouble && song.happened.find((e) => e.id === m.kept);
    return line && line.keep !== undefined && !line.undone ? [{ name: "Change", label: "Change what was captured", onPress: () => { onSaid(m.id); openKeep({ of: line.id, bars: line.keep!, newest: line.newest, beside: true }); } }] : [];
  };
  const part = { song, now, act, open: openTab, grid, onGrid: setGrid };
  const shared = { part, keeping, selected, onSelect: pick, opened }, editor = { tabs: slots.tabs, tab, onTab: setTab, tall: { tall, onTall: setTall }, open, onOpen: (to: boolean) => { if (view !== "Sound") setBelow(view, to); } };
  // What's typed in About is never dropped without a word.
  const unsaid: Said[] = [
    ...((panel !== "About" || !sides.agents) && about.stuck && !about.hushed ? [{ id: "about unsaved", stays: true, text: "What you typed in About isn’t saved.", actions: [{ name: "Show it", onPress: () => showPanel("About") }] }] : []),
    ...(about.lost ? [{ id: "about lost", stays: true, text: `“${about.lost.song}” was closed, so what you typed in About wasn’t saved.`, actions: [{ name: "Copy it", onPress: () => void navigator.clipboard.writeText(about.lost!.text).then(() => about.closeLost()) }] }] : []),
  ];
  const closed = (id: string) => (id === "about unsaved" ? about.hush() : id === "about lost" ? about.closeLost() : onSaid(id));
  return (
    <MappedNames value={macroNames}><Selected value={picked}><Tools value={slots.tools}><Connects value={connects}><Frame
      bar={bar}
      top={<TopBar song={song} last={trouble ? live.song : undefined} now={now} view={view} act={act} goto={goto} trouble={trouble} none={none} saved={saved} quit={quit} saveAsked={saveAsked} onWhyNotSaved={onWhyNotSaved} unheard={unheard} volume={volume} onView={setView} keepAt={keepAt} keeping={keepBox?.beside ? undefined : keepBox} onKeeping={openKeep} agents={agents} connecting={connecting} onConnecting={connect} sides={sides} onSide={onSide} clipped={!none && song.master?.clipped} onClipped={() => showPanel("Master")} pinned={pinned} onPinned={setPinned} />}
      pinned={!none && pinned && <Pinned song={song} act={act} off={!!trouble} knobs={(id, e) => macros.current.set(id, e)} added={addedMacro} onAdded={() => setAddedMacro(undefined)} shows={showLink} onShown={() => setShowLink(undefined)} />}
      road={trouble ? <SoundTrouble trouble={trouble} none={none} act={act} saved={saved} fault={fault} quit={quit} /> : <Road song={song} now={now} unused={!waited} onOpen={showChange} />}
      side={!none && <AgentsPanel openClip={trouble ? undefined : openClip} song={song} playing={live.now.playing} act={act} agents={agents} onConnect={() => connect(true)} onChangeKeep={trouble ? undefined : (of, bars, newest) => openKeep({ of, bars, newest })} />}
      browser={!none && sides.browser && <SoundsPanel song={song} selected={selected} act={act} search={searched} onBack={back} onAdded={select} onEffect={effectAdded} importing={importing} />}
      notices={<>
        <Notices busy={busy} onGone={closed} messages={[...said, ...unsaid].map((m) => ({ ...m, actions: [...hears(m), ...toSound(m), ...(m.actions ?? []), ...changes(m), ...shows(m), ...inSong(m), ...inLane(m), ...inWay(m)] }))} />
        <span ref={putAt} className="put-at" />
        {keepBox?.beside && putAt.current && <KeepBox key={keepBox.n} now={now} asked={keepBox} under={putAt.current} song={song} act={act} onClose={closeBeside} />}
        {menus}
        {fading && <FadeBox key={fading.n} asked={fading} song={song} act={act} onClose={() => setFading(undefined)} />}
        {putBox && putAt.current && <PutBox key={putBox.n} put={putBox} under={putAt.current} change={changePut} onClose={() => setPutBox(undefined)} />}
      </>}
      panel={panel}
      open={!none && sides.agents}
      master={!none && <><Mastering song={song} act={act} measured={measured.latest.song} />{song.exports && <Export song={song} act={act} state={exporting} set={setExporting} />}</>}
      measurements={!none && song.measuring && <Measure song={song} act={act} state={measured} set={setMeasured} selected={selected} onShow={showMeasured} />}
      about={!none && <AboutPanel about={about} />}
      onPanel={setPanel}
      clipped={!none && song.master?.clipped}
      onSeen={act.clearClipped}
      off={!!trouble}
    >
      {!none && view === "Song" && <SongView {...shared} {...editor} slots={slots} line={line} picked={picked} naming={naming} onNaming={setNaming} />}
      {!none && view === "Clips" && <ClipsView {...shared} {...editor} openSlot={slot} onSlot={(to) => { chose("track", "tile"); setSlot(to); }} />}
      {!none && view === "Sound" && <SoundView {...shared} {...editor} macroAt={macroAt} pinned={pinned} />}
    </Frame>
      {listing && <Shortcuts view={view} soundTab={tab === "sound" && open} onClose={() => list(false)} />}
      {held && <div className={"drop-over" + (held.box ? " on-track" : "")} style={held.box}><DropHere text={held.text} /></div>}
    </Connects></Tools></Selected></MappedNames>
  );
}
