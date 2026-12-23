// The editor: below Clips and Sound, and inside an open track in Song. It's the same one everywhere.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  Blank, Box, Button, Cable, Choices, Drawing, Edge, Heading, Knob, colours, drawGrid, drawLine, drawNotes, drawPoint, drawPlayhead, evenBars, failed, letters, trackPaint, trackVars, useFrame, type Point,
} from "../look/index.ts";
import { barsIn, page } from "./bars.ts";
import { GridMenu, type Snap } from "./grid.tsx";
import { pitches, sounding, type Act, type Chosen, type Clip, type Node, type Now, type Song, type Tab, type Tall, type Track } from "./model.ts";
import { Stretch, useWide } from "./timeline.ts";

/** A clip's notes, repeated from `from` until `until`. In the grid that's once, and on the timeline it's as long as it lasts.
 *  `into`: how far into its loop it starts. */
export function Notes({ track, clip, line, from = 0, until, into = 0, at }: { track: Track; clip: Clip; line: Stretch; from?: number; until?: number; into?: number; at: () => number }) {
  const paint = trackPaint(track.colour);
  return (
    <div className="lane notes" style={{ minHeight: track.rows ? track.rows.length * 30 : undefined }}>
      <Drawing label={`${clip.name}: ${clip.notes.length} notes`} draw={(c, w, h) => {
        const { view, beat } = line, all = { x: 0, y: 0, w, h }, end = until ?? from + clip.beats;
        const span = track.rows ? pitches(track, clip.notes) : wide(pitches(track, clip.notes), Math.floor(h / 12));
        const row = h / (span[1] - span[0] + 1), head = track.rows && row >= 44 ? 22 : 0; // a drum row's name goes above its steps
        for (let p = span[0]; p <= span[1]; p++) {
          const black = [1, 3, 6, 8, 10].includes(((p % 12) + 12) % 12);
          c.globalAlpha = track.rows ? (p % 2 ? 0.03 : 0.07) : black ? 0.05 : 0;
          c.fillStyle = colours.ink;
          c.fillRect(0, (span[1] - p) * row, w, row);
        }
        c.globalAlpha = 1;
        const lines = line.bars();
        drawGrid(c, all, view, lines);
        const now = at(), rows = track.rows ? track.rows.map((_, i) => span[1] - i) : [undefined];
        if (track.rows && beat > 24) {
          c.fillStyle = colours.ink;
          for (const bar of lines) for (let b = bar.at; b < Math.min(bar.at + bar.length, end, view[1]); b += 0.25) {
            if (b < Math.max(from, view[0])) continue;
            c.globalAlpha = (b - bar.at) % bar.beat === 0 ? 0.12 : 0.06;
            for (let i = 0; i < track.rows.length; i++) c.fillRect(line.x(b) + 1, i * row + head + 2, beat / 4 - 2, row - head - 5);
          }
          c.globalAlpha = 1;
        }
        for (let loop = from - into; loop < Math.min(end, view[1]); loop += clip.beats) {
          if (loop + clip.beats < view[0]) continue;
          // One that's held across the clip's start is heard from there.
          const notes = clip.notes.map((n) => { const at = Math.max(from, n.at + loop); return { ...n, at, long: n.at + loop + n.long - at }; }).filter((n) => n.at < end && n.long > 0);
          const on = notes.filter((n) => now >= n.at && now < n.at + n.long);
          for (const p of rows) {
            // Drums fill their row's steps. A piano roll is drawn in one go.
            const area = p === undefined ? all : { x: 1, y: (span[1] - p) * row + head + 2, w, h: row - head - 5 }, here = p === undefined ? span : ([p, p] as [number, number]);
            const mine = (list: typeof notes) => (p === undefined ? list : list.filter((n) => n.pitch === p));
            drawNotes(c, mine(notes), area, view, here, paint.editor, p === undefined ? 12 : area.h);
            drawNotes(c, mine(on), area, view, here, { ...paint.editor, note: paint.colour }, p === undefined ? 12 : area.h);
          }
        }
        c.font = `${letters.normal} 12px ${letters.font}`;
        track.rows?.forEach((name, i) => {
          if (!head) {
            c.fillStyle = colours.well;
            c.fillRect(0, i * row + row / 2 - 10, c.measureText(name).width + 14, 20);
          }
          c.fillStyle = colours.ink;
          c.fillText(name, 7, head ? i * row + 16 : i * row + row / 2 + 4);
        });
        if (now >= view[0] && now <= view[1]) drawPlayhead(c, line.x(now), 0, h);
      }} />
    </div>
  );
}

