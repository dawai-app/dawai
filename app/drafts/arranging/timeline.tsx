// Mock-up: the timeline and its clips. Click, drag, trim, split, zoom and scroll all work. It makes no sound.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Actions, ActionsAt, Blank, Button, Drawing, Launch, Level, Mute, Notice, Rename, Solo, colours, drawNotes, drawPlace, drawPlayhead, drawSelected, letters, trackPaint, trackVars, useFrame, type MenuItem,
  trackColours,
} from "../../look/index.ts";
import { moss } from "../../gallery/song.ts";
import { GridMenu, snapTo, stepLong, stepOf, type Grid } from "./grid.tsx";
import { Automation, Fills } from "./lanes.tsx";
import { changeTimes } from "./times.tsx";
import { NoteEditor, withIds } from "./notes.tsx";
import { barAt, barsUntil, clips as usual, endOf, full, put, sections, signatures, split, tempos, tracks as few, trim, useTimes, type Bar, type Clip, type Track } from "./song.ts";

const ask = new URLSearchParams(location.search), state = ask.get("state") ?? "usual";
const EMPTY_BARS = 8, EDGE = 7;
const near = (n: number) => Math.round(n * 960) / 960;

interface Draft { kind: "move" | "copy" | "start" | "end"; was: Clip[]; now: Clip[] }
interface Said { text: string; undo?: boolean }

