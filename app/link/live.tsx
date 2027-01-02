// The window on a real song: what dawai says, given to the views, and what a person does, given to dawai.
import ready from "virtual:ready-players";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { Arrivals, Movers, useFrame, type Mover, type Person } from "../look/index.ts";
import { barAt } from "../views/bars.ts";
import { inWords } from "../views/loop.ts";
import { clipIn, placedAt, type Act, type Change, type FoldersHere, type Now, type Picking, type Said, type Trouble } from "../views/model.ts";
import { CouldNotStart, Reaching, Stopped } from "../views/opening.tsx";
import { Window } from "../views/window.tsx";
import { AboutText, heldOnLeaving } from "../views/about-text.ts";
import { acting, curly, linedUp, noticing, sentence, telling, type Copying } from "./act.ts";
import { openedAt } from "./versions.ts";
import type { Lately } from "./changed.ts";
import { Imports } from "./imports.ts";
import { REAL, type Dawai, type Known } from "./dawai.ts";
import { Folders } from "./folders.ts";
import { attend } from "./here.ts";
import { watching } from "./watching.ts";
import { aheadOf, begun, comingOf, hereOf, leftOf, loopOf, marksOf, SOMEONE, peopleOf, Shapes, handsOf, movedTempoOf, songOf, rowNames, type More } from "./now.ts";
import { rampsOf } from "./ramps.ts";
import type { PickFor } from "./messages.ts";
import { ExportFolder, exportsOf } from "./exports.ts";
import { measurementsOf } from "./measuring.ts";
import { RackAdds, savedRacksOf, savesRacks } from "./saved-racks.ts";
import { launchedAt } from "./plays.ts";
import { moment } from "./stopped.ts";
import { removedBy } from "./who.ts";
import { noLongerClips } from "./keep.ts";
import { savedAs, useSaving } from "./saving.ts";
import type { Ended, Stuck } from "./socket.ts";
import { useBusy } from "./busy.ts";
import { useFailed } from "./failed.ts";
import { inTurn, useTroubles } from "./troubles.ts";
import { place } from "./units.ts";

/** Until there's a first song nothing is wrong yet: that takes less than a blink. */
const troubleOf = (known: Known): Trouble | undefined => ({ opening: undefined, on: undefined, lost: "lost", away: "away", stopped: "ended", fault: "fault", other: "other" } as const)[known.state];

/** `stuck`: dawai ended before it had a song, and why, or it ended by itself later. `onAgain` starts it again, and `onFirst` with First song.
 *  All three are for whoever hands out this window to know. */