/** At least `rows` pitches, with the notes in the middle. */
const wide = ([low, high]: [number, number], rows: number): [number, number] => {
  const spare = Math.max(0, rows - (high - low + 1));
  return [low - Math.floor(spare / 2), high + Math.ceil(spare / 2)];
};

export function Automation({ track, line, at }: { track: Track; line: Stretch; at: () => number }) {
  const a = track.automation, paint = trackPaint(track.colour);
  if (!a) return <div className="lane"><p className="none inside">Nothing is automated yet. Turn a knob while recording moves, or draw here.</p></div>;
  return (
    <div className="lane">
      <Drawing label={`${a.name} automation, ${a.points.length} points`} draw={(c, w, h) => {
        const x = (b: number) => line.x(b), y = (v: number) => 8 + (1 - v) * (h - 16);
        drawGrid(c, { x: 0, y: 0, w, h }, line.view, line.bars());
        drawLine(c, a.points.map(([b, v]) => ({ x: x(b), y: y(v) })), { paint, floor: h });
        for (const [b, v] of a.points) drawPoint(c, x(b), y(v));
        c.font = `${letters.normal} 12px ${letters.font}`;
        const wideText = c.measureText(a.name).width;
        c.fillStyle = colours.well;
        c.fillRect(0, 0, wideText + 14, 20);
        c.fillStyle = colours.ink;
        c.fillText(a.name, 7, 14);
        drawPlayhead(c, x(at()), 0, h);
      }} />
    </div>
  );
}

const RATES = ["1/4", "1/8", "1/16", "1/32"];

export function Fills({ track, line, at }: { track: Track; line: Stretch; at: () => number }) {
  const paint = trackPaint(track.colour);
  return (
    <div className="lane fills">
      <Drawing label={`Stutter fills: ${track.fills.length || "none"}`} draw={(c, w, h) => {
        const { beat } = line, row = h / 4, now = at();
        c.fillStyle = colours.ink;
        for (let r = 0; r < 4; r += 2) {
          c.globalAlpha = 0.05;
          c.fillRect(0, r * row, w, row);
        }
        c.globalAlpha = 1;
        drawGrid(c, { x: 0, y: 0, w, h }, line.view, line.bars());
        for (const f of track.fills) {
          const hits = f.beats * 2 ** f.rate, step = (f.beats * beat) / hits, on = now >= f.from && now < f.from + f.beats;
          c.fillStyle = on ? paint.colour : paint.editor.note;
          for (let i = 0; i < hits; i++) {
            c.globalAlpha = 1 - (0.45 * i) / hits;
            c.fillRect(line.x(f.from) + i * step, f.rate * row + 3, Math.max(1, step - 1), row - 6);
          }
        }
        c.globalAlpha = 1;
        c.font = `${letters.normal} 12px ${letters.font}`;
        RATES.forEach((name, r) => {
          c.fillStyle = colours.well;
          c.fillRect(0, r * row + row / 2 - 8, 36, 16);
          c.fillStyle = colours.dim;
          c.fillText(name, 7, r * row + row / 2 + 4);
        });
        drawPlayhead(c, line.x(now), 0, h);
      }} />
    </div>
  );
}

/** Everything one box has, in place of the patch. Escape goes back. */
function BoxPanel({ track, node, act, onClose }: { track: Track; node: Node; act: Act; onClose: () => void }) {
  const at = useRef<HTMLDivElement>(null), n = track.nodes.indexOf(node);
  useEffect(() => at.current?.querySelector("button")?.focus({ preventScroll: true }), [node.id]);
  return (
    <div ref={at} className="lane box-panel" role="group" aria-label={node.name} onKeyDown={(e) => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); onClose(); } }}>
      <div className="back"><Button small kind="quiet" keys="Esc" onPress={onClose}>{`‹ ${track.name}’s sound`}</Button></div>
      <Heading>{node.name}</Heading>
      {node.state && <p className={failed(node.state) ? "bad" : "dim"}>{node.state}</p>}
      {node.settings.length ? <div className="all">{node.settings.map((s, i) => <Knob key={s.name} name={s.name} value={s.value} live={s.live} text={s.text} movedBy={s.movedBy} onTurn={(v) => act.setting(track.id, n, i, v)} />)}</div> : <p className="dim">Nothing to set here.</p>}
    </div>
  );
}

