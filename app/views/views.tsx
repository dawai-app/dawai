// Song, Clips and Sound: three ways to draw one song. None of them keeps anything about it.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  Blank, Box, Button, Cable, ClipTile, Drawing, Launch, Level, Mute, Solo, Stop, colours, drawGrid, drawNotes, drawPlayhead, drawWho, failed, fontsLoaded, letters, trackPaint, trackVars, useArrows, type MenuItem, type Person, type Point, type Run,
} from "../look/index.ts";
import { barAt, beatFrom, startOf } from "./bars.ts";
import { Automation, Editor, Fills, Notes, NoteTools, Patch } from "./editor.tsx";
import { GridMenu, type Snap } from "./grid.tsx";
import { pitches, placedAt, sounding, unheard, type Act, type Chosen, type Clip, type Node, type Now, type Placed, type Song, type Tab, type Tall, type Track } from "./model.ts";
import { useSeen, useWide, type Timeline } from "./timeline.ts";

export interface ViewProps { song: Song; now: Now; act: Act; selected?: string; onSelect: (track: string) => void; tab: Tab; onTab: (tab: Tab) => void; box?: Chosen; onBox: (box?: Chosen) => void; tall: Tall; snap: Snap }

const NoTracks = ({ act }: { act: Act }) => (
  <Blank title="No tracks yet" action={[{ name: "Add a track", onPress: act.addTrack }, { name: "Find a sound", onPress: act.findSound }]}>Add one, or ask an agent to start something.</Blank>
);

/* ---- Song ---- */

const NARROW = 28; // pixels: a clip narrower than this has no name
const REPEATS = 20; // pixels: closer together than this, repeats have no mark

export function SongView({ song, now, act, onSelect, open, onOpen, line, snap }: ViewProps & { open?: string; onOpen: (track?: string) => void; line: Timeline }) {
  const page = useRef<HTMLDivElement>(null);
  // Sideways moves along the song, and Cmd or a pinch zooms where the pointer is, as fast as in a patch. Up and down is the page's own.
  useEffect(() => {
    const e = page.current, wheel = (w: WheelEvent) => {
      const zooms = w.ctrlKey || w.metaKey, on = w.target as HTMLElement;
      if (w.defaultPrevented || (!zooms && (Math.abs(w.deltaX) <= Math.abs(w.deltaY) || on.closest(".popover") || scrollsSideways(on, e!)))) return;
      w.preventDefault();
      if (!zooms) return line.scroll(w.deltaX / line.beat);
      const left = e!.querySelector(".ruler-strip")!.getBoundingClientRect().left;
      line.zoom(Math.exp(Math.max(-40, Math.min(40, w.deltaY)) * 0.01), line.beatAt(Math.max(0, Math.min(line.wide, w.clientX - left))));
    };
    e?.addEventListener("wheel", wheel, { passive: false });
    return () => e?.removeEventListener("wheel", wheel);
  }, [line, !song.tracks.length]);
  if (!song.tracks.length) return <NoTracks act={act} />;
  return (
    <div className="song scrolls" ref={page}>
      <div className="pair-row ruler">
        <Corner line={line} snap={snap} />
        <Ruler {...{ song, now, act, line }} />
      </div>
      {song.tracks.map((t) => <SongTrack key={t.id} {...{ song, now, act, line }} track={t} open={open === t.id} onOpen={() => {
        onSelect(t.id);
        if (open !== t.id) line.open();
        onOpen(open === t.id ? undefined : t.id);
      }} />)}
    </div>
  );
}

/** Whether something between the pointer and the page goes sideways itself, such as a long patch. */
function scrollsSideways(from: HTMLElement, page: HTMLElement) {
  for (let e: HTMLElement | null = from; e && e !== page; e = e.parentElement) if (e.scrollWidth > e.clientWidth && /auto|scroll/.test(getComputedStyle(e).overflowX)) return true;
  return false;
}

