// The changes of tempo and signature after the start, in a row of their own under the bar numbers. A click opens the panel for
// that place, a drag moves it. A glide is a slope. The row is only there while the song has a change (ruler.tsx).
import { useLayoutEffect, useRef, useState, type KeyboardEvent as Key, type MouseEvent, type PointerEvent as Press } from "react";
import { Drawing, PanelUnder, colours, drawPlayhead, drawSelected, letters, useMenu, type MenuItem } from "../look/index.ts";
import { barAt, landsWithout, startOf } from "./bars.ts";
import { follow } from "./drag.ts";
import { nearestLine } from "./loop.ts";
import type { Act, Now, Song } from "./model.ts";
import { Panel, type Opened } from "./times.tsx";
import { useSeen, type Timeline } from "./timeline.ts";

/** A place after the start that has a change: a tempo, a signature, or both, which then move together. */
interface Mark { at: number; ids: string[]; words: string[]; signature?: string }
interface Draft { ids: string[]; at: number }
/** Where a mark was drawn, in pixels from the left. */
interface Drawn { id: string; edge: number; to: number }

const EDGE = 6; // pixels on each side of a mark's edge that take it, however narrow it is
const TOP = 24; // where the row is on its canvas, which starts where the bar numbers do
const HIGH = 20;

/** In order. The one being dragged is where it is now, on its own. */
function marksOf(song: Pick<Song, "tempos" | "signatures">, draft?: Draft) {
  const marks: Mark[] = [];
  const add = (id: string, at: number, word: string, signature: boolean) => {
    const moving = !!draft?.ids.includes(id), where = moving ? draft!.at : at;
    let mark = marks.find((m) => Math.abs(m.at - where) < 0.001 && !!draft?.ids.includes(m.ids[0]!) === moving);
    if (!mark) marks.push((mark = { at: where, ids: [], words: [] }));
    mark.ids.push(id);
    mark.words.push(word);
    if (signature) mark.signature = id;
  };
  song.signatures.slice(1).forEach((s) => add(s.id, s.at, `${s.top}/${s.bottom}`, true));
  song.tempos.slice(1).forEach((t) => add(t.id, t.at, `${t.bpm} bpm`, false));
  return marks.sort((a, b) => a.at - b.at);
}

export function Marks({ song, now, act, line }: { song: Song; now: Now; act: Act; line: Timeline }) {
  const [chosen, choose] = useState<string>(), [focused, setFocused] = useState(false), [opened, setOpened] = useState<Opened>(), [under, setUnder] = useState<HTMLDivElement | null>(null);
  const row = useRef<HTMLDivElement>(null), drawn = useRef<Drawn[]>([]), draft = useRef<Draft>(undefined), stop = useRef<() => void>(undefined), dragged = useRef(false), leaving = useRef(new Set<() => void>()), times = useRef(0);
  const latest = useRef({ song, act });
  latest.current = { song, act };
  const marks = marksOf(song);
  const find = (id?: string) => marksOf(latest.current.song).find((m) => id !== undefined && m.ids.includes(id));
  const here = find(chosen) ?? marks[0];

  useLayoutEffect(() => {
    if (stop.current && !draft.current?.ids.every((id) => find(id))) stop.current(); // someone removed what's being dragged
  }, [song.tempos, song.signatures]);
  // With the last change gone so is the row, and the keyboard goes to the ruler.
  useLayoutEffect(() => {
    const own = row.current!;
    return () => {
      stop.current?.();
      const at = document.activeElement;
      if (at === own || at?.closest(".marks-panel")) own.closest(".ruler-place")?.querySelector<HTMLElement>(".ruler-strip")?.focus({ preventScroll: true });
    };
  }, []);

  const open = (mark: Mark) => {
    choose(mark.ids[0]);
    line.following = false; // or the page could turn away from under the panel
    setOpened({ at: mark.at, paused: true, n: ++times.current });
  };
  const closed = () => {
    leaving.current.forEach((leave) => leave());
    setOpened(undefined);
    requestAnimationFrame(() => { const at = document.activeElement; if (at === document.body || at?.closest(".marks-panel")) row.current?.focus({ preventScroll: true }); });
  };
  const remove = (mark: Mark) => {
    const i = marks.findIndex((m) => m.ids[0] === mark.ids[0]), next = marks[i + 1] ?? marks[i - 1];
    choose(next?.ids[0]);
    void latest.current.act.removeMarks(mark.ids);
  };
  const move = (mark: Mark, way: 1 | -1) => {
    const without = landsWithout(song, mark.signature), bar = barAt(without, mark.at), own = startOf(without, bar);
    const to = startOf(without, Math.min(line.last, way < 0 && mark.at > own + 0.001 ? bar : bar + way));
    if (to === mark.at) return;
    void act.moveMarks(mark.ids, to);
    line.reveal(to);
  };

  const xOf = (e: { clientX: number }) => e.clientX - row.current!.getBoundingClientRect().left;
  /** Of those the pointer is on or beside, the one whose edge is nearest. */
  const markAt = (x: number) => find(drawn.current.filter((d) => (x >= d.edge && x < d.to) || Math.abs(x - d.edge) <= EDGE).sort((a, b) => Math.abs(x - a.edge) - Math.abs(x - b.edge))[0]?.id);

  function press(e: Press<HTMLDivElement>) {
    dragged.current = false;
    if (e.button || e.ctrlKey || stop.current) return;
    const mark = markAt(xOf(e));
    if (!mark) return;
    const without = landsWithout(song, mark.signature), beats = line.beat;
    line.held = true;
    stop.current = follow(e.nativeEvent, {
      sideways: true,
      move: (m) => {
        dragged.current = true;
        choose(mark.ids[0]);
        draft.current = { ids: mark.ids, at: startOf(without, Math.min(line.last, nearestLine(without, mark.at + (m.clientX - e.clientX) / beats))) };
      },
      over: (how) => {
        stop.current = undefined;
        line.held = false;
        const made = draft.current;
        if (how !== "done" || !made || made.at === mark.at || !made.ids.every((id) => find(id))) return void (draft.current = undefined);
        // It's shown where it was let go until there's an answer.
        void Promise.resolve(latest.current.act.moveMarks(made.ids, made.at)).then(() => { if (draft.current === made) draft.current = undefined; });
      },
    });
  }

  const items: MenuItem[] | undefined = here && [{ name: "Open", keys: "↩", onPress: () => open(here) }, { name: "Remove", keys: "⌫", onPress: () => remove(here) }];
  const { props, menu } = useMenu("Tempo and signature changes", items);

  function keys(e: Key<HTMLDivElement>) {
    const way = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
    if (!way || !here || e.metaKey || e.ctrlKey || e.shiftKey) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.altKey) return move(here, way);
    const next = marks[marks.findIndex((m) => m.ids[0] === here.ids[0]) + way];
    if (!next) return;
    choose(next.ids[0]);
    line.reveal(next.at);
  }

  const shown = focused || opened ? here?.ids[0] : undefined;
  const spoken = here ? `${here.words.join(" and ")} at bar ${barAt(song, here.at)}` : "";
  const underAt = useSeen(line, () => (opened ? Math.max(0, Math.min(line.wide, line.x(opened.at))) : 0));
  return (<>
    <div className="marks-drawn">
      <Drawing moves={() => [draft.current, now.beat(), ...line.moves()]} draw={(c, w, h) => { drawn.current = drawMarks(c, w, h, song, line, draft.current, shown, now.beat(), now.silent !== undefined); }} />
    </div>
    <div ref={row} className="marks-row" role="slider" tabIndex={0} aria-label="Tempo and signature changes" aria-valuemin={1} aria-valuemax={marks.length} aria-valuenow={marks.findIndex((m) => m.ids[0] === here?.ids[0]) + 1} aria-valuetext={spoken}
      onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} onPointerDown={press}
      onPointerMove={(e) => { e.currentTarget.style.cursor = stop.current ? "ew-resize" : markAt(xOf(e)) ? "pointer" : ""; }}
      onClick={(e) => { const mark = dragged.current ? undefined : markAt(xOf(e)); if (mark) open(mark); }}
      {...props}
      onContextMenu={props && ((e: MouseEvent<HTMLElement>) => {
        const mark = markAt(xOf(e));
        e.preventDefault();
        if (!mark) return;
        choose(mark.ids[0]);
        e.currentTarget.focus();
        props.onContextMenu(e);
      })}
      onKeyDown={keys} />
    {opened && <div ref={setUnder} className="marks-under" style={{ left: underAt }} />}
    {opened && under && <PanelUnder under={under} label="Tempo, signature and key" onClose={closed}>
      <div className="times-panel marks-panel"><Panel key={opened.n} song={song} act={act} place={opened} onPlace={(at) => setOpened({ ...opened, at })} leaving={leaving} /></div>
    </PanelUnder>}
    {menu}
  </>);
}