/** The patch: sound goes left to right, and what controls it sits underneath. */
export function Patch({ song, track, act, box: chosen, onBox }: { song: Song; track: Track; act: Act; box?: string; onBox?: (box: string, open?: boolean) => void }) {
  const box = useRef<HTMLDivElement>(null), [cables, setCables] = useState<{ kind: "sound" | "control" | "trigger"; from: Point; to: Point; track?: number }[]>([]);
  const trigger = song.tracks.find((t) => t.id === track.trigger);
  useLayoutEffect(() => {
    const measure = () => {
      const e = box.current;
      if (!e) return;
      const home = e.getBoundingClientRect(), of = (part: string) => [...e.querySelectorAll(`[data-part="${part}"]`)].map((x) => x.getBoundingClientRect());
      const chain = of("chain"), under = of("control"), out: typeof cables = [];
      const at = (r: DOMRect, x: number, y: number) => ({ x: r.left - home.left + r.width * x, y: r.top - home.top + (y < 0 ? 18 : r.height * y) });
      chain.slice(1).forEach((r, i) => out.push({ kind: "sound", from: at(chain[i]!, 1, -1), to: at(r, 0, -1), track: track.colour }));
      track.controls.forEach((k, i) => under[i] && out.push({ kind: "control", from: at(under[i], 0.5, 0), to: at(chain[k.moves.node + 1]!, 0.4, 1) }));
      const listens = of("trigger")[0];
      if (listens && trigger) out.push({ kind: "trigger", from: at(listens, 0.5, 0), to: at(chain[chain.length - 2]!, 0.7, 1), track: trigger.colour });
      setCables(out);
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [track, trigger]);
  const knobs = (n: number, control: boolean) => (control ? track.controls : track.nodes)[n]!.settings.map((s, i) => (
    <Knob key={s.name} size="small" name={s.name} value={s.value} live={s.live} text={s.text} onTurn={(v) => act.setting(track.id, n, i, v, control)} />));
  return (
    <div className="lane patch">
      <div className="inner" ref={box}>
        <svg className="cables" aria-hidden>{cables.map((k, i) => <Cable key={i} {...k} />)}</svg>
        <div className="chain">
          <div data-part="chain"><Box name="Notes" /></div>
          {track.nodes.map((n, i) => (
            <div key={i} className="stack">
              <div data-part="chain"><Box name={n.name} selected={chosen === n.id} onPress={onBox && (() => onBox(n.id))} onOpen={onBox && (() => onBox(n.id, true))} track={track.colour} state={n.state} progress={n.progress}>{n.settings.length > 0 && knobs(i, false)}</Box></div>
              {track.controls.map((k, c) => k.moves.node === i && <div key={c} data-part="control"><Box name={k.name}>{knobs(c, true)}</Box></div>)}
              {trigger && i === track.nodes.length - 1 && <div data-part="trigger"><Box name={`Listens to ${trigger.name}`} /></div>}
            </div>
          ))}
          <div data-part="chain"><Box name="Mixer" /></div>
        </div>
      </div>
    </div>
  );
}

const USUAL = 344, LEAST = 180, ABOVE = 230; // pixels. ABOVE: what the view above it always keeps, with the space round it

const TOOLS = ["Swing", "Humanise", "Octave up", "Octave down", "Reverse", "Snap to grid", "Turn into a sample"];
/** `end`: what comes after them, on the right. */
export const NoteTools = ({ drums, end }: { drums: boolean; end?: ReactNode }) => <div className="tools">{TOOLS.filter((t) => !drums || !t.startsWith("Octave")).map((t) => <Button key={t} small>{t}</Button>)}{end && <><span className="gap" />{end}</>}</div>;

/** The editor below Clips and Sound. In Clips it edits the clip that's open, and in Sound whatever is playing. */
export function Editor({ song, now, track, clip, act, tab, onTab, box, onBox, tall, snap }: { song: Song; now: Now; track?: Track; clip?: Clip; act: Act; tab: Tab; onTab: (tab: Tab) => void; box?: Chosen; onBox: (box?: Chosen) => void; tall: Tall; snap: Snap }) {
  const lane = useRef<HTMLElement>(null), [most, setMost] = useState(USUAL + 100);
  useLayoutEffect(() => {
    const around = lane.current!.parentElement!, measure = () => setMost(Math.max(LEAST + 20, around.clientHeight - ABOVE));
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(around);
    return () => watch.disconnect();
  }, []);
  const shown = track && (clip ?? sounding(track, now.beat()) ?? track.clips.find((c) => c));
  // The clip from end to end, and the song's bars round the playhead, 16 at a time. A new one is as wide as the last from
  // the start, so what's worked out from its width, such as the name on the Grid button, doesn't change and change back.
  const whole = useMemo(() => new Stretch((r) => evenBars(r, shown?.bar?.length, shown?.bar?.beat), [0, shown?.beats ?? 4], lane.current?.clientWidth), [shown]);
  const near = useMemo(() => new Stretch((r) => barsIn(song, r), page(song, now.beat(), 16), lane.current?.clientWidth), [song.time]);
  useFrame(() => near.show(...page(song, now.beat(), 16)));
  useWide(lane, whole, near);
  const high = Math.min(most, Math.max(LEAST, tall.tall ?? USUAL)), part = (px: number) => (Math.min(most, px) - LEAST) / (most - LEAST);
  const edge = <Edge name="Height of the editor" value={part(high)} start={part(USUAL)} text={`${Math.round(part(high) * 100)} %`} reach={most - LEAST} onTurn={(v) => tall.onTall(v === part(USUAL) ? undefined : Math.round(LEAST + v * (most - LEAST)))} />;
  if (!track) return <section ref={lane} className="editor" aria-label="Editor" style={{ height: high }}>{edge}<Blank title="Nothing selected">Select a track to see its notes and its sound.</Blank></section>;
  const first = track.rows ? "Steps" : "Notes", at = () => (shown ? now.clipAt(track, shown) * shown.beats : 0);
  const mine = box?.track === track.id ? box : undefined, panel = mine?.open ? track.nodes.find((n) => n.id === mine.id) : undefined;
  const names = [first, "Sound", "Automation", "Fills"] as const;
  return (
    <section ref={lane} className="editor" aria-label={`${track.name} editor`} style={{ ...trackVars(track.colour), height: high }}>
      {edge}
      <div className="bar">
        <b className="track-name">{track.name}</b>
        <Choices tabs label="What to edit" options={names} value={tab === "Notes" ? first : tab} onChoose={(t) => onTab(t === first ? "Notes" : (t as Tab))} />
        {tab === "Notes" && shown && <span>{shown.name}</span>}
        <span className="gap" />
        {tab === "Notes" && clip && <Button>Put in the song</Button>}
      </div>
      {tab === "Notes" && <NoteTools drums={!!track.rows} end={<GridMenu {...snap} line={whole} />} />}
      {tab === "Notes" && (shown ? <Notes track={track} clip={shown} line={whole} at={at} /> : <div className="lane"><Blank title="No clip yet" action={{ name: "Add a clip", onPress: () => {} }} /></div>)}
      {tab === "Sound" && (panel ? <BoxPanel track={track} node={panel} act={act} onClose={() => { onBox({ track: track.id, id: panel.id }); requestAnimationFrame(() => lane.current?.querySelector<HTMLElement>(".patch [aria-pressed=true]")?.focus()); }} />
        : <Patch song={song} track={track} act={act} box={mine?.id} onBox={(id, open) => onBox({ track: track.id, id, open })} />)}
      {tab === "Automation" && <Automation track={track} line={near} at={now.beat} />}
      {tab === "Fills" && <Fills track={track} line={near} at={now.beat} />}
    </section>
  );
}