/** Beside the ruler. "Whole song" is there while there's more to see. */
function Corner({ line, snap }: { line: Timeline; snap: Snap }) {
  const zoomed = useSeen(line, () => line.zoomed), corner = useRef<HTMLDivElement>(null), used = useRef(false);
  useLayoutEffect(() => { // it went while it had the keyboard
    if (used.current && document.activeElement === document.body) corner.current!.querySelector("button")!.focus({ preventScroll: true });
  }, [zoomed]);
  return (
    <div className="corner-tools" ref={corner} onFocus={() => { used.current = true; }} onBlur={(e) => { const was = e.target; setTimeout(() => { if (was.isConnected) used.current = false; }); }}>
      {zoomed && <Button small onPress={() => line.whole()}>Whole song</Button>}
      <GridMenu {...snap} line={line} />
    </div>
  );
}

/** Click a bar to go to its start, or use the keys: a bar, a beat with Shift, or a section at a time. */
function Ruler({ song, now, act, line }: { song: Song; now: Now; act: Act; line: Timeline }) {
  const strip = useRef<HTMLDivElement>(null), last = useSeen(line, () => line.last);
  const shown = barAt(song, now.beat()) - 1, section = song.sections.findLast((s) => s.bar <= shown);
  useWide(strip, line);
  return (
    <div ref={strip} className="ruler-strip" role="slider" tabIndex={0} aria-label="Place in the song" aria-valuemin={1} aria-valuemax={last} aria-valuenow={shown + 1} aria-valuetext={`Bar ${shown + 1}${section ? `, ${section.name}` : ""}`}
      onClick={(e) => {
        const there = startOf(song, Math.min(line.last, barAt(song, line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left))));
        act.seek(there);
        line.reveal(there); // zoomed in far, the bar may start before what's shown
      }}
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
        // Asked again for each key: the last one may not have been drawn yet.
        const beat = now.beat(), bar = barAt(song, beat), on = e.shiftKey ? beatFrom(song, beat, 1) : startOf(song, bar + 1), back = e.shiftKey ? beatFrom(song, beat, -1) : startOf(song, bar - 1), end = startOf(song, song.bars);
        const next = song.sections.find((s) => s.bar >= bar)?.bar, before = song.sections.findLast((s) => s.bar < bar - 1)?.bar ?? 0;
        const to = ({ ArrowRight: on, ArrowUp: on, ArrowLeft: back, ArrowDown: back, PageUp: next === undefined ? Math.max(beat, end) : startOf(song, next + 1), PageDown: startOf(song, before + 1), Home: 0, End: end } as Record<string, number>)[e.key];
        if (to === undefined) return;
        e.preventDefault();
        const there = Math.max(0, Math.min(beatFrom(song, line.end, -1), to));
        act.seek(there);
        line.reveal(there);
      }}>
      <Drawing draw={(c, w, h) => drawRuler(c, w, h, song, line, now.beat())} />
    </div>
  );
}

function drawRuler(c: CanvasRenderingContext2D, w: number, h: number, song: Song, line: Timeline, beat: number) {
  c.font = `${letters.strong} 12px ${letters.font}`;
  song.sections.forEach((s, i) => {
    const l = line.x(startOf(song, s.bar + 1)), r = line.x(startOf(song, s.bar + s.bars + 1));
    c.fillStyle = i % 2 ? colours.raised : colours.lifted;
    c.fillRect(l, 0, r - l - 1, 19);
    c.fillStyle = colours.ink;
    if (r - Math.max(0, l) > c.measureText(s.name).width + 10) c.fillText(s.name, Math.max(6, l + 6), 14);
  });
  c.font = `${letters.normal} 12px ${letters.font}`;
  c.fillStyle = colours.dim;
  // How many bars there's room for. One that's cut by the edge counts for the part that shows, so the numbers don't come and go while it scrolls.
  const [from, to] = line.view, bars = line.bars(), many = bars.reduce((n, b) => n + (Math.min(to, b.at + b.length) - Math.max(from, b.at)) / b.length, 0);
  const every = [1, 2, 4, 8, 16, 32].find((n) => (n * w) / many > 34) ?? 64;
  let room = -Infinity; // numbers never touch, also where bars are short
  for (const b of bars) {
    const x = line.x(b.at), number = String(b.bar);
    if ((b.bar - 1) % every || b.at < from || x < room || x + 4 + c.measureText(number).width > w) continue;
    c.fillText(number, x + 4, 33);
    room = x + 30;
  }
  drawPlayhead(c, line.x(beat), 0, h);
}

