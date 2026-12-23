// Song, Clips and Sound: three ways to draw one song. None of them keeps anything about it.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  Blank, Box, Button, Cable, ClipTile, Drawing, Launch, Level, Mute, Solo, Stop, colours, drawGrid, drawNotes, drawPlayhead, drawWho, failed, fontsLoaded, letters, trackPaint, trackVars, useArrows, type MenuItem, type Person, type Point, type Run,
} from "../look/index.ts";
import { barAt, barsIn, beatFrom, page, startOf } from "./bars.ts";
import { Automation, Editor, Fills, Notes, NoteTools, Patch } from "./editor.tsx";
import { pitches, sounding, unheard, type Act, type Chosen, type Clip, type Node, type Now, type Song, type Tab, type Tall, type Track } from "./model.ts";

export interface ViewProps { song: Song; now: Now; act: Act; selected?: string; onSelect: (track: string) => void; tab: Tab; onTab: (tab: Tab) => void; box?: Chosen; onBox: (box?: Chosen) => void; tall: Tall }

const NoTracks = ({ act }: { act: Act }) => (
  <Blank title="No tracks yet" action={[{ name: "Add a track", onPress: act.addTrack }, { name: "Find a sound", onPress: act.findSound }]}>Add one, or ask an agent to start something.</Blank>
);

/* ---- Song ---- */

export function SongView({ song, now, act, onSelect, open, onOpen, showing }: ViewProps & { open?: string; onOpen: (track?: string) => void; showing?: () => [number, number] }) {
  const end = startOf(song, song.bars + 1), range = (): [number, number] => (showing ? showing() : open ? page(song, now.beat(), 4) : [0, end]);
  if (!song.tracks.length) return <NoTracks act={act} />;
  return (
    <div className="song scrolls">
      <div className="pair-row ruler">
        <div>{open && <Button onPress={() => onOpen(undefined)}>Whole song</Button>}</div>
        <Ruler {...{ song, now, act, range }} />
      </div>
      {song.tracks.map((t) => <SongTrack key={t.id} {...{ song, now, act, range }} track={t} open={open === t.id} onOpen={() => { onSelect(t.id); onOpen(open === t.id ? undefined : t.id); }} />)}
    </div>
  );
}

/** Click a place to go there, or use the keys: a bar, a beat with Shift, or a section at a time. */
function Ruler({ song, now, act, range }: { song: Song; now: Now; act: Act; range: () => [number, number] }) {
  const shown = barAt(song, now.beat()) - 1, section = song.sections.findLast((s) => s.bar <= shown);
  return (
    <div className="ruler-strip" role="slider" tabIndex={0} aria-label="Place in the song" aria-valuemin={1} aria-valuemax={song.bars} aria-valuenow={shown + 1} aria-valuetext={`Bar ${shown + 1}${section ? `, ${section.name}` : ""}`}
      onClick={(e) => {
        const r = e.currentTarget.getBoundingClientRect(), [from, to] = range();
        act.seek(from + ((e.clientX - r.left) / r.width) * (to - from));
      }}
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
        // Asked again for each key: the last one may not have been drawn yet.
        const beat = now.beat(), bar = barAt(song, beat), on = e.shiftKey ? beatFrom(song, beat, 1) : startOf(song, bar + 1), back = e.shiftKey ? beatFrom(song, beat, -1) : startOf(song, bar - 1);
        const next = song.sections.find((s) => s.bar >= bar)?.bar ?? song.bars - 1, before = song.sections.findLast((s) => s.bar < bar - 1)?.bar ?? 0;
        const to = ({ ArrowRight: on, ArrowUp: on, ArrowLeft: back, ArrowDown: back, PageUp: startOf(song, next + 1), PageDown: startOf(song, before + 1), Home: 0, End: startOf(song, song.bars) } as Record<string, number>)[e.key];
        if (to === undefined) return;
        e.preventDefault();
        act.seek(Math.max(0, Math.min(beatFrom(song, startOf(song, song.bars + 1), -1), to)));
      }}>
      <Drawing draw={(c, w, h) => drawRuler(c, w, h, song, range(), now.beat())} />
    </div>
  );
}

function drawRuler(c: CanvasRenderingContext2D, w: number, h: number, song: Song, [from, to]: [number, number], beat: number) {
  const x = (b: number) => ((b - from) / (to - from)) * w;
  c.font = `${letters.strong} 12px ${letters.font}`;
  song.sections.forEach((s, i) => {
    const l = x(startOf(song, s.bar + 1)), r = x(startOf(song, s.bar + s.bars + 1));
    c.fillStyle = i % 2 ? colours.raised : colours.lifted;
    c.fillRect(l, 0, r - l - 1, 19);
    c.fillStyle = colours.ink;
    if (r - Math.max(0, l) > c.measureText(s.name).width + 10) c.fillText(s.name, Math.max(6, l + 6), 14);
  });
  c.font = `${letters.normal} 12px ${letters.font}`;
  c.fillStyle = colours.dim;
  const bars = barsIn(song, [from, to]), every = [1, 2, 4, 8, 16, 32].find((n) => (n * w) / bars.length > 34) ?? 64;
  let room = -Infinity; // numbers never touch, also where bars are short
  for (const b of bars) {
    if ((b.bar - 1) % every || b.at < from || x(b.at) < room) continue;
    c.fillText(String(b.bar), x(b.at) + 4, 33);
    room = x(b.at) + 30;
  }
  drawPlayhead(c, x(beat), 0, h);
}