export function Live({ dawai, quit, stuck: ended, onAgain, onFirst, first, pick, as: Shown = Window }: { pick?: (what: PickFor) => Promise<Picking>; // the Mac's own dialog, in the Mac app only
 as?: typeof Window; dawai: Dawai; quit?: string; stuck?: Stuck | Ended; onAgain?: () => void; onFirst?: () => void; first?: Parameters<typeof Window>[0]["first"] }) {
  const known = useSyncExternalStore(dawai.watch, dawai.known), { playback, music, takes } = known, stuck = ended === "ended" ? undefined : ended;
  const [said, setSaid] = useState<Said[]>([]), [refused, setRefused] = useState<ReadonlyMap<string, string>>(new Map());
  const [more, setMore] = useState<ReadonlyMap<string, More>>(new Map()); // what a refused Cancel or Undo is about
  // The newest is last.
  const say = useCallback((m: Said) => setSaid((all) => [...all.filter((o) => o.id !== m.id), m]), []), unsay = useCallback((id: string) => setSaid((all) => all.filter((m) => m.id !== id)), []);
  // A notice about one change goes once that's undone, however it was. It watches dawai itself, so no change is missed.
  useEffect(() => dawai.watch(() => {
    const undone = dawai.known().last?.undoes;
    if (undone?.length) setSaid((all) => (all.some((m) => undone.includes(m.change!)) ? all.filter((m) => !undone.includes(m.change!)) : all));
  }), [dawai]);
  useEffect(() => attend(dawai), [dawai]);
  useEffect(() => watching(dawai), [dawai]);
  const gesture = useGesture(dawai);
  const copied = useRef<Copying>(undefined), copies = useCallback((copy?: Copying) => { copied.current = copy; }, []);
  const [saveIn] = useState(() => pick && new ExportFolder(dawai, () => pick("exports")));
  useEffect(() => saveIn?.attend(), [saveIn]);
  const act = useMemo(() => acting(dawai, {
    saveIn, pick, say, unsay, quit, startAgain: onAgain, ready, copies, ...gesture, elsewhere: () => { const at = document.activeElement; return !!at && at !== document.body && !at.matches("input.rename"); },
    panelOpen: () => !!document.querySelector(".times-panel:popover-open, :popover-open > .times-panel"),
    refuse: (row, why, about) => {
      setRefused((all) => { const next = new Map(all); if (why) next.set(row, why); else next.delete(row); return next; });
      setMore((all) => { const next = new Map(all); if (about) next.set(row, about); else next.delete(row); return next; });
    },
  }), [dawai, known.songs, takes, say, unsay, quit, onAgain, gesture]);

  const importing = useImports(dawai, known, say, unsay);
  const folders = useFolders(dawai, known, act, say, unsay, pick);
  const rackAdds = useRackAdds(dawai, known, act);

  const [shapes] = useState(() => new Shapes()), called = known.people.map((p) => `${p.id} ${p.name}`).join("\n"), who = useMemo(() => peopleOf(known, shapes), [called, known.you]);
  const coming = useComing(dawai, known, who), just = useJustChanged(dawai.justChanged, known), marks = useMemo(() => marksOf(just, who), [just, who]);
  const turned = useJustChanged(dawai.justSet, known), justSet = useMemo(() => marksOf(turned, who), [turned, who]); // apart, so a knob's mark makes no new track
  const loop = useMemo(() => loopOf(known, who), [known.loop, takes, who]);
  const hands = useMemo(() => handsOf(known.moved, who, dawai.hand), [dawai, music, known.moved, who]);
  const allButPeople = useMemo(() => {
    const all = { ...songOf(known, coming, refused, who, loop, more, marks, rowNames(dawai)), songIn: known.songIn, number: known.song, playMarker: known.playMarker?.at, endComing: known.endWaits, hands, exports: exportsOf(known), measuring: measurementsOf(known), savedRacks: savedRacksOf(known.takes, known.racks), ...(takes.has("versions") && known.versions && { versions: known.versions }), ...(known.louder && { limiter: { box: known.louder.set, push: known.louder.field.replace(/^set\./, "") } }), ...(known.tempoTaken && { tempoMoved: movedTempoOf(known.tempoTaken, who, dawai.running, music?.macros) }) };
    const by = aboutBy(known.happened), person = by && who.get(by);
    if (person) Object.assign(all, { aboutBy: person });
    return all.master ? { ...all, master: { ...all.master, clipped: known.clipped } } : all;
  }, [music, coming, refused, more, who, marks, known.happened, known.history, known.looped, known.turnedOn, known.beside, loop, known.plays, known.going, known.goingClips, known.goingBoxes, known.waiting, known.keeps, known.exports, known.measuring, known.louder, known.racks, known.versions, known.songs, known.songIn, known.song, known.run, takes, known.solo, playback.playing, hands, known.clipped, known.tempoTaken, known.players, !known.recording, known.endWaits, known.playMarker]);
  const here = useMemo(() => hereOf(known, who), [known.people, who]), song = useMemo(() => ({ ...allButPeople, people: here, justSet, yourName: known.yourName }), [allButPeople, here, justSet, known.yourName]); // each call of an agent's changes only `people`
  const level = useMemo(() => known.nodes.find((n) => n.id === "level")?.settings.find((s) => s.id === "level"), [known.nodes]);
  const newest = useRef(known); // the next bars are told at every bar, and nothing that's drawn from `now` should be drawn again for that
  newest.current = known;
  const now = useMemo<Now>(() => ({
    playing: playback.playing, beat: dawai.beat,
    clipAt: (t, c) => {
      if (typeof t.launched === "number" && clipIn(t, t.launched) === c) return launchedAt(newest.current.plays, t.id, c, dawai);
      const p = placedAt(t, dawai.beat());
      return p?.clip === c ? ((dawai.beat() - p.from + (p.into ?? 0)) % c.beats) / c.beats : 0;
    },
    ahead: () => { const { bars, music } = newest.current; return music && aheadOf(bars, music, dawai.beat(), dawai.running()); },
    // Along the same scale as the level's handle.
    meter: level && ((track) => () => { const loud = dawai.loud(track); return loud > 0 ? place(level, 20 * Math.log10(loud)) : 0; }),
    peaks: (track) => known.peaks[track],
    loudness: dawai.loudness,
    tempo: dawai.tempo,
  }), [dawai, playback.playing, level, known.peaks]);

  const names = useCallback((m: Mover) => {
    const { bars, music } = newest.current, by = m.by === undefined ? undefined : who.get(m.by);
    return { ...(by && { who: by }), ...(m.ends !== undefined && music && { left: leftOf(m.ends, music, dawai.beat(), dawai.running(), bars) }) };
  }, [dawai, who]);

  const arrives = useCallback((change: number) => {
    const { waiting, music, playback } = newest.current, w = waiting.find((w) => w.number === change);
    return w && !w.undone_by ? { who: who.get(w.who) ?? SOMEONE, when: !playback.playing && !w.held ? "once you press Play" : moment(w, music) } : undefined;
  }, [who]);

  const [about] = useState(() => new AboutText());
  useEffect(() => heldOnLeaving(about, () => dawai.known().state === "on", window), [about, dawai]);
  // Another song: a notice or a refusal about the last one has numbers and ids that can be something else in this one. So they
  // go before anyone can press them, and before what's below says anything new.
  useLayoutEffect(() => {
    if (!known.songs) return;
    setSaid([]);
    setRefused(new Map());
    setMore(new Map());
  }, [known.songs]);
  // Once for each time a song opens, and not again when the connection breaks and comes back. What was wrong with it is for
  // everyone, also when dawai has just started with it.
  const opened = useRef<string>(undefined);
  useLayoutEffect(() => {
    const { run, songs, openedBy, songBefore, notes = [] } = known;
    if (!run || run === opened.current) return;
    const other = songs > 0 && openedBy !== undefined;
    opened.current = run;
    // The first song to open after a copy was asked for here. Anyone else's is said as any other song.
    const asked = copied.current, copy = asked && openedBy === "You" && asked.name === music?.name && songBefore ? asked : undefined;
    copied.current = undefined;
    // One that was opened here at a version says that itself, below.
    const ownVersion = known.atVersion !== undefined && openedBy === "You";
    if (ownVersion && !notes.length) return;
    if (!other && !notes.length) return;
    const text = [copy ? `You’re in “${music?.name}”, a copy of “${songBefore}”, which is saved.` : other && !ownVersion ? `${openedBy} opened “${music?.name}”.` : `“${music?.name}” is open.`, ...notes.map((n) => sentence(n).trim()), // right after the song they're about
      ...(copy ? (copy.hadChanges ? ["Changes from before can’t be undone here."] : []) : other && !ownVersion ? [`${songBefore ? `“${songBefore}”` : "The song before it"} is saved.`] : [])].join(" ");
    const back = other && openedBy !== "You" && songBefore && act.openSong ? { actions: [{ name: `Open ${songBefore}`, onPress: () => {
      unsay("another song");
      void act.openSong!(songBefore).then((no) => { if (no) act.notOpened?.(songBefore, no); });
    } }] } : {};
    say({ id: "another song", text, ...(notes.length > 0 && { stays: true }), ...back });
  }, [known.run]);
  // A song that was opened at a version: said once, and only when the versions are here, which have that one's name.
  const saidAt = useRef<string>(undefined);
  useEffect(() => {
    if (!known.atVersion || !known.versions || known.run === saidAt.current) return;
    saidAt.current = known.run;
    say(openedAt(dawai, known.atVersion));
  }, [known.run, known.versions]);
  useTroubles(known, setSaid);
  useBusy(known, setSaid);
  const failedClosed = useFailed(dawai, act, setSaid);
  useHeardLater(known, who, say, unsay);
  useMusic(known, say, unsay);
  const aloud = useEnded(known);
  const over = known.state === "on" || known.state === "stopped" || !!known.fault?.quiet;
  useEffect(() => { if (over) unsay("not stopped"); }, [over]); // it is quiet, or it can be asked again
  useArrivals(known, say);
  useLostSolo(dawai, known, say, unsay);
  useLooped(known, who, act, say, unsay);
  useLinedUp(dawai, known, said.some((m) => m.id === "off bar"), unsay);
  useLeftClips(known, setSaid);
  const { saveAsked, onWhyNotSaved } = useSaving(dawai, known, say, unsay);

  // Nothing else in the window says the song's name.
  const name = known.state === "opening" ? "" : music?.name;
  useEffect(() => { document.title = (!stuck && name) || "dawai"; }, [name, stuck]);

  const volume = useMemo(() => { const v = known.volume; return v && takes.has("volume") ? { ...v, noSound: v.no_sound } : undefined; }, [known.volume, takes]);
  const fault = useMemo(() => known.fault && { title: curly(known.fault.wrong), text: sentence(known.fault.fix).trim(), quiet: known.fault.quiet }, [known.fault]);
  if (stuck) return <><NoDrops /><CouldNotStart why={sentence(stuck.wrong).trim()} exactly={stuck.exactly} first={stuck.first ? onFirst : undefined} again={onAgain} /></>;
  if (ended && known.state === "opening") return <><NoDrops /><Stopped again={onAgain} /></>;
  if (known.state === "opening") return <><NoDrops /><NotYet there={known.there} quit={quit} /></>;
  // By `key`: it keeps what's selected and open by ids, so it begins afresh with another song.
  return <><p className="unseen" role="status">{aloud}</p><Movers value={names}><Arrivals value={arrives}><Shown key={known.songs} songs={known.songs} about={about} none={!music} fault={fault} quit={quit} song={song} now={now} act={act} trouble={ended && known.state !== "on" && known.state !== "stopped" ? "stopped" : troubleOf(known)} saved={savedAs(known.saving)} saveAsked={saveAsked} onWhyNotSaved={onWhyNotSaved} volume={volume} unheard={playback.unheard} said={inTurn(said)} onSaid={(id) => { failedClosed(id); unsay(id); }} importing={importing} folders={folders} rackAdds={rackAdds} onChosen={dawai.choose} first={known.songs ? undefined : first} /></Arrivals></Movers></>;
}