function SongTrack({ song, now, act, track: t, line, open, onOpen }: { song: Song; now: Now; act: Act; track: Track; line: Timeline; open: boolean; onOpen: () => void }) {
  const playing = typeof t.launched === "number" ? t.launched : -1, arrows = useArrows<HTMLDivElement>("row"), end = useSeen(line, () => line.end);
  const here = playing < 0 ? placedAt(t, now.beat()) : undefined; // a launched clip goes on for as long as there's song
  const clip = playing >= 0 ? t.clips[playing] : here?.clip ?? t.placed[0]?.clip ?? t.clips[0];
  const inside = { track: t, line, at: now.beat };
  return (
    <section className={"song-track" + (open ? " open" : "")} style={trackVars(t.colour)} aria-label={t.name}>
      <div className="pair-row">
        <div className="head">
          <button type="button" className="track-name" aria-expanded={open} onClick={onOpen}>{t.name}</button>
          <div className="launches" role="group" aria-label={`${t.name} clips`} {...arrows}>
            {t.clips.slice(0, 3).map((c, i) => c && <Launch key={i} track={t.colour} label={`Launch ${c.name}`} playing={playing === i} unheard={unheard(t)} waiting={t.waiting?.slot === i} onPress={() => act.launch(t.id, i)}>{i + 1}</Launch>)}
          </div>
          <Level along="right" name={`${t.name} level`} value={t.level} text={t.levelText} meter={now.meter(t.id)} muted={t.muted} clipped={t.clipped} onSeen={() => act.seen(t.id)} onTurn={(v) => act.level(t.id, v)} />
        </div>
        <div className="timeline">
          <Lane {...{ song, now, line }} track={t} />
        </div>
      </div>
      {open && <div className="inside">
        <div className="pair-row"><div><h3>{t.rows ? "Steps" : "Notes"}</h3><NoteTools drums={!!t.rows} /></div>{clip ? <Notes {...inside} clip={clip} from={here?.from} into={here?.into} until={here ? here.from + here.beats : end} /> : <div className="lane"><p className="none inside">No clip here.</p></div>}</div>
        <div className="pair-row"><h3>Automation</h3><Automation {...inside} /></div>
        <div className="pair-row"><h3>Stutter fills</h3><Fills {...inside} /></div>
        <div className="pair-row"><h3>Sound</h3><Patch song={song} track={t} act={act} /></div>
      </div>}
    </section>
  );
}

/** What a clip on the timeline says besides its name, if anything. */
const says = (clip: Clip) => clip.problem ?? (clip.loading ? "Loading" : undefined);

