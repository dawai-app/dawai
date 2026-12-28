// The named parts of a song, in a row of their own over the bar numbers. Each lasts until the next one starts. A click here
// chooses a place and never jumps: "Go to" in its menu does. The ruler's canvas is over this one, so the playhead crosses the names.
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent as Key, type MouseEvent, type PointerEvent as Press, type RefObject } from "react";
import { Drawing, Rename, colours, drawPlace, drawSelected, letters, useMenu, type Area, type MenuItem } from "../look/index.ts";
import { barAt, startOf } from "./bars.ts";
import { follow } from "./drag.ts";
import { bandOf, nearestLine } from "./loop.ts";
import { closes, notYet, type Act, type Song } from "./model.ts";
import type { Picked } from "./picked.ts";
import { useSeen, type Timeline } from "./timeline.ts";

type Section = Song["sections"][number];
/** What's chosen: the bar that starts at `at`, or the section with that `id`. */
interface Place { at: number; id?: string }
interface Draft { id: string; at: number }
/** Where a name was drawn, in pixels from the left. */
interface Drawn { id: string; edge: number; from: number; to: number }
/** The name field: for a section there is, or for one that starts `at` and isn't in the song yet. `was`: its name when it opened. */
type Naming = { id: string; at: number; was: string } | { id?: undefined; at: number; was: "" };

const EDGE = 6; // pixels on each side of a start that take it
const ANSWER = 500; // milliseconds until a section that was moved isn't shown there any more, if dawai says nothing
const EMPTY = "Double-click to add a section";

/** In order, with the one that's being dragged where it is now. */
const inOrder = (sections: readonly Section[], draft?: Draft) => (draft ? sections.map((s) => (s.id === draft.id ? { ...s, at: draft.at } : s)).sort((a, b) => a.at - b.at) : sections);
/** The one that starts in this bar. Of two in one place, the later one, which is the one that shows. */
const starting = (song: Song, bar: number) => song.sections.findLast((s) => barAt(song, s.at) === bar);