/** Who last changed the text about the song, or took such a change back, of what this window saw happen. */
function aboutBy(happened: Known["happened"]) {
  let at = 0, who: string | undefined;
  for (const { change, undone } of happened) {
    if (!change.did?.some((f) => "set" in f && f.set === "song" && f.field === "about")) continue;
    if ((undone?.by ?? change.edit) > at) [at, who] = [undone?.by ?? change.edit, undone?.who ?? change.who];
  }
  return who;
}

/** Where there's no window to take it, what's dropped does nothing. Without this the browser would leave dawai and open the
 *  file. */
function NoDrops() {
  useEffect(() => {
    const keep = (e: DragEvent) => {
      e.preventDefault();
      if (e.type === "dragover") e.dataTransfer!.dropEffect = "none";
    };
    addEventListener("dragover", keep);
    addEventListener("drop", keep);
    return () => { removeEventListener("dragover", keep); removeEventListener("drop", keep); };
  }, []);
  return null;
}

/** The sound files on their way in, if dawai takes them. */
function useImports(dawai: Dawai, known: Known, say: (m: Said) => void, unsay: (id: string) => void) {
  const [imports] = useState(() => {
    let n = 0;
    return new Imports(dawai, (text, number) => noticing(dawai, (is, more) => dawai.ask(is, more), telling(say, dawai), { say, unsay })(`imported ${++n}`, text, number, { name: "The import" }));
  });
  const rows = useSyncExternalStore(imports.watch, imports.rows), takes = known.takes.has("file");
  // After the notices about the last song are taken away, which is before this.
  useEffect(() => { if (known.songs) imports.moved(); }, [known.songs]);
  useEffect(() => { if (known.state === "fault") imports.fault(); }, [known.state]);
  return useMemo(() => (takes || rows.length ? { rows, add: imports.add.bind(imports), cancel: imports.cancel.bind(imports), close: imports.close.bind(imports) } : undefined), [imports, rows, takes]);
}