/** A track's clips on the timeline. They're kept until they change, or another one sounds. What moves is drawn on top. */
function Lane({ song, now, track: t, line }: { song: Song; now: Now; track: Track; line: Timeline }) {
  const { placed, colour, rows } = t, paint = trackPaint(colour), away = t.launched !== undefined, faded = away || !!t.muted;
  const runs = useMemo(() => placed.map((p): Run => ({ notes: says(p.clip) ? [] : p.clip.notes, from: p.from, until: p.from + p.beats, every: p.clip.beats, into: p.into, pitches: pitches({ rows }, p.clip.notes) })), [placed, rows]);
  const label = useMemo(() => placed.map((p) => [p.clip.name, says(p.clip), p.waiting && "waiting to land"].filter(Boolean).join(": ")).join(", ") || "empty", [placed]);
  const lit = () => { const here = faded || t.hushed ? undefined : placedAt(t, now.beat()); return here ? placed.indexOf(here) : -1; };
  return (
    <Drawing label={`${t.name} on the timeline: ${label}`} when={() => [placed, rows, colour, faded, line.bars(), lit(), ...line.view]}
        notes={(w, h) => ({ runs: faded ? [] : runs, area: { x: 0, y: h > 44 ? 22 : 18, w, h: h - (h > 44 ? 29 : 23) }, view: line.view, edge: 1, note: paint.rest.note, lit: { run: lit(), note: paint.lit.note } })}
        draw={(c, w, h, put) => {
          const on = lit();
          drawGrid(c, { x: 0, y: 0, w, h }, line.view, line.bars());
          c.globalAlpha = faded ? 0.4 : 1; // the timeline isn't what's playing here
          c.font = `${letters.strong} 12px ${letters.font}`;
          const shown: { p: Placed; l: number; r: number; ink: string }[] = [];
          placed.forEach((p, i) => {
            const left = line.x(p.from) + 1, right = line.x(p.from + p.beats) - 1, look = paint[i === on ? "lit" : "rest"];
            if (right <= 0 || left >= w || right <= left) return;
            const l = Math.max(-6, left), r = Math.min(w + 6, right); // one that goes on past the edge has no corners there
            c.save();
            c.beginPath();
            c.roundRect(l, 2, r - l, h - 4, 3);
            c.clip();
            c.fillStyle = p.waiting ? paint.tint : look.fill;
            c.fillRect(l, 0, r - l, h);
            c.restore();
            shown.push({ p, l, r, ink: look.text });
          });
          put(c);
          for (const { p, l, r, ink } of shown) {
            const from = Math.max(0, l), wide = Math.min(w, r) - from, words = says(p.clip);
            c.fillStyle = ink;
            if (wide > NARROW) {
              c.fillText(fit(c, p.clip.name, wide - 12), from + 7, 15);
              if (words) c.fillText(fit(c, words, wide - 12), from + 7, h > 44 ? 36 : 30);
            }
            if (p.clip.beats * line.beat >= REPEATS) drawRepeats(c, p, line, h);
            if (!p.waiting) continue;
            c.strokeStyle = paint.colour;
            c.lineWidth = 1.5;
            c.setLineDash([4, 3]);
            c.strokeRect(l + 0.5, 2.5, r - l - 1, h - 5);
            c.setLineDash([]);
          }
        }}
        over={(c, w, h) => drawOver(c, w, h, song, t, line, now)} />
  );
}

/** A mark at the foot of a clip wherever its loop starts again. */
function drawRepeats(c: CanvasRenderingContext2D, p: Placed, line: Timeline, h: number) {
  const { beats } = p.clip, first = p.from - (p.into ?? 0) + beats, [from, to] = line.view;
  c.beginPath();
  for (let at = first + Math.max(0, Math.floor((from - first) / beats)) * beats; at < Math.min(to, p.from + p.beats - 0.001); at += beats) {
    const x = line.x(at);
    c.moveTo(x - 3.5, h - 2);
    c.lineTo(x + 3.5, h - 2);
    c.lineTo(x, h - 7);
  }
  c.fill();
}

/** `text`, or as much of it as fits, with "…". How wide each length of it is gets measured once. */
function fit(c: CanvasRenderingContext2D, text: string, wide: number) {
  if (fontsLoaded() !== measured.fonts || measured.widths.size > 5000) measured = { fonts: fontsLoaded(), widths: new Map() };
  let widths = measured.widths.get(text);
  if (!widths) measured.widths.set(text, (widths = Array.from({ length: text.length + 1 }, (_, n) => c.measureText(n < text.length ? text.slice(0, n) + "…" : text).width)));
  if (widths[text.length]! <= wide) return text;
  let n = text.length - 1;
  while (n > 1 && widths[n]! > wide) n--;
  return text.slice(0, n).trimEnd() + "…";
}
let measured = { fonts: 0, widths: new Map<string, number[]>() };

