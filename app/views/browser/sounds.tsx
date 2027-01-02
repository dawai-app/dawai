// The browser, in two halves. Devices: dawai's instruments and effects and the saved racks. Files: the open song with its
// samples, and the folders. Every group is a heading that folds, and a search looks through both halves. A row has Add. An
// instrument or a
// sample also has Use, which puts it in place of the chosen track's sound; a saved rack's row has no room for it, so
// there it's only in the menu. It says where one will go. Every row has a
// menu with all that can be done to it, and a recording's also has Rename and Remove. In a narrow window that menu is
// where Use and the rest are, and a row has only Add.
// Pressing a row chooses it and plays it, without putting it in the song. Pressing again, or another row, stops it. A
// row's buttons stand on the chosen one and on the one that has the keyboard. "Playing" stands on it for as long as it's
// heard, and a drum plays again at every press. A saved instrument rack is heard too, from a dawai that can.
// The headings, and what's remembered of the halves and folds, are in fold.tsx.
// A row is also dragged into the song: see carry.ts. The foot shows the last one that was listened to: see foot.tsx.
// dawai does the searching: the window only drops what can’t be added here, and what another category has. One or two
// letters it looks for itself: see short.ts.
// The open song's versions stand under its sounds: see versions.tsx.
// The sounds in the folders that a person picked are rows like these, under their folder once it's open, or found by a
// search. The folders themselves are in folders.tsx, and the tree they make in tree.tsx. The songs in them are in
// songrows.tsx. A sound that's inside a song, or one of its versions, is one from a folder too.
import { useEffect, useRef, useState, type CSSProperties, type Dispatch, type KeyboardEvent, type PointerEvent, type ReactNode, type SetStateAction } from "react";
import { ActionsAt, Blank, Button, Choices, Day, Field, Icon, keyName, List, Progress, Refusal, Rename, Row, type MenuItem } from "../../look/index.ts";
import "./browser.css";
import "./listen.css";
import "./folders.css";
import { useCarry } from "../graph/move.tsx";
import { aimFor, type Drop } from "./carry.ts";
import { Foot, type Listened } from "./foot.tsx";
import { found as finds, headings, RackRow, rackName } from "./saved.tsx";
import { Matching } from "./matching.tsx";
import { counted, holds, listSays, NotRead, PickedRow, useScreen } from "./folders.tsx";
import { useSongRows } from "./songrows.tsx";
import { fromKey } from "../../link/folder-keys.ts";
import { roomHeight, useTree, type Drawn } from "./tree.tsx";
import { Fold, useBrowser, type Half } from "./fold.tsx";
import { useVersionRows } from "./versions.tsx";
import { begins, isShort } from "../short.ts";
import type { SavedRack, SoundInFolder, SoundInSong } from "../../link/messages.ts";
import { closes, type Act, type Arriving, type FoldersHere, type Heard, type Importing, type RacksAdding, type Song } from "../model.ts";

export interface Search { text: string }
const HALVES: readonly Half[] = ["Devices", "Files"];
const HINTS: Record<Half, string> = { Devices: "Instruments, effects and racks", Files: "Your song, and folders of your own" };
/** As many of the song's sounds show before "Show 7 more". */
const FIRST = 10;
type Group = "Instruments" | "Effects" | "Racks" | "Song" | "Folders";
/** A row, before it's drawn. `group`: the heading it stands under. `kind`: what a search's row says it is. `heard`: how long "Playing"
 *  stands on it, in ms, if that's not as long as it's held. `again`: a press plays it from the start, also while it plays. */