/** The saved racks on their way into the song, if dawai saves them. */
function useRackAdds(dawai: Dawai, known: Known, act: Act) {
  const land = useRef(act.addSound);
  land.current = act.addSound;
  const [adds] = useState(() => new RackAdds(dawai, (what, to, instead, place) => land.current(what, to, instead, place)));
  const coming = useSyncExternalStore(adds.watch, adds.state), takes = savesRacks(known.takes);
  useEffect(() => { if (known.songs) adds.moved(); }, [known.songs]);
  return useMemo(() => (takes ? { coming, add: adds.add, close: adds.close } : undefined), [adds, coming, takes]);
}

/** The folders of sounds that were picked, if dawai has them. */
function useFolders(dawai: Dawai, known: Known, act: Act, say: (m: Said) => void, unsay: (id: string) => void, pick?: (what: PickFor) => Promise<Picking>): FoldersHere | undefined {
  const land = useRef(act.addSound);
  land.current = act.addSound;
  const [folders] = useState(() => new Folders(dawai, REAL, { pick: pick && (() => pick("browse")), land: (what, to, instead, row) => land.current(what, to, instead, undefined, row), say: (id, text) => noticing(dawai, (is, more) => dawai.ask(is, more), telling(say, dawai), { say, unsay })(id, text) }));
  const state = useSyncExternalStore(folders.watch, folders.state), takes = known.takes.has("folders");
  useEffect(() => { if (known.songs) folders.moved(); }, [known.songs]);
  const inside = known.takes.has("inside_songs"), bin = known.takes.has("bin_songs");
  return useMemo(() => (takes ? { ...folders.acts(), ...state, takesInside: inside, takesBin: bin } : undefined), [folders, state, takes, inside, bin]);
}