export function Timeline({ beat, playing, seek, waitingJump, onSeek, onMark }: {
  beat: () => number; playing: boolean; seek: (beat: number) => void; waitingJump?: Bar; onSeek: (bar?: Bar) => void; onMark: (at: number) => void;
}) {
  const first = useMemo(() => (state === "full" ? full() : state === "empty" ? { tracks: [], clips: [] } : { tracks: few, clips: usual }), []);
  const [tracks, setTracks] = useState<Track[]>(first.tracks), [clips, setClips] = useState<Clip[]>(first.clips);
  const [picked, pick] = useState<string[]>(ask.has("open") ? [] : state === "drag" || state === "picked" ? ["c12"] : []), [renaming, rename] = useState<string>();
  const [grid, setGrid] = useState<Grid>({ by: "auto", triplets: false }), [open, setOpen] = useState<string | undefined>(ask.get("open") ?? undefined), [agent, setAgent] = useState(ask.get("agent"));
  const [said, say] = useState<Said>(), [menu, setMenu] = useState<{ at: { x: number; y: number }; clip?: string; track?: string }>();
  const past = useRef<{ clips: Clip[]; tracks: Track[] }[]>([]);
  // Playing carries on in silence past the last clip, so there are always empty bars ahead. They come 8 at a time, so the whole song isn't redrawn smaller at every bar.
  const [extra, setExtra] = useState(0), changed = useTimes(), mark = useRef<{ from: number; to: number }>(undefined);
  const [bars, usually] = useMemo(() => { const all = barsUntil(endOf(clips) + 200 + extra * 4), last = all.findIndex((b) => b.at >= endOf(clips)) + EMPTY_BARS; return [all.slice(0, last + extra), all[last - 1]!.at] as const; }, [clips, extra, changed]); // eslint-disable-line
  useFrame(() => { const b = beat(); if (b >= bars.at(-1)!.at) setExtra(extra + 8); else if (extra && b < usually) setExtra(0); });
  const whole = bars.at(-1)!.at + bars.at(-1)!.long;

  // What's in view, in beats. Read while drawing, so scrolling never goes through React.
  const view = useRef({ from: 0, to: whole }), follow = useRef(true), [zoomed, setZoomed] = useState(false), draft = useRef<Draft>(undefined), [, look] = useState(0);
  const strip = useRef<HTMLDivElement>(null), place = useRef<{ track: number; at: number }>(undefined);
  const show = useCallback((from: number, long: number) => {
    const wide = Math.max(1, Math.min(whole, long)), start = Math.max(0, Math.min(whole - wide, from));
    view.current = { from: start, to: start + wide };
    setZoomed(wide < whole - 0.01);
    look((n) => n + 1);
  }, [whole]);
  const drawn = useRef(false);
  useEffect(() => { if (drawn.current && !zoomed) show(0, whole); drawn.current = true; }, [whole]); // eslint-disable-line
  const zoom = useCallback((by: number, round = beat()) => { const v = view.current, long = (v.to - v.from) * by; show(round - ((round - v.from) / (v.to - v.from)) * long, long); }, [beat, show]);
  useEffect(() => { if (state === "usual" || state === "waiting" || state === "empty" || state === "full") { if (state === "full") show(0, 300); else show(0, whole); } else show(8, open ? 16 : 40); }, []); // eslint-disable-line

  const px = () => (strip.current?.clientWidth ?? 800) / (view.current.to - view.current.from);
  const step = () => stepOf(grid, px()), snap = (b: number, free = false) => snapTo(b, free ? 0 : step(), bars);

  const change = (next: Clip[], text?: string) => { past.current.push({ clips, tracks }); setClips(next); say(text ? { text, undo: true } : undefined); };
  const undo = () => { const was = past.current.pop(); if (was) { setClips(was.clips); setTracks(was.tracks); } say(undefined); };
  const chosen = clips.filter((c) => picked.includes(c.id));

  // The picture of a clip halfway through being put down on others.
  useEffect(() => { if (state !== "drag") return; const c = usual.find((x) => x.id === "c12")!; draft.current = { kind: "move", was: [c], now: [{ ...c, track: "bass", at: 12, long: 12 }] }; }, []);

  const moved = (list: Clip[], by: number, down: number) => {
    const shift = Math.max(by, -Math.min(...list.map((c) => c.at)));
    const at = list.map((c) => tracks.findIndex((t) => t.id === c.track)), rows = Math.max(-Math.min(...at), Math.min(tracks.length - 1 - Math.max(...at), down));
    return list.map((c, i) => ({ ...c, at: near(c.at + shift), track: tracks[at[i]! + rows]!.id }));
  };
  const drop = (d: Draft) => {
    if (d.kind === "copy") { const made = d.now.map((c, i) => ({ ...c, id: c.id + "d" + past.current.length + i })); change(put(clips, made)); pick(made.map((c) => c.id)); }
    else if (JSON.stringify(d.now) !== JSON.stringify(d.was)) change(put(clips, d.now));
  };

  const press = (e: React.PointerEvent<HTMLDivElement>, t: Track) => {
    if (e.button !== 0 || renaming) return;
    const box = e.currentTarget.getBoundingClientRect(), beatOf = (x: number) => view.current.from + (x - box.left) / px(), at = beatOf(e.clientX);
    const hit = clips.find((c) => c.track === t.id && at >= c.at && at < c.at + c.long);
    place.current = undefined;
    if (!hit) { if (!e.shiftKey) pick([]); return; }
    const list = picked.includes(hit.id) ? (e.shiftKey ? picked.filter((id) => id !== hit.id) : picked) : e.shiftKey ? [...picked, hit.id] : [hit.id];
    pick(list);
    if (hit.waiting) return say({ text: "Moss adds this clip at bar 19. Move it and it’s in at once." });
    const fromStart = (at - hit.at) * px(), fromEnd = (hit.at + hit.long - at) * px(), kind = fromStart < EDGE ? "start" : fromEnd < EDGE ? "end" : "move";
    const was = kind === "move" ? clips.filter((c) => list.includes(c.id)) : [hit], home = tracks.indexOf(t);
    const lane = e.currentTarget, begun = e.clientX, up = e.clientY;
    let going = false;
    lane.setPointerCapture(e.pointerId);
    const go = (m: PointerEvent) => {
      if (!going && Math.hypot(m.clientX - begun, m.clientY - up) < 4) return;
      going = true;
      const now = beatOf(m.clientX), free = m.metaKey;
      if (kind === "start") { const s = Math.min(snap(now, free), hit.at + hit.long - 0.125); draft.current = { kind, was, now: [trim(hit, s, hit.at + hit.long)] }; }
      else if (kind === "end") { const s = Math.max(snap(now, free), hit.at + 0.125); draft.current = { kind, was, now: [trim(hit, hit.at, s)] }; }
      else {
        const over = document.elementsFromPoint(m.clientX, m.clientY).map((x) => (x as HTMLElement).dataset?.lane).find(Boolean);
        draft.current = { kind: m.altKey ? "copy" : "move", was, now: moved(was, snap(hit.at + now - at, free) - hit.at, over ? tracks.findIndex((x) => x.id === over) - home : 0) };
      }
      look((n) => n + 1);
    };
    const stop = (keep: boolean) => {
      lane.removeEventListener("pointermove", go);
      lane.removeEventListener("pointerup", done);
      removeEventListener("keydown", escape, true);
      const d = draft.current;
      draft.current = undefined;
      if (d && keep) drop(d);
      look((n) => n + 1);
    };
    const done = () => stop(true), escape = (k: KeyboardEvent) => { if (k.key === "Escape") { k.stopPropagation(); stop(false); } };
    lane.addEventListener("pointermove", go);
    lane.addEventListener("pointerup", done);
    addEventListener("keydown", escape, true);
  };

  const duplicate = (list = chosen) => {
    if (!list.length) return;
    const start = Math.min(...list.map((c) => c.at)), long = Math.max(...list.map((c) => c.at + c.long)) - start, made = list.map((c, i) => ({ ...c, id: c.id + "d" + past.current.length + i, at: c.at + long }));
    change(put(clips, made));
    pick(made.map((c) => c.id));
  };
  const cut = (list = chosen) => { const at = place.current?.at ?? snap(beat()); change(clips.flatMap((c) => (list.includes(c) ? split(c, at) : [c]))); };
  const remove = (list = chosen) => { if (list.length) { change(clips.filter((c) => !list.includes(c)), `Deleted ${list.length > 1 ? `${list.length} clips` : `“${list[0]!.name}”`}.`); pick([]); } };
  const later = (what: string) => say({ text: `${what} is in another mock-up.` });
  const openAt = (id: string, c?: Clip) => { setOpen(id); if (c) pick([c.id]); const b = c ? c.at : barAt(bars, beat()).at; show(b, Math.min(16, whole)); };
  const clipMenu = (c: Clip): MenuItem[] => { const l = picked.includes(c.id) ? chosen : [c]; return [
    { name: "Open", keys: "Enter", onPress: () => openAt(c.track, c) }, { name: "Rename", keys: "Cmd R", onPress: () => rename(c.id) }, { name: "Duplicate", keys: "Cmd D", onPress: () => duplicate(l) }, { name: "Split", keys: "Cmd E", onPress: () => cut(l) },
    { name: "Copy", keys: "Cmd C", onPress: () => {} }, { name: "Copy to Clips", onPress: () => say({ text: `Copied “${c.name}” to row 4 in Clips.`, undo: true }) }, { name: "Add player…", onPress: () => later("Adding a player") }, { name: "Delete", keys: "Delete", onPress: () => remove(l) },
  ]; };
  // A new track takes the first colour no other has, and when all are taken, the next in turn.
  const nextColour = () => { const used = tracks.map((t) => t.colour % trackColours.length), free = trackColours.findIndex((_, i) => !used.includes(i)); return free < 0 ? tracks.length : free; };
  const trackMenu = (t: Track): MenuItem[] => {
    const i = tracks.indexOf(t), swap = (to: number) => { past.current.push({ clips, tracks }); const next = [...tracks]; next.splice(i, 1); next.splice(to, 0, t); setTracks(next); };
    return [
      { name: "Open", keys: "Enter", onPress: () => openAt(t.id) }, { name: "Rename", keys: "Cmd R", onPress: () => rename(t.id) },
      { name: "Duplicate", keys: "Cmd D", onPress: () => { past.current.push({ clips, tracks }); const id = t.id + "2" + past.current.length; setTracks([...tracks.slice(0, i + 1), { ...t, id, name: t.name + " 2", colour: nextColour() }, ...tracks.slice(i + 1)]); setClips([...clips, ...clips.filter((c) => c.track === t.id).map((c) => ({ ...c, id: c.id + id, track: id }))]); } },
      { name: "Add a track after", keys: "Cmd T", onPress: () => addTrack(i + 1) }, { name: "Move up", keys: "Option Up", disabled: i === 0, onPress: () => swap(i - 1) }, { name: "Move down", keys: "Option Down", disabled: i === tracks.length - 1, onPress: () => swap(i + 1) },
      { name: "Delete", keys: "Delete", onPress: () => { const n = clips.filter((c) => c.track === t.id).length; past.current.push({ clips, tracks }); setTracks(tracks.filter((x) => x !== t)); setClips(clips.filter((c) => c.track !== t.id)); say({ text: `Deleted ${t.name}${n ? ` and its ${n === 1 ? "clip" : `${n} clips`}` : ""}.${t.id === "kick" ? " Bass and Chords lost their trigger." : ""}`, undo: true }); } },
    ];
  };
  // Drag a track's name to put it somewhere else. A line shows where.
  const [going, go] = useState<{ id: string; to: number }>(), dragged = useRef(false);
  const lift = (e: React.PointerEvent<HTMLElement>, t: Track) => {
    if (e.button) return;
    const el = e.currentTarget, all = [...el.closest(".lanes")!.querySelectorAll(".song-track")], start = e.clientY;
    let to: number | undefined;
    dragged.current = false;
    const move = (m: PointerEvent) => { if (!dragged.current && Math.abs(m.clientY - start) < 5) return; if (!dragged.current) { dragged.current = true; el.setPointerCapture(m.pointerId); } to = all.filter((s) => { const r = s.getBoundingClientRect(); return m.clientY > r.top + r.height / 2; }).length; go({ id: t.id, to }); };
    const end = (keep: boolean) => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("keydown", esc, true); go(undefined); const i = tracks.indexOf(t); if (!keep || to === undefined || to === i || to === i + 1) return; past.current.push({ clips, tracks }); const next = tracks.filter((x) => x !== t); next.splice(to > i ? to - 1 : to, 0, t); setTracks(next); };
    const up = () => end(true), esc = (k: KeyboardEvent) => { if (k.key === "Escape") { k.stopPropagation(); end(false); } };
    addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("keydown", esc, true);
  };
  const addTrack = (at = tracks.length) => { past.current.push({ clips, tracks }); const id = "new" + past.current.length; setTracks([...tracks.slice(0, at), { id, name: `Track ${tracks.length + 1}`, colour: nextColour() }, ...tracks.slice(at)]); rename(id); };

  const keys = (e: React.KeyboardEvent) => {
    if ((e.target as HTMLElement).matches("input") || inPanel(e)) return;
    const cmd = e.metaKey || e.ctrlKey, side = { ArrowLeft: -1, ArrowRight: 1 }[e.key], down = { ArrowUp: -1, ArrowDown: 1 }[e.key], s = step(), v = view.current;
    const one = (b: number) => stepLong(s, bars, b);
    const select = (p: { track: number; at: number }) => { place.current = p; const c = clips.find((x) => x.track === tracks[p.track]!.id && p.at >= x.at && p.at < x.at + x.long); pick(c ? [c.id] : []); look((n) => n + 1); if (p.at < v.from || p.at >= v.to) show(p.at - (v.to - v.from) / 4, v.to - v.from); };
    if (cmd && e.key === "z") undo();
    else if (cmd && e.key === "d") duplicate();
    else if (cmd && e.key === "e") cut();
    else if (cmd && e.key === "a") pick(clips.map((c) => c.id));
    else if (cmd && e.key === "r") { if (chosen[0]) rename(chosen[0].id); }
    else if (cmd && e.key === "Enter") { if (chosen[0]) { const r = strip.current!.getBoundingClientRect(); setMenu({ at: { x: r.left + (Math.max(v.from, chosen[0].at) - v.from) * px() + 8, y: r.bottom + tracks.findIndex((t) => t.id === chosen[0]!.track) * 59 + 30 }, clip: chosen[0].id }); } }
    else if (e.key === "Delete" || e.key === "Backspace") remove();
    else if (e.key === "Escape") { pick([]); place.current = undefined; }
    else if (e.key === "Enter") { if (chosen[0]) openAt(chosen[0].track, chosen[0]); }
    else if (e.key === "+" || e.key === "=") zoom(0.7);
    else if (e.key === "-" || e.key === "−") zoom(1 / 0.7);
    else if (e.key === "0") show(0, whole);
    else if (e.key.toLowerCase() === "f") { follow.current = true; show(beat() - 1, v.to - v.from); }
    else if (e.altKey && e.shiftKey && side && chosen.length) change(put(clips, chosen.map((c) => trim(c, c.at, Math.max(c.at + 0.25, near(c.at + c.long + side * one(c.at + c.long)))))));
    else if (e.altKey && (side || down) && chosen.length) { const next = moved(chosen, (side ?? 0) * one(chosen[0]!.at), down ?? 0); change(put(clips, next)); }
    else if (side || down) { const p = place.current ?? { track: 0, at: snap(beat()) }; select(place.current ? { track: Math.max(0, Math.min(tracks.length - 1, p.track + (down ?? 0))), at: Math.max(0, side ? snap(p.at + side * one(side < 0 ? p.at - 0.01 : p.at)) : p.at) } : p); }
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  // The track menu's keys, on a track's name.
  const nameKeys = (e: React.KeyboardEvent<HTMLElement>, t: Track) => {
    const cmd = e.metaKey || e.ctrlKey, k = e.key.toLowerCase(), name = cmd ? { r: "Rename", d: "Duplicate", t: "Add a track after" }[k] : e.altKey ? { arrowup: "Move up", arrowdown: "Move down" }[k] : k === "delete" || k === "backspace" ? "Delete" : undefined;
    if (cmd && k === "enter") { const r = e.currentTarget.getBoundingClientRect(); setMenu({ at: { x: r.left, y: r.bottom }, track: t.id }); }
    else if (name) {
      const item = trackMenu(t).find((x) => x.name === name)!, el = e.currentTarget, lanes = el.closest<HTMLElement>(".lanes");
      if (!item.disabled) item.onPress();
      // Moving a row drops the focus. After a delete it goes to the clips.
      if (e.altKey) setTimeout(() => el.focus()); else if (name === "Delete") setTimeout(() => lanes?.focus());
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  // Cmd+T works wherever you are.
  useEffect(() => {
    const add = (e: KeyboardEvent) => { if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "t" && !e.defaultPrevented) { e.preventDefault(); addTrack(); } };
    addEventListener("keydown", add);
    return () => removeEventListener("keydown", add);
  });

  // Scroll sideways and pinch. Following stops when you go elsewhere.
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const e = box.current;
    const wheel = (w: WheelEvent) => {
      const r = strip.current!.getBoundingClientRect(), v = view.current, long = v.to - v.from;
      if (w.ctrlKey || w.metaKey) zoom(Math.exp(w.deltaY * 0.004), v.from + ((w.clientX - r.left) / r.width) * long);
      else if (Math.abs(w.deltaX) > Math.abs(w.deltaY)) { follow.current = false; show(v.from + (w.deltaX / r.width) * long, long); }
      else return;
      w.preventDefault();
    };
    e?.addEventListener("wheel", wheel, { passive: false });
    return () => e?.removeEventListener("wheel", wheel);
  }, [show, zoom]);
  useFrame(() => { const v = view.current, b = beat(), long = v.to - v.from; if (playing && follow.current && !draft.current && long < whole - 0.01 && (b >= v.to || b < v.from)) show(Math.floor(b / long) * long, long); });

  if (!tracks.length) return <Blank title="No tracks yet" action={{ name: "Add a track", onPress: () => addTrack() }}>Add one, or ask an agent to start something.</Blank>;
  const p = place.current, onIt = p && tracks[p.track] ? chosen[0] : undefined, where = p && tracks[p.track] ? `${tracks[p.track]!.name}, bar ${barAt(bars, p.at).number}, ${onIt ? onIt.name : "empty"}` : "";
  const changes = signatures.length > 1 || tempos.length > 1, tall = changes ? 60 : 40;
  return (
    <div className="song scrolls arrange" ref={box} onKeyDown={keys}>
      <div className="pair-row ruler" style={{ height: tall + 4 }}>
        <div className="corner-tools">
          {zoomed && <Button small onPress={() => show(0, whole)}>Whole song</Button>}
          <GridMenu grid={grid} set={setGrid} beat={px()} />
        </div>
        <div ref={strip} className="ruler-strip" style={{ height: tall }} role="slider" tabIndex={0} aria-label="Place in the song" aria-valuemin={1} aria-valuemax={bars.length} aria-valuenow={barAt(bars, beat()).number} aria-valuetext={`Bar ${barAt(bars, beat()).number}`}
          onPointerDown={(e) => {
            // A change of signature or tempo: click opens its panel, dragging moves it to another bar.
            const el = e.currentTarget, r = el.getBoundingClientRect(), beatOf = (m: { clientX: number }) => view.current.from + (m.clientX - r.left) / px(), at = beatOf(e);
            const from = e.clientY - r.top < 40 ? undefined : [...signatures.slice(1), ...tempos.slice(1)].map((m) => m.at).sort((a, b) => b - a).find((m) => m <= at + 3 / px() && (at - m) * px() < 90);
            if (from === undefined) return;
            mark.current = { from, to: from };
            el.setPointerCapture(e.pointerId);
            const others = barsUntil(whole, signatures.filter((s) => s.at !== from));
            const go = (m: PointerEvent) => { if (Math.abs(m.clientX - e.clientX) > 4) mark.current = { from, to: Math.max(others[1]!.at, snapTo(beatOf(m), "bar", others)) }; };
            const up = () => {
              const to = mark.current!.to, move = <T extends { at: number }>(list: T[]) => (list.some((x) => x.at === from) ? [...list.filter((x) => x.at !== from && x.at !== to), { ...list.find((x) => x.at === from)!, at: to }].sort((a, b) => a.at - b.at) : list);
              el.removeEventListener("pointermove", go);
              if (to !== from) changeTimes({ signatures: move(signatures), tempos: move(tempos) }); else onMark(from);
              setTimeout(() => (mark.current = undefined));
            };
            el.addEventListener("pointermove", go);
            el.addEventListener("pointerup", up, { once: true });
          }}
          onClick={(e) => { if (mark.current) return; const r = e.currentTarget.getBoundingClientRect(), bar = barAt(bars, view.current.from + (e.clientX - r.left) / px()); if (playing) onSeek(bar); else seek(bar.at); }}>
          <Drawing draw={(c, w, h) => drawRuler(c, w, h, bars, view.current, beat(), waitingJump, mark.current)} />
        </div>
      </div>
      <div className="lanes" role="application" tabIndex={0} aria-label="Clips on the timeline. Arrows move the place">
        <span className="spoken" role="status">{where}</span>
        {tracks.map((t, i) => (
          <section key={t.id} className={"song-track" + (open === t.id ? " open" : "") + (going?.to === i ? " drop-before" : going?.to === tracks.length && i === tracks.length - 1 ? " drop-after" : "") + (going?.id === t.id ? " moving" : "")} style={trackVars(t.colour)} aria-label={t.name}>
            <div className="pair-row">
              <div className="head two-rows" onContextMenu={(e) => { e.preventDefault(); setMenu({ at: { x: e.clientX, y: e.clientY }, track: t.id }); }}>
                {renaming === t.id ? <Rename label="Track name" name={t.name} onDone={(name) => { if (name) setTracks(tracks.map((x) => (x === t ? { ...t, name } : x))); rename(undefined); }} />
                  : <button type="button" className="track-name" aria-expanded={open === t.id} onPointerDown={(e) => lift(e, t)} onKeyDown={(e) => nameKeys(e, t)} onClick={() => (dragged.current ? undefined : open === t.id ? setOpen(undefined) : openAt(t.id))}>{t.name}</button>}
                <span className="more-button"><Actions small button={<span aria-label={`${t.name} menu`}>⋯</span>} label={`${t.name} menu`} items={trackMenu(t)} /></span>
                <div className="launches" role="group" aria-label={`${t.name} clips`}>{[1, 2, 3].map((n) => <Launch key={n} track={t.colour} label={`Launch row ${n}`} onPress={() => {}}>{n}</Launch>)}</div>
                <div className="mix"><Level along="right" name={`${t.name} level`} value={0.7} text="−4.8 dB" meter={() => 0} onTurn={() => {}} /><Mute track={t.name} on={false} onPress={() => {}} /><Solo track={t.name} on={false} onPress={() => {}} /></div>
              </div>
              <div className="timeline" data-lane={t.id} role="img" aria-label={`${t.name} on the timeline: ${clips.filter((c) => c.track === t.id).map((c) => c.name).join(", ") || "empty"}`}
                onPointerDown={(e) => press(e, t)}
                onPointerMove={(e) => { const at = view.current.from + (e.clientX - e.currentTarget.getBoundingClientRect().left) / px(), c = clips.find((x) => x.track === t.id && at >= x.at && at < x.at + x.long); e.currentTarget.style.cursor = c && !c.waiting && Math.min(at - c.at, c.at + c.long - at) * px() < EDGE ? "ew-resize" : ""; e.currentTarget.title = c && c.long * px() < 40 ? c.name : ""; }}
                onDoubleClick={(e) => { const at = view.current.from + (e.clientX - e.currentTarget.getBoundingClientRect().left) / px(), bar = barAt(bars, at); if (clips.some((c) => c.track === t.id && at >= c.at && at < c.at + c.long)) return openAt(t.id, clips.find((c) => c.track === t.id && at >= c.at && at < c.at + c.long)); const made: Clip = { id: "n" + past.current.length, track: t.id, name: "Clip", notes: [], loop: bar.long, from: 0, at: bar.at, long: bar.long }; change([...clips, made]); pick([made.id]); }}
                onContextMenu={(e) => { e.preventDefault(); const at = view.current.from + (e.clientX - e.currentTarget.getBoundingClientRect().left) / px(), c = clips.find((x) => x.track === t.id && at >= x.at && at < x.at + x.long); if (c) { if (!picked.includes(c.id)) pick([c.id]); setMenu({ at: { x: e.clientX, y: e.clientY }, clip: c.id }); } }}>
                <Drawing draw={(c, w, h) => drawLane(c, w, h, { t, bars, view: view.current, beat: beat(), clips, picked, draft: draft.current, place: place.current?.track === i ? { at: place.current.at, long: stepLong(step(), bars, place.current.at) } : undefined })} />
                {t.id.startsWith("new") && !clips.some((c) => c.track === t.id) && <p className="none">No sound yet. Add one from Sounds.</p>}
                {clips.map((c) => c.id === renaming && c.track === t.id && <div key={c.id} className="rename-clip" style={{ left: Math.max(0, (c.at - view.current.from) * px()) + 4 }}><Rename label="Clip name" name={c.name} onDone={(name) => { if (name) change(clips.map((x) => (x === c ? { ...c, name } : x))); rename(undefined); }} /></div>)}
              </div>
            </div>
            {open === t.id && <div className="inside" onKeyDown={(e) => e.key === "Escape" && !inPanel(e) && setOpen(undefined)}>{(() => {
              const v = view.current, seen = clips.filter((c) => c.track === t.id && c.at < v.to && c.at + c.long > v.from), c = seen.find((x) => picked.includes(x.id)) ?? seen.find((x) => beat() >= x.at && beat() < x.at + x.long) ?? seen[0];
              if (!c) return <div className="pair-row"><h3>{t.rows ? "Steps" : "Notes"}</h3><div className="lane"><p className="none inside">No clip here. Click to make one.</p></div></div>;
              const notes = withIds(c.notes, t.rows ? 0 : 36);
              // The agent's change: up to two notes go, and two come where nothing starts yet. A clip can be short or empty.
              const low = !t.rows && c.loop > 12, going = notes.filter((_, k) => (notes.length > 8 ? k === 4 || k === 8 : k === 1 || k === 3)), like = notes[2] ?? notes[0];
              const free = low ? [6, 12] : Array.from({ length: Math.ceil(c.loop * 2) }, (_, k) => k / 2).filter((b) => b < c.loop && !notes.some((n) => Math.abs(n.at - b) < 0.01)).slice(-2);
              const changing = agent === "waiting" && !!like;
              if (changing) { for (const n of going) n.waiting = "going"; free.forEach((b, k) => notes.push({ ...like, id: "m" + (k + 1), at: b, pitch: low && k ? 44 : like.pitch, waiting: "new" })); }
              const asked = low ? "Thin out the low notes" : "Change the pattern";
              const lanes = { track: t, clip: c, bars, range: (): [number, number] => [view.current.from, view.current.to], beat, grid };
              return <>{!ask.has("auto") && <NoteEditor key={c.id} inSong track={t} clip={c} first={notes} bars={bars} range={() => [view.current.from, view.current.to]} beat={beat} grid={grid} setGrid={setGrid} pickFirst={ask.has("notes") ? 2 : 0} panel={ask.get("panel") ?? undefined}
                agent={changing ? { who: moss, what: `${asked}: ${free.length} new, ${going.length} going`, when: "in 2 bars", act: "Cancel" } : agent === "forward" ? { who: moss, what: `${low ? "Thinned out the low notes" : "Changed the pattern"}. It came forward with your change`, when: "just now", act: "Undo" } : agent === "landed" ? { who: moss, what: "Changed 4 notes", when: "just now", act: "Undo" } : undefined} onAgent={(d) => setAgent(d === "forward" ? d : null)} />}<Automation {...lanes} /><Fills {...lanes} /></>;
            })()}</div>}
          </section>
        ))}
      </div>
      <div className="pair-row add-track"><Button small onPress={() => addTrack()}>Add a track</Button><span /></div>
      {menu && <ActionsAt at={menu.at} label="Menu" items={menu.clip ? clipMenu(clips.find((c) => c.id === menu.clip)!) : trackMenu(tracks.find((t) => t.id === menu.track)!)} onClose={() => setMenu(undefined)} />}
      {said && <Notice actions={said.undo ? [{ name: "Undo", onPress: undo }] : [{ name: "Close", onPress: () => say(undefined) }]}>{said.text}</Notice>}
    </div>
  );
}