/** What moves over a track's clips: what's playing instead of them, changes on their way, and the playhead. */
function drawOver(c: CanvasRenderingContext2D, w: number, h: number, song: Song, t: Track, line: Timeline, now: Now) {
  const [from, to] = line.view, x = (b: number) => line.x(b), at = now.beat(), paint = trackPaint(t.colour), away = t.launched !== undefined;
  const landing = new Map<number, Person[]>();
  for (const change of song.coming) {
    if (change.track !== t.id) continue;
    const b = startOf(song, barAt(song, at) + Math.ceil(change.bar));
    if (b >= from && b <= to) landing.set(b, [...(landing.get(b) ?? []), change.who]);
  }
  for (const b of landing.keys()) {
    c.strokeStyle = colours.ink;
    c.lineWidth = 1.5;
    c.setLineDash([3, 3]);
    c.beginPath();
    c.moveTo(x(b), 0);
    c.lineTo(x(b), h);
    c.stroke();
    c.setLineDash([]);
  }
  if (away) {
    // What's playing instead, from the playhead on.
    const name = t.launched === "stopped" ? "Stopped" : `${t.clips[t.launched as number]?.name ?? ""}, from Clips`;
    c.font = `${letters.strong} 12px ${letters.font}`;
    const wide = c.measureText(name).width + 18, left = Math.min(Math.max(0, x(at)) + 6, w - wide), silent = t.launched === "stopped" || t.muted || t.hushed;
    c.fillStyle = silent ? colours.raised : paint.colour;
    c.beginPath();
    c.roundRect(left, h / 2 - 12, wide, 24, 3);
    c.fill();
    c.fillStyle = silent ? colours.ink : colours.dark;
    c.fillText(name, left + 9, h / 2 + 4);
  }
  for (const [b, who] of landing) drawWho(c, who.length > 1 ? who.length : who[0]!, Math.max(9, Math.min(w - 9, x(b))), h - 9);
  drawPlayhead(c, x(at), 0, h);
}

/* ---- Clips ---- */

export function ClipsView(p: ViewProps & { openSlot: number; onSlot: (slot: number) => void }) {
  const { song, now, act, selected, onSelect, openSlot } = p;
  const rows = Math.max(1, ...song.tracks.map((t) => t.clips.length)), arrows = useArrows<HTMLDivElement>({ columns: song.tracks.length });
  if (!song.tracks.length) return <NoTracks act={act} />;
  const track = song.tracks.find((t) => t.id === selected);
  return (
    <>
      <div className="clips scrolls" style={{ "--rows": rows, "--tracks": song.tracks.length } as Record<string, number>}>
        <div className="corner top" />
        <NamesRow {...{ song, selected, onSelect }} />
        <div className="rows">
          {Array.from({ length: rows }, (_, r) => <Button key={r} label={`Launch row ${r + 1}`} onPress={() => act.launchRow(r)}>{r + 1}</Button>)}
        </div>
        <div className="grid" role="group" aria-label="Clips" {...arrows}>
          {Array.from({ length: rows }, (_, r) => song.tracks.map((t) => {
            const c = t.clips[r], waits = t.waiting?.slot === r, show = () => { onSelect(t.id); p.onSlot(r); };
            return <ClipTile key={t.id + r} name={c?.name} track={t.colour} trackName={t.name} notes={c?.notes} length={c?.beats} pitches={c && pitches(t, c.notes)} loading={c?.loading} problem={c?.problem} note={c?.note}
              playing={t.launched === r} unheard={unheard(t)} at={() => (c ? now.clipAt(t, c) : 0)} open={selected === t.id && openSlot === r}
              waiting={waits ? t.waiting : t.waiting?.slot === "stop" && t.launched === r ? t.waiting : undefined}
              onPress={() => { onSelect(t.id); p.onSlot(r); if (c) act.launch(t.id, r); }} onOpen={c && show}
              menu={c && [{ name: "Launch", keys: "↩", onPress: () => { show(); act.launch(t.id, r); } }, { name: "Open without launching", keys: "⌥↩", onPress: show }]} />;
          }))}
        </div>
        <div className="corner stop"><Button small onPress={() => act.launchRow("stop")}>Stop all</Button></div>
        <div className="stops">{song.tracks.map((t) => <Stop key={t.id} track={t.name} waiting={t.waiting?.slot === "stop" ? t.waiting : undefined} stopped={t.launched === "stopped"} onPress={() => act.launch(t.id, "stop")} />)}</div>
        <div className="corner foot" />
        <div className="strips">{song.tracks.map((t) => <Strip key={t.id} {...{ song, now, act }} track={t} />)}</div>
      </div>
      <Editor song={song} now={now} act={act} track={track} clip={track?.clips[openSlot]} tab={p.tab} onTab={p.onTab} box={p.box} onBox={p.onBox} tall={p.tall} snap={p.snap} />
    </>
  );
}