function drawMarks(c: CanvasRenderingContext2D, w: number, h: number, song: Song, line: Timeline, draft: Draft | undefined, chosen: string | undefined, beat: number, dim: boolean): Drawn[] {
  const drawn: Drawn[] = [], marks = marksOf(song, draft);
  c.font = `${letters.normal} 12px ${letters.font}`;
  // Glides are slopes, under the words: up if it gets faster.
  const tempos = song.tempos.map((t) => (draft?.ids.includes(t.id) ? { ...t, at: draft.at } : t)).sort((a, b) => a.at - b.at);
  c.strokeStyle = colours.dim;
  c.lineWidth = 1.5;
  tempos.forEach((t, i) => {
    const next = tempos[i + 1];
    if (!t.glides || !next || next.bpm === t.bpm) return;
    const [from, to] = next.bpm > t.bpm ? [TOP + HIGH - 3, TOP + 3] : [TOP + 3, TOP + HIGH - 3];
    c.beginPath();
    c.moveTo(line.x(t.at), from);
    c.lineTo(line.x(next.at), to);
    c.stroke();
  });
  marks.forEach((m, i) => {
    const l = line.x(m.at), next = marks.slice(i + 1).find((x) => x.at > m.at + 0.001), room = (next ? line.x(next.at) : w + 200) - l - 4;
    const text = [m.words.join("  "), m.words[0]! + (m.words.length > 1 ? " …" : ""), ""].find((t) => !t || c.measureText(t).width + 10 <= room)!;
    const wide = text ? c.measureText(text).width + 10 : 2;
    if (l + wide < 0 || l > w) return;
    c.fillStyle = colours.raised;
    c.fillRect(l, TOP, wide, HIGH - 1);
    c.fillStyle = colours.edge;
    c.fillRect(l, TOP, 1.5, HIGH - 1);
    c.fillStyle = colours.ink;
    if (text) c.fillText(text, l + 6, TOP + 14);
    drawn.push({ id: m.ids[0]!, edge: l, to: l + wide });
    if (chosen !== undefined && m.ids.includes(chosen)) drawSelected(c, { x: l, y: TOP, w: Math.max(4, wide), h: HIGH - 1 });
  });
  if (draft) { c.fillStyle = colours.ink; c.fillRect(line.x(draft.at) - 1, 0, 2, h); }
  drawPlayhead(c, line.x(beat), TOP, h - TOP, dim);
  return drawn;
}
