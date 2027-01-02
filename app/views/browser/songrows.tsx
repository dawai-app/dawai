// The songs in the folders, as rows of the tree and of a search. A double-click or Enter opens one, and its menu opens or
// renames it, shows it in Finder or puts it in the Bin. The open song's row is marked "Open", and a click on it goes to the
// first row, whose menu only shows it in Finder. A narrow window has no button
// for the menu on the row. Any other song has an arrow: it opens up to its sounds and versions (tree.tsx) without being
// opened, and a version in it opens the song at that version.
import { useEffect, useRef, useState } from "react";
import { ActionsAt, Icon, Rename, Row, type MenuItem } from "../../look/index.ts";
import type { SongInFolder, Version } from "../../link/messages.ts";
import { dayMade, whenMade } from "../days.ts";
import "./songrows.css";
import { closes, insideKey, notYet, versionName, type Act, type FoldersHere, type Song } from "../model.ts";

/** Until something that takes long says so, in milliseconds. */
const SOON = 500;
/** The open song's own row, first in Files. */
const FIRST = "open-song";
/** A song was opened from here, so the window begins afresh, and the keyboard goes to the first row again. */
let arriving = false;

/** A song's row, or with `version` the row of one of its versions. */
type Of = { id: string; file: SongInFolder; version?: Version };