const NamesRow = ({ song, selected, onSelect }: Pick<ViewProps, "song" | "selected" | "onSelect">) => (
  <div className="names">{song.tracks.map((t) => (
    <button key={t.id} type="button" className="track-name" aria-pressed={selected === t.id} style={trackVars(t.colour)} onClick={() => onSelect(t.id)}>{t.name}</button>))}
  </div>
);

function Strip({ song, now, act, track: t }: { song: Song; now: Now; act: Act; track: Track }) {
  const trigger = song.tracks.find((o) => o.id === t.trigger);
  return (
    <div className="strip" style={trackVars(t.colour)}>
      <Level name={`${t.name} level`} value={t.level} text={t.levelText} meter={now.meter(t.id)} muted={t.muted} clipped={t.clipped} onSeen={() => act.seen(t.id)} onTurn={(v) => act.level(t.id, v)} />
      <div>
        <Mute track={t.name} on={!!t.muted} onPress={() => act.mute(t.id)} />
        <Solo track={t.name} on={!!t.soloed} onPress={() => act.solo(t.id)} />
        {trigger && <span className="dim">Listens to {trigger.name}</span>}
      </div>
    </div>
  );
}

/* ---- Sound ---- */

export function SoundView(p: ViewProps & { macroAt: (id: string) => HTMLElement | null | undefined }) {
  const { song, now, act, selected, onSelect } = p;
  if (!song.tracks.length) return <NoTracks act={act} />;
  const track = song.tracks.find((t) => t.id === selected);
  return (
    <>
      <div className="sound scrolls">
        <div className="sound-rows">
          <SoundCables {...p} />
          {song.tracks.map((t) => <SoundRow key={t.id} {...{ song, now, act }} track={t} selected={t.id === selected} box={p.box?.track === t.id ? p.box.id : undefined} onSelect={(box, open) => { onSelect(t.id); p.onTab(box ? "Sound" : "Notes"); p.onBox(box === undefined ? undefined : { track: t.id, id: box, open }); }} />)}
        </div>
      </div>
      <Editor song={song} now={now} act={act} track={track} tab={p.tab} onTab={p.onTab} box={p.box} onBox={p.onBox} tall={p.tall} snap={p.snap} />
    </>
  );
}