function SongTrack({ song, now, act, track: t, range, open, onOpen }: { song: Song; now: Now; act: Act; track: Track; range: () => [number, number]; open: boolean; onOpen: () => void }) {
  const playing = typeof t.launched === "number" ? t.launched : -1, arrows = useArrows<HTMLDivElement>("row");
  const here = t.placed.find((p) => now.beat() >= p.from && now.beat() < p.from + p.beats);
  const clip = typeof t.launched === "number" ? t.clips[t.launched] : here?.clip ?? t.placed[0]?.clip ?? t.clips[0];
  const inside = { song, now, track: t, range, at: now.beat, bars: (r: [number, number]) => barsIn(song, r) };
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
          <Lane {...{ song, now, range }} track={t} />
        </div>
      </div>
      {open && <div className="inside">
        <div className="pair-row"><div><h3>{t.rows ? "Steps" : "Notes"}</h3><NoteTools drums={!!t.rows} /></div>{clip ? <Notes {...inside} clip={clip} from={here?.from ?? 0} until={here ? here.from + here.beats : startOf(song, song.bars + 1)} /> : <div className="lane"><p className="none inside">No clip here.</p></div>}</div>
        <div className="pair-row"><h3>Automation</h3><Automation {...inside} /></div>
        <div className="pair-row"><h3>Stutter fills</h3><Fills {...inside} /></div>
        <div className="pair-row"><h3>Sound</h3><Patch song={song} track={t} act={act} /></div>
      </div>}
    </section>
  );
}

/** A track's clips on the timeline. They're kept until they change, or another one sounds. What moves is drawn on top. */
function Lane({ song, now, track: t, range }: { song: Song; now: Now; track: Track; range: () => [number, number] }) {
  const { placed, colour, rows } = t, paint = trackPaint(colour), away = t.launched !== undefined, faded = away || !!t.muted;
  const runs = useMemo(() => placed.map((p): Run => ({ notes: p.clip.notes, from: p.from, until: p.from + p.beats, every: p.clip.beats, pitches: pitches({ rows }, p.clip.notes) })), [placed, rows]);
  const label = useMemo(() => placed.map((p) => p.clip.name).join(", ") || "empty", [placed]);
  const lit = () => { const at = now.beat(); return faded || t.hushed ? -1 : placed.findIndex((p) => at >= p.from && at < p.from + p.beats); };
  return (
    <Drawing label={`${t.name} on the timeline: ${label}`} when={() => [placed, rows, colour, faded, song.time, lit(), ...range()]}
        notes={(w, h) => ({ runs: faded ? [] : runs, area: { x: 0, y: h > 44 ? 22 : 18, w, h: h - (h > 44 ? 29 : 23) }, view: range(), edge: 1, note: paint.rest.note, lit: { run: lit(), note: paint.lit.note } })}
        draw={(c, w, h, put) => {
          const view = range(), on = lit();
          drawGrid(c, { x: 0, y: 0, w, h }, view, barsIn(song, view));
          c.globalAlpha = faded ? 0.4 : 1; // the timeline isn't what's playing here
          c.font = `${letters.strong} 12px ${letters.font}`;
          const beat = w / (view[1] - view[0]), shown: [name: string, l: number, wide: number, colour: string][] = [];
          placed.forEach((p, i) => {
            const l = Math.max(0, (p.from - view[0]) * beat) + 1, r = Math.min(w, (p.from + p.beats - view[0]) * beat) - 1, look = paint[i === on ? "lit" : "rest"];
            if (r <= l) return;
            c.save();
            c.beginPath();
            c.roundRect(l, 2, r - l, h - 4, 3);
            c.clip();
            c.fillStyle = look.fill;
            c.fillRect(l, 0, r - l, h);
            c.restore();
            if (r - l > 28) shown.push([p.clip.name, l, r - l, look.text]);
          });
          put(c);
          for (const [name, l, wide, ink] of shown) {
            c.fillStyle = ink;
            c.fillText(fit(c, name, wide - 12), l + 7, 15);
          }
        }}
        over={(c, w, h) => drawOver(c, w, h, song, t, range(), now)} />
  );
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
function drawOver(c: CanvasRenderingContext2D, w: number, h: number, song: Song, t: Track, [from, to]: [number, number], now: Now) {
  const beat = w / (to - from), x = (b: number) => (b - from) * beat, at = now.beat(), paint = trackPaint(t.colour), away = t.launched !== undefined;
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
      <Editor song={song} now={now} act={act} track={track} clip={track?.clips[openSlot]} tab={p.tab} onTab={p.onTab} box={p.box} onBox={p.onBox} tall={p.tall} />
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
      <Editor song={song} now={now} act={act} track={track} tab={p.tab} onTab={p.onTab} box={p.box} onBox={p.onBox} tall={p.tall} />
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
