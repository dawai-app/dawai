// Clips and Sound: two more ways to draw the song. None of them keeps anything about it. Song is in song.tsx.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  Amount, Blank, Box, Button, Cable, ClipTile, Drawing, Level, Mute, Solo, Stop, colours, drawNotes, failed, trackPaint, trackVars, useArrows, type MenuItem, type Point,
} from "../look/index.ts";
import { clipMenu } from "./clipmenu.ts";
import { Editor } from "./editor.tsx";
import type { Keeping, Kept } from "./kept.ts";
import { closes, lineOf, notYet, onLine, onRows, pitches, sounding, unheard, type Act, type Clip, type Node, type Now, type Song, type Tall, type Track } from "./model.ts";
import type { Opened, Part, Slots } from "./slot.ts";
import { openSound, useBox } from "./tabs/sound.tsx";

/** What a view gets. `part`: all a tab gets that isn't about one track. `opened`: what a tab was asked to open, until it has. */
export interface ViewProps { part: Omit<Part, "track" | "kept">; keeping: Keeping; selected?: string; onSelect: (track: string) => void; opened?: Opened }
export interface WithEditor { tabs: Slots["tabs"]; tab: string; onTab: (tab: string) => void; tall: Tall }

export const NoTracks = ({ act }: { act: Act }) => (
  <Blank title="No tracks yet" action={[{ name: "Add a track", cannot: notYet(act, "addTrack"), onPress: () => void act.addTrack() }, { name: "Find a sound", cannot: notYet(act, "findSound"), onPress: act.findSound }]}>Add one, or ask an agent to start something.</Blank>
);

/* ---- Clips ---- */

export function ClipsView(p: ViewProps & WithEditor & { openSlot: number; onSlot: (slot: number) => void }) {
  const { part: { song, now, act }, selected, onSelect, openSlot } = p;
  const rows = Math.max(1, ...song.tracks.map((t) => t.clips.length)), arrows = useArrows<HTMLDivElement>({ columns: song.tracks.length });
  if (!song.tracks.length) return <NoTracks act={act} />;
  const track = song.tracks.find((t) => t.id === selected);
  /** Its sound, with the keyboard on what it listens to. That's there a frame or two later. */
  const showTrigger = (t: Track) => {
    onSelect(t.id);
    openSound(p.part.open, t.id, { box: t.nodes[t.listens ?? t.nodes.length - 1]?.id });
    requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>('.editor [data-part="trigger"] button')?.focus()));
  };
  return (
    <>
      <div className="clips scrolls" style={{ "--rows": rows, "--tracks": song.tracks.length } as Record<string, number>}>
        <div className="corner top" />
        <NamesRow {...{ song, selected, onSelect }} />
        <div className="rows">
          {Array.from({ length: rows }, (_, r) => <Button key={r} label={`Launch row ${r + 1}`} cannot={notYet(act, "launchRow")} onPress={() => act.launchRow(r)}>{r + 1}</Button>)}
        </div>
        {/* Enter held down on an empty slot makes one clip, and the keyboard goes to it: the repeats mustn't launch it. */}
        <div className="grid" role="group" aria-label="Clips" {...arrows} onKeyDownCapture={(e) => { if (e.repeat && e.key === "Enter") e.preventDefault(); }}>
          {Array.from({ length: rows }, (_, r) => song.tracks.map((t) => {
            const c = t.clips[r], waits = t.waiting?.slot === r, show = () => { onSelect(t.id); p.onSlot(r); };
            return <ClipTile key={t.id + r} name={c?.name} track={t.colour} trackName={t.name} notes={c && onRows(t, c.notes)} length={c?.beats} pitches={c && pitches(t, c.notes)} loading={c?.loading} problem={c?.problem} note={c?.note} hint={notYet(act, "launch") && "dawai can’t launch clips yet. This opens it below."}
              playing={t.launched === r} unheard={unheard(t)} at={() => (c ? now.clipAt(t, c) : 0)} open={selected === t.id && openSlot === r}
              waiting={waits ? t.waiting : t.waiting?.slot === "stop" && t.launched === r ? t.waiting : undefined}
              onPress={() => { onSelect(t.id); p.onSlot(r); if (c) act.launch(t.id, r); }} onOpen={c && show} onAdd={() => void act.addClip(t.id, r)}
              menu={c && clipMenu({ view: "Clips", act, open: show, launch: () => { show(); act.launch(t.id, r); } })} />;
          }))}
        </div>
        <div className="corner stop"><Button small cannot={notYet(act, "launchRow")} onPress={() => act.launchRow("stop")}>Stop all</Button></div>
        <div className="stops">{song.tracks.map((t) => <Stop key={t.id} track={t.name} waiting={t.waiting?.slot === "stop" ? t.waiting : undefined} stopped={t.launched === "stopped"} cannot={notYet(act, "launch")} onPress={() => act.launch(t.id, "stop")} />)}</div>
        <div className="corner foot">{song.master && <><span>Master</span><Level name="Master level" value={song.master.level} at={song.master.levelAt} text={song.master.levelText} movedBy={song.master.levelBy} meter={now.meter?.("main")} onTurn={(v) => act.level("main", v)} /></>}</div>
        <div className="strips">{song.tracks.map((t) => <Strip key={t.id} {...{ song, now, act }} track={t} onListens={() => showTrigger(t)} />)}</div>
      </div>
      <Editor {...p} track={track} clip={track?.clips[openSlot]} />
    </>
  );
}

