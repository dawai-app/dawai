// Pressing, dragging and the keys of the note editor: selecting, adding, moving, lengthening and removing notes.
//
// While something is dragged, the window shows a draft and asks for nothing. Letting go asks once. The draft stays until the
// answer, as in Song.
import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent, type PointerEvent as Press, type RefObject } from "react";
import { keyName, type Note } from "../look/index.ts";
import { follow } from "./drag.ts";
import { barsIn } from "./bars.ts";
import { boxOf, stepOf } from "./grid.tsx";
import { NAME, SHORTEST, barsOf, chosenIn, copiedTo, edgeAt, inBox, inLoop, kept, loudAt, moved, noteAt, ownBars, pastedAt, reached, repeatsIn, same, shown, spanOf, stretched, type Changed, type Chosen, type Draft, type Loop, type Spot } from "./notes.ts";
import { board, clipAt, roomAt } from "./picked.ts";
import { BOX, boxes } from "./rows.ts";
import type { TabPart } from "./slot.ts";
import { near, nextLine, snapTo, stepLong } from "./snap.ts";
import { boxUnder, hitsOf, newHit, type Cell } from "./steps.ts";
import { Zooming } from "./timeline.ts";

const STILL = 6; // pixels. Moved less than this to the side, a note keeps its timing
const LOUD = 96 / 127; // a new note's, as dawai has it for one without a velocity
const NONE: ReadonlySet<string> = new Set();
const byId = (notes: readonly Note[]) => new Map(notes.map((n) => [n.id!, n]));

/** The rows as they are on screen: the highest pitch, how high one is, and how far they're scrolled. */
export interface Rows { high: number; row: number; top: number }
interface Given { part: TabPart; box: RefObject<HTMLElement | null>; area: RefObject<HTMLElement | null>; rows: () => Rows }
/** What's being dragged. `again`: works it out anew, when the song or the view changed under the pointer. */
interface Dragged { clip: string; name: string; held?: string; ids: readonly string[]; moved: boolean; doing: "moved" | "changed"; draft?: Draft; again: () => void; stop: () => void }

