// Pressing, dragging and the keys of the note editor: selecting, adding, moving, lengthening and removing notes.
//
// While something is dragged, the window shows a draft and asks for nothing. Letting go asks once. The draft stays until the
// answer, as in Song.
import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent, type PointerEvent as Press, type RefObject } from "react";
import { keyName, type Note } from "../look/index.ts";
import { follow } from "./drag.ts";
import { stepOf } from "./grid.tsx";
import { NAME, SHORTEST, chosenIn, copiedTo, edgeAt, inBox, inLoop, kept, moved, noteAt, ownBars, reached, same, shown, spanOf, stretched, type Changed, type Chosen, type Draft, type Loop, type Spot } from "./notes.ts";
import { clipAt, roomAt } from "./picked.ts";
import type { TabPart } from "./slot.ts";
import { near, nextLine, snapTo, stepLong } from "./snap.ts";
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
  /** The clip that's shown, as it is now. Drums have none of this yet. */
  const now = () => {
    const { part } = latest.current, c = part.inClip;
    if (!c || part.track.rows) return undefined;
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
    return { beat, pitch: Math.max(0, Math.min(127, high - Math.floor((m.clientY - top + scrolled) / row))) };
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
  function start(e: Press<HTMLElement>, c: Now, d: Pick<Dragged, "held" | "ids" | "doing" | "draft">, work: (m: PointerEvent, c: Now) => readonly Note[] | { copies: readonly Note[] } | undefined, over: (how: "done" | "dropped" | "click", d: Dragged) => void) {
    let last: PointerEvent | undefined;
    const lifted = d.draft?.lifted ?? new Set(d.ids);
    const move = (m: PointerEvent) => {
      const c = now(), dragged = drag.current;
      if (!dragged) return;
      last = m;
      dragged.moved = true;
      const notes = c && work(m, c);
      if (!notes) return;
      const draft: Draft = "copies" in notes ? { clip: dragged.clip, lifted: NONE, notes: notes.copies } : { clip: dragged.clip, lifted, notes };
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

  function press(e: Press<HTMLElement>) {
    const c = now(), { part } = latest.current;
    if (e.button || e.ctrlKey || drag.current || part.track.rows) return; // with Control it's a right-click on a Mac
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
  function outside(e: Press<HTMLElement>, beat: number, pitch: number) {
    follow(e, { move: () => {}, over: (how) => {
      if (how !== "click") return;
      const { part } = latest.current, { track, song, inSong: { line }, showClip } = part, there = clipAt(track, beat), c = now();
      if (there) return there.waiting ? undefined : showClip?.(there.from);
      if (c?.sel.ids.size) return choose(c.id, []);
      const room = roomAt(song, track, beat), step = stepOf(part.grid, line.beat);
      if (!room) return;
      const at = Math.max(0, near(snapTo(song, beat, step, true) - room.at)), long = Math.min(room.long - at, all().long ?? (step ? stepLong(song, room.at + at, step) : 0.25));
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

  function remove(c: Now, ids: readonly string[]) {
    if (line instanceof Zooming) line.following = false;
    void act().removeNotes(c.id, ids);
  }
  /** Removes the note, if the first of the two presses was on it already. */
  function twice(_: MouseEvent) {
    const c = now(), [first, second] = presses.current;
    if (!c || first === undefined || first !== second) return;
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
  function key(e: KeyboardEvent) {
    const c = now(), name = keyName(e);
    if (!c) return;
    const once = (does: () => unknown) => { if (!e.repeat && !drag.current) does(); };
    if (/^[⌥⇧]*[←→↑↓]$|^⌘[←→]$/.test(name)) {
      // A key that's held down goes on from the draft, and doesn't ask again while a request has no answer.
      if (!drag.current && (!name.startsWith("⌥") || !e.repeat || !asking.current)) arrow(c, name);
    } else if (name === "⌘A") choose(c.id, c.notes.flatMap((n) => n.id ?? []));
    else if (name === "⌫") { if (!c.sel.ids.size && !c.sel.place) return; once(() => erase(c)); }
    else if (name === "↩") once(() => addAt(c));
    else if (name === "⌘D") { if (!mine(c).length) return; once(() => duplicate(c)); }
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

  return { press, twice, key, point };
}
