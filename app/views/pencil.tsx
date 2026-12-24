// Pressing, dragging and the keys of the note editor: selecting, adding, moving, lengthening and removing notes.
//
// While something is dragged, the window shows a draft and asks for nothing. Letting go asks once. The draft stays until the
// answer, as in Song.
import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent, type PointerEvent as Press, type RefObject } from "react";
import { keyName, type Note } from "../look/index.ts";
import { follow } from "./drag.ts";
import { stepOf } from "./grid.tsx";
import { NAME, SHORTEST, chosenIn, edgeAt, inLoop, kept, moved, noteAt, ownBars, reached, same, shown, stretched, type Chosen, type Draft, type Loop, type Spot } from "./notes.ts";
import type { TabPart } from "./slot.ts";
import { near, snapTo, stepLong } from "./snap.ts";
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
    try { await what(); } finally { drop(draft); }
  };

  /** The beat and the pitch under the pointer. */
  const under = (m: { clientX: number; clientY: number }) => {
    const { area, rows } = latest.current, { left, top } = area.current!.getBoundingClientRect(), { high, row, top: scrolled } = rows();
    const beat = latest.current.part.inClip!.line.beatAt(m.clientX - left);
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
  function start(e: Press<HTMLElement>, c: Now, d: Pick<Dragged, "held" | "ids" | "doing" | "draft">, work: (m: PointerEvent, c: Now) => readonly Note[] | undefined, over: (how: "done" | "dropped" | "click", d: Dragged) => void) {
    let last: PointerEvent | undefined;
    const lifted = d.draft?.lifted ?? new Set(d.ids);
    const move = (m: PointerEvent) => {
      const c = now(), dragged = drag.current;
      if (!dragged) return;
      last = m;
      dragged.moved = true;
      const notes = c && work(m, c);
      if (!notes) return;
      const draft: Draft = { clip: dragged.clip, lifted, notes };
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
    const c = now();
    if (!c || e.button || e.ctrlKey || drag.current) return; // with Control it's a right-click on a Mac
    const { beat, pitch } = under(e), hit = hitAt(c, beat, pitch), id = hit?.note.id;
    presses.current = [presses.current[1], id];
    if (beat < c.from || beat >= c.until) return;
    if (!hit) {
      if (c.sel.ids.size) choose(c.id, []); else if (!e.shiftKey) add(e, c, beat, pitch);
      return;
    }
    if (id === undefined) return; // it's new, and dawai hasn't answered
    const { shiftKey } = e, was = c.sel.ids.has(id), ids = was ? [...c.sel.ids] : shiftKey ? [...c.sel.ids, id] : [id];
    if (!was) choose(c.id, ids);
    const edge = shiftKey ? undefined : edgeAt(hit.x, hit.wide), { origin } = hit;
    /** The dragged ones as they are now. The held one is first. */
    const order = [id, ...ids.filter((x) => x !== id)], taken = (c: Now) => { const there = byId(still(c)); return order.flatMap((x) => there.get(x) ?? []); };
    start(e, c, { held: id, ids, doing: edge ? "changed" : "moved" }, (m, c) => {
      const from = taken(c), [held] = from, by = under(m).beat - beat;
      if (held?.id !== id) return undefined;
      const end = origin + held.at + (edge === "end" ? held.long : 0), { timed, step } = grid(c, m.metaKey);
      const to = Math.abs(by * c.line.beat) < STILL ? end : snapTo(timed, end + by, step);
      return edge ? stretched(from, edge, to - end, c.loop.every) : moved(from, to - end, under(m).pitch - pitch, c.loop.every);
    }, (how, d) => {
      const c = now(), { draft } = d;
      if (how === "click" && was && c) return choose(c.id, shiftKey ? [...c.sel.ids].filter((x) => x !== id) : [id]);
      if (how !== "done" || !draft || !c) return drop(draft);
      const there = byId(shown(c.clip.notes, c.sel.drafts.filter((x) => x !== draft)));
      const to = draft.notes.filter((n) => there.has(n.id!)); // those that are gone are left out
      if (same(to, to.map((n) => there.get(n.id!)!))) return drop(draft);
      if (edge) put({ long: to.find((n) => n.id === id)?.long ?? all().long });
      void land(draft, () => act().changeNotes(c.id, to.map((n) => ({ id: n.id!, at: n.at, pitch: n.pitch, long: n.long }))));
    });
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

  function key(e: KeyboardEvent) {
    const c = now(), name = keyName(e);
    if (!c) return;
    const there = c.notes.filter((n) => n.id !== undefined);
    if (name === "⌘A") choose(c.id, there.map((n) => n.id!));
    else if (name === "⌫") {
      if (drag.current || e.repeat) return;
      const { ids, place } = c.sel, mine = there.filter((n) => ids.has(n.id!)), at = !mine.length && place ? noteAt(there, place.at, place.pitch) : undefined;
      const gone = at ? [at] : mine, [first] = gone.toSorted((a, b) => a.at - b.at || b.pitch - a.pitch);
      if (!first) return;
      choose(c.id, [], { at: first.at, pitch: first.pitch }); // the place is where it was
      remove(c, gone.map((n) => n.id!));
    } else if (name === "ESCAPE") {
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
  useEffect(() => () => { lost(); if (all().drafts.length) put({ drafts: [] }); }, []);

  return { press, twice, key, point };
}