/** `onSelect` without a box: the track itself. `open`: its whole panel, below. */
function SoundRow({ song, now, act, track: t, selected, box, onSelect }: { song: Song; now: Now; act: Act; track: Track; selected: boolean; box?: string; onSelect: (box?: string, open?: boolean) => void }) {
  const [renaming, rename] = useState<string>();
  const clip: Clip | undefined = sounding(t, now.beat()), arrows = useArrows<HTMLDivElement>("row"), paint = trackPaint(t.colour)[clip ? "lit" : "rest"];
  return (
    <div className={"sound-row" + (selected ? " selected" : "") + (clip ? "" : " silent")} style={trackVars(t.colour)} data-track={t.id}>
      <i className="wire" />
      <button type="button" className={"source" + (clip ? " playing" : "")} aria-pressed={selected} aria-label={`${t.name}: ${clip ? clip.name : "silent"}`} onClick={() => onSelect()}>
        <b>{t.name}</b>
        <Drawing draw={(c, w, h) => {
          if (!clip) return;
          drawNotes(c, clip.notes, { x: 0, y: 0, w, h }, [0, clip.beats], pitches(t, clip.notes), paint);
          c.fillStyle = colours.dark;
          c.fillRect(now.clipAt(t, clip) * (w - 2), 0, 2, h);
        }} />
      </button>
      <div className="row-nodes" role="group" aria-label={`${t.name}: sound`} {...arrows}>
        {t.nodes.map((n, i) => <div key={n.id} data-node={i}><Box selected={selected && box === n.id} onOpen={() => onSelect(n.id, true)} menu={boxMenu(act, t.id, n, () => onSelect(n.id, true), () => rename(n.id))}
          onRename={renaming === n.id ? (name) => { const wrong = name && name !== n.name ? act.renameBox(t.id, n.id, name) : undefined; if (!wrong) rename(undefined); return wrong; } : undefined}
           name={n.name} track={t.colour} state={n.state} progress={n.progress} moved={song.macros.some((m) => m.moves.some((v) => v.track === t.id && v.node === i))} onPress={() => onSelect(n.id)} /></div>)}
      </div>
      <div className="out"><Level along="right" name={`${t.name} level`} value={t.level} text={t.levelText} meter={now.meter(t.id)} muted={t.muted} clipped={t.clipped} onSeen={() => act.seen(t.id)} onTurn={(v) => act.level(t.id, v)} /></div>
    </div>
  );
}

/** What can be done with a box from its row. Connecting it and moving it are for the patch, where there's room to see it. */
const boxMenu = (act: Act, track: string, n: Node, open: () => void, rename: () => void): MenuItem[] => [
  ...(failed(n.state) ? [{ name: "Start it again", onPress: () => act.box(track, n.id, "restart") }] : []),
  { name: "Open", keys: "↩", onPress: open }, { name: "Rename", keys: "⌘R", onPress: rename },
  { name: n.state === "Off" ? "Switch on" : "Switch off", keys: "0", disabled: failed(n.state), onPress: () => act.box(track, n.id, "switch") },
  { name: "Duplicate", keys: "⌘D", onPress: () => act.box(track, n.id, "duplicate") }, { name: "Turn into a sample…", onPress: () => act.box(track, n.id, "sample") },
  { name: "Remove", keys: "⌫", onPress: () => act.box(track, n.id, "remove") },
];

interface Way { kind: "control" | "trigger"; from: Point; by: Point[]; to: Point; track?: number; state?: "high" | "silent" | "faded" }

/** Pale cables show what macros move, coloured ones who listens to whom. None goes behind a box: from a knob they go down
 *  a channel beside the macros, along the gap above the track, and into the box. The selected track's are bright. Pointing
 *  at a macro brings out what it moves, also through other macros. */