/** Before the first song: nothing for a blink, then that it's opening, and after ten seconds that something is wrong.
 *  `there`: dawai has answered, so it's only the song that takes long. */
function NotYet({ there, quit }: { there: boolean; quit?: string }) {
  const [at, set] = useState(0);
  useEffect(() => { const all = [500, 10_000].map((ms, i) => setTimeout(() => set(i + 1), ms)); return () => all.forEach(clearTimeout); }, []);
  return at ? <Reaching now={at < 2 ? "opening" : there ? "slow" : "away"} quit={quit} /> : null;
}

/** Another number after each press or key is let go, when what's down now will be, and whether it went down in the song before. */
function useGesture(dawai: Dawai) {
  const [hand] = useState(() => ({ n: 0, pointer: false, down: undefined as { until: Promise<"back" | undefined>; go: (how?: "back") => void; back?: "back"; songs: number } | undefined }));
  useEffect(() => {
    const down = (e: Event) => {
      if (e.type === "pointerdown") hand.pointer = true;
      if (hand.pointer && hand.down && (e as KeyboardEvent).key === "Escape") hand.down.back = "back"; // see `useDial`: it's as it was, and stays so until the button is let go
      if (hand.down) return;
      hand.n++; // a double-click comes after its button is let go, and isn't part of the next press
      let go!: (how?: "back") => void;
      hand.down = { until: new Promise<"back" | undefined>((r) => { go = r; }), go, songs: dawai.known().songs };
    };
    const up = (e: Event) => {
      if (e.type === "keyup" && hand.pointer) return; // such as Shift during a drag
      hand.pointer = false;
      hand.n++;
      hand.down?.go(hand.down.back);
      hand.down = undefined;
    };
    const downs = ["pointerdown", "keydown"], ups = ["pointerup", "pointercancel", "keyup", "blur"];
    downs.forEach((e) => addEventListener(e, down, true)); // before whatever it's on, which may keep it to itself
    ups.forEach((e) => addEventListener(e, up));
    return () => { downs.forEach((e) => removeEventListener(e, down, true)); ups.forEach((e) => removeEventListener(e, up)); };
  }, [hand, dawai]);
  return useMemo(() => ({ gesture: () => hand.n, letGo: () => hand.down?.until, before: () => !!hand.down && hand.down.songs !== dawai.songs }), [hand, dawai]);
}