const NamesRow = ({ song, selected, onSelect }: Pick<ViewProps, "selected" | "onSelect"> & { song: Song }) => (
  <div className="names">{song.tracks.map((t) => (
    <button key={t.id} type="button" className="track-name" aria-pressed={selected === t.id} style={trackVars(t.colour)} onClick={() => onSelect(t.id)}>{t.name}</button>))}
  </div>
);

function Strip({ song, now, act, track: t, onListens }: { song: Song; now: Now; act: Act; track: Track; onListens: () => void }) {
  const trigger = song.tracks.find((o) => o.id === t.trigger);
  return (
    <div className="strip" style={trackVars(t.colour)}>
      <Level name={`${t.name} level`} value={t.level} at={t.levelAt} text={t.levelText} movedBy={t.levelBy} meter={now.meter?.(t.id)} muted={t.muted} clipped={t.clipped} onSeen={() => act.seen(t.id)} onTurn={(v) => act.level(t.id, v)} />
      <div>
        <span className="two"><Mute track={t.name} on={!!t.muted} onPress={() => act.mute(t.id)} /><Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} /></span>
        <Amount name={`${t.name} pan`} value={t.pan ?? 0.5} at={t.panAt} text={t.panText ?? "Centre"} movedBy={t.panBy} start={0.5} showText={false} onTurn={(v) => act.pan(t.id, v)} />
        {trigger && <Button small kind="quiet" label={`${t.name}: Listens to ${trigger.name}. Show where`} onPress={onListens}>Listens to {trigger.name}</Button>}
        {t.levelBy && !trigger && <span className="dim by" aria-hidden>{t.levelBy === "automation" ? "Automated" : `Moved: ${t.levelBy}`}</span>}
      </div>
    </div>
  );
}

/* ---- Sound ---- */

export function SoundView(p: ViewProps & WithEditor & { macroAt: (id: string) => HTMLElement | null | undefined }) {
  const { part: { song, now, act, open }, keeping, selected, onSelect } = p;
  if (!song.tracks.length) return <NoTracks act={act} />;
  const track = song.tracks.find((t) => t.id === selected);
  return (
    <>
      <div className="sound scrolls">
        <div className="sound-rows">
          <SoundCables song={song} now={now} selected={selected} macroAt={p.macroAt} />
          {song.tracks.map((t) => <SoundRow key={t.id} {...{ song, now, act }} track={t} selected={t.id === selected} kept={keeping.of("sound", t.id)} onSelect={(box, panel) => { if (box) return openSound(open, t.id, { box, panel }); onSelect(t.id); p.onTab("notes"); }} />)}
        </div>
      </div>
      <Editor {...p} track={track} />
    </>
  );
}

/** `onSelect` without a box: the track itself. `panel`: its whole panel, below. */
function SoundRow({ song, now, act, track: t, selected, kept, onSelect }: { song: Song; now: Now; act: Act; track: Track; selected: boolean; kept: Kept; onSelect: (box?: string, panel?: boolean) => void }) {
  const [renaming, rename] = useState<string>(), [{ box }, choose] = useBox(kept);
  const clip: Clip | undefined = sounding(t, now.beat()), arrows = useArrows<HTMLDivElement>("row"), paint = trackPaint(t.colour)[clip ? "lit" : "rest"];
  return (
    <div className={"sound-row" + (selected ? " selected" : "") + (clip ? "" : " silent")} style={trackVars(t.colour)} data-track={t.id}>
      {!t.unreached && <i className="wire" />}
      <button type="button" className={"source" + (clip ? " playing" : "")} aria-pressed={selected} aria-label={`${t.name}: ${clip ? clip.name : "silent"}`} onClick={() => { choose({}); onSelect(); }}>
        <b>{t.name}</b>
        <Drawing moves={() => [clip && now.clipAt(t, clip)]} draw={(c, w, h) => {
          if (!clip) return;
          drawNotes(c, onRows(t, clip.notes), { x: 0, y: 0, w, h }, [0, clip.beats], pitches(t, clip.notes), paint);
          c.fillStyle = colours.dark;
          c.fillRect(now.clipAt(t, clip) * (w - 2), 0, 2, h);
        }} />
      </button>
      <div className="row-nodes" role="group" aria-label={`${t.name}: sound`} {...arrows}>
        {onLine(t).map(({ node: n, at: i, inside }) => <div key={n.id} data-node={i}><Box selected={selected && box === n.id} onOpen={() => onSelect(n.id, true)} menu={boxMenu(act, t.id, n, () => onSelect(n.id, true), () => rename(n.id))}
          onRename={renaming === n.id ? (name) => closes(name && name !== n.name ? act.renameBox(t.id, n.id, name) : undefined, () => rename(undefined)) : undefined}
           name={n.name} track={t.colour} state={n.state ?? failedIn(inside)} progress={n.progress} moved={song.macros.some((m) => m.moves.some((v) => v.track === t.id && lineOf(t, v.node) === i))} onPress={() => onSelect(n.id)} /></div>)}
      </div>
      <div className="out"><Level along="right" name={`${t.name} level`} value={t.level} at={t.levelAt} text={t.levelText} meter={now.meter?.(t.id)} muted={t.muted} clipped={t.clipped} onSeen={() => act.seen(t.id)} onTurn={(v) => act.level(t.id, v)} /></div>
    </div>
  );
}