export interface Item { id: string; name: string; about: string; kind: string; group: Group; what: Heard; heard?: number; again?: boolean; file?: SoundInFolder; cant?: string }
/** A drum is over at once. */
const HIT = 1000;
const ONLINE = "Download it in Finder first.", MISSING = "Its file is missing or has changed.";
const length = (seconds: number) => { const s = Math.max(1, Math.round(seconds)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };

/** `selected`: the track that's chosen, if any. `onBack`: the keyboard goes back to where it was. `onAdded`: a new track.
 *  `onEffect`: a new box, last on a track. `search`: what's typed and what the menu shows. `importing`: the files on their way
 *  in, which stand under the song's sounds. `folders`: the folders of sounds, if dawai has them. */
export function SoundsPanel({ song, playing = false, selected, act, search: [{ text }, setSearch], onBack, onAdded, onEffect, importing, folders, rackAdds, listened: [last, setLast], used: [using, setUsing], shown, onShown }: { song: Song; playing?: boolean; selected?: string; act: Act; search: [Search, Dispatch<SetStateAction<Search>>]; onBack: () => void; onAdded: (track: string) => void; onEffect: (track: string, box: string) => void; importing?: Importing; folders?: FoldersHere; rackAdds?: RacksAdding; listened: [Listened | undefined, Dispatch<SetStateAction<Listened | undefined>>]; used: [ReadonlySet<string>, Dispatch<SetStateAction<ReadonlySet<string>>>]; shown?: number; onShown?: () => void }) {
  // An effect goes on any track, and on Master. Anything else makes a new track rather than go on Master.
  const master = selected === "main" ? song.master : undefined, track = song.tracks.find((t) => t.id === selected), on = master ?? track, to = track?.free ? track : undefined;
  const { half, show, open, fold, inside, openFolder } = useBrowser();
  const versions = useVersionRows(song, act, folders, open("song"), open("versions"), (to) => fold("versions", to));
  const [every, setEvery] = useState(false); // all of the song's sounds, and not only the first few
  const end = on && `the end of ${on.name}${master?.limited ? ", before the limiter" : ""}`;
  const [refused, setRefused] = useState<{ row: string; text: string }>();
  const has = track && !track.free ? track : undefined; // it has a sound, which another can take the place of
  // The row that was pressed last. `plays`: it's heard now. `said`: why it isn't. `hit`: a drum that was heard.
  const [chosen, setChosen] = useState<{ id: string; plays?: boolean; said?: string; hit?: boolean }>(), stops = useRef<() => void>(undefined);
  const hush = () => {
    stops.current?.();
    stops.current = undefined;
    setChosen((c) => c && { id: c.id });
  };
  useEffect(() => () => stops.current?.(), []); // the browser is shut, or another song opened
  const press = (i: Item) => {
    const stopping = chosen?.id === i.id && chosen.plays && !i.again;
    hush();
    setRefused(undefined);
    if (stopping || i.group === "Effects" || i.cant) return setChosen({ id: i.id });
    setChosen({ id: i.id, plays: true, hit: i.again });
    // The same sound's waveform stays while it's asked for again. Its line waits at the start.
    setLast((l) => ({ item: i, wave: l?.item.id === i.id && l.wave ? { ...l.wave, since: undefined } : undefined }));
    // If another is pressed before this is over, that one is left alone.
    stops.current = act.audition!(i.what, (said, wrong) => {
      // A drum's word goes by itself, and that's not said aloud: see below.
      setChosen((c) => (c?.id === i.id ? { id: i.id, said, hit: i.again && !said && !wrong } : c));
      if (wrong) setRefused({ row: i.id, text: wrong });
    }, i.heard, (wave) => setLast((l) => (l?.item.id === i.id ? { item: l.item, wave } : l))) || undefined;
    if (!stops.current) setChosen({ id: i.id });
  };
  /** Add, or Use with `instead`, on the chosen track. `drop`: it was dragged there, and what it's on is chosen. */
  const add = async (i: Item, instead = false, drop?: Drop) => {
    const effect = i.group === "Effects", row = i.id, at = drop ? drop.to : (effect ? on : instead ? has : to)?.id;
    // The same "Use" again, while dawai is still at it, does nothing more. One from a folder is held by the folders.
    const use = instead && !i.file ? `${row} ${at}` : undefined;
    if (use && using.has(use)) return;
    hush();
    setRefused(undefined);
    const landed = (made: string) => {
      if (!at) return onAdded(made);
      if (drop) onAdded(at);
      if (effect) onEffect(at, made);
    };
    if (i.file) {
      // It's read first. Why it didn't come stands under its row, and the folders keep that.
      const got = await folders!.add(i.file.sound, i.name, at, instead, drop?.row);
      if (got?.id) landed(got.id);
      return;
    }
    if (use) setUsing((now) => new Set(now).add(use));
    const made = await act.addSound(i.what as Exclude<Heard, { in_folder: number } | { saved: number }>, at, instead, drop?.place, drop?.row);
    if (use) setUsing((now) => new Set([...now].filter((u) => u !== use)));
    if (made?.wrong) setRefused({ row, text: `${made.wrong} Nothing was ${instead ? "changed" : "added"}.` });
    else if (made?.id) landed(made.id);
  };
  /** The same for a saved rack. dawai copies it in first, which takes a moment. */
  const addRack = async (r: SavedRack, instead = false, drop?: Drop) => {
    hush();
    setRefused(undefined);
    const effect = r.sort !== "instrument", at = drop ? drop.to : (effect ? on : instead ? has : to)?.id;
    const made = await rackAdds!.add({ saved: r.saved, name: rackName(r), sort: r.sort! }, at, instead, drop?.place);
    if (!made?.id) return;
    if (!at) return onAdded(made.id);
    if (drop) onAdded(at);
    if (effect) onEffect(at, made.id);
  };
  // The drag sees the song and the window as they are at each moment, not as they were at the press.
  const now = useRef({ song, add, addRack, hush });
  now.current = { song, add, addRack, hush };
  const { drawn: dragged, carry, pressed, onClickCapture } = useCarry();
  const takes = (e: PointerEvent) => {
    pressed();
    const at = e.target as Element, row = at.closest("li[id^='sound-']");
    if (e.button !== 0 || e.ctrlKey || e.shiftKey || !row || at.closest("button, input, .refusal")) return;
    const r = racks.find((r) => `sound-rack-${r.saved}` === row.id);
    // One that can't be used has nothing to drag, and one that's on its way is coming already.
    if (r && rackAdds && !r.wrong && !row.querySelector("[data-coming]")) return carry(e, {
      name: rackName(r), begin: () => now.current.hush(),
      aim: (pointer) => aimFor(now.current.song, `rack ${r.sort!}`, pointer, (drop) => void now.current.addRack(r, drop.instead, drop)),
    });
    const i = items.find((i) => `sound-${i.id}` === row.id);
    // One that can't be used can't come in, and one that's on its way is coming already.
    if (!i || i.cant || row.querySelector("[data-coming]")) return;
    carry(e, {
      name: i.name, begin: () => now.current.hush(),
      aim: (pointer) => aimFor(now.current.song, i.group === "Effects" ? "effect" : i.group === "Song" || i.file ? "sample" : "instrument", pointer, (drop) => void now.current.add(i, drop.instead, drop),
        now.current.song.modules?.some((m) => m.id === i.id && m.once) ? i.name : undefined),
    });
  };
  const asked = act.find && text.trim() ? text : undefined;
  // The last answer to what was typed at the time. Its rows stay while the next is on its way.
  const [answer, setAnswer] = useState<NonNullable<Awaited<ReturnType<NonNullable<Act["find"]>>>> & { for: string }>();
  const typed = useRef(asked);
  typed.current = asked;
  const short = asked !== undefined && isShort(asked);
  useEffect(() => {
    if (asked === undefined) return setAnswer(undefined);
    if (short) return;
    void (async () => {
      const got = await act.find!(asked);
      if (got && typed.current === asked) setAnswer({ ...got, for: asked });
    })();
  }, [asked]);
  const recordings = song.recordings ?? [];
  const changes = (id: string) => act.removeSample !== undefined && recordings.some((r) => r.id === id);
  /** The sound or recording whose row this is on. */
  const rowAt = (at: Element) => at.closest("li[id^='sound-']")?.id.slice("sound-".length);
  const opens = (id: string, at: Element, x?: number, y?: number) => {
    const r = at.getBoundingClientRect();
    // The menu closes onto what had the keyboard, and so does the name field. So it's the row, however it was opened.
    document.getElementById(`sound-${id}`)!.focus();
    setMenu({ id, x: x ?? r.left, y: y ?? r.bottom + 4 });
  };
  const remove = async (id: string, away = () => act.removeSample!(id)) => {
    setRefused(undefined);
    // The keyboard goes to the next row, else the one before, else to Import.
    const rows = [...here.current!.querySelectorAll<HTMLElement>("li[data-item]")], at = rows.findIndex((r) => r.id === `sound-${id}`);
    const next = rows[at + 1] ?? rows[at - 1];
    const got = await away();
    if (got?.wrong) setRefused({ row: id, text: got.wrong });
    else if (got?.gone) requestAnimationFrame(() => {
      if (document.activeElement !== document.body) return; // it's gone on to something else
      (next?.isConnected ? next : here.current?.querySelector<HTMLElement>(".import button"))?.focus({ focusVisible: true } as FocusOptions);
    });
  };
  // What the folders show here: the open folder's sounds, or what a search finds in them.
  useEffect(() => folders?.use(), [!folders]);
  const sought = text.trim().slice(0, 80);
  const got = short ? { for: asked, found: ours().filter((i) => begins(i.name, asked)).map((i) => ({ is: "sound" as const, id: i.id, name: i.name })), more: 0 } : answer;
  const searching = asked !== undefined && got !== undefined;
  const here = useRef<HTMLDivElement>(null);
  // The folders as a tree, where they're shown. A row that's chosen, has the keyboard or says something stays drawn.
  const treeShown = !!folders && half === "Files" && !searching && open("folders");
  const [held, setHeld] = useState<string>(); // the row that has the keyboard
  const [menu, setMenu] = useState<{ id: string; x: number; y: number }>(), [renaming, setRenaming] = useState<string>();
  const songRows = useSongRows(song, act, folders, playing, () => focus("#fold-song"));
  const pinned = new Set([held, ...songRows.pinned, chosen && `sound-${chosen.id}`, menu && `sound-${menu.id}`, refused && `sound-${refused.row}`, ...[...(folders?.coming.keys() ?? [])].map((s) => `sound-file-${s}`)].filter((id) => id !== undefined));
  const tree = useTree(folders, inside, here, treeShown, pinned, song.number);
  const want = !folders ? undefined : sought ? { for: sought } : treeShown ? { open: inside, pages: tree.pages } : undefined;
  useEffect(() => { folders?.show(want); }, [!folders, JSON.stringify(want)]);
  useEffect(() => () => folders?.show(undefined), []);
  // A new search starts at the top. Left far down, as after a long folder, it would load page after page to stay at its end.
  useEffect(() => { if (sought) here.current?.closest(".scrolls")?.scrollTo(0, 0); }, [sought]);
  const rows = searching ? folders?.found : undefined;
  const inTree = tree.drawn.flatMap((d) => (d.is === "sound" ? [d.file] : []));
  const fromFolders: Item[] = (searching ? rows?.sounds ?? [] : inTree).map((f) => {
    const seconds = folders!.lengths.get(f.sound) ?? f.length, lies = f.in?.name ?? folders!.list?.find((p) => p.folder === f.folder)?.name ?? "";
    // In a search it says where it lies.
    const about = f.only_online ? "Only online" : sought ? lies : seconds === undefined ? "" : length(seconds);
    return { id: `file-${f.sound}`, name: f.name, about, kind: about, group: "Folders", what: { in_folder: f.sound }, file: f, ...(f.only_online && { cant: ONLINE }), ...(seconds !== undefined && { heard: seconds * 1000 }) };
  });
  // Those inside a song: `place` is the row of that song, or the open one's version, that they stand under.
  const insideItem = (s: SoundInSong, place: string): Item => {
    const about = s.missing ? "Missing" : length(s.length);
    return { id: `file-${s.sound}@${place}`, name: s.name, about, kind: about, group: "Folders", what: { in_folder: s.sound }, file: { sound: s.sound, name: s.name, folder: -1, length: s.length }, heard: s.length * 1000, ...(s.missing && { cant: MISSING }) };
  };
  const inSongs = searching ? [] : tree.drawn.flatMap((d) => (d.is === "in-sound" ? [insideItem(d.sound, d.place)] : []));
  const versionsShown = !searching && half === "Files" && open("song") && open("versions");
  const inVersions = versionsShown ? versions.sounds.map(([version, sounds]) => [version, sounds.map((s) => insideItem(s, `v${version}`))] as const) : [];
  const files = [...fromFolders, ...inSongs];
  function ours(): Item[] {
    return [
    ...(song.sounds ?? []).map((s): Item => ({ id: s.id, name: s.name, about: s.about, kind: s.sort === "effect" ? "Effect" : s.sort === "drum" ? "Drum" : "Instrument", group: s.sort === "effect" ? "Effects" : "Instruments", what: { sound: s.id }, ...(s.sort === "drum" && { heard: HIT, again: true }) })),
    // A sample that loops is held until it's pressed again, as an instrument is.
    ...recordings.map((r): Item => ({ id: r.id, name: r.name, about: r.seconds === undefined ? "Sample" : length(r.seconds), kind: "Sample", group: "Song", what: { sample: r.id }, ...(r.seconds !== undefined && !r.loops && { heard: r.seconds * 1000 }) })),
    ];
  }
  const ofVersions = inVersions.flatMap(([, of]) => of);
  const sounds = ours(), items = [...sounds, ...files, ...ofVersions];
  // The saved racks are dawai's list. The window looks through it itself.
  const saved = song.savedRacks, racks = saved?.how === "read" ? saved.racks : [];
  // The instrument racks that a press plays, from a dawai that can. They're kept apart: their rows have their own menu and drag.
  const heardRacks: Item[] = !act.audition || !act.renameSavedRack ? [] : racks.filter((r) => r.sort === "instrument" && !r.wrong)
    .map((r) => ({ id: `rack-${r.saved}`, name: rackName(r), about: "", kind: "Instrument rack", group: "Racks", what: { saved: r.saved } }));
  const heard = [...items, ...heardRacks];
  // "Show it" after saving one: there, with the row chosen.
  useEffect(() => {
    if (shown === undefined) return;
    const id = `rack-${shown}`;
    show("Devices");
    fold("racks", true);
    setSearch({ text: "" });
    hush();
    setChosen({ id });
    onShown?.();
    requestAnimationFrame(() => document.getElementById(`sound-${id}`)?.focus({ focusVisible: true } as FocusOptions));
  }, [shown]);
  /** All that can be done to a row, whatever of it stands on the row. */
  const lines = (i: Item): MenuItem[] => {
    const effect = i.group === "Effects", cannot = i.cant ?? (effect && !on ? "Select a track first." : undefined);
    return [
      { name: "Add", cannot, onPress: () => void add(i) },
      ...(has && !effect ? [{ name: `Use on ${has.name}`, cannot, onPress: () => void add(i, true) }] : []),
      ...(changes(i.id) ? [{ name: "Rename", onPress: () => setRenaming(i.id) }, { name: "Remove", onPress: () => void remove(i.id) }] : []),
    ];
  };
  // What's found while the next is on its way is kept as an answer too, so that its rows stay until dawai has the third
  // letter.
  useEffect(() => { if (short && got) setAnswer({ ...got, for: asked! }); }, [asked]);
  const rackRows = !saved ? [] : searching ? racks.filter((r) => finds(r, asked)) : racks;
  const racked = headings(rackRows).flatMap(([, rows]) => rows);
  const found = searching && "found" in got ? got.found.flatMap((f) => sounds.filter((i) => i.id === f.id)) : [];
  const more = searching && "more" in got ? got.more : 0;
  // What the chosen row says of it.
  const picked = chosen && heard.find((i) => i.id === chosen.id);
  const says = chosen?.plays ? "Playing" : picked && picked.group !== "Effects" ? chosen!.said : undefined;
  const row = (i: Item, depth?: number) => {
    const effect = i.group === "Effects";
    // In a search, what it is and then what it does, unless that only says the same.
    const come = i.file && folders!.coming.get(i.file.sound), going = come && come.wrong === undefined ? come : undefined;
    const about = going ? (going.waits ? "Waiting" : going.done === 1 || going.landing ? "Reading" : `Adding… ${Math.round((going.done ?? 0) * 100)} %`) : searching && i.about !== i.kind ? `${i.kind} · ${i.about}` : i.about;
    const own = i.group === "Song";
    const why = come?.wrong !== undefined ? { text: come.wrong, onClose: () => folders!.close(i.file!.sound) } : refused?.row === i.id ? { text: refused.text, onClose: () => setRefused(undefined) } : undefined;
    const name = renaming === i.id && own
      ? <Rename label={`Name of ${i.name}`} name={i.name} onDone={(to) => closes(to && to !== i.name ? act.renameSample!(i.id, to) : undefined, () => setRenaming(undefined))} />
      : <span className="name" data-hint={i.name}>{i.name}</span>;
    const at = chosen?.id === i.id ? chosen : undefined;
    const matching = going ? going.landing && going.instead : [...using].some((u) => u.startsWith(`${i.id} `));
    const usual = at && says && !going ? <span className={at.plays ? (own || i.file ? "says unseen" : "says") : "says dim"}>{says}</span> : about && <span className={!sought && (own || i.file) && !going ? "dim long" : "dim"} data-hint={about}>{about}</span>;
    return (
      <Row key={i.id} id={`sound-${i.id}`} depth={depth} flat title="" past={!!i.cant} what={<><Icon name={effect ? "effect" : own || i.file ? "sample" : "instrument"} />{name}{matching ? <Matching>{usual}</Matching> : usual}{own && !searching && <i data-under hidden />}{at && <i data-chosen hidden />}{going && <i data-coming hidden />}</>}
        hint={i.cant ?? i.name} refusal={why}
        actions={going ? (going.landing ? [] : [{ name: "Cancel", label: `Cancel adding ${i.name}`, onPress: () => folders!.close(i.file!.sound) }]) : [
          { name: "Add", label: `Add ${i.name}`, cannot: i.cant ?? (effect && !on ? "Select a track first." : undefined), onPress: () => void add(i) },
          // One from a folder has this in its menu.
          ...(has && !effect && !i.file ? [{ name: "Use", label: `Use ${i.name} on ${has.name}`, hint: `Use ${i.name} on ${has.name}`, onPress: () => void add(i, true) }] : []),
          ...(changes(i.id) ? [{ name: "⋯", label: `${i.name} menu`, onPress: () => opens(i.id, here.current!.querySelector(`#sound-${i.id} .top`)!.lastElementChild!) }] : []),
        ]} />
    );
  };
  // What can be heard is played: see `heard`. Any other saved rack is only chosen.
  const pressRow = (row: Element) => {
    const i = heard.find((i) => `sound-${i.id}` === row.id);
    if (i) return press(i);
    hush();
    setRefused(undefined);
    setChosen({ id: row.id.slice("sound-".length) });
  };
  // The rows that are there now: not those under a folded heading, or in the other half.
  const instruments = sounds.filter((i) => i.group === "Instruments"), effects = sounds.filter((i) => i.group === "Effects"), samples = sounds.filter((i) => i.group === "Song");
  const soundsOpen = open("song") && open("sounds");
  const listedFiles = [...(treeShown || searching ? files : []), ...ofVersions];
  const listedSounds = searching ? found : half === "Devices" ? [...(open("instruments") ? instruments : []), ...(open("effects") ? effects : [])] : soundsOpen ? samples.slice(0, every ? undefined : FIRST) : [];
  const listedRacks = searching || (half === "Devices" && open("racks")) ? racked : [];
  // A recording that's removed, or a row that a search or a fold leaves out, is heard no more.
  const listed = [...listedSounds, ...listedFiles].some((i) => i.id === chosen?.id) || listedRacks.some((r) => `rack-${r.saved}` === chosen?.id);
  // Only one that leaves: the foot can play a sound whose row isn't here.
  const stood = useRef<{ id?: string; listed?: boolean }>({});
  useEffect(() => {
    const before = stood.current;
    stood.current = { id: chosen?.id, listed };
    if (chosen && !listed && before.id === chosen.id && before.listed) hush(); // also a drum that still rings
  }, [chosen?.id, listed]);
  // What the foot shows, as it's called now. A recording that's gone from the song leaves the foot as in the beginning.
  const footed = last && (heard.find((i) => i.id === last.item.id) ?? last.item);
  const removed = last !== undefined && (("sample" in last.item.what && !recordings.some((r) => r.id === last.item.id)) || ("saved" in last.item.what && !heardRacks.some((i) => i.id === last.item.id)));
  useEffect(() => {
    if (!removed) return;
    if (chosen?.id === last!.item.id) hush();
    setLast(undefined);
  }, [removed]);
  const arriving = importing?.rows ?? [], chooser = useRef<HTMLInputElement>(null);
  // Why a row's button did nothing stands under it, also when that's the last row in sight.
  useEffect(() => { if (refused) document.getElementById(`sound-${refused.row}`)?.scrollIntoView({ block: "nearest" }); }, [refused]);
  // What's brought in is shown where it went: in Files, under the song's sounds, which open for it. It's brought into sight,
  // and so is the whole row of one that's refused. The keyboard stays where it was.
  const had = useRef(0), refusedSeen = useRef(new Set<number>());
  useEffect(() => {
    const newest = Math.max(0, ...arriving.map((r) => r.id)), first = arriving.find((r) => r.id > had.current)?.id;
    had.current = Math.max(had.current, newest);
    const inSight = (id: number, block: ScrollLogicalPosition) => here.current?.querySelector(`[data-arriving="${id}"]`)?.scrollIntoView({ block });
    if (first !== undefined) {
      show("Files");
      fold("song", true);
      fold("sounds", true);
      setEvery(true);
      setSearch({ text: "" });
      requestAnimationFrame(() => inSight(first, "center"));
    }
    for (const r of arriving) if (r.refused && !refusedSeen.current.has(r.id)) {
      refusedSeen.current.add(r.id);
      requestAnimationFrame(() => inSight(r.id, "nearest"));
    }
  }, [arriving]);
  /** A row's button takes the row away. The keyboard goes to the next one, or to the one before, or else to Import. */
  const goes = (away: () => void) => {
    const at = document.activeElement?.closest<HTMLElement>("[data-arriving]");
    const next = at && [at.nextElementSibling, at.previousElementSibling].find((e) => e?.matches("[data-arriving]"))?.getAttribute("data-arriving");
    away();
    if (at) requestAnimationFrame(() => (here.current?.querySelector<HTMLElement>(`[data-arriving="${next}"]`) ?? here.current?.querySelector<HTMLElement>(".import button"))?.focus({ focusVisible: true } as FocusOptions));
  };
  const coming = (r: Arriving) => (
    <li key={`in ${r.id}`} className="line arriving" data-item data-arriving={r.id} tabIndex={-1}>
      {r.refused ? <><div className="what"><span className="name" data-hint={r.name}>{r.name}</span></div><Refusal failed={r.unsure ? undefined : "Not imported."} text={r.refused} onClose={() => goes(() => importing!.close(r.id))} /></>
        : <Progress name={r.name} done={r.waits ? 0 : r.done === 1 ? undefined : r.done} text={r.waits ? "Waiting" : r.done === 1 ? "Reading" : `${Math.round((r.done ?? 0) * 100)} %`} onCancel={r.landing ? undefined : () => goes(() => importing!.cancel(r.id))} />}
    </li>
  );
  /** Why a rack's Add can't be pressed. */
  const noTrack = (r: SavedRack) => (r.sort !== "instrument" && !on ? "Select a track first." : undefined);
  const rackLines = (r: SavedRack): MenuItem[] => [
    ...(rackAdds && !r.wrong ? [
      { name: "Add", cannot: noTrack(r), onPress: () => void addRack(r) },
      ...(has && r.sort === "instrument" ? [{ name: `Use on ${has.name}`, onPress: () => void addRack(r, true) }] : []),
    ] : []),
    ...(act.renameSavedRack && !r.wrong ? [{ name: "Rename", onPress: () => setRenaming(`rack-${r.saved}`) }] : []),
    { name: "Remove", onPress: () => void remove(`rack-${r.saved}`, () => act.removeSavedRack!(r.saved)) },
  ];
  const rackMenued = menu && racks.find((r) => `rack-${r.saved}` === menu.id);
  const menued = menu && items.find((i) => i.id === menu.id);
  const rackOf = (r: SavedRack) => {
    const naming = renaming === `rack-${r.saved}` && !r.wrong && !!act.renameSavedRack;
    const id = `rack-${r.saved}`, name = rackName(r), come = rackAdds?.coming.get(r.saved), going = come && come.wrong === undefined ? come : undefined;
    const why = come?.wrong !== undefined ? { text: come.wrong, onClose: () => rackAdds!.close(r.saved) } : refused?.row === id ? { text: refused.text, onClose: () => setRefused(undefined) } : undefined;
    // No Use here, so the name has its room: it's in the menu.
    const add = rackAdds && !r.wrong ? [{ name: "Add", label: `Add ${name}`, cannot: noTrack(r), onPress: () => void addRack(r) }] : [];
    return (
      <RackRow key={id} rack={r} searching={searching} chosen={chosen?.id === id} refusal={why} coming={!!going} matching={!!going?.instead}
        says={chosen?.id === id ? says : undefined} plays={chosen?.plays}
        naming={naming ? <Rename label={`Name of ${name}`} name={name} onDone={(to) => closes(to && to !== name ? act.renameSavedRack!(r.saved, to) : undefined, () => setRenaming(undefined))} /> : undefined}
        actions={naming ? [] : going ? (going.landing ? [] : [{ name: "Cancel", label: `Cancel adding ${name}`, onPress: () => rackAdds!.close(r.saved) }])
          : [...add, { name: "⋯", label: `${name} menu`, onPress: () => opens(id, here.current!.querySelector(`#sound-${id} .top`)!.lastElementChild!) }]} />
    );
  };
  const field = (within: HTMLElement) => within.closest(".sounds")!.querySelector<HTMLInputElement>("input");
  const focus = (selector: string) => requestAnimationFrame(() => here.current?.querySelector<HTMLElement>(selector)?.focus({ focusVisible: true } as FocusOptions));
  // A folder's menu: a picked one's, or one in it, which only has "New song…".
  const [folderMenu, setFolderMenu] = useState<{ folder: number; inner?: number; name: string; own?: true; x: number; y: number }>();
  /** A new song in a folder: the panel under the song's name asks for its name. */
  const newSong = (folder: number, inner?: number) => requestAnimationFrame(() => dispatchEvent(new CustomEvent("dawai-new", { cancelable: true, detail: { folder, ...(inner !== undefined && { in: inner }) } })));
  const newSongs = !!act.newSong && !!folders?.list?.some((f) => f.songs !== undefined || f.own);
  const opensFolder = (row: HTMLElement, x?: number, y?: number) => {
    const entry = tree.entries.find((e) => (e.is === "picked" || e.is === "inner") && e.id === row.id);
    if (entry?.is !== "picked" && (entry?.is !== "inner" || !newSongs)) return;
    const r = row.getBoundingClientRect(), at = { x: x ?? r.left, y: y ?? r.bottom + 4 };
    row.querySelector<HTMLElement>("[aria-expanded]")!.focus();
    if (entry.is === "inner") return setFolderMenu({ folder: fromKey(entry.key).folder, inner: Number(row.id.slice("inner-".length)), name: entry.name, ...at });
    setFolderMenu({ folder: entry.folder.folder, name: entry.folder.name, own: entry.folder.own, ...at });
  };
  const removeFolder = async (folder: number) => {
    const all = [...here.current!.querySelectorAll<HTMLElement>("li[id^='folder-']")], at = all.findIndex((r) => r.id === `folder-${folder}`);
    const next = all[at + 1] ?? all[at - 1];
    if (await folders!.remove(folder)) focus(next ? `#${next.id} > [aria-expanded]` : ".add-folder button");
  };
  /** To the row of the folder that this one stands in. */
  const upwards = (id: string) => {
    const it = tree.entries.find((e) => e.is !== "gap" && e.id === id);
    // A song's row takes the keyboard itself, and a folder's has a button that does.
    if (it && it.is !== "gap" && it.is !== "picked") focus(it.parent.startsWith("song-") ? `#${it.parent}` : `#${it.parent} > [aria-expanded]`);
  };
  /** Right opens a song's row or a version's and Left folds it, as a folder's. It's taken before the list moves along a
   *  row's buttons. */
  const opensUp = (e: KeyboardEvent) => {
    const at = e.target as HTMLElement, to = e.key === "ArrowRight";
    if (!(to || e.key === "ArrowLeft") || e.metaKey || e.ctrlKey || e.altKey || !at.matches("li")) return;
    if (!(songRows.unfold(at, to) || versions.unfold(at, to))) return;
    e.preventDefault();
    e.stopPropagation();
  };
  const keys = (e: KeyboardEvent) => {
    const at = e.target as HTMLElement;
    if (e.defaultPrevented) return;
    const onRow = keyName(e) === "⌘↩" ? rowAt(at) : undefined, onFolder = keyName(e) === "⌘↩" ? at.closest<HTMLElement>("li[id^='folder-'], li[id^='inner-']") : null;
    // Right opens a heading or a folder and Left folds it. Left again, or on a sound, goes to the folder it's in, and
    // Right on an open folder to "Look again" beside it.
    if (at.matches(".fold > [aria-expanded]") && (e.key === "ArrowRight" || e.key === "ArrowLeft")) {
      e.preventDefault();
      if ((e.key === "ArrowRight") !== (at.ariaExpanded === "true")) at.click();
      else if (e.key === "ArrowLeft") upwards(at.closest("li")!.id);
      else at.parentElement!.querySelector<HTMLElement>(":scope > .button")?.focus();
      return;
    }
    if (e.key === "ArrowLeft" && at.matches(".fold > .button")) { e.preventDefault(); return at.parentElement!.querySelector<HTMLElement>(":scope > [aria-expanded]")!.focus(); }
    if (e.key === "ArrowLeft" && at.matches("li[id^='version-']")) { e.preventDefault(); return focus("#fold-versions"); }
    const under = /^sound-file-\d+@v(\d+)$/.exec(at.id)?.[1];
    if (e.key === "ArrowLeft" && under) { e.preventDefault(); return focus(`#version-${under}`); }
    if (e.key === "ArrowLeft" && at.matches("li[data-depth]")) { e.preventDefault(); return upwards(at.id); }
    if (keyName(e) === "⌘↩" && (songRows.opens(at) || versions.opens(at))) {
      e.preventDefault();
      return e.stopPropagation();
    }
    if (e.key === "Enter" && at.matches("li[id^='song-'], li[id^='version-'], li[id^='in-']")) {
      e.preventDefault();
      if (!e.repeat) { songRows.start(at); versions.start(at); }
      return;
    }
    if (onFolder) {
      e.preventDefault();
      e.stopPropagation();
      return opensFolder(onFolder);
    }
    if (onRow) {
      e.preventDefault();
      e.stopPropagation();
      return opens(onRow, at.closest("li")!);
    }
    // In a menu, Escape is the menu's: it shuts it.
    if (e.key === "Escape" && !at.closest("[popover]")) {
      e.preventDefault();
      if (!act.find || !text) return onBack();
      setSearch({ text: "" });
      field(at)!.focus();
    }
    // Down from the field to the first row, and up from there back.
    if (e.key === "ArrowDown" && at.matches("input")) { e.preventDefault(); at.closest(".sounds")!.querySelector<HTMLElement>(".list [data-item]")?.focus(); }
    if (e.key === "ArrowUp" && act.find && at.closest(".list [data-item]") && at.closest(".list [data-item]") === at.closest(".sounds")!.querySelector(".list [data-item]")) { e.preventDefault(); field(at)!.focus(); }
    // On a row itself. On its button, the button does it.
    if (e.key === "Enter" && at.matches("li[data-item]")) {
      e.preventDefault();
      if (e.repeat) return;
      if ((act.audition || at.id.startsWith("sound-rack-")) && at.id.startsWith("sound-")) pressRow(at);
      else at.querySelector("button")!.click();
    }
  };
  // A drum is said aloud once, not at every tap, so its words stay after "Playing" has gone from the row.
  const aloud = says ?? (chosen?.hit ? "Playing" : undefined);
  const choose = importing && (() => chooser.current!.click());
  const where = end ? `At ${end}` : "Select a track first.";
  const moreHere = rows && rows.sounds.length < rows.all ? <li className="more-here" aria-hidden /> : null;
  const many = rows && rows.all > rows.sounds.length ? <p className="dim end">{counted(rows.all, "found", "found")}</p> : null;
  // Sounds that are on their way from a folder whose row isn't here.
  const elsewhere = folders ? [...folders.coming].filter(([sound]) => !listedFiles.some((i) => i.file!.sound === sound)) : [];
  useScreen(here, `${half} ${listedFiles.map((i) => i.id).join()} ${!!moreHere}`, listedFiles.length ? folders : undefined);
  const rackNote = !saved ? undefined : saved.how === "reading" ? "Reading" : saved.how === "cant" ? `${saved.wrong} ${saved.fix ?? ""}` : racks.length ? undefined : "Right-click a rack to save it here.";
  /** A heading that folds. */
  const heading = (id: Parameters<typeof fold>[0], name: string, holds: number | undefined, more: Partial<Parameters<typeof Fold>[0]> = {}) =>
    <Fold key={`fold ${id}`} id={id} name={name} holds={holds} open={open(id)} onFold={(to) => fold(id, to)} {...more} />;
  const devices = (
    <List label="Devices">
      {heading("instruments", "Instruments", instruments.length)}
      {open("instruments") && (instruments.length ? instruments.map((i) => row(i)) : <li className="dim none">There are no sounds to add yet.</li>)}
      {heading("effects", "Effects", effects.length, { children: open("effects") && <span className="where" role="status">{where}</span> })}
      {open("effects") && effects.map((i) => row(i))}
      {saved && heading("racks", "Racks", saved.how === "read" ? racks.length : undefined)}
      {saved && open("racks") && (rackNote ? <li className="dim none"><span role="status">{rackNote}</span></li> : racked.map(rackOf))}
    </List>
  );
  /** A folder, a sound in one, or the room of rows that aren't drawn. */
  const branch = (d: Drawn) => {
    if (d.is === "room") return <li key={d.key} className="room" aria-hidden style={{ height: roomHeight(d.many) }} />;
    if (d.is === "sound") return row(fromFolders.find((i) => i.file === d.file)!, d.depth);
    if (d.is === "song") return songRows.row(d.id, d.file, d.depth);
    if (d.is === "note") return <li key={d.id} className={d.id.startsWith("note-") ? "dim end tree" : "dim end tree within"} style={{ "--depth": d.depth } as CSSProperties}>{d.text}</li>;
    if (d.is === "group") return <Fold key={d.id} id={d.id} rowId={d.id} kind="tree group" name={d.name} open={d.open} holds={d.holds} says={d.open && d.name === "Sounds" ? "Now" : undefined} depth={d.depth} onFold={(to) => folders!.unfold(d.id, to)} />;
    if (d.is === "in-sound") return row(files.find((i) => i.id === `file-${d.sound.sound}@${d.place}`)!, d.depth);
    if (d.is === "in-version") return songRows.version(d.id, d.version, d.song, d.depth);
    // The button goes, so the keyboard goes on to the first of those that came.
    if (d.is === "in-more") return <li key={d.id} className="show-more tree" style={{ "--depth": d.depth } as CSSProperties}><button type="button" data-item onClick={() => { folders!.unfold(d.key, true); focus(`[id="${d.first}"]`); }}>Show {d.many.toLocaleString("en-US")} more</button></li>;
    const onFold = (to: boolean) => { openFolder(d.key, to); if (to && d.is === "picked") folders!.open(d.folder.folder); };
    if (d.is === "picked") return <PickedRow key={d.key} folders={folders!} folder={d.folder} open={d.open} onFold={onFold} />;
    return <Fold key={d.key} id={d.id} rowId={d.id} kind="tree" name={d.name} icon="folder" open={d.open} holds={holds(d)} depth={d.depth} onFold={onFold} />;
  };
  const own = (
    <List label="Files">
      {heading("song", song.name, undefined, { icon: "song", says: "Open now", now: true, rowId: songRows.first.id })}
      {songRows.first.refusal && <li key="song refused" className="under"><Refusal {...songRows.first.refusal} /></li>}
      {open("song") && heading("sounds", "Sounds", samples.length, { depth: 1, says: open("sounds") ? "Now" : undefined })}
      {soundsOpen && samples.slice(0, every ? undefined : FIRST).map((i) => row(i))}
      {soundsOpen && !every && samples.length > FIRST && <li key="more" className="show-more"><button type="button" data-item onClick={() => setEvery(true)}>Show {samples.length - FIRST} more</button></li>}
      {soundsOpen && arriving.map(coming)}
      {soundsOpen && !samples.length && !arriving.length && <li key="no sounds" className="dim none under">No samples in this song yet.</li>}
      {versions.rows((version) => inVersions.find(([v]) => v === version)?.[1].map((i) => row(i, 2)))}
      {folders && heading("folders", "Folders", folders.list?.length)}
      {treeShown && listSays(folders)}
      {tree.drawn.map(branch)}
    </List>
  );
  const bringIn = (
    <div className="add-folder">
      {folders?.canPick && <Button small label="Add a folder" onPress={folders.pick}>+ Folder…</Button>}
      {choose && <span className="import">
        <Button small title="Import a file, or drop one from Finder." onPress={choose}>Import…</Button>
        <input ref={chooser} type="file" multiple hidden onChange={(e) => {
          const files = [...e.target.files!].map((file) => ({ file }));
          e.target.value = ""; // or the same one can't be chosen again
          if (files.length) importing!.add(files);
        }} />
      </span>}
      {folders?.unpicked && <Refusal text={folders.unpicked} onClose={folders.unpickedClosed} />}
    </div>
  );
  // A search's rows stand under the same headings, and say what they are themselves. The arrows go through all of them.
  const under = (name: string, rows: ReactNode[]) => (rows.length ? [<Day key={`under ${name}`}>{name}</Day>, ...rows] : []);
  const songs = rows?.songs ?? [];
  /** Where a song that a search found is. */
  const lies = (f: (typeof songs)[number]) => f.in?.name ?? folders!.list?.find((p) => p.folder === f.folder)?.name ?? "";
  const results = searching && "found" in got && <>
    {found.length + racked.length + files.length + songs.length > 0 ? <div className="found"><List label="Results">
      {under("Instruments", found.filter((i) => i.group === "Instruments").map((i) => row(i)))}
      {under("Effects", found.filter((i) => i.group === "Effects").map((i) => row(i)))}
      {under("Racks", racked.map(rackOf))}
      {under(song.name, found.filter((i) => i.group === "Song").map((i) => row(i)))}
      {under("Songs", songs.map((f) => songRows.row(`song-found-${f.song}`, f, undefined, lies(f))))}
      {under("Folders", files.map((i) => row(i)))}
      {moreHere}
    </List></div>
      // Not before the folders have answered too.
      : want && !rows ? null : <Blank title={`Nothing here fits “${got.for.trim()}”.`} />}
    {(more > 0 || (rows?.allSongs ?? 0) > songs.length) && <p className="dim">Type more to narrow it down.</p>}
    {rows && <>{many}<NotRead folders={folders!} count={rows.notRead} /></>}
  </>;
  return (
    <div className={act.audition ? "sounds auditions" : "sounds"} onKeyDown={keys} onKeyDownCapture={opensUp} ref={here} onPointerDown={takes} onFocus={(e) => setHeld((e.target as Element).closest(".list > li")?.id || undefined)} onClickCapture={onClickCapture} onClick={items.length || folders || racks.length ? (e) => {
      // On the row itself: not on a button, the name's field or what's said under it.
      const at = e.target as Element, row = at.closest("li[id^='sound-']"), folder = at.closest("li[id^='folder-']");
      if (at.closest("button, input, .refusal") || songRows.press(at)) return;
      if (folder) folder.querySelector<HTMLElement>("[aria-expanded]")!.click();
      else if (row && (act.audition || row.id.startsWith("sound-rack-"))) pressRow(row);
    } : undefined} onDoubleClick={(e) => {
      const at = e.target as Element;
      if (!at.closest("button, input, .refusal")) { songRows.start(at); versions.start(at); }
    }} onContextMenu={(e) => {
      if (!(e.target as Element).matches("input") && (songRows.opens(e.target as Element, e.clientX, e.clientY) || versions.opens(e.target as Element, e.clientX, e.clientY))) return e.preventDefault();
      const at = e.target as Element, folder = at.closest<HTMLElement>("li[id^='folder-'], li[id^='inner-']"), id = at.matches("input") ? undefined : rowAt(at);
      if (folder) {
        e.preventDefault();
        return opensFolder(folder, e.clientX, e.clientY);
      }
      if (!id) return;
      e.preventDefault();
      opens(id, at, e.clientX, e.clientY);
    }}>
      <div className="sounds-top">
        {act.find && <div className="finds">
          <Field search hideLabel label="Search everything" placeholder="Search everything" value={text} problem={searching && "wrong" in got ? got.wrong : undefined} onChange={(text) => setSearch({ text })} />
        </div>}
        {!searching && <Choices label="Show" options={HALVES} value={half} hints={HINTS} onChoose={show} />}
        {/* Each sentence is one piece of text: the contrast check can't judge one in several pieces over a list that has
            scrolled under it. */}
        <p className="goes" role="status">{to ? `Adds to ${to.name}` : has && treeShown && inTree.length ? `Add makes a new track. Right-click to use it on ${has.name}.` : has ? <><span className="wide"><span>{`Use puts it on ${has.name}.`}</span> <span>Add makes a new track.</span></span><span className="narrow">{`Add makes a new track. Right-click to use it on ${has.name}.`}</span></> : "Add makes a new track."}</p>
        {found.some((i) => i.group === "Effects") && <p className="effects-go" role="status">{end ? `Effects go at ${end}` : "Effects: select a track first."}</p>}
      </div>
      {searching ? results : half === "Devices" ? devices : <>{own}{bringIn}</>}
      {/* Where the song isn't shown, what's on its way into it still is. */}
      {(searching || half === "Devices") && arriving.length > 0 && <List label="Coming into this song"><Day>{song.name}</Day>{arriving.map(coming)}</List>}
      {elsewhere.length > 0 && <List label="Coming from your folders"><Day>{song.name}</Day>{elsewhere.map(([sound, f]) => (
        <li key={`folder ${sound}`} className="line arriving" data-item tabIndex={-1}>
          {f.wrong !== undefined ? <><div className="what"><span className="name" data-hint={f.name}>{f.name}</span></div><Refusal failed="Not added." text={f.wrong} onClose={() => folders!.close(sound)} /></>
            : <Progress name={f.name} done={f.waits ? 0 : f.done === 1 ? undefined : f.done} text={f.waits ? "Waiting" : f.done === 1 ? "Reading" : `${Math.round((f.done ?? 0) * 100)} %`} onCancel={f.landing ? undefined : () => folders!.close(sound)} />}
        </li>
      ))}</List>}
      {act.audition && <span className="aloud" role="status">{aloud && `${(heard.find((i) => i.id === chosen!.id) ?? footed)?.name}: ${aloud}`}</span>}
      {act.audition && <Foot hint listened={last && !removed ? { name: footed!.name, wave: last.wave, plays: chosen?.id === footed!.id && !!chosen.plays } : undefined} onPreview={() => press(footed!)} onStop={hush} />}
      {dragged}
      {versions.menu}
      {menued && <ActionsAt at={menu!} label={menued.name} items={lines(menued)} onClose={() => setMenu(undefined)} />}
      {rackMenued && <ActionsAt at={menu!} label={rackName(rackMenued)} items={rackLines(rackMenued)} onClose={() => setMenu(undefined)} />}
      {songRows.menu}
      {folderMenu && folders && <ActionsAt at={folderMenu} label={folderMenu.name} items={[
        ...(newSongs ? [{ name: "New song…", onPress: () => newSong(folderMenu.folder, folderMenu.inner) }] : []),
        ...(folderMenu.inner === undefined ? [
          { name: "Look again", onPress: () => folders.lookAgain(folderMenu.folder) },
          // The songs folder is always there.
          ...(folderMenu.own ? [] : [{ name: "Remove from browser", onPress: () => void removeFolder(folderMenu.folder) }]),
        ] : []),
      ]} onClose={() => setFolderMenu(undefined)} />}
    </div>
  );
}