export function usePencil(given: Given) {
  const latest = useRef(given), drag = useRef<Dragged>(undefined), presses = useRef<[string?, string?]>([]);
  const changes = useRef<Promise<unknown>>(Promise.resolve()), asking = useRef(0);
  /** Calls off a box that's being dragged, and says which clip it's on. */
  const boxing = useRef<{ clip: string; stop: () => void }>(undefined);
  latest.current = given;
  const { part, box } = given, inClip = part.inClip, id = inClip?.id, clip = inClip?.clip, line = inClip?.line;
  const all = () => kept(latest.current.part.kept), act = () => latest.current.part.act;
  const put = (what: Partial<Chosen>) => latest.current.part.kept.put(NAME, { ...all(), ...what });
  const set = (what: Partial<Chosen>) => latest.current.part.kept.set(NAME, { ...all(), ...what });
  /** The clip that's shown, as it is now. */
  const now = () => {
    const { part } = latest.current, c = part.inClip;
    if (!c) return undefined;
    const sel = chosenIn(part.kept, c.id), loop: Loop = { from: c.from, into: c.into, every: c.clip.beats };
    return { ...c, loop, sel, notes: reached(shown(c.clip.notes, sel.drafts), loop.every) };
  };
  type Now = NonNullable<ReturnType<typeof now>>;
  /** What the clip has without the draft that's being dragged. */
  const still = (c: Now) => reached(shown(c.clip.notes, c.sel.drafts.filter((d) => d !== drag.current?.draft)), c.loop.every);
  const choose = (clip: string, ids: Iterable<string>, place?: Spot) => set({ clip, ids: new Set(ids), place });
  const drop = (draft?: Draft) => { if (draft) set({ drafts: all().drafts.filter((d) => d !== draft) }); };
  const shows = (draft: Draft, instead?: Draft) => put({ drafts: [...all().drafts.filter((d) => d !== instead), draft] });
  /** Asks for something. It's an edit, so the view stops following the playhead. The draft stays until the answer. */
  const land = async (draft: Draft, what: () => unknown) => {
    const { line } = latest.current.part.inClip ?? {};
    if (line instanceof Zooming) line.following = false;
    set({});
    asking.current++;
    try { await what(); } finally { asking.current--; drop(draft); }
  };

  /** The beat and the pitch under the pointer. */
  const under = (m: { clientX: number; clientY: number }) => {
    const { area, rows } = latest.current, { left, top } = area.current!.getBoundingClientRect(), { high, row, top: scrolled } = rows();
    const beat = (latest.current.part.inClip ?? latest.current.part.inSong).line.beatAt(m.clientX - left);
    const index = Math.floor((m.clientY - top + scrolled) / row);
    return { beat, index, pitch: Math.max(0, Math.min(127, high - index)) };
  };
  /** The note there, and where on the line its repeat begins. */
  const hitAt = (c: Now, beat: number, pitch: number) => {
    if (beat < c.from || beat >= c.until) return undefined;
    const at = inLoop(beat, c.loop), least = 2 / c.line.beat;
    for (const loop of [at, at + c.loop.every]) { // one can go on past its loop's end
      const note = noteAt(c.notes, loop, pitch, least);
      if (note) return { note, origin: beat - loop, x: (loop - note.at) * c.line.beat, wide: Math.max(2, note.long * c.line.beat) };
    }
    return undefined;
  };
  /** The Grid's lines: in an open track the song's, and otherwise the clip's own. */
  const grid = (c: Now, free: boolean) => {
    const { song, openTrack, grid } = latest.current.part;
    return { timed: openTrack ? song : ownBars(song, c.clip), step: free ? 0 : stepOf(grid, c.line.beat) };
  };

  /** Follows the pointer for one drag, which `work` turns into the draft. */
  function start(e: Press<HTMLElement>, c: Now, d: Pick<Dragged, "held" | "ids" | "doing" | "draft">, work: (m: PointerEvent, c: Now) => readonly Note[] | { copies: readonly Note[] } | Pick<Draft, "lifted" | "notes"> | undefined, over: (how: "done" | "dropped" | "click", d: Dragged) => void) {
    let last: PointerEvent | undefined;
    const lifted = d.draft?.lifted ?? new Set(d.ids);
    const move = (m: PointerEvent) => {
      const c = now(), dragged = drag.current;
      if (!dragged) return;
      last = m;
      dragged.moved = true;
      const notes = c && work(m, c);
      if (!notes) return;
      const draft: Draft = { clip: dragged.clip, ...("copies" in notes ? { lifted: NONE, notes: notes.copies } : "lifted" in notes ? notes : { lifted, notes }) };
      shows(draft, dragged.draft);
      dragged.draft = draft;
    };
    const dragged: Dragged = drag.current = { ...d, clip: c.id, name: c.clip.name, moved: false, again: () => { if (last) move(last); }, stop: () => {} };
    if (d.draft) shows(d.draft);
    if (c.line instanceof Zooming) c.line.held = true;
    dragged.stop = follow(e, { move, over: (how) => {
      drag.current = undefined;
      if (c.line instanceof Zooming) c.line.held = false;
      over(how, dragged);
    } });
  }

  /** A new note on the line it's on or just past. Dragging right sets its length. */
  function add(e: Press<HTMLElement>, c: Now, beat: number, pitch: number) {
    const { timed, step } = grid(c, e.metaKey), line = snapTo(timed, beat, step, true), origin = beat - inLoop(beat, c.loop);
    const at = Math.max(0, near(line - origin)), room = c.loop.every - at, short = step ? stepLong(timed, line, step) : SHORTEST;
    const usual = Math.min(room, c.sel.long ?? (step ? short : 0.25));
    const note = (long: number): Note => ({ at, long, pitch, loud: LOUD });
    start(e, c, { ids: [], doing: "changed", draft: { clip: c.id, lifted: NONE, notes: [note(usual)] } }, (m, c) => {
      if (Math.abs(m.clientX - e.clientX) < STILL) return [note(usual)];
      const { timed, step } = grid(c, m.metaKey), end = snapTo(timed, under(m).beat, step);
      return [note(near(Math.min(room, Math.max(step ? short : SHORTEST, end - origin - at))))];
    }, (how, d) => {
      const draft = d.draft!, [made] = draft.notes;
      if (how === "dropped") return drop(draft);
      set({ clip: c.id, ids: new Set(), place: { at, pitch }, long: made!.long });
      void land(draft, () => act().putNotes(c.id, draft.notes));
    });
  }

  /* ---- Drums: a step grid. Nothing is selected, moved or lengthened here ---- */

  /** The boxes along the line, the same as are drawn, and why there are none if there are none. They're those on screen, and
   *  those out to \`reach\`, which a drag or the keys may have left behind: \`view\` is both together. */
  const cells = (c: Now, reach: readonly [number, number] = c.line.view): { cells: readonly Cell[]; view: readonly [number, number]; why?: string } => {
    const { grid: by, song, openTrack } = latest.current.part, step = boxOf(by);
    const view = [Math.min(c.line.view[0], reach[0]), Math.max(c.line.view[1], reach[1])] as const, [left, right] = view;
    if (!step) return { cells: [], view, why: "Turn the Grid on to change hits." };
    const bars = barsIn(openTrack ? song : ownBars(song, c.clip), [left - 8, right + 8]);
    const all = boxes(bars, step, c.from, c.until, c.line.beat);
    return all.length || bars.some((b) => (step === "bar" ? b.length : step) * c.line.beat >= BOX) ? { cells: all, view } : { cells: all, view, why: "Zoom in to change hits." };
  };
  /** A row by its place from the top: the note that plays it, and nothing for "Other notes", which has none of its own. */
  const rowOf = (index: number) => latest.current.part.track.rows![index]?.note;
  const onRow = (notes: readonly Note[], note: number | undefined) => {
    const rows = latest.current.part.track.rows!;
    return notes.filter((n) => (note === undefined ? rows.every((r) => r.note !== n.pitch) : n.pitch === note));
  };
  /** How many rows there are on screen. */
  const rowCount = (c: Now) => latest.current.part.track.rows!.length + (onRow(c.clip.notes, undefined).length ? 1 : 0);
  const hits = (c: Now, row: readonly Note[], box: Cell, { cells, view }: { cells: readonly Cell[]; view: readonly [number, number] }) => hitsOf(row, box, cells, c.loop, c.until, view);

  /** Where on the line the place's box is, in the first repeat that has it. */
  const beatOf = (c: Now, at: number) => { const on = c.from - c.into + at; return (on < c.from - 1e-4 ? on + c.loop.every : on) + 1e-4; };
  /** The hits of the box at the place, on drums. Nothing if there's no place, or no box there. */
  const hitsHere = () => {
    const c = now(), place = c?.sel.place, { rows } = latest.current.part.track;
    if (!c || !place || !rows) return undefined;
    const beat = beatOf(c, place.at), on = cells(c, [beat, beat]), box = boxUnder(on.cells, beat);
    return box && hits(c, onRow(c.notes, rows.find((r) => r.note === place.pitch)?.note), box, on);
  };

  /** The press decides: if its box has hits the drag clears, and otherwise it paints. It stays on its row, and every box it
   *  passes is done. */
  function paint(e: Press<HTMLElement>, c: Now, beat: number, index: number) {
    const shownNow = cells(c), first = boxUnder(shownNow.cells, beat);
    if (!first || index < 0 || index >= rowCount(c)) return;
    const note = rowOf(index), clearing = hits(c, onRow(c.notes, note), first, shownNow).length > 0;
    if (!clearing && note === undefined) return;
    set({ clip: c.id, ids: new Set(), place: { at: inLoop(first.at, c.loop), pitch: note ?? -1 } }); // the velocity strip shows its row
    const passed = new Set<number>(); // where the boxes start that it has been over
    let last = beat, lowest = beat, highest = beat;
    const work = (to: number, c: Now) => {
      const at = Math.max(c.from, Math.min(c.until - 1e-4, to)), [low, high] = [Math.min(last, at), Math.max(last, at)];
      [lowest, highest] = [Math.min(lowest, at), Math.max(highest, at)];
      const on = cells(c, [lowest, highest]), all = on.cells;
      for (const b of all) if (b.at + b.long > low && b.at <= high) passed.add(b.at);
      last = at;
      const row = onRow(still(c), note), done = all.filter((b) => passed.has(b.at));
      if (clearing) return { lifted: new Set(done.flatMap((b) => hits(c, row, b, on).flatMap((n) => n.id ?? []))), notes: [] };
      const added = new Map<number, Note>(); // one for each place in the loop, however often it's passed
      for (const b of done) if (!hits(c, row, b, on).length) { const n = newHit(b, c.loop, note!, LOUD); if (n.at < c.loop.every) added.set(n.at, n); }
      return { lifted: NONE, notes: [...added.values()] };
    };
    start(e, c, { ids: [], doing: "changed", draft: { clip: c.id, ...work(beat, c) } }, (m, c) => work(under(m).beat, c), (how, d) => {
      const draft = d.draft!;
      if (how === "dropped" || (!draft.lifted.size && !draft.notes.length)) return drop(draft);
      void land(draft, () => (clearing ? act().removeNotes(c.id, [...draft.lifted]) : act().putNotes(c.id, draft.notes)));
    });
  }

  /** Clears the box, or with `add` also puts a hit in one that has none. */
  function switchBox(c: Now, box: Cell, note: number | undefined, add: boolean) {
    const there = hits(c, onRow(c.notes, note), box, cells(c, [box.at, box.at + box.long])), ids = there.flatMap((n) => n.id ?? []);
    if (ids.length) {
      const draft: Draft = { clip: c.id, lifted: new Set(ids), notes: [] };
      shows(draft);
      void land(draft, () => act().removeNotes(c.id, ids));
    } else if (add && !there.length && note !== undefined) {
      const draft: Draft = { clip: c.id, lifted: NONE, notes: [newHit(box, c.loop, note, LOUD)] };
      shows(draft);
      void land(draft, () => act().putNotes(c.id, draft.notes));
    }
  }

  /** The keys on drums. The place is the start of a box in the loop, and the note of a row, or -1 for "Other notes". */
  function drumKey(e: KeyboardEvent, c: Now, name: string) {
    const all = cells(c).cells, { place } = c.sel, rows = latest.current.part.track.rows!;
    const indexOf = (pitch: number) => { const i = rows.findIndex((r) => r.note === pitch); return i < 0 ? rows.length : i; };
    /** The box at the place, in the first repeat that has it. */
    const boxAt = () => {
      return place && boxUnder(all, beatOf(c, place.at));
    };
    const goTo = (box: Cell, index: number) => {
      choose(c.id, [], { at: inLoop(box.at, c.loop), pitch: rowOf(index) ?? -1 });
      const { row } = latest.current.rows(), scroller = latest.current.box.current!, y = index * row;
      if (y < scroller.scrollTop) scroller.scrollTop = y; else if (y + row > scroller.scrollTop + scroller.clientHeight) scroller.scrollTop = y + row - scroller.clientHeight;
      if (c.line instanceof Zooming) c.line.reveal(box.at);
    };
    if (/^[←→↑↓]$/.test(name)) {
      const box = boxAt();
      if (!box) { // the first press only shows where it is
        const playhead = c.at(), from = playhead >= c.from && playhead < c.until && c.line.shows(playhead) ? playhead : Math.max(c.from, c.line.view[0]);
        const first = boxUnder(all, from + 1e-4);
        if (first) goTo(first, place ? indexOf(place.pitch) : 0);
      } else {
        const along = name === "→" ? 1 : name === "←" ? -1 : 0, down = name === "↓" ? 1 : name === "↑" ? -1 : 0;
        goTo(all[all.indexOf(box) + along] ?? box, Math.max(0, Math.min(rowCount(c) - 1, indexOf(place!.pitch) + down)));
      }
    } else if (name === "↩" || name === "⌫") {
      const box = boxAt();
      if (!box) return;
      if (!e.repeat) switchBox(c, box, rowOf(indexOf(place!.pitch)), name === "↩");
    } else if (name === "⌘V") { if (!board.notes) return; if (!e.repeat && !drag.current) paste(c); }
    else if (name === "ESCAPE") {
      if (drag.current) drag.current.stop();
      else if (place) choose(c.id, []);
      else return;
    } else if (name !== "⌘A" && name !== "⌘D" && !/^[⌥⇧]+[←→↑↓]$/.test(name)) return; // those do nothing here
    e.preventDefault();
  }

  function press(e: Press<HTMLElement>) {
    const c = now(), { part } = latest.current;
    if (e.button || e.ctrlKey || drag.current) return; // with Control it's a right-click on a Mac
    if (part.track.rows) {
      const { beat, index } = under(e);
      if (c && beat >= c.from && beat < c.until) paint(e, c, beat, index);
      else if (part.openTrack) outside(e, beat, rowOf(index));
      return;
    }
    const { beat, pitch } = under(e), hit = c && hitAt(c, beat, pitch), id = hit?.note.id;
    presses.current = [presses.current[1], id];
    if (!c || beat < c.from || beat >= c.until) return void (part.openTrack && outside(e, beat, pitch));
    if (e.shiftKey) return around(e, c, beat, pitch, id);
    if (!hit) {
      if (c.sel.ids.size) choose(c.id, []); else add(e, c, beat, pitch);
      return;
    }
    if (id === undefined) return; // it's new, and dawai hasn't answered
    const was = c.sel.ids.has(id), ids = was ? [...c.sel.ids] : [id];
    if (!was) choose(c.id, ids);
    const edge = edgeAt(hit.x, hit.wide), { origin } = hit;
    /** The dragged ones as they are now. The held one is first. */
    const order = [id, ...ids.filter((x) => x !== id)], taken = (c: Now) => { const there = byId(still(c)); return order.flatMap((x) => there.get(x) ?? []); };
    start(e, c, { held: id, ids, doing: edge ? "changed" : "moved" }, (m, c) => {
      const from = taken(c), [held] = from, by = under(m).beat - beat;
      if (held?.id !== id) return undefined;
      const end = origin + held.at + (edge === "end" ? held.long : 0), { timed, step } = grid(c, m.metaKey);
      const to = Math.abs(by * c.line.beat) < STILL ? end : snapTo(timed, end + by, step);
      if (edge) return stretched(from, edge, to - end, c.loop.every);
      const there = moved(from, to - end, under(m).pitch - pitch, c.loop.every);
      return m.altKey ? { copies: there.map(({ id: _, ...n }) => n) } : there;
    }, (how, d) => {
      const c = now(), { draft } = d;
      if (how === "click" && was && c) return choose(c.id, [id]);
      if (how !== "done" || !draft || !c) return drop(draft);
      // Copies that land just where their notes are would only take their place.
      if (draft.notes.some((n) => n.id === undefined)) return same(draft.notes, taken(c)) ? drop(draft) : void copies(c, draft);
      const there = byId(shown(c.clip.notes, c.sel.drafts.filter((x) => x !== draft)));
      const to = draft.notes.filter((n) => there.has(n.id!)); // those that are gone are left out
      if (same(to, to.map((n) => there.get(n.id!)!))) return drop(draft);
      if (edge) put({ long: to.find((n) => n.id === id)?.long ?? all().long });
      void land(draft, () => act().changeNotes(c.id, to.map((n) => ({ id: n.id!, at: n.at, pitch: n.pitch, long: n.long }))));
    });
  }

  /** A box round notes, dragged with Shift from anywhere, in the repeat where it began. What's in it is added to what was
   *  selected. A Shift-click on a note adds it or takes it out. */
  function around(e: Press<HTMLElement>, c: Now, beat: number, pitch: number, on?: string) {
    const before = [...c.sel.ids], origin = beat - inLoop(beat, c.loop);
    if (c.line instanceof Zooming) c.line.held = true;
    const stop = follow(e, { move: (m) => {
      const c = now(), to = under(m);
      if (!c) return;
      const area = { from: Math.min(beat, to.beat), to: Math.max(beat, to.beat), low: Math.min(pitch, to.pitch), high: Math.max(pitch, to.pitch) };
      set({ clip: c.id, box: area, place: undefined, ids: new Set([...before, ...inBox(c.notes, area, origin, c.from, c.until)]) });
    }, over: (how) => {
      boxing.current = undefined;
      if (c.line instanceof Zooming) c.line.held = false;
      if (how === "click") { if (on !== undefined) choose(c.id, before.includes(on) ? before.filter((x) => x !== on) : [...before, on]); }
      else set({ box: undefined, ...(how === "dropped" && { ids: new Set(before) }) });
    } });
    boxing.current = { clip: c.id, stop };
  }

  /** In an open track, outside the clip that's shown: another clip there is shown, and where there's none a click makes
   *  one with this note. */
  function outside(e: Press<HTMLElement>, beat: number, pitch: number | undefined) {
    follow(e, { move: () => {}, over: (how) => {
      if (how !== "click") return;
      const { part } = latest.current, { track, song, inSong: { line }, showClip } = part, there = clipAt(track, beat), c = now();
      if (there) return there.waiting ? undefined : showClip?.(there.from);
      if (c?.sel.ids.size) return choose(c.id, []);
      // On drums it's a hit in the box there, if there are boxes, and the row has a note of its own.
      const room = roomAt(song, track, beat), drums = !!track.rows, step = drums ? boxOf(part.grid) : stepOf(part.grid, line.beat);
      if (!room || pitch === undefined || (drums && (!step || (step !== "bar" && step * line.beat < BOX)))) return;
      const at = Math.max(0, near(snapTo(song, beat, step, true) - room.at)), one = step ? stepLong(song, room.at + at, step) : 0.25;
      const long = Math.min(room.long - at, drums ? Math.min(one, 0.25) : (all().long ?? one));
      if (line instanceof Zooming) line.following = false;
      void Promise.resolve(act().newClip(track.id, room, [{ at, long, pitch, loud: LOUD }])).then((made) => { if (made) latest.current.part.showClip?.(room.at); });
    } });
  }

  /** Puts new notes where a draft has them, and selects them once they're there. */
  async function copies(c: Now, draft: Draft) {
    const made: string[] = [];
    choose(c.id, []);
    await land(draft, async () => void made.push(...((await act().putNotes(c.id, draft.notes)) ?? [])));
    if (made.length) choose(c.id, made);
  }
  /** The same without a drag. */
  function write(c: Now, notes: readonly Note[]) {
    if (!notes.length) return;
    const draft: Draft = { clip: c.id, lifted: NONE, notes };
    shows(draft);
    void copies(c, draft);
  }
  /** Changes notes by key. One after another, so each is worked out from the one before. */
  function change(c: Now, to: readonly Note[]) {
    if (same(to, to.map((n) => c.notes.find((x) => x.id === n.id)!))) return;
    const draft: Draft = { clip: c.id, lifted: new Set(to.map((n) => n.id!)), notes: to };
    const asked: Changed[] = to.map((n) => ({ id: n.id!, at: n.at, pitch: n.pitch, long: n.long }));
    shows(draft);
    void land(draft, () => (changes.current = changes.current.then(() => act().changeNotes(c.id, asked))));
  }

  /** The notes the velocity strip is about: on drums, those of the row the place is on, or of the top one. */
  const onStrip = (c: Now, notes: readonly Note[]) => {
    const rows = latest.current.part.track.rows, place = c.sel.place;
    return rows ? onRow(notes, place ? rows.find((r) => r.note === place.pitch)?.note : rows[0]?.note) : notes;
  };

  /** A press in the velocity strip. A selected note's bar moves all that are selected by as much. Another one's, with a
   *  selection, moves only that one. Without, dragging across paints every bar it passes. */
  function louder(e: Press<HTMLElement>) {
    const c = now();
    if (!c || e.button || e.ctrlKey || drag.current) return;
    const { left, top } = e.currentTarget.getBoundingClientRect(), loud = (m: { clientY: number }) => loudAt(m.clientY - top);
    /** The bars on screen, and where. */
    const bars = (c: Now) => {
      const there = barsOf(onStrip(c, still(c)).filter((n) => n.id !== undefined), c.sel.ids);
      return repeatsIn(c.loop, c.line.view).flatMap((origin) => there.flatMap((n) => (origin + n.at >= c.from && origin + n.at < c.until ? [{ n, x: c.line.x(origin + n.at) }] : [])));
    };
    let last = e.clientX - left;
    const on = bars(c).filter((b) => Math.abs(b.x - last) <= 4).sort((a, b) => Math.abs(a.x - last) - Math.abs(b.x - last))[0]?.n;
    const together = !!on && c.sel.ids.has(on.id!), alone = !!on && !together && c.sel.ids.size > 0;
    const to = new Map<string, number>();
    const work = (m: { clientX: number; clientY: number }, c: Now) => {
      const x = m.clientX - left;
      if (together) for (const n of onStrip(c, still(c))) { if (c.sel.ids.has(n.id!)) to.set(n.id!, Math.max(1 / 127, Math.min(1, n.loud + loud(m) - on!.loud))); }
      else if (alone) to.set(on!.id!, loud(m));
      else for (const b of bars(c)) if (b.x >= Math.min(last, x) - 3 && b.x <= Math.max(last, x) + 3) to.set(b.n.id!, loud(m));
      last = x;
      const notes = still(c).flatMap((n) => (to.has(n.id!) ? [{ ...n, loud: to.get(n.id!)! }] : []));
      return { lifted: new Set(notes.map((n) => n.id!)), notes };
    };
    start(e, c, { ids: [], doing: "changed", draft: { clip: c.id, ...work(e, c) } }, work, (how, d) => {
      const draft = d.draft!, now_ = now();
      const changed = how !== "dropped" && now_ && draft.notes.some((n) => now_.clip.notes.some((x) => x.id === n.id && Math.round(x.loud * 127) !== Math.round(n.loud * 127)));
      if (!changed) return drop(draft);
      louden(c, draft);
    });
  }
  /** One after another, as with the keys: a change back would otherwise look like none, while the one before has no answer. */
  const louden = (c: Now, draft: Draft) => void land(draft, () => (changes.current = changes.current.then(() => act().loudNotes(c.id, draft.notes.map((n) => ({ id: n.id!, loud: n.loud }))))));

  /** The notes whose velocity ↑ and ↓ change on the strip, and ⌘↑ and ⌘↓ on the grid: the selected ones, or the one at
   *  the place. On drums, the hits of the box at the place. */
  const toLouden = (c: Now) => {
    if (latest.current.part.track.rows) return (hitsHere() ?? []).filter((n) => n.id !== undefined);
    const chosen = mine(c), { place } = c.sel, there = !chosen.length && place ? noteAt(c.notes, place.at, place.pitch) : undefined;
    return there?.id === undefined ? chosen : [there];
  };
  function loudKey(e: KeyboardEvent): void {
    const name = keyName(e), way = name.endsWith("↑") ? 1 : name.endsWith("↓") ? -1 : 0, c = now();
    if (!way || !c || !/^⇧?⌘?[↑↓]$/.test(name)) return key(e); // the other keys work here as they do on the notes
    e.preventDefault();
    const notes = toLouden(c).map((n) => ({ ...n, loud: Math.max(1, Math.min(127, Math.round(n.loud * 127) + way * (e.shiftKey ? 1 : 10))) / 127 }));
    if (!notes.length || drag.current || (e.repeat && asking.current)) return;
    const draft: Draft = { clip: c.id, lifted: new Set(notes.map((n) => n.id!)), notes };
    shows(draft);
    louden(c, draft);
  }
  /** What the strip says it's at: the first of those, or nothing. */
  const loudness = () => { const c = now(), [first] = c ? toLouden(c) : []; return first ? Math.round(first.loud * 127) : 0; };

  /* ---- Cut, copy and paste ---- */

  const copy = (c: Now) => {
    const chosen = mine(c);
    if (chosen.length) board.notes = copiedTo(chosen, 0, Infinity);
  };
  /** At the place, or where the playhead is in the clip, or at its start. */
  function paste(c: Now) {
    const copied = board.notes, { rows } = latest.current.part.track;
    if (!copied) return;
    const playhead = c.at(), { place } = c.sel, at = place && place.at < c.loop.every ? place.at : (playhead >= c.from && playhead < c.until ? Math.max(0, lineBy(c, inLoop(playhead, c.loop))) % c.loop.every : 0);
    const all = pastedAt(copied, at, c.loop.every);
    if (!all.length) return void act().putNotes(c.id, [], copied.length); // it only says so
    // The place goes to after them, so the next goes there.
    const [, end] = spanOf(copied)!, after = near(at + end), pitch = c.sel.place?.pitch ?? (rows && !rows.some((r) => r.note === all[0]!.pitch) ? -1 : all[0]!.pitch);
    set({ clip: c.id, ids: new Set(), place: { at: after < c.loop.every ? after : at, pitch } });
    const draft: Draft = { clip: c.id, lifted: NONE, notes: all };
    shows(draft);
    const made: string[] = [];
    void land(draft, async () => void made.push(...((await act().putNotes(c.id, all, copied.length)) ?? []))).then(() => {
      if (made.length && !rows) set({ clip: c.id, ids: new Set(made) });
    });
  }

  function remove(c: Now, ids: readonly string[]) {
    if (line instanceof Zooming) line.following = false;
    void act().removeNotes(c.id, ids);
  }
  /** Removes the note, if the first of the two presses was on it already. */
  function twice(_: MouseEvent) {
    const c = now(), [first, second] = presses.current;
    if (!c || latest.current.part.track.rows || first === undefined || first !== second) return;
    choose(c.id, [...c.sel.ids].filter((x) => x !== first));
    remove(c, [first]);
  }

  /** The selected notes, as they're shown. */
  const mine = (c: Now) => c.notes.filter((n) => n.id !== undefined && c.sel.ids.has(n.id));
  /** Where the loop's first beat is on the line. */
  const origin = (c: Now) => c.from - c.into;
  /** The nearest line of the Grid to a beat in the loop, or with `way` the next one that way. */
  const lineBy = (c: Now, at: number, way?: 1 | -1) => {
    const { timed, step } = grid(c, false), on = origin(c) + at;
    return near((way ? nextLine(timed, on, step, way) : snapTo(timed, on, step, true)) - origin(c));
  };
  const oneStep = (c: Now, at: number) => { const { timed, step } = grid(c, false); return step ? stepLong(timed, origin(c) + at, step) : 0.25; };
  /** Where the keys go on from. */
  const keysFrom = (c: Now): Spot => {
    if (c.sel.place && c.sel.place.at < c.loop.every) return c.sel.place; // the loop may be shorter now
    const [first] = mine(c).toSorted((a, b) => a.at - b.at || b.pitch - a.pitch);
    if (first) return { at: first.at, pitch: first.pitch };
    const { high, row, top } = latest.current.rows(), middle = high - Math.floor((top + (box.current?.clientHeight ?? 0) / 2) / row);
    const playhead = c.at(), beat = playhead >= c.from && playhead < c.until && c.line.shows(playhead) ? playhead : Math.max(c.from, c.line.view[0]);
    return { at: Math.max(0, lineBy(c, inLoop(beat, c.loop))) % c.loop.every, pitch: Math.max(0, Math.min(127, middle)) };
  };
  /** The place can be seen. */
  const show = (c: Now, { at, pitch }: Spot) => {
    const { high, row } = latest.current.rows(), e = box.current!, y = (high - pitch) * row;
    if (y < e.scrollTop) e.scrollTop = y; else if (y + row > e.scrollTop + e.clientHeight) e.scrollTop = y + row - e.clientHeight;
    if (c.line instanceof Zooming) c.line.reveal(Math.max(c.from, origin(c) + at));
  };
  /** The place goes there, and the note under it is selected. */
  const goTo = (c: Now, to: Spot, keep: boolean) => {
    const there = noteAt(c.notes, to.at, to.pitch)?.id, ids = keep ? [...c.sel.ids] : [];
    choose(c.id, there === undefined ? ids : [...ids, there], to);
    show(c, to);
  };
  const arrow = (c: Now, name: string) => {
    const [, mod, way] = /^([⌥⇧⌘]*)([←→↑↓])$/.exec(name)!, along = way === "←" || way === "→" ? (way === "→" ? 1 : -1) : 0, up = way === "↑" ? 1 : way === "↓" ? -1 : 0;
    const chosen = mine(c), from = keysFrom(c);
    if (mod === "⌥" && chosen.length) {
      const [first] = chosen.toSorted((a, b) => a.at - b.at), to = moved(chosen, along ? lineBy(c, first!.at, along) - first!.at : 0, up, c.loop.every);
      const was = chosen.find((n) => n.pitch === from.pitch && Math.abs(n.at - from.at) < 1e-4), now = was && to.find((n) => n.id === was.id);
      change(c, to);
      if (now && c.sel.place) set({ place: { at: now.at, pitch: now.pitch } });
      show(c, now ?? to[0]!);
    } else if (mod === "⌥⇧" && along && chosen.length) {
      const [first] = chosen;
      change(c, stretched(chosen, "end", along * oneStep(c, first!.at + first!.long), c.loop.every));
    } else if (mod === "⌘" && along) { // to the next edge of a note on this row
      const edges = c.notes.filter((n) => n.pitch === from.pitch).flatMap((n) => [n.at, n.at + n.long]).filter((x) => x < c.loop.every - 1e-4 && (x - from.at) * along > 1e-4);
      if (edges.length) goTo(c, { ...from, at: along > 0 ? Math.min(...edges) : Math.max(...edges) }, false);
    } else if (mod === "" || mod === "⇧") {
      if (!c.sel.place && !chosen.length) return goTo(c, from, false); // the first press only shows where it is
      const at = along ? lineBy(c, from.at, along) : from.at;
      goTo(c, { at: at >= 0 && at < c.loop.every - 1e-4 ? at : from.at, pitch: Math.max(0, Math.min(127, from.pitch + up)) }, mod === "⇧");
    }
  };
  const addAt = (c: Now) => {
    const place = keysFrom(c), there = noteAt(c.notes, place.at, place.pitch);
    if (there) return choose(c.id, there.id === undefined ? [] : [there.id], place);
    const long = Math.min(c.loop.every - place.at, c.sel.long ?? oneStep(c, place.at)), draft: Draft = { clip: c.id, lifted: NONE, notes: [{ at: place.at, long, pitch: place.pitch, loud: LOUD }] };
    set({ clip: c.id, ids: new Set(), place, long });
    shows(draft);
    void land(draft, () => act().putNotes(c.id, draft.notes));
  };
  const duplicate = (c: Now) => {
    const chosen = mine(c), span = spanOf(chosen);
    if (span) write(c, copiedTo(chosen, near(span[0] + Math.max(oneStep(c, span[0]), span[1] - span[0])), c.loop.every));
  };
  const erase = (c: Now) => {
    const there = c.notes.filter((n) => n.id !== undefined), { place } = c.sel, chosen = mine(c), under = !chosen.length && place ? noteAt(there, place.at, place.pitch) : undefined;
    const gone = under ? [under] : chosen, [first] = gone.toSorted((a, b) => a.at - b.at || b.pitch - a.pitch);
    if (!first) return false;
    choose(c.id, [], { at: first.at, pitch: first.pitch }); // the place is where it was
    remove(c, gone.map((n) => n.id!));
    return true;
  };
  function key(e: KeyboardEvent): void {
    const c = now(), name = keyName(e);
    if (!c) return;
    if (/^⇧?⌘[↑↓]$/.test(name)) return loudKey(e);
    if (latest.current.part.track.rows) return drumKey(e, c, name);
    const once = (does: () => unknown) => { if (!e.repeat && !drag.current) does(); };
    if (/^[⌥⇧]*[←→↑↓]$|^⌘[←→]$/.test(name)) {
      // A key that's held down goes on from the draft, and doesn't ask again while a request has no answer.
      if (!drag.current && (!name.startsWith("⌥") || !e.repeat || !asking.current)) arrow(c, name);
    } else if (name === "⌘A") choose(c.id, c.notes.flatMap((n) => n.id ?? []));
    else if (name === "⌫") { if (!c.sel.ids.size && !c.sel.place) return; once(() => erase(c)); }
    else if (name === "↩") once(() => addAt(c));
    else if (name === "⌘D") { if (!mine(c).length) return; once(() => duplicate(c)); }
    else if (name === "⌘C") { if (!mine(c).length) return; once(() => copy(c)); }
    else if (name === "⌘X") { if (!mine(c).length) return; once(() => { copy(c); erase(c); }); }
    else if (name === "⌘V") { if (!board.notes) return; once(() => paste(c)); }
    else if (name === "ESCAPE") {
      if (drag.current) drag.current.stop();
      else if (c.sel.ids.size || c.sel.place) choose(c.id, []);
      else return;
    } else return;
    e.preventDefault();
  }

  /** The pointer says where an edge can be taken. */
  function point(e: Press<HTMLElement>) {
    const c = now();
    if (drag.current || !c) return;
    if (latest.current.part.track.rows) return void (e.currentTarget.title = cells(c).why ?? "");
    const { beat, pitch } = under(e), hit = hitAt(c, beat, pitch);
    e.currentTarget.style.cursor = hit?.note.id !== undefined && edgeAt(hit.x, hit.wide) ? "ew-resize" : "";
  }

  /** The drag ends because its clip isn't shown any more. If someone removed it, that's said. */
  const lost = () => {
    const d = drag.current;
    if (!d) return;
    d.stop();
    if (d.moved) act().lostClip(d.clip, d.name, d.doing);
  };
  // The song may have changed. Other notes coming and going end neither the drag nor the selection.
  useLayoutEffect(() => {
    const d = drag.current, c = now();
    if (boxing.current && boxing.current.clip !== c?.id) boxing.current.stop();
    if (d && d.clip !== c?.id) return lost();
    if (!c) return;
    const there = new Set(c.clip.notes.map((n) => n.id));
    if (all().clip === c.id && [...all().ids].some((x) => !there.has(x))) set({ ids: new Set([...all().ids].filter((x) => there.has(x))) });
    if (d?.held !== undefined && !there.has(d.held)) d.stop();
    else d?.again();
  }, [id, clip?.notes]);
  useEffect(() => {
    const again = () => drag.current?.again(), e = box.current, off = line?.watch(again);
    e?.addEventListener("scroll", again);
    return () => { off?.(); e?.removeEventListener("scroll", again); };
  }, [line]);
  useEffect(() => () => { boxing.current?.stop(); lost(); if (all().drafts.length) put({ drafts: [] }); }, []);

  return { press, twice, key, point, louder, loudKey, loudness, hitsHere };
}