/** `names`: where the words were drawn, for the ruler, whose playhead passes behind them. */
export function Sections({ song, now, act, line, picked, names }: { song: Song; now: { beat: () => number }; act: Act; line: Timeline; picked: Picked; names: RefObject<Area[]> }) {
  const [place, setPlace] = useState<Place>(), [focused, setFocused] = useState(false), [naming, setNaming] = useState<Naming>();
  const row = useRef<HTMLDivElement>(null), drawn = useRef<Drawn[]>([]), draft = useRef<Draft>(undefined), stop = useRef<() => void>(undefined), dragged = useRef(false);
  const latest = useRef({ song, act });
  latest.current = { song, act };
  const find = (id?: string) => (id === undefined ? undefined : latest.current.song.sections.find((s) => s.id === id));

  useLayoutEffect(() => {
    if (!stop.current) draft.current = undefined; // dawai has said what became of it
    else if (!find(draft.current?.id)) stop.current(); // someone removed what's being dragged
    if (naming?.id !== undefined && !find(naming.id)) setNaming(undefined);
  }, [song.sections]);
  useEffect(() => () => stop.current?.(), []);

  /** Where the keyboard is: what was chosen, or else the playhead's bar. */
  const here = (): Place => {
    const chosen = find(place?.id);
    if (chosen) return { at: startOf(song, barAt(song, chosen.at)), id: chosen.id };
    const at = startOf(song, barAt(song, Math.max(0, place?.at ?? now.beat())));
    return { at, id: starting(song, barAt(song, at))?.id };
  };
  const choose = (at: number, id = starting(song, barAt(song, at))?.id) => setPlace({ at, id });
  const chooseBar = (bar: number) => {
    const at = startOf(song, Math.max(1, Math.min(line.last, bar)));
    choose(at);
    line.reveal(at);
  };
  /** The section whose name is that many pixels from the left. */
  const named = (x: number) => find(drawn.current.findLast((d) => x >= d.from && x < d.to)?.id);
  const xOf = (e: { clientX: number }) => e.clientX - row.current!.getBoundingClientRect().left;
  const barUnder = (x: number) => Math.max(1, Math.min(line.last, barAt(song, Math.max(0, line.beatAt(x)))));

  const rename = (s: Section) => {
    choose(startOf(song, barAt(song, s.at)), s.id);
    setNaming({ id: s.id, at: s.at, was: s.name });
  };
  /** Renames that one, or the one that starts in this bar. With neither, a new one starts here. */
  const open = (bar: number, on?: Section) => {
    const s = on ?? starting(song, bar);
    if (s) return rename(s);
    const at = startOf(song, bar);
    choose(at);
    setNaming({ at, was: "" });
  };
  const keep = (field: Naming, name?: string) => {
    const { act } = latest.current;
    let said: ReturnType<Act["renameSection"]> = undefined;
    // One that someone removed meanwhile is left alone, and so is a name nothing was typed over: an agent's stays.
    if (name !== undefined && field.id === undefined) said = act.addSection(field.at, name);
    else if (name !== undefined && name !== field.was && find(field.id)) said = act.renameSection(field.id!, name);
    return closes(said, () => setNaming(undefined));
  };

  const move = (s: Section, way: 1 | -1) => {
    const bar = barAt(song, s.at), own = startOf(song, bar), to = startOf(song, way < 0 && s.at > own + 0.001 ? bar : bar + way);
    if (to === s.at || (way > 0 && bar + 1 > line.last)) return;
    act.moveSection(s.id, to);
    line.reveal(to);
  };

  function press(e: Press<HTMLDivElement>) {
    dragged.current = false;
    if (e.button || e.ctrlKey || stop.current) return;
    const x = xOf(e), s = named(x) ?? find(drawn.current.findLast((d) => Math.abs(x - d.edge) <= EDGE)?.id);
    if (!s) return;
    const beats = line.beat;
    stop.current = follow(e.nativeEvent, {
      sideways: true,
      move: (m) => {
        const { song } = latest.current, to = startOf(song, Math.min(line.last, nearestLine(song, s.at + (m.clientX - e.clientX) / beats)));
        dragged.current = true;
        draft.current = { id: s.id, at: to };
      },
      over: (how) => {
        stop.current = undefined;
        const made = draft.current;
        if (how !== "done" || !made || made.at === s.at || !find(s.id)) return void (draft.current = undefined);
        latest.current.act.moveSection(made.id, made.at);
        setTimeout(() => { if (draft.current === made) draft.current = undefined; }, ANSWER);
      },
    });
  }

  /** That section's bars on every track, as a drag over them would, and the keyboard with them. */
  const selectBars = (s: Section) => {
    const band = bandOf(song, s.bar + 1, s.bar + s.bars), tracks = song.tracks.map((t) => t.id), first = tracks[0]!;
    picked.chooseBars({ tracks, ...band }, { track: first, at: band.from });
    const lane = row.current!.closest(".song")!.querySelector<HTMLElement>(`[data-lane="${CSS.escape(first)}"]`);
    lane?.focus({ preventScroll: true });
    lane?.scrollIntoView({ block: "nearest" });
    line.reveal(band.from);
  };

  /** That section's bars go from every track, the name too, and all that's after them moves up. */
  const removeBars = async (s: Section) => {
    const { from, to } = bandOf(song, s.bar + 1, s.bar + s.bars);
    line.following = false; // it's an edit
    if (await latest.current.act.removeBars(from, to)) picked.choose([]);
  };

  const goTo = (s: Section) => {
    const to = startOf(song, s.bar + 1);
    act.seek(to);
    line.reveal(to);
  };

  const chosen = find(place?.id);
  // The one whose band that bar is in: its menu goes to it from anywhere on the band, not only from its name.
  const under = chosen ?? song.sections.findLast((s) => s.bar < barAt(song, Math.max(0, place?.at ?? now.beat())));
  const go: MenuItem[] = under ? [{ name: `Go to “${under.name}”`, cannot: notYet(act, "seek"), onPress: () => goTo(under) }] : [];
  const items: MenuItem[] | undefined = chosen
    ? [...go, { name: "Rename", keys: "⌘R", onPress: () => rename(chosen) }, { name: "Select its bars", keys: "⌘A", disabled: !chosen.bars, onPress: () => selectBars(chosen) }, { name: "Remove", keys: "⌫", onPress: () => act.removeSection(chosen.id) }, { name: "Remove with its bars", disabled: !chosen.bars, onPress: () => void removeBars(chosen) }]
    : [...go, { name: "Name a section here", onPress: () => open(barAt(song, here().at)) }];
  const { props, menu } = useMenu("Sections", items);

  function keys(e: Key<HTMLDivElement>) {
    const at = here(), bar = barAt(song, at.at), s = find(at.id), way = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
    if (e.altKey) { if (!way || e.shiftKey || !s) return; move(s, way); }
    else if (e.metaKey || e.ctrlKey) {
      if (!way) return;
      const next = way > 0 ? song.sections.find((x) => barAt(song, x.at) > bar) : song.sections.findLast((x) => barAt(song, x.at) < bar);
      if (next) chooseBar(barAt(song, next.at));
    } else if (way) chooseBar(place ? bar + way : bar);
    else if (e.key === "Enter") { if (!e.repeat) open(bar, s); }
    else if ((e.key === "Delete" || e.key === "Backspace") && s) { if (!e.repeat) act.removeSection(s.id); }
    else if (e.key === "Escape" && place) setPlace(undefined);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  const at = focused || naming ? here() : undefined, shown = at && find(at.id);
  const spoken = !song.sections.length ? EMPTY : `Bar ${barAt(song, at?.at ?? now.beat())}${shown ? `, ${shown.name}` : ""}`;
  const fieldAt = useSeen(line, () => (naming ? Math.max(0, Math.min(line.wide - 140, line.x(find(naming.id)?.at ?? naming.at))) : 0));
  return (<>
    <div className="sections-drawn">
      <Drawing moves={() => [draft.current, ...line.moves()]} draw={(c, w, h) => { const words: Area[] = []; drawn.current = drawSections(c, w, h, song, line, inOrder(song.sections, draft.current), words, at); names.current = words; }} />
    </div>
    <div ref={row} className="sections-row" role="slider" tabIndex={0} aria-label="Sections" aria-valuemin={1} aria-valuemax={line.last} aria-valuenow={barAt(song, at?.at ?? now.beat())} aria-valuetext={spoken}
      onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} onPointerDown={press}
      onPointerMove={(e) => { const x = xOf(e); e.currentTarget.style.cursor = stop.current || drawn.current.some((d) => Math.abs(x - d.edge) <= EDGE) ? "ew-resize" : ""; }}
      onClick={(e) => {
        if (dragged.current) return;
        const x = xOf(e), s = named(x), bar = barUnder(x);
        choose(startOf(song, s ? barAt(song, s.at) : bar), s?.id);
      }}
      onDoubleClick={(e) => { const x = xOf(e); if (!dragged.current) open(barUnder(x), named(x)); }}
      {...props}
      onContextMenu={props && ((e: MouseEvent<HTMLElement>) => { const x = xOf(e), s = named(x); choose(startOf(song, s ? barAt(song, s.at) : barUnder(x)), s?.id); e.currentTarget.focus(); props.onContextMenu(e); })}
      onKeyDown={keys} />
    {naming && <div className="section-name" style={{ left: fieldAt }}>
      <Rename key={naming.id ?? `new ${naming.at}`} label={naming.id === undefined ? "Name of the new section" : "Name of section"} name={naming.was} onDone={(name) => keep(naming, name)} />
    </div>}
    {menu}
  </>);
}

