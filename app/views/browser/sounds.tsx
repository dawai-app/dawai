// The browser: dawai's instruments and effects and the song's samples, each with Add, all of them or one category. An instrument or a
// sample also has Use, which puts it in place of the chosen track's sound; a saved rack's row has no room for it, so
// there it's only in the menu. It says where one will go. Every row has a
// menu with all that can be done to it, and a recording's also has Rename and Remove. In a narrow window that menu is
// where Use and the rest are, and a row has only Add.
// Pressing a row chooses it and plays it, without putting it in the song. Pressing again, or another row, stops it. A
// row's buttons stand on the chosen one and on the one that has the keyboard. "Playing" stands on it for as long as it's
// heard, and a drum plays again at every press. A saved instrument rack is heard too, from a dawai that can.
// A row is also dragged into the song: see carry.ts. The foot shows the last one that was listened to: see foot.tsx.
// dawai does the searching: the window only drops what can’t be added here, and what another category has. One or two
// letters it looks for itself: see short.ts.
// The sounds in the folders that a person picked are rows like these, once their folder is open or a search finds them. The
// folders themselves are in folders.tsx.
import { useEffect, useRef, useState, type Dispatch, type KeyboardEvent, type PointerEvent, type SetStateAction } from "react";
import { ActionsAt, Blank, Button, Choices, Day, Field, Icon, keyName, List, Progress, Refusal, Rename, Row, type MenuItem } from "../../look/index.ts";
import "./browser.css";
import "./listen.css";
import "./folders.css";
import { useCarry } from "../graph/move.tsx";
import { aimFor, type Drop } from "./carry.ts";
import { Foot, type Listened } from "./foot.tsx";
import { found as finds, headings, RackRow, rackName } from "./saved.tsx";
import { counted, FolderEnd, FolderList, FolderTop, NotRead, useScreen } from "./folders.tsx";
import { begins, isShort } from "../short.ts";
import type { SavedRack, SoundInFolder } from "../../link/messages.ts";
import { closes, type Act, type Arriving, type FoldersHere, type Heard, type Importing, type RacksAdding, type Song } from "../model.ts";

const CATEGORIES = ["All", "Instruments", "Effects", "Racks", "This song", "Folders"] as const;
type Category = (typeof CATEGORIES)[number];
export interface Search { text: string }
// The category that's chosen stays for as long as the window is open, also over to another song.
let kept: Category = "All";
/** A row, before it's drawn. `group`: its category. `kind`: what a search's row says it is. `heard`: how long "Playing"
 *  stands on it, in ms, if that's not as long as it's held. `again`: a press plays it from the start, also while it plays. */