function SoundCables({ song, now, selected, macroAt }: ViewProps & { macroAt: (id: string) => HTMLElement | null | undefined }) {
  const svg = useRef<SVGSVGElement>(null);
  const [cables, set] = useState<Way[]>([]), [pointed, point] = useState<string>();
  const playing = song.tracks.map((t) => (sounding(t, now.beat()) ? 1 : 0)).join(""); // measured again when it changes

  useEffect(() => {
    const macro = (at: EventTarget | Element | null) => song.macros.find((m) => macroAt(m.id)?.contains(at as globalThis.Node | null))?.id;
    let under: string | undefined; // the pointer. Without one, the macro the keyboard is on.
    const look = () => point(under ?? macro(document.querySelector(":focus-visible")));
    const over = (e: PointerEvent) => { under = macro(e.target); look(); };
    const out = (e: PointerEvent) => { if (!e.relatedTarget) { under = undefined; look(); } }; // it left the window
    const focus = (e: FocusEvent) => { if (macro(e.target)) under = undefined; look(); };
    const blur = (e: FocusEvent) => { if (!e.relatedTarget) point(under); };
    addEventListener("pointerover", over);
    addEventListener("pointerout", out);
    addEventListener("focusin", focus);
    addEventListener("focusout", blur);
    return () => {
      removeEventListener("pointerover", over);
      removeEventListener("pointerout", out);
      removeEventListener("focusin", focus);
      removeEventListener("focusout", blur);
    };
  }, [song.macros, macroAt]);

  useLayoutEffect(() => {
    const rows = svg.current!.parentElement!, scrolls = rows.parentElement!;
    const moving = new Set(pointed === undefined ? [] : [pointed]);
    for (const id of moving) song.macros.find((m) => m.id === id)?.movesMacros.forEach((other) => moving.add(other));
    const listened = song.tracks.filter((o) => song.tracks.some((t) => t.trigger === o.id));
    const measure = () => {
      const seen = scrolls.getBoundingClientRect(), found: Way[] = [];
      const part = (track: string, what: string) => {
        const r = rows.querySelector(`[data-track="${CSS.escape(track)}"] ${what}`)?.getBoundingClientRect();
        return r && r.top >= seen.top - 4 && r.bottom <= seen.bottom + 4 ? r : undefined; // scrolled away: no cable
      };
      // Each macro and each track that's listened to has its own place in the gap above a row.
      const users = new Map(song.tracks.map((t) => [t.id, [...song.macros.filter((m) => m.moves.some((v) => v.track === t.id)).map((m) => m.id), ...(t.trigger ? [t.trigger] : [])]]));
      const gap = (track: string, who: string) => {
        const all = users.get(track) ?? [], top = Math.min(...[".source", ".row-nodes"].map((w) => part(track, w)?.top ?? Infinity));
        return top - 4 - all.indexOf(who) * Math.min(4, 8 / Math.max(1, all.length - 1));
      };
      song.macros.forEach((m, i) => {
        const knob = macroAt(m.id), k = knob?.querySelector(".face")?.getBoundingClientRect(), column = knob?.parentElement?.getBoundingClientRect();
        const middle = k ? k.top + k.height / 2 : 0;
        if (!k || !column || middle < column.top || middle > column.bottom) return;
        const others = song.macros.length - 1, x = column.right + 2 + (others - i) * Math.min(4, 10 / Math.max(1, others));
        for (const to of m.moves) {
          const n = part(to.track, `[data-node="${to.node}"]`);
          if (!n) continue;
          const y = gap(to.track, m.id), end = n.left + n.width / 2;
          found.push({ kind: "control", from: { x: k.right + 2, y: middle }, by: [{ x, y: middle }, { x, y }, { x: end, y }], to: { x: end, y: n.top },
            state: pointed === undefined ? (to.track === selected ? "high" : undefined) : moving.has(m.id) ? "high" : "faded" });
        }
      });
      for (const t of song.tracks) {
        const heard = song.tracks.find((o) => o.id === t.trigger), n = part(t.id, `[data-node="${t.nodes.length - 1}"]`), out = heard && part(heard.id, ".out");
        if (!heard || !n || !out) continue;
        const x = out.left - 14 - listened.indexOf(heard) * 4, y = gap(t.id, heard.id), end = n.right - 12;
        found.push({ kind: "trigger", track: heard.colour, state: pointed !== undefined ? "faded" : sounding(heard, now.beat()) ? undefined : "silent",
          from: { x, y: out.top + out.height / 2 }, by: [{ x, y }, { x: end, y }], to: { x: end, y: n.top } });
      }
      set(found.sort((a, b) => Number(a.state === "high") - Number(b.state === "high"))); // bright ones on top
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(rows);
    watch.observe(scrolls);
    addEventListener("scroll", measure, true); // whichever part scrolls: the tracks, the macros or the window
    void document.fonts.ready.then(measure);
    return () => {
      watch.disconnect();
      removeEventListener("scroll", measure, true);
    };
  }, [song.macros, song.tracks, selected, macroAt, now, playing, pointed]);
  return <svg ref={svg} className="cables" aria-hidden>{cables.map((c, i) => <Cable key={i} {...c} />)}</svg>;
}