/** With a panel or a menu open, keys are for that, not for what's behind it. Just opened, it may not have the focus yet. */
const inPanel = (e: React.KeyboardEvent) => !!(e.target as HTMLElement).closest("[popover]") || !!document.querySelector(":popover-open");
const font = (c: CanvasRenderingContext2D, strong = false) => { c.font = `${strong ? letters.strong : letters.normal} 12px ${letters.font}`; };
const fit = (c: CanvasRenderingContext2D, text: string, wide: number) => { if (c.measureText(text).width <= wide) return text; let n = text.length; while (n > 1 && c.measureText(text.slice(0, n) + "…").width > wide) n--; return text.slice(0, n).trimEnd() + "…"; };

export function drawBars(c: CanvasRenderingContext2D, w: number, h: number, bars: Bar[], view: { from: number; to: number }) {
  const beat = w / (view.to - view.from);
  c.fillStyle = colours.ink;
  let last = -99;
  for (const b of bars) {
    if (b.at + b.long < view.from || b.at > view.to) continue;
    const x = (b.at - view.from) * beat;
    if (x - last >= 7) { c.globalAlpha = (b.number - 1) % 4 === 0 ? 0.2 : 0.12; c.fillRect(Math.round(x), 0, 1, h); last = x; }
    const s = beat > 48 ? 0.25 : beat > 10 ? 1 : 0;
    if (s) for (let q = s; q < b.long - 0.01; q += s) { c.globalAlpha = q % 1 === 0 ? 0.06 : 0.03; c.fillRect(Math.round(x + q * beat), 0, 1, h); }
  }
  c.globalAlpha = 1;
}