/** What's wrong in a Notes box, when what's in it isn't there to say so. */
const failedIn = (inside: Node[]) => { const many = inside.filter((n) => failed(n.state)).length; return many ? `${many} failed` : undefined; };

/** What can be done with a box from its row. Connecting it and moving it are for the patch, where there's room to see it. */
const boxMenu = (act: Act, track: string, n: Node, open: () => void, rename: () => void): MenuItem[] => [
  ...(failed(n.state) ? [{ name: "Start it again", cannot: notYet(act, "restart"), onPress: () => act.box(track, n.id, "restart") }] : []),
  { name: "Open", keys: "↩", onPress: open }, { name: "Rename", keys: "⌘R", onPress: rename },
  { name: n.off ? "Switch on" : "Switch off", keys: "0", disabled: failed(n.state), onPress: () => act.box(track, n.id, "switch") },
  { name: "Duplicate", keys: "⌘D", cannot: notYet(act, "duplicate"), onPress: () => act.box(track, n.id, "duplicate") }, { name: "Turn into a sample…", cannot: notYet(act, "sample"), onPress: () => act.box(track, n.id, "sample") },
  { name: "Remove", keys: "⌫", cannot: notYet(act, "remove"), onPress: () => act.box(track, n.id, "remove") },
];

interface Way { kind: "control" | "trigger"; from: Point; by: Point[]; to: Point; track?: number; state?: "high" | "silent" | "faded" }

/** Pale cables show what macros move, coloured ones who listens to whom. None goes behind a box: from a knob they go down
 *  a channel beside the macros, along the gap above the track, and into the box. The selected track's are bright. Pointing
 *  at a macro brings out what it moves, also through other macros. */
function SoundCables({ song, now, selected, macroAt }: { song: Song; now: Now; selected?: string; macroAt: (id: string) => HTMLElement | null | undefined }) {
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
      const seen = scrolls.getBoundingClientRect(), { left, right } = seen, found: Way[] = []; // none turns up or down further left, and one that goes on past the right is cut off
      svg.current!.style.clipPath = `inset(0 ${Math.max(0, innerWidth - right)}px 0 0)`; // one to a box further right is cut off with its row
      const part = (track: string, what: string) => {
        const r = rows.querySelector(`[data-track="${CSS.escape(track)}"] ${what}`)?.getBoundingClientRect();
        return r && r.top >= seen.top - 4 && r.bottom <= seen.bottom + 4 ? r : undefined; // scrolled away: no cable
      };
      const boxAt = (track: string, node: number) => part(track, `[data-node="${node}"]`);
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
        // One cable to each box, however much it moves in there.
        const ends = new Map(m.moves.flatMap((to) => { const t = song.tracks.find((o) => o.id === to.track), node = t ? lineOf(t, to.node) : -1; return node < 0 ? [] : [[`${to.track} ${node}`, { track: to.track, node }]]; }));
        for (const to of ends.values()) {
          const n = boxAt(to.track, to.node);
          if (!n) continue;
          const y = gap(to.track, m.id), end = n.left + n.width / 2;
          if (end < left) continue; // it would come down over the macros
          found.push({ kind: "control", from: { x: k.right + 2, y: middle }, by: [{ x, y: middle }, { x, y }, { x: end, y }], to: { x: end, y: n.top },
            state: pointed === undefined ? (to.track === selected ? "high" : undefined) : moving.has(m.id) ? "high" : "faded" });
        }
      });
      for (const t of song.tracks) {
        const heard = song.tracks.find((o) => o.id === t.trigger), n = boxAt(t.id, lineOf(t, t.listens ?? onLine(t).at(-1)?.at ?? -1)), out = heard && part(heard.id, ".out");
        if (!heard || !n || !out) continue;
        const x = out.left - 14 - listened.indexOf(heard) * 4, y = gap(t.id, heard.id), end = n.right - 12;
        if (Math.min(x, end) < left) continue; // the same, at either end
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