/** `playing`: the music plays. `top`: to the first row, which is the open song's. */
export function useSongRows(song: Song, act: Act, folders: FoldersHere | undefined, playing: boolean, top: () => void) {
  const [going, go] = useState<string>(), [long, slow] = useState(false), [no, refuse] = useState<{ row: string; text: string }>();
  const [menu, setMenu] = useState<Of & { x: number; y: number }>(), [renaming, setRenaming] = useState<string>();
  const [own, setOwn] = useState<{ x: number; y: number }>();
  useEffect(() => { setMenu(undefined); setOwn(undefined); setRenaming(undefined); }, [folders?.dropped]);
  const here = useRef(true), rows = useRef(new Map<string, Of>());
  useEffect(() => { here.current = true; return () => { here.current = false; }; }, []);
  useEffect(() => {
    if (!arriving) return;
    arriving = false;
    if (document.activeElement === document.body) top();
  }, []);
  useEffect(() => {
    if (going === undefined) return;
    const t = setTimeout(() => slow(true), SOON);
    return () => { clearTimeout(t); slow(false); };
  }, [going]);
  const isOpen = (f: SongInFolder) => f.song === song.number;
  /** The open one can have a new name that its folder doesn't have yet. */
  const called = (f: SongInFolder) => (isOpen(f) ? song.name : f.name);
  const start = async ({ id, file, version }: Of) => {
    if (isOpen(file)) return top();
    if (going !== undefined || !act.openSong || version?.cant) return;
    refuse(undefined);
    go(id);
    arriving = true;
    const wrong = await act.openSong({ song: file.song, ...(version && { version: version.version }) });
    if (!wrong) return; // the other song is on its way, and all of this goes
    arriving = false;
    if (!here.current) return act.notOpened?.(version ? versionName(version) : file.name, wrong); // it was closed meanwhile
    go(undefined);
    refuse({ row: id, text: wrong.wrong });
  };
  /** The menu, under the row's button or where the pointer is. It closes onto what had the keyboard, and so does the name
   *  field: so that's the row, however it was opened. */
  const opens = (of: Of, at?: { x: number; y: number }) => {
    const row = document.getElementById(of.id)!, r = (row.querySelector(".top")!.lastElementChild ?? row).getBoundingClientRect();
    row.focus();
    setMenu({ ...of, ...(at ?? { x: r.left, y: r.bottom + 4 }) });
  };
  const finder = (id: string, number: number): MenuItem[] => (folders?.takesBin ? [{ name: "Show in Finder", onPress: () => void says(id, folders.showSong(number)) }] : []);
  /** Why it couldn't is said under the row. True if it could. */
  const says = async (row: string, asked: Promise<string | void>) => {
    refuse(undefined);
    const text = await asked;
    if (text && here.current) refuse({ row, text });
    return !text;
  };
  /** The row goes, so the keyboard goes on to the row after it, or else to the one before. */
  const bin = async ({ id, file }: Of) => {
    const beside = (next: "nextElementSibling" | "previousElementSibling") => {
      let at = document.getElementById(id)?.[next];
      // Not the rows of what's in it, which go with it.
      while (at && (at.id.startsWith(`in-${id}-`) || !at.matches("li[data-item], li:has([data-item])"))) at = at[next];
      return at;
    };
    const to = beside("nextElementSibling") ?? beside("previousElementSibling");
    if (!await says(id, folders!.binSong(file.song, file.name))) return;
    const now = document.activeElement;
    if (now !== document.body && now?.closest("li")?.id !== id) return; // the keyboard is elsewhere by now
    (to?.matches("li[data-item]") ? to as HTMLElement : to?.querySelector<HTMLElement>("[data-item]"))?.focus({ focusVisible: true } as FocusOptions);
  };
  const items = (of: Of): MenuItem[] => {
    if (of.version) return act.openSong && !of.version.cant ? [{ name: "Open", onPress: () => void start(of) }] : [];
    const open = isOpen(of.file), rename = { name: "Rename…", onPress: () => setRenaming(of.id) };
    if (open) return [...(act.renameSong ? [rename] : []), ...finder(of.id, of.file.song)];
    return [...(act.openSong ? [{ name: "Open", onPress: () => void start(of) }] : []), rename, ...finder(of.id, of.file.song),
      ...(folders?.takesBin ? [{ name: "Move to Bin", onPress: () => void bin(of) }] : [])];
  };
  const renamed = (f: SongInFolder, to: string) => (isOpen(f) ? act.renameSong!(to).then((wrong) => wrong?.wrong) : folders!.renameSong(f.song, to));
  // What opening another song changes, said on its row, and only what's true now.
  const warns = [playing && "Playback stops.", song.tracks.some((t) => typeof t.launched === "number") && !notYet(act, "keep") && "Launched clips aren’t in Song: capture them first."].filter(Boolean);
  /** `found`: a search's row, which also says where the song is. */
  const row = (id: string, file: SongInFolder, depth?: number, found?: string) => {
    const of = { id, file };
    rows.current.set(id, of);
    const open = isOpen(file), name = called(file);
    const side = going === id && long ? "Opening…" : open ? "Open" : "";
    const about = found === undefined ? side : [side, found].filter(Boolean).join(" · ");
    // A search's rows don't open up. The open song's sounds and versions are at the top.
    const arrow = depth !== undefined && !open && !!folders?.takesInside;
    const unfolded = arrow && folders!.unfolded.has(id), got = unfolded ? folders!.inside.get(insideKey(file.song)) : undefined;
    const words = got?.why ?? (unfolded && !got?.sounds && !got?.versions ? "Reading…" : undefined);
    // On the name too, whose own hint would hide the row's.
    const hint = open ? `“${name}” is open now. A click goes to the top.` : [`Double-click or Enter opens “${name}”.`, ...warns].join(" ");
    return (
      <Row key={id} id={id} depth={depth} flat title="" hint={hint}
        what={<>{arrow && <button type="button" className="arrow" aria-expanded={unfolded} aria-label={`Sounds and versions of ${name}`} onClick={() => unfold(of, !unfolded)}><Icon name={unfolded ? "down" : "right"} /></button>}<Icon name="song" />{renaming === id
          ? <Rename label={`Name of ${name}`} name={name} onDone={(to) => closes(to && to !== name ? renamed(file, to) : undefined, () => setRenaming(undefined))} />
          : <span className="name" data-hint={hint}>{name}</span>}{about && <span className="dim">{about}</span>}{open && <i data-on hidden />}{words && <span className="state dim" role="status">{words}</span>}</>}
        refusal={no?.row === id ? { text: no.text, onClose: () => refuse(undefined) } : undefined}
        actions={renaming === id || !items(of).length ? [] : [{ name: "⋯", label: `${name} menu`, onPress: () => opens(of) }]} />
    );
  };
  const unfold = ({ id, file }: Of, to: boolean) => {
    folders!.unfold(id, to);
    if (to) folders!.look(file.song);
  };
  /** A version of a song that isn't open, under it. */
  const version = (id: string, version: Version, file: SongInFolder, depth: number) => {
    const of = { id, file, version }, name = versionName(version);
    rows.current.set(id, of);
    const by = version.by && version.by !== "You" ? `by ${version.by}` : undefined;
    const said = [version.date ? whenMade(version.date) : undefined, by].filter(Boolean).join(", ");
    const side = version.cant ? (version.cant === "newer" ? "Newer dawai" : "Damaged") : going === id && long ? "Opening…" : version.date ? dayMade(version.date) : "";
    // When it was made and by whom, then what opening it changes.
    const hint = version.cant ? said || name : [said && `${said}.`, `Double-click or Enter opens “${name}”.`, ...warns].filter(Boolean).join(" ");
    return (
      <Row key={id} id={id} depth={depth} flat title="" past={!!version.cant} hint={hint}
        what={<><span className="name" data-hint={hint}>{name}</span><span className="dim">{side}</span></>}
        refusal={no?.row === id ? { text: no.text, onClose: () => refuse(undefined) } : undefined}
        actions={items(of).length ? [{ name: "⋯", label: `${name} menu`, onPress: () => opens(of) }] : []} />
    );
  };
  const of = (at: Element): Of | undefined => {
    const id = at.closest("li[id^='song-'], li[id^='in-']")?.id;
    return id === undefined ? undefined : rows.current.get(id);
  };
  const first = song.number === undefined ? [] : finder(FIRST, song.number);
  return {
    row,
    version,
    /** What the open song's own row is called, and why something asked of it there didn't happen. */
    first: { id: FIRST, refusal: no?.row === FIRST ? { text: no.text, onClose: () => refuse(undefined) } : undefined },
    /** Right or Left on a song's row. False if there's nothing to do. */
    unfold: (at: Element, to: boolean) => {
      const it = at.matches("li[id^='song-']") ? of(at) : undefined;
      if (!it || !at.querySelector(".arrow") || folders!.unfolded.has(it.id) === to) return false;
      unfold(it, to);
      return true;
    },
    /** The rows that stay drawn wherever the list is scrolled. */
    pinned: [going, renaming, menu?.id, no?.row],
    menu: <>
      {menu && <ActionsAt at={menu} label={menu.version ? versionName(menu.version) : called(menu.file)} items={items(menu)} onClose={() => setMenu(undefined)} />}
      {own && <ActionsAt at={own} label={song.name} items={first} onClose={() => setOwn(undefined)} />}
    </>,
    /** A double-click or Enter on a row. False if it isn't a song's. */
    start: (at: Element) => { const it = of(at); if (it) void start(it); return !!it; },
    /** A click on a row: only the open one's does something. */
    press: (at: Element) => { const it = of(at); if (it && !it.version && isOpen(it.file)) top(); return !!it; },
    /** Right-click or Cmd Enter on a row. */
    opens: (at: Element, x?: number, y?: number) => {
      const top = at.closest(`#${FIRST}`)?.querySelector<HTMLElement>("[data-item]");
      if (top && first.length) {
        const r = top.getBoundingClientRect();
        top.focus();
        setOwn(x === undefined ? { x: r.left, y: r.bottom + 4 } : { x, y: y! });
        return true;
      }
      const it = of(at);
      if (it && items(it).length) opens(it, x === undefined ? undefined : { x, y: y! });
      return !!it;
    },
  };
}