function drawRuler(c: CanvasRenderingContext2D, w: number, h: number, bars: Bar[], view: { from: number; to: number }, at: number, jump?: Bar, moving?: { from: number; to: number }) {
  const beat = w / (view.to - view.from), x = (b: number) => (b - view.from) * beat;
  font(c, true);
  sections.forEach((s, i) => {
    const l = Math.max(0, x(s.at)), r = Math.min(w, x(sections[i + 1]?.at ?? bars.at(-1)!.at + bars.at(-1)!.long));
    if (r <= l) return;
    c.fillStyle = i % 2 ? colours.raised : colours.lifted;
    c.fillRect(l, 0, r - l - 1, 19);
    c.fillStyle = colours.ink;
    if (r - l > 24) c.fillText(fit(c, s.name, r - l - 12), l + 6, 14);
  });
  font(c);
  const narrow = Math.min(...bars.filter((b) => b.at >= view.from && b.at < view.to).map((b) => b.long)) * beat, every = [1, 2, 4, 8, 16, 32].find((n) => n * narrow > 34) ?? 64;
  c.fillStyle = colours.dim;
  for (const b of bars) if ((b.number - 1) % every === 0 && b.at >= view.from - 0.01 && b.at < view.to && !(jump && x(b.at) > x(jump.at) - 20 && x(b.at) < x(jump.at) + 62)) c.fillText(String(b.number) + (b.short && b.long * beat > 60 ? " short" : ""), x(b.at) + 4, 33);
  if (h > 44) {
    // Tempo glides are slopes, under the words.
    tempos.forEach((t, i) => { const next = tempos[i + 1]; if (t.then !== "line" || !next) return; c.strokeStyle = colours.dim; c.lineWidth = 1.5; c.beginPath(); c.moveTo(x(t.at), next.bpm > t.bpm ? 57 : 44); c.lineTo(x(next.at), next.bpm > t.bpm ? 44 : 57); c.stroke(); });
    const marks = [...signatures.slice(1).map((s) => ({ at: s.at, text: `${s.top}/${s.bottom}` })), ...tempos.slice(1).map((t) => ({ at: t.at, text: `${t.bpm} bpm` }))];
    // Too close to the next one: only the first of its words, or only its edge.
    const places = [...new Set(marks.map((m) => m.at))].sort((a, b) => a - b);
    for (const [i, place] of places.entries()) {
      const words = marks.filter((m) => m.at === place).map((m) => m.text), l = x(place), room = (i + 1 < places.length ? x(places[i + 1]!) : w + 99) - l - 4;
      const text = [words.join("  "), words[0]! + (words[1] ? " …" : ""), ""].find((t) => c.measureText(t).width + 10 <= room) ?? "", wide = text ? c.measureText(text).width + 10 : 2;
      if (l + wide < 0 || l > w) continue;
      c.fillStyle = colours.raised;
      c.fillRect(l, 40, wide, 19);
      c.fillStyle = colours.edge;
      c.fillRect(l, 40, 1.5, 19);
      c.fillStyle = colours.ink;
      c.fillText(text, l + 6, 54);
    }
  }
  if (moving && moving.to !== moving.from) { c.fillStyle = colours.ink; c.fillRect(x(moving.to) - 1, 19, 2, h - 19); }
  if (jump) {
    const l = x(jump.at), text = "Next bar", wide = c.measureText(text).width + 12;
    c.fillStyle = colours.ground;
    c.fillRect(l, 20, wide, 18);
    c.strokeStyle = colours.ink;
    c.lineWidth = 1.5;
    c.setLineDash([4, 3]);
    c.strokeRect(l + 1, 20.5, wide, 17);
    c.beginPath(); c.moveTo(l + 1, 0); c.lineTo(l + 1, h); c.stroke();
    c.setLineDash([]);
    c.fillStyle = colours.ink;
    c.fillText(text, l + 7, 33);
  }
  drawPlayhead(c, x(at), 0, h);
}