/** Says who has come since the first song. dawai adds an agent when it first asks for something. */
function useArrivals({ state, people }: Known, say: (m: Said) => void) {
  const known = useRef<ReadonlySet<string>>(undefined);
  useEffect(() => {
    if (state !== "on") return;
    const here = people.filter((p) => p.is); // in another song they're here still, and are no news
    if (known.current) for (const p of here) if (!known.current.has(p.id)) say({ id: `here ${p.id}`, text: `${p.name} is here.` });
    known.current = new Set(here.map((p) => p.id));
  }, [state, people]);
}

/** Says so when someone else removes a soloed track, open here or not: what's heard changes with it. */
function useLostSolo(dawai: Dawai, { lostSolo }: Known, say: (m: Said) => void, unsay: (id: string) => void) {
  useEffect(() => {
    if (!lostSolo) return;
    const { happened, people, you, solo } = dawai.known(), gone = lostSolo.tracks.map((t) => t.id);
    const still = (solo?.tracks ?? []).flatMap((s) => (gone.includes(s.track) ? [] : dawai.song.is(s.track, "track") ?? []));
    for (const { id, name } of lostSolo.tracks) {
      const by = removedBy(happened, id);
      if (!by || by.who === you) continue;
      const rest = still.length > 1 ? `${still.length} tracks are still soloed.` : still.length ? `${still[0]!.name} is still soloed.` : "It was soloed, so the other tracks are heard again.";
      // The same id as the notice about any track that was open, so there's only ever one.
      const notice = noticing(dawai, (is, more) => dawai.ask(is, more), telling(say, dawai), { say, unsay });
      notice("lost track", curly(`${people.find((p) => p.id === by.who)?.name ?? "Someone"} removed “${name}”. ${rest}`), by.number, { back: "Undo theirs" });
    }
  }, [lostSolo]);
}

/** Says so when an agent makes some bars go round, or stops it, with a way back. */
function useLooped({ looped, loop, music }: Known, who: ReadonlyMap<string, Person>, act: Act, say: (m: Said) => void, unsay: (id: string) => void) {
  const newest = looped[0], seen = useRef(newest), on = !!loop?.now?.on;
  useEffect(() => {
    if (newest === seen.current) return;
    seen.current = newest;
    const by = newest && (who.get(newest.who)?.shape === 0 ? undefined : who.get(newest.who)?.name ?? "An agent");
    if (!newest || !by || !music) return unsay("looped"); // you did it yourself, or it's another song
    const bars = inWords(music, newest);
    say({ id: "looped", text: newest.on ? `${by} is looping ${bars}.` : `${by} stopped looping ${bars}.`, actions: [newest.on ? { name: "Stop looping", onPress: () => { unsay("looped"); act.switchLoop(false); } } : { name: "Loop again", onPress: () => { unsay("looped"); act.switchLoop(true); } }] });
  }, [newest]);
  useEffect(() => { if (seen.current && seen.current.on !== on) unsay("looped"); }, [on]); // it went off by itself, or on again
}

/** Takes away the notice about clips off the bar lines once they're on them again. */
function useLinedUp(dawai: Dawai, { music }: Known, there: boolean, unsay: (id: string) => void) {
  useEffect(() => { if (there && linedUp(dawai)) unsay("off bar"); }, [music, there]);
}

/** Takes "You're still hearing Clips." out of the notice after a Keep once no track plays a clip from the grid. The rest
 *  of the notice stays, and it doesn't count as a new one. */
function useLeftClips({ plays }: Known, setSaid: (to: (all: Said[]) => Said[]) => void) {
  const clips = plays.some((p) => "clip" in p);
  useEffect(() => { if (!clips) setSaid((all) => all.map((m) => (m.id === "kept" ? { ...m, text: noLongerClips(m.text) } : m))); }, [clips]);
}