/** Each from its start to the next one's, and the last to the end of the song, or past it when it starts there. `at`: the place. */
function drawSections(c: CanvasRenderingContext2D, w: number, h: number, song: Song, line: Timeline, sections: readonly Section[], words: Area[], at?: Place): Drawn[] {
  const end = startOf(song, song.bars + 1), drawn: Drawn[] = [];
  c.font = `${letters.strong} 12px ${letters.font}`;
  if (!sections.length) {
    c.fillStyle = colours.dim;
    c.fillText(EMPTY, 6, 16);
    words.push({ x: 6, y: 4, w: c.measureText(EMPTY).width, h: 16 });
  }
  sections.forEach((s, i) => {
    const until = sections[i + 1]?.at ?? (s.at < end ? end : line.end), l = line.x(s.at), r = line.x(until);
    if (until <= s.at || r <= 0 || l >= w) return;
    c.fillStyle = i % 2 ? colours.raised : colours.lifted;
    c.fillRect(l, 0, r - l - 1, h);
    // It starts out of view: its name waits at the edge.
    const from = Math.max(0, l), name = fitted(c, s.name, r - from - 10);
    c.fillStyle = colours.ink;
    if (name) {
      c.fillText(name, from + 6, 16);
      words.push({ x: from + 6, y: 4, w: c.measureText(name).width, h: 16 });
    }
    drawn.push({ id: s.id, edge: l, from, to: name ? Math.min(r, from + 10 + c.measureText(name).width) : from });
    if (at?.id === s.id) drawSelected(c, { x: l, y: 0, w: Math.max(4, r - l - 1), h });
  });
  if (at && at.id === undefined) {
    const l = line.x(at.at);
    drawPlace(c, { x: l + 3, y: 3, w: Math.max(6, line.x(startOf(song, barAt(song, at.at) + 1)) - l - 6), h: h - 6 });
  }
  return drawn;
}

/** A name, cut off with "…" if need be. Nothing when there isn't room for a letter. */
function fitted(c: CanvasRenderingContext2D, name: string, wide: number) {
  if (c.measureText(name).width <= wide) return name;
  for (let n = name.length - 1; n > 0; n--) { const cut = `${name.slice(0, n).trimEnd()}…`; if (c.measureText(cut).width <= wide) return cut; }
  return "";
}