export interface Item { id: string; name: string; about: string; kind: string; group: Category; what: Heard; heard?: number; again?: boolean; file?: SoundInFolder }
/** A drum is over at once. */
const HIT = 1000;
const length = (seconds: number) => { const s = Math.max(1, Math.round(seconds)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };

/** `selected`: the track that's chosen, if any. `onBack`: the keyboard goes back to where it was. `onAdded`: a new track.
 *  `onEffect`: a new box, last on a track. `search`: what's typed and what the menu shows. `importing`: the files on their way
 *  in, which stand under "This song". `folders`: the folders of sounds, if dawai has them. */
export function SoundsPanel({ song, selected, act, search: [{ text }, setSearch], onBack, onAdded, onEffect, importing, folders, rackAdds, listened: [last, setLast], shown, onShown }: { song: Song; selected?: string; act: Act; search: [Search, Dispatch<SetStateAction<Search>>]; onBack: () => void; onAdded: (track: string) => void; onEffect: (track: string, box: string) => void; importing?: Importing; folders?: FoldersHere; rackAdds?: RacksAdding; listened: [Listened | undefined, Dispatch<SetStateAction<Listened | undefined>>]; shown?: number; onShown?: () => void }) {
  // An effect goes on any track, and on Master. Anything else makes a new track rather than go on Master.
  const master = selected === "main" ? song.master : undefined, track = song.tracks.find((t) => t.id === selected), on = master ?? track, to = track?.free ? track : undefined;
  const [wanted, setOnly] = useState(kept), only: Category = (wanted === "Folders" && !folders) || (wanted === "Racks" && !song.savedRacks) ? "All" : wanted;
  const show = (category: Category) => setOnly((kept = category));
  const end = on && `the end of ${on.name}${master?.limited ? ", before the limiter" : ""}`;
  const [refused, setRefused] = useState<{ row: string; text: string }>();
  const has = track && !track.free ? track : undefined; // it has a sound, which another can take the place of
  // The row that was pressed last. `plays`: it's heard now. `said`: why it isn't. `hit`: a drum that was heard.
  const [chosen, setChosen] = useState<{ id: string; plays?: boolean; said?: string; hit?: boolean }>(), stops = useRef<() => void>(undefined);
  const silent = song.tracks.some((t) => t.silent); // an agent plays with the sound off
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
    if (stopping || i.group === "Effects" || silent || i.file?.only_online) return setChosen({ id: i.id });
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
    hush();
    setRefused(undefined);
    const effect = i.group === "Effects", row = i.id, at = drop ? drop.to : (effect ? on : instead ? has : to)?.id;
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
    const made = await act.addSound(i.what as Exclude<Heard, { in_folder: number } | { saved: number }>, at, instead, drop?.place, drop?.row);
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
    // One that's only online can't come in, and one that's on its way is coming already.
    if (!i || i.file?.only_online || row.querySelector("[data-coming]")) return;
    carry(e, {
      name: i.name, begin: () => now.current.hush(),
      aim: (pointer) => aimFor(now.current.song, i.group === "Effects" ? "effect" : i.group === "This song" || i.file ? "sample" : "instrument", pointer, (drop) => void now.current.add(i, drop.instead, drop),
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
  // A row's menu, and the recording whose name is being typed.
  const [menu, setMenu] = useState<{ id: string; x: number; y: number }>(), [renaming, setRenaming] = useState<string>();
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
      (next?.isConnected ? next : here.current?.querySelector<HTMLElement>(".sounds-foot .import button"))?.focus({ focusVisible: true } as FocusOptions);
    });
  };
  // What the folders show here: the open folder's sounds, or what a search finds in them.
  useEffect(() => folders?.use(), [!folders]);
  const inside = only === "Folders" ? folders?.list?.find((f) => f.folder === folders.opened) : undefined;
  const sought = text.trim().slice(0, 80);
  const want = !folders ? undefined : inside ? { folder: inside.folder, for: sought } : sought && (only === "All" || only === "Folders") ? { for: sought } : undefined;
  useEffect(() => folders?.show(want), [!folders, want?.folder, want?.for]);
  useEffect(() => () => folders?.show(undefined), []);
  const held = folders?.found, rows = want && held && held.folder === want.folder && !held.for === !want.for ? held : undefined;
  const files: Item[] = (rows?.sounds ?? []).map((f) => {
    const seconds = folders!.lengths.get(f.sound) ?? f.length, lies = f.in?.name ?? folders!.list?.find((p) => p.folder === f.folder)?.name ?? "";
    // In a search it says where it lies.
    const about = f.only_online ? "Only online" : sought ? lies : seconds === undefined ? "" : length(seconds);
    return { id: `file-${f.sound}`, name: f.name, about, kind: about, group: "Folders", what: { in_folder: f.sound }, file: f, ...(seconds !== undefined && { heard: seconds * 1000 }) };
  });
  const ours: Item[] = [
    ...(song.sounds ?? []).map((s): Item => ({ id: s.id, name: s.name, about: s.about, kind: s.sort === "effect" ? "Effect" : s.sort === "drum" ? "Drum" : "Instrument", group: s.sort === "effect" ? "Effects" : "Instruments", what: { sound: s.id }, ...(s.sort === "drum" && { heard: HIT, again: true }) })),
    // A sample that loops is held until it's pressed again, as an instrument is.
    ...recordings.map((r): Item => ({ id: r.id, name: r.name, about: r.seconds === undefined ? "Sample" : length(r.seconds), kind: "Sample", group: "This song", what: { sample: r.id }, ...(r.seconds !== undefined && !r.loops && { heard: r.seconds * 1000 }) })),
  ];
  const items = [...ours, ...files];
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
    show("Racks");
    setSearch({ text: "" });
    hush();
    setChosen({ id });
    onShown?.();
    requestAnimationFrame(() => document.getElementById(`sound-${id}`)?.focus({ focusVisible: true } as FocusOptions));
  }, [shown]);
  /** All that can be done to a row, whatever of it stands on the row. */
  const lines = (i: Item): MenuItem[] => {
    const effect = i.group === "Effects", cannot = i.file?.only_online ? "Download it in Finder first." : effect && !on ? "Select a track first." : undefined;
    return [
      { name: "Add", cannot, onPress: () => void add(i) },
      ...(has && !effect ? [{ name: `Use on ${has.name}`, cannot, onPress: () => void add(i, true) }] : []),
      ...(changes(i.id) ? [{ name: "Rename", onPress: () => setRenaming(i.id) }, { name: "Remove", onPress: () => void remove(i.id) }] : []),
    ];
  };
  const shows = (i: Item) => (i.file ? only === "Folders" : only === "All" || i.group === only);
  // What the window finds itself is kept as an answer too, so that its rows stay while dawai looks for the third letter.
  const near = short ? { for: asked, found: ours.filter((i) => begins(i.name, asked)), more: 0 } : undefined;
  useEffect(() => { if (near) setAnswer({ ...near, found: near.found.map((i) => ({ is: "sound", id: i.id, name: i.name })) }); }, [asked]);
  const got = near ?? answer;
  const searching = asked !== undefined && got !== undefined;
  const rackRows = !saved || (only !== "All" && only !== "Racks") ? [] : searching ? racks.filter((r) => finds(r, asked)) : racks;
  const racked = headings(rackRows);
  const all = searching && "found" in got ? got.found.flatMap((f) => ours.filter((i) => i.id === f.id)) : [], found = all.filter(shows);
  // dawai cuts off each category at 50. So with fewer of the chosen one, all of it is here.
  const more = searching && "more" in got && (only === "All" || found.length >= 50) ? got.more : 0;
  // What the chosen row says of it.
  const picked = chosen && heard.find((i) => i.id === chosen.id);
  const says = chosen?.plays ? "Playing" : picked && picked.group !== "Effects" ? (silent ? "Unmute first" : chosen!.said) : undefined;
  const row = (i: Item) => {
    const effect = i.group === "Effects";
    // In a search, what it is and then what it does, unless that only says the same.
    const come = i.file && folders!.coming.get(i.file.sound), going = come && come.wrong === undefined ? come : undefined;
    const about = going ? (going.waits ? "Waiting" : going.done === 1 || going.landing ? "Reading" : `Adding… ${Math.round((going.done ?? 0) * 100)} %`) : searching && i.about !== i.kind ? `${i.kind} · ${i.about}` : i.about;
    const why = come?.wrong !== undefined ? { text: come.wrong, onClose: () => folders!.close(i.file!.sound) } : refused?.row === i.id ? { text: refused.text, onClose: () => setRefused(undefined) } : undefined;
    const name = renaming === i.id && i.group === "This song"
      ? <Rename label={`Name of ${i.name}`} name={i.name} onDone={(to) => closes(to && to !== i.name ? act.renameSample!(i.id, to) : undefined, () => setRenaming(undefined))} />
      : <span className="name" data-hint={i.name}>{i.name}</span>;
    const at = chosen?.id === i.id ? chosen : undefined;
    return (
      <Row key={i.id} id={`sound-${i.id}`} flat title="" past={i.file?.only_online} what={<><Icon name={effect ? "effect" : i.group === "This song" || i.file ? "sample" : "instrument"} />{name}{at && says && !going ? <span className={at.plays ? "says" : "says dim"}>{says}</span> : about && <span className={!sought && (i.group === "This song" || i.file) && !going ? "dim long" : "dim"} data-hint={about}>{about}</span>}{at && <i data-chosen hidden />}{going && <i data-coming hidden />}</>}
        hint={i.file?.only_online ? "Download it in Finder first." : i.name} refusal={why}
        actions={going ? (going.landing ? [] : [{ name: "Cancel", label: `Cancel adding ${i.name}`, onPress: () => folders!.close(i.file!.sound) }]) : [
          { name: "Add", label: `Add ${i.name}`, cannot: i.file?.only_online ? "Download it in Finder first." : effect && !on ? "Select a track first." : undefined, onPress: () => void add(i) },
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
  // A recording that's removed, or a row that a search leaves out, is heard no more.
  const listedFiles = only === "Folders" || (only === "All" && searching) ? files : [];
  const listed = [...(searching && only !== "Folders" ? found : items.filter(shows)), ...listedFiles].some((i) => i.id === chosen?.id) || rackRows.some((r) => `rack-${r.saved}` === chosen?.id);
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
  const arriving = importing?.rows ?? [], chooser = useRef<HTMLInputElement>(null), here = useRef<HTMLDivElement>(null);
  // Why a row's button did nothing stands under it, also when that's the last row in sight.
  useEffect(() => { if (refused) document.getElementById(`sound-${refused.row}`)?.scrollIntoView({ block: "nearest" }); }, [refused]);
  // New ones are brought into sight, under all that dawai comes with, and so is the whole row of one that's refused.
  // The keyboard stays where it was.
  const had = useRef(0), refusedSeen = useRef(new Set<number>());
  useEffect(() => {
    const newest = Math.max(0, ...arriving.map((r) => r.id));
    if (newest > had.current) here.current?.querySelector(`[data-arriving="${arriving.find((r) => r.id > had.current)!.id}"]`)?.scrollIntoView({ block: "center" });
    had.current = Math.max(had.current, newest);
    for (const r of arriving) if (r.refused && !refusedSeen.current.has(r.id)) {
      refusedSeen.current.add(r.id);
      here.current?.querySelector(`[data-arriving="${r.id}"]`)?.scrollIntoView({ block: "nearest" });
    }
  }, [arriving]);
  /** A row's button takes the row away. The keyboard goes to the next one, or to the one before, or else to Import. */
  const goes = (away: () => void) => {
    const at = document.activeElement?.closest<HTMLElement>("[data-arriving]");
    const next = at && [at.nextElementSibling, at.previousElementSibling].find((e) => e?.matches("[data-arriving]"))?.getAttribute("data-arriving");
    away();
    if (at) requestAnimationFrame(() => (here.current?.querySelector<HTMLElement>(`[data-arriving="${next}"]`) ?? here.current?.querySelector<HTMLElement>(".sounds-foot .import button"))?.focus({ focusVisible: true } as FocusOptions));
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
      <RackRow key={id} rack={r} searching={searching} chosen={chosen?.id === id} refusal={why} coming={!!going}
        says={chosen?.id === id ? says : undefined} plays={chosen?.plays}
        naming={naming ? <Rename label={`Name of ${name}`} name={name} onDone={(to) => closes(to && to !== name ? act.renameSavedRack!(r.saved, to) : undefined, () => setRenaming(undefined))} /> : undefined}
        actions={naming ? [] : going ? (going.landing ? [] : [{ name: "Cancel", label: `Cancel adding ${name}`, onPress: () => rackAdds!.close(r.saved) }])
          : [...add, { name: "⋯", label: `${name} menu`, onPress: () => opens(id, here.current!.querySelector(`#sound-${id} .top`)!.lastElementChild!) }]} />
    );
  };
  // Among the song's own recordings. While something else is shown, they're under it.
  const among = !searching && (only === "All" || only === "This song");
  const field = (within: HTMLElement) => within.closest(".sounds")!.querySelector<HTMLInputElement>("input");
  const focus = (selector: string) => requestAnimationFrame(() => here.current?.querySelector<HTMLElement>(selector)?.focus({ focusVisible: true } as FocusOptions));
  const enter = (row: Element) => {
    folders!.enter(Number(row.id.slice("folder-".length)));
    focus(".folder-top button");
  };
  const leave = () => {
    folders!.back();
    focus(`#folder-${inside!.folder}`);
  };
  // A folder's menu.
  const [folderMenu, setFolderMenu] = useState<{ folder: number; name: string; x: number; y: number }>();
  const opensFolder = (row: HTMLElement, x?: number, y?: number) => {
    const folder = Number(row.id.slice("folder-".length)), r = row.getBoundingClientRect();
    row.focus();
    setFolderMenu({ folder, name: folders!.list!.find((f) => f.folder === folder)!.name, x: x ?? r.left, y: y ?? r.bottom + 4 });
  };
  const removeFolder = async (folder: number) => {
    const all = [...here.current!.querySelectorAll<HTMLElement>("li[id^='folder-']")], at = all.findIndex((r) => r.id === `folder-${folder}`);
    const next = all[at + 1] ?? all[at - 1];
    if (await folders!.remove(folder)) focus(next ? `#${next.id}` : ".add-folder button");
  };
  const keys = (e: KeyboardEvent) => {
    const at = e.target as HTMLElement;
    if (e.defaultPrevented) return;
    const onRow = keyName(e) === "⌘↩" ? rowAt(at) : undefined, onFolder = keyName(e) === "⌘↩" ? at.closest<HTMLElement>("li[id^='folder-']") : null;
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
    if (e.key === "Escape") {
      e.preventDefault();
      if (inside && !text) return leave();
      if (!act.find || !text) return onBack();
      setSearch({ text: "" });
      field(at)!.focus();
    }
    // Down from the field to the first row, and up from there back.
    if (e.key === "ArrowDown" && (at.matches("input") || at.closest(".folder-top"))) { e.preventDefault(); at.closest(".sounds")!.querySelector<HTMLElement>("li[data-item]")?.focus(); }
    if (e.key === "ArrowUp" && act.find && at.closest("li[data-item]") && at.closest("li[data-item]") === at.closest(".sounds")!.querySelector("li[data-item]")) { e.preventDefault(); field(at)!.focus(); }
    // On a row itself. On its button, the button does it.
    if (e.key === "Enter" && at.matches("li[data-item]")) {
      e.preventDefault();
      if (e.repeat) return;
      if (at.id.startsWith("folder-")) enter(at);
      else if ((act.audition || at.id.startsWith("sound-rack-")) && at.id.startsWith("sound-")) pressRow(at);
      else at.querySelector("button")!.click();
    }
  };
  const group = (name: Category) => ours.filter((i) => i.group === name && shows(i));
  const instruments = group("Instruments"), effects = group("Effects"), own = group("This song");
  // A drum is said aloud once, not at every tap, so its words stay after "Playing" has gone from the row.
  const aloud = says ?? (chosen?.hit ? "Playing" : undefined);
  const choose = importing && (() => chooser.current!.click());
  // "This song" with nothing in it says so, and how to bring something in. A search says what it found elsewhere first.
  const bare = only === "This song" && !recordings.length && !arriving.length && !(searching && all.length);
  const where = end ? `At ${end}` : "Select a track first.";
  // Only where there's something to listen to: an effect can't be played.
  const previews = act.audition && !bare && ([...(searching && only !== "Folders" ? found : items.filter(shows)), ...listedFiles].some((i) => i.group !== "Effects") || rackRows.some((r) => heardRacks.some((i) => i.id === `rack-${r.saved}`)));
  // The sounds of a folder, under the names of the folders in it that they lie in. Its own come first.
  const headed = files.map((i, n) => {
    const lies = i.file!.in, under = lies && lies.id !== files[n - 1]?.file!.in?.id;
    return under ? [<Day key={`in ${lies.id}`}>{lies.name}</Day>, row(i)] : row(i);
  });
  const moreHere = rows && rows.sounds.length < rows.all ? <li className="more-here" aria-hidden /> : null;
  const many = rows && sought && rows.all > rows.sounds.length ? <p className="dim end">{counted(rows.all, "found", "found")}</p> : null;
  // Sounds that are on their way from a folder whose row isn't here.
  const elsewhere = folders ? [...folders.coming].filter(([sound]) => !listedFiles.some((i) => i.file!.sound === sound)) : [];
  useScreen(here, `${only} ${listedFiles.map((i) => i.id).join()} ${!!moreHere}`, listedFiles.length ? folders : undefined);
  const inFolders = !folders || only !== "Folders" ? null : inside ? <>
    <FolderTop folders={folders} folder={inside} onBack={leave} />
    {many}
    {/* What a search finds says where it lies, so it needs no headings. */}
    {files.length > 0 && <div className={sought ? "found" : "found-in"}><List label="Sounds">{sought ? files.map(row) : headed}{moreHere}</List></div>}
    {sought && rows && !files.length && <Blank title={`Nothing here fits “${rows.for}”.`} />}
    {!sought && <FolderEnd folder={inside} />}
  </> : sought ? rows && <>
    {many}
    {files.length > 0 ? <div className="found"><List label="Sounds">{files.map(row)}{moreHere}</List></div> : <Blank title={`Nothing here fits “${rows.for}”.`} />}
    <NotRead folders={folders} count={rows.notRead} />
  </> : <FolderList folders={folders} />;
  return (
    <div className={act.audition ? "sounds auditions" : "sounds"} onKeyDown={keys} ref={here} onPointerDown={takes} onClickCapture={onClickCapture} onClick={items.length || folders || racks.length ? (e) => {
      // On the row itself: not on a button, the name's field or what's said under it.
      const at = e.target as Element, row = at.closest("li[id^='sound-']"), folder = at.closest("li[id^='folder-']");
      if (at.closest("button, input, .refusal")) return;
      if (folder) enter(folder);
      else if (row && (act.audition || row.id.startsWith("sound-rack-"))) pressRow(row);
    } : undefined} onContextMenu={(e) => {
      const at = e.target as Element, folder = at.closest<HTMLElement>("li[id^='folder-']"), id = at.matches("input") ? undefined : rowAt(at);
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
          <Field search hideLabel label="Search sounds" placeholder="Search sounds" value={text} problem={searching && "wrong" in got ? got.wrong : undefined} onChange={(text) => setSearch({ text })} />
        </div>}
        <Choices label="Show" options={CATEGORIES.filter((c) => (c !== "Folders" || folders) && (c !== "Racks" || song.savedRacks))} value={only} onChoose={show} />
        {/* Over the list of folders there's nothing to add. Each sentence is one piece of text: the contrast check can't judge one
            in several pieces over a list that has scrolled under it. */}
        {only !== "Effects" && !(only === "Folders" && !inside && !sought) && <p className="goes" role="status">{to ? `Adds to ${to.name}` : has && (only === "Folders" || only === "Racks") ? `Add makes a new track. Right-click to use it on ${has.name}.` : has ? <><span className="wide"><span>{`Use puts it on ${has.name}.`}</span> <span>Add makes a new track.</span></span><span className="narrow">{`Add makes a new track. Right-click to use it on ${has.name}.`}</span></> : "Add makes a new track."}</p>}
        {found.some((i) => i.group === "Effects") && <p className="effects-go" role="status">{end ? `Effects go at ${end}` : "Effects: select a track first."}</p>}
      </div>
      {only === "Folders" ? inFolders
      : bare ? <Blank title="No samples in this song yet." action={choose && { name: "Import…", onPress: choose }} />
      : only === "Racks" && !searching ? (saved!.how === "reading" ? <Blank title="Reading" />
        : saved!.how === "cant" ? <Blank failed title={saved!.wrong}>{saved!.fix}</Blank>
        : !racks.length ? <Blank title="Right-click a rack to save it here." />
        : <List label="Saved racks">{racked.flatMap(([title, rows]) => [<Day key={title}>{title}{title === "Effects" && <span className="where" role="status">{where}</span>}</Day>, ...rows.map(rackOf)])}</List>)
      : searching ? "found" in got && <>
        {found.length > 0 ? <div className="found"><List label="Sounds">{found.map(row)}</List></div>
          : rackRows.length ? null : all.length ? <Blank title={`Nothing in ${only}.`} action={{ name: "Search all", onPress: () => show("All") }} />
          // Not before the folders have answered too.
          : listedFiles.length || (want && !rows) ? null
          : <Blank title={`Nothing here fits “${got.for.trim()}”.`} />}
        {more > 0 && <p className="dim">Type more to narrow it down.</p>}
        {rackRows.length > 0 && <div className="found"><List label="Saved racks"><Day>Racks</Day>{racked.flatMap(([, rows]) => rows).map(rackOf)}</List></div>}
        {listedFiles.length > 0 && <div className="found"><List label="In your folders"><Day>Folders</Day>{listedFiles.map(row)}{moreHere}</List></div>}
        {only === "All" && rows && <>{many}<NotRead folders={folders!} count={rows.notRead} /></>}
      </> : (
        <List label="Sounds" empty="There are no sounds to add yet.">
          {only === "All" && instruments.length > 0 && <Day>Instruments</Day>}
          {instruments.map(row)}
          {effects.length > 0 && <Day>{only === "All" && "Effects"}<span className="where" role="status">{where}</span></Day>}
          {effects.map(row)}
          {only === "All" && rackRows.length > 0 && <Day>Racks</Day>}
          {only === "All" && racked.flatMap(([, rows]) => rows).map(rackOf)}
          {only === "All" && (own.length > 0 || arriving.length > 0) && <Day>This song</Day>}
          {own.map(row)}
          {among && arriving.map(coming)}
        </List>
      )}
      {!among && arriving.length > 0 && <List label="Coming into this song"><Day>This song</Day>{arriving.map(coming)}</List>}
      {elsewhere.length > 0 && <List label="Coming from your folders"><Day>This song</Day>{elsewhere.map(([sound, f]) => (
        <li key={`folder ${sound}`} className="line arriving" data-item tabIndex={-1}>
          {f.wrong !== undefined ? <><div className="what"><span className="name" data-hint={f.name}>{f.name}</span></div><Refusal failed="Not added." text={f.wrong} onClose={() => folders!.close(sound)} /></>
            : <Progress name={f.name} done={f.waits ? 0 : f.done === 1 ? undefined : f.done} text={f.waits ? "Waiting" : f.done === 1 ? "Reading" : `${Math.round((f.done ?? 0) * 100)} %`} onCancel={f.landing ? undefined : () => folders!.close(sound)} />}
        </li>
      ))}</List>}
      {act.audition && <span className="aloud" role="status">{aloud && `${(heard.find((i) => i.id === chosen!.id) ?? footed)?.name}: ${aloud}`}</span>}
      {(previews || choose || last) && <Foot hint={previews} listened={last && !removed ? { name: footed!.name, wave: last.wave, plays: chosen?.id === footed!.id && !!chosen.plays } : undefined}
        cannot={silent ? "Unmute first" : undefined} onPreview={() => press(footed!)} onStop={hush}>
        {choose && <span className="import">
          <Button small title="Import a file, or drop one from Finder." onPress={choose}>Import…</Button>
          <input ref={chooser} type="file" multiple hidden onChange={(e) => {
            const files = [...e.target.files!].map((file) => ({ file }));
            e.target.value = ""; // or the same one can't be chosen again
            if (files.length) importing!.add(files);
          }} />
        </span>}
      </Foot>}
      {dragged}
      {menued && <ActionsAt at={menu!} label={menued.name} items={lines(menued)} onClose={() => setMenu(undefined)} />}
      {rackMenued && <ActionsAt at={menu!} label={rackName(rackMenued)} items={rackLines(rackMenued)} onClose={() => setMenu(undefined)} />}
      {folderMenu && folders && <ActionsAt at={folderMenu} label={folderMenu.name} items={[
        { name: "Look again", onPress: () => folders.lookAgain(folderMenu.folder) },
        { name: "Remove from browser", onPress: () => void removeFolder(folderMenu.folder) },
      ]} onClose={() => setFolderMenu(undefined)} />}
    </div>
  );
}