/** What's waiting, counted again when what's waiting changes, or the bar that's playing. */
function useComing(dawai: Dawai, { waiting, music, bars, taken, tempoTaken }: Known, who: ReadonlyMap<string, Person>) {
  const [coming, set] = useState<Change[]>([]), last = useRef<unknown[]>([]);
  useFrame(() => {
    const beat = dawai.beat();
    // Where a ramp goes comes with the place, and so does whether it's there.
    const heading = taken.map((t) => (t.does === "ramp" ? `${t.ends > dawai.running()} ${(dawai.mover(t.set, t.field.slice(4)) as { to?: number } | undefined)?.to}` : "")).join();
    const now = [waiting, who, music?.time, music && barAt(music, beat), bars, begun(bars ?? [], dawai.running()), taken, tempoTaken, heading];
    if (now.every((x, i) => x === last.current[i])) return;
    last.current = now;
    const file = (name: string) => dawai.song.all("sample").find((s) => s.file === name)?.name ?? name;
    set(music ? [...rampsOf(dawai, { taken, tempoTaken }, who, music, beat, dawai.running(), bars ?? []), ...comingOf(waiting, who, music, beat, dawai.running(), bars, file)] : []);
  });
  return coming;
}

/** Who just changed each track, or each setting. Looked at on every frame, because a mark goes by how much has been
 *  played. */
function useJustChanged(read: () => ReadonlyMap<string, Lately>, { lately }: Known) {
  const [just, set] = useState<ReadonlyMap<string, Lately>>(new Map());
  useFrame(() => {
    if (!lately.length && !just.size) return;
    const now = read();
    if (now.size !== just.size || [...now].some(([name, by]) => just.get(name) !== by)) set(now);
  });
  return just;
}

/** Says which agent started or stopped the music, when that has just happened to this song. How it is when the song opens, or the
 *  connection is back, is only where it begins from. */
function useMusic({ state, songs, playback, people, you }: Known, say: (m: Said) => void, unsay: (id: string) => void) {
  const { playing, by, stopped_by } = playback, there = state === "on", last = useRef<{ songs: number; playing: boolean }>(undefined);
  useEffect(() => {
    const before = last.current;
    last.current = there ? { songs, playing } : undefined;
    if (before && there && before.songs === songs && before.playing === playing) return;
    const id = playing ? by : stopped_by, who = people.find((p) => p.id === id);
    if (!before || !there || before.songs !== songs || !id || id === you || who?.person) return unsay("music");
    say({ id: "music", text: `${who?.name ?? "An agent"} ${playing ? "started" : "stopped"} the music.` });
  }, [there, songs, playing]);
}

/** What's read aloud when the song has just come to its end. Nobody is shown anything: that's what they expect. */
function useEnded({ state, songs, playback }: Known) {
  const { playing, stopped } = playback, there = state === "on", last = useRef<{ songs: number; playing: boolean }>(undefined), [aloud, setAloud] = useState("");
  useEffect(() => {
    const before = last.current;
    if (!there) return void (last.current = undefined);
    last.current = { songs, playing };
    setAloud(before?.songs === songs && before.playing && stopped ? "The song has ended." : "");
  }, [there, songs, playing]);
  return aloud;
}

/** The first change after each press of Play says that it's heard later. The rest only have the button in the top bar. */
function useHeardLater({ state, playback, last }: Known, who: ReadonlyMap<string, Person>, say: (m: Said) => void, unsay: (id: string) => void) {
  const { playing, unheard } = playback, owed = useRef(false), heard = useRef(last?.edit);
  useEffect(() => { if (state !== "on") unsay("heard later"); }, [state]); // there's no Play to press then
  useEffect(() => { owed.current = playing; }, [playing]);
  useEffect(() => {
    if (!playing) heard.current = last?.edit;
    if (!owed.current || !playing || !unheard || !last || last.edit === heard.current) return;
    owed.current = false;
    const by = who.get(last.who), whose = !by || by.shape === 0 ? "this" : `${by.name}’s change`;
    say({ id: "heard later", text: `You’ll hear ${whose} after you stop and press Play again.` });
  }, [playing, unheard, last]);
}