function drawLane(c: CanvasRenderingContext2D, w: number, h: number, { t, bars, view, beat: at, clips, picked, draft, place }: {
  t: Track; bars: Bar[]; view: { from: number; to: number }; beat: number; clips: Clip[]; picked: string[]; draft?: Draft; place?: { at: number; long: number };
}) {
  const beat = w / (view.to - view.from), x = (b: number) => (b - view.from) * beat, paint = trackPaint(t.colour);
  drawBars(c, w, h, bars, view);
  const held = new Set(draft && draft.kind !== "copy" ? draft.was.map((k) => k.id) : []);
  const one = (k: Clip, selected: boolean, faint = false) => {
    if (k.at + k.long <= view.from || k.at >= view.to) return;
    const l = x(k.at) + 1, r = x(k.at + k.long) - 1, seenL = Math.max(-6, l), seenR = Math.min(w + 6, r), look = !k.waiting && !faint && at >= k.at && at < k.at + k.long ? paint.lit : paint.rest;
    c.save();
    c.beginPath();
    c.roundRect(seenL, 2, Math.max(2, seenR - seenL), h - 4, 3);
    c.clip();
    c.fillStyle = k.waiting ? paint.tint : look.fill;
    c.fillRect(seenL, 0, seenR - seenL, h);
    const low = Math.min(...k.notes.map((n) => n.pitch), 60), high = Math.max(...k.notes.map((n) => n.pitch), low + 1), span: [number, number] = t.rows ? [0, t.rows.length - 1] : [low - Math.max(0, Math.floor((11 - high + low) / 2)), high + Math.max(0, Math.ceil((11 - high + low) / 2))];
    if (k.notes.length) for (let s = k.at - k.from; s < k.at + k.long && s < view.to; s += k.loop) {
      if (s + k.loop <= view.from) continue;
      drawNotes(c, k.notes.filter((n) => s + n.at >= k.at - 0.001 && s + n.at < k.at + k.long), { x: 0, y: 22, w, h: h - 29 }, [view.from - s, view.to - s], span, look);
      if (s > k.at + 0.01 && k.loop * beat > 20) { c.fillStyle = look.text; c.beginPath(); c.moveTo(x(s) - 3.5, h - 2); c.lineTo(x(s) + 3.5, h - 2); c.lineTo(x(s), h - 7); c.fill(); } // it starts again here
    }
    c.fillStyle = look.text;
    font(c, true);
    if (seenR - Math.max(0, seenL) > 28) c.fillText(fit(c, k.name, seenR - Math.max(0, seenL) - 12), Math.max(0, seenL) + 7, 15);
    c.restore();
    if (k.waiting) { c.strokeStyle = paint.colour; c.lineWidth = 1.5; c.setLineDash([4, 3]); c.strokeRect(l + 0.5, 2.5, r - l - 1, h - 5); c.setLineDash([]); }
    if (selected) drawSelected(c, { x: l, y: 2, w: Math.max(4, r - l), h: h - 4 });
  };
  for (const k of clips) if (k.track === t.id && !held.has(k.id)) one(k, picked.includes(k.id) && !draft);
  for (const k of draft?.now ?? []) if (k.track === t.id) {
    // What's under it will go.
    c.globalAlpha = 0.75; c.fillStyle = colours.ground; c.fillRect(x(k.at), 0, k.long * beat, h); c.globalAlpha = 1;
    one(k, true, true); // it isn't sounding here yet
  }
  if (place) drawPlace(c, { x: x(place.at) + 7, y: 9, w: Math.max(6, place.long * beat - 14), h: h - 18 });
  drawPlayhead(c, x(at), 0, h);
}
