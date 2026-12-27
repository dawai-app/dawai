// Clips and Sound: two more ways to draw the song. None of them keeps anything about it. Song is in song.tsx.
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import {
  Amount, BackButton, Blank, Button, Cable, Level, Mute, Solo, Stop, trackVars, type Point,
} from "../look/index.ts";
import { ClipGrid, gridRows, RowHeads } from "./clipgrid.tsx";
import { useConnects } from "./connecting.tsx";
import { Editor, ShutPanel, useEscape } from "./editor.tsx";
import type { Keeping } from "./kept.ts";
import { useLow } from "./layout.ts";
import { Goes, saidLeaving, useLeavingMenu } from "./leaving.tsx";
import { channels, drawn, heardAt, lineOf, listeners, notYet, reachesNothing, sounding, typing, wayBack, whyLeaving, type Act, type Channel, type Now, type Song, type Tall, type Track } from "./model.ts";
import type { Opened, Part, Slots } from "./slot.ts";
import { heardSays } from "./listens.tsx";
import { openSound } from "./tabs/sound.tsx";
import { SoundRow } from "./soundrow.tsx";
import { WhereItGoes } from "./goes.tsx";
import { nameAloud, TrackName } from "./trackname.tsx";

/** What a view gets. `part`: all a tab gets that isn't about one track. `opened`: what a tab was asked to open, until it has. */
export interface ViewProps { part: Omit<Part, "track" | "kept">; keeping: Keeping; selected?: string; onSelect: (track: string) => void; opened?: Opened }
export interface WithEditor { tabs: Slots["tabs"]; tab: string; onTab: (tab: string) => void; tall: Tall;
  open: boolean; onOpen: (open: boolean) => void } // the panel below, in Song and Clips

export const NoTracks = ({ act }: { act: Act }) => (
  <Blank title="No tracks yet" action={[{ name: "Add a track", cannot: notYet(act, "addTrack"), onPress: () => void act.addTrack() }, { name: "Search sounds", cannot: notYet(act, "findSound"), onPress: act.findSound }]}>Add one, or ask an agent to start something.</Blank>
);

/* ---- Clips ---- */

/** What the grid needs for one row whole and half of the next: the names, those rows, "Stop all" and the mixer, as
 *  `.clips` in views.css has them, and a little for a scroll bar. */
const ROW_AND_A_HALF = 34 + 64 + 6 + 32 + 30 + 112 + 10;
/** In a low window the mixer gives way, and the panel begins low enough for every clip and the row of Stop buttons. */
const allClips = (rows: number) => 34 + rows * 64 + 32 + 30 + 10;

export function ClipsView(p: ViewProps & WithEditor & { openSlot: number; onSlot: (slot: number) => void }) {
  const { part: { song, now, act }, selected, onSelect, openSlot, open, onOpen } = p;
  const connects = useConnects(), gave = useLow() && open;
  const rows = gridRows(song);
  const tracks = drawn(song), page = useRef<HTMLDivElement>(null);
  const nameOf = (track: string) => page.current?.querySelector<HTMLElement>(`[data-track-name="${CSS.escape(track)}"]`);
  const close = () => {
    flushSync(() => onOpen(false));
    if (selected) nameOf(selected)?.focus();
  };
  useEscape(open && !!tracks.length, close);
  // What's chosen stays in sight above the panel: its track, and the clip that's open.
  useEffect(() => {
    if (!open || !selected) return;
    const frame = requestAnimationFrame(() => [nameOf(selected), page.current?.querySelector<HTMLElement>(".tile.open")].forEach((e) => e?.scrollIntoView({ block: "nearest", inline: "nearest" })));
    return () => cancelAnimationFrame(frame);
  }, [open, selected, openSlot]);
  if (!tracks.length) return <NoTracks act={act} />;
  const track = selected === "main" ? song.master : tracks.find((t) => t.id === selected);
  /** A track's name opens the panel with that track, and the same name again shuts it. */
  const openOn = (id: string) => {
    onSelect(id); // also when it's the chosen one already: now the person has chosen it
    onOpen(!(open && selected === id));
  };
  const showMaster = () => {
    flushSync(() => { if (!(open && selected === "main")) p.onTab("sound"); openOn("main"); });
    // In a low window the mixer has gone, with the name that had the keyboard.
    if (!document.activeElement?.checkVisibility()) document.querySelector<HTMLElement>("button[data-panel=name]")?.focus();
  };
  /** A clip that's opened: its notes, if the panel was shut. */
  const openClip = () => { if (!open) p.onTab("notes"); onOpen(true); };
  const below = track ?? tracks[0]!;
  /** Its sound, with the keyboard on what it listens to. That's there a frame or two later. */
  const showTrigger = (t: Track, box: string) => {
    onSelect(t.id);
    openSound(p.part.open, t.id, { box });
    requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(`.editor [data-listens="${CSS.escape(box)}"] select`)?.focus()));
  };
  return (
    <>
      <div ref={page} className={"clips scrolls" + (gave ? " gave" : "")} style={{ "--rows": rows, "--tracks": tracks.length } as Record<string, number>}>
        <div className="corner top" />
        <NamesRow {...{ song, act, selected, open }} onPress={openOn} />
        <RowHeads song={song} act={act} />
        <ClipGrid song={song} now={now} act={act} selected={selected} openSlot={openSlot} onSelect={onSelect} onSlot={p.onSlot} onShow={openClip} />
        <div className="corner stop"><Button small cannot={notYet(act, "launchRow")} onPress={() => act.launchRow("stop")}>Stop all</Button></div>
        <div className="stops">{tracks.map((t) => <Stop key={t.id} track={t.name} waiting={t.waiting?.slot === "stop" ? t.waiting : undefined} stopped={t.launched === "stopped"} cannot={notYet(act, "launch")} onPress={() => act.launch(t.id, "stop")} />)}</div>
        <div className="corner foot">{song.master && <><button type="button" className="master-name" data-track-name="main" aria-expanded={open && selected === "main"} aria-pressed={selected === "main"} aria-label="Master: show its sound" onClick={showMaster}>Master</button><Level name="Master level" value={song.master.level} at={song.master.levelAt} says={song.master.levelSays} mover={song.master.levelMover} coming={song.master.levelComing} text={song.master.levelText} movedBy={song.master.levelBy} back={wayBack(act, song.master.levelBack)} meter={now.meter?.("main")} clipped={song.master.clipped} onSeen={act.clearClipped} onTurn={(v) => act.level("main", v)} onType={typing(song.master.levelRead, (v, exact) => act.level("main", v, exact))} menu={connects.menu({ track: "main", setting: "level" })} /></>}</div>
        <div className="strips">{tracks.map((t) => <Strip key={t.id} {...{ song, now, act }} track={t} onListens={(box) => showTrigger(t, box)} />)}</div>
      </div>
      {open ? <Editor {...p} track={track} clip={track?.clips[openSlot]} keeps={gave ? allClips(rows) : ROW_AND_A_HALF} panel={{ onHide: close, onName: () => onOpen(false), ...(gave && { onMixer: close }) }} />
        : <ShutPanel track={below} onOpen={() => { onSelect(below.id); onOpen(true); }} />}
    </>
  );
}

const NamesRow = ({ song, act, selected, open, onPress }: { song: Song; act: Act; selected?: string; open: boolean; onPress: (track: string) => void }) => (
  <div className="names">{drawn(song).map((t) => <Name key={t.id} track={t} act={act} selected={selected === t.id} open={open && selected === t.id} onPress={() => onPress(t.id)} />)}</div>
);

function Name({ track: t, act, selected, open, onPress }: { track: Track; act: Act; selected: boolean; open: boolean; onPress: () => void }) {
  const { props, menu } = useLeavingMenu(act, t);
  return (<>
    <button type="button" className={"track-name" + (t.leaving ? " leaving" : t.coming?.whole ? " coming" : "")} data-drop-track={t.id} data-track-name={t.id} aria-expanded={open} aria-pressed={selected} aria-label={t.leaving ? `${nameAloud(t)}, ${saidLeaving(t.leaving)}` : nameAloud(t)} style={trackVars(t.colour)} onClick={onPress} {...props}><TrackName track={t} /></button>
    {menu}
  </>);
}

function Strip({ song, now, act, track: t, onListens }: { song: Song; now: Now; act: Act; track: Track; onListens: (box: string) => void }) {
  const connects = useConnects(), why = whyLeaving(t);
  // Each thing it listens to once, with the first box that does.
  const heard = new Map<string, string>();
  for (const { node, hears } of listeners(t)) if (hears.from.length) { const name = heardSays(song, hears.from); if (!heard.has(name)) heard.set(name, node.id); }
  /** Why one of them can't be turned. It's said to whoever points at it, and to a screen reader. */
  const stays = (still: boolean | undefined, what: "level" | "pan") => {
    const says = still ? `Something else had this ${what}, so it can’t be turned before ${t.name} goes.` : undefined;
    return says ? { className: "still", title: says, role: "group", "aria-label": says } : { className: "stands" };
  };
  return (
    <div className={"strip" + (why ? " leaving" : t.coming?.whole ? " coming" : "")} data-drop-track={t.id} style={trackVars(t.colour)}>
      {/* What's still heard can be turned down and panned, unless something else has had it: see `Strip` in going.ts. */}
      <div {...stays(t.levelStill, "level")}><div className="stands" inert={t.levelStill}><Level name={`${t.name} level`} value={t.level} at={t.levelAt} says={t.levelSays} mover={t.levelMover} coming={t.levelComing} text={t.levelText} movedBy={t.levelBy} back={wayBack(act, t.levelBack)} noMark meter={now.meter?.(t.id)} muted={t.muted || t.hushed || reachesNothing(t)} peaks={now.peaks?.(t.id)} peaksUnsaid={now.playing} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "level" })} /></div></div>
      <div>
        <span className="two"><Mute track={t.name} on={!!t.muted} back={wayBack(act, t.muteBack)} coming={t.muteComing} cannot={why} onPress={() => act.mute(t.id)} /><Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} /></span>
        <div {...stays(t.panStill, "pan")}><div className="stands" inert={t.panStill}><Amount name={`${t.name} pan`} value={t.pan ?? 0.5} at={t.panAt} says={t.panSays} mover={t.panMover} coming={t.panComing} text={t.panText ?? "Centre"} movedBy={t.panBy} back={wayBack(act, t.panBack)} start={0.5} showText={false} onTurn={(v) => act.pan(t.id, v)} onType={typing(t.panRead, (v, exact) => act.pan(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "pan" })} /></div></div>
        {why ? <Goes track={t} act={act} /> : <WhereItGoes song={song} act={act} track={t} />}
        {/* The fourth line: "Held, go back" has it until it's pressed. */}
        {!why && !t.levelBack && [...heard].map(([name, box]) => <Button key={name} small kind="quiet" label={`Sidechain: ${name}, ${t.name}. Show where`} onPress={() => onListens(box)}>Sidechain: {name}</Button>)}
        {t.levelBack && <BackButton name={`Overridden, go back: ${t.name} level, ${t.levelBack.held === undefined ? "automation off" : `to ${t.levelBack.held}`}`} words="Overridden, go back" back={wayBack(act, t.levelBack)!} home=".strip" />}
        {!why && t.levelBy && !heard.size && !t.levelBack && <span className="dim by" aria-hidden>{t.levelBy === "automation" ? "Automated" : `${song.macros.some((m) => m.name === t.levelBy) ? "Mapped" : "Moved"}: ${t.levelBy}`}</span>}
      </div>
    </div>
  );
}

/* ---- Sound ---- */

export function SoundView(p: ViewProps & WithEditor & { macroAt: (id: string) => HTMLElement | null | undefined; pinned?: boolean }) {
  const { part: { song, now, act, open }, keeping, selected, onSelect } = p;
  const [view, narrow] = useNarrow();
  const tracks = drawn(song);
  if (!tracks.length) return <NoTracks act={act} />;
  const track = selected === "main" ? song.master : tracks.find((t) => t.id === selected);
  const row = (t: Channel) => <SoundRow key={t.id} {...{ song, now, act }} track={t} selected={t.id === selected} kept={keeping.of("sound", t.id)} onSelect={(box, panel, keys) => { if (box) return openSound(open, t.id, { box, panel, keys }); onSelect(t.id); p.onTab(t.id === "main" ? "sound" : "notes"); }} />;
  return (
    <>
      <div ref={view} className="sound scrolls">
        <div className={"sound-rows" + (narrow ? " narrow" : "")}>
          <SoundCables song={tracks === song.tracks ? song : { ...song, tracks }} now={now} selected={selected} macroAt={p.macroAt} pinned={p.pinned} />
          {tracks.map(row)}
          {song.master && row(song.master)}
        </div>
      </div>
      <Editor {...p} track={track} />
    </>
  );
}

/** Narrow, the tracks' names take less, on every track alike so that their boxes start in line. */
function useNarrow() {
  const [narrow, set] = useState(false), watch = useRef<ResizeObserver>(null);
  const view = useCallback((e: HTMLDivElement | null) => {
    watch.current?.disconnect();
    if (!e) return;
    watch.current = new ResizeObserver(() => set(e.clientWidth < NARROW));
    watch.current.observe(e);
  }, []);
  return [view, narrow] as const;
}
/** Under this, an ordinary track with five boxes doesn't fit beside the whole drawing of its notes. */
const NARROW = 680;

interface Way { kind: "control" | "trigger"; from: Point; by: Point[]; to: Point; track?: number; state?: "high" | "silent" | "faded" }

/** Pale cables show what macros move, coloured ones who listens to whom. None goes behind a box: from a knob in the pinned row
 *  they go down to the row's foot, left and down the channel beside the tracks, along the gap above the track, and into the
 *  box. While the row is shut there are none from macros. The selected track's are bright. Pointing
 *  at a macro brings out what it moves, also through other macros. */
function SoundCables({ song, now, selected, macroAt, pinned }: { song: Song; now: Now; selected?: string; macroAt: (id: string) => HTMLElement | null | undefined; pinned?: boolean }) {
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
    // What each track's boxes listen to on other tracks, and at which of its own.
    const rowsOf = channels(song); // Master's boxes are moved and listen as a track's do
    const listening = new Map(rowsOf.map((t) => [t.id, listeners(t).flatMap(({ at, hears }) => hears.from.flatMap((id) => {
      const of = heardAt(song, id).track;
      return of && of !== t ? [{ of, at }] : [];
    }))]));
    const listened = song.tracks.filter((o) => [...listening.values()].some((all) => all.some((x) => x.of === o)));
    const measure = () => {
      const seen = scrolls.getBoundingClientRect(), { left, right } = seen, found: Way[] = []; // none turns up or down further left, and one that goes on past the right is cut off
      const foot = rows.querySelector(".sound-row.master")?.getBoundingClientRect().top ?? seen.bottom; // Master stays there, over the tracks
      svg.current!.style.clipPath = `inset(0 ${Math.max(0, innerWidth - right)}px 0 0)`; // one to a box further right is cut off with its row
      const part = (track: string, what: string) => {
        const r = rows.querySelector(`[data-track="${CSS.escape(track)}"] ${what}`)?.getBoundingClientRect();
        return r && r.top >= seen.top - 4 && r.bottom <= (track === "main" ? seen.bottom : foot) + 4 ? r : undefined; // scrolled away: no cable
      };
      const boxAt = (track: string, node: number) => part(track, `:is([data-node="${node}"], [data-nodes~="${node}"])`); // or the “3 more” it's in
      // Each macro and each track that's listened to has its own place in the gap above a row.
      const users = new Map(rowsOf.map((t) => [t.id, [...song.macros.filter((m) => m.moves.some((v) => v.track === t.id)).map((m) => m.id), ...new Set(listening.get(t.id)!.map((x) => x.of.id))]]));
      const gap = (track: string, who: string) => {
        const all = users.get(track) ?? [], top = Math.min(...[".source", ".row-nodes"].map((w) => part(track, w)?.top ?? Infinity));
        return top - 4 - all.indexOf(who) * Math.min(4, 8 / Math.max(1, all.length - 1));
      };
      song.macros.forEach((m, i) => {
        const knob = macroAt(m.id), k = knob?.querySelector(".face")?.getBoundingClientRect();
        const row = knob?.parentElement?.getBoundingClientRect(), foot = knob?.closest(".pinned")?.getBoundingClientRect().bottom;
        if (!k || !row || foot === undefined) return;
        const middle = k.top + k.height / 2;
        if (middle < row.top || middle > row.bottom) return; // scrolled away
        // Each has its own place in the channel left of the tracks, and at the row's foot.
        const others = song.macros.length - 1, step = Math.min(3, 9 / Math.max(1, others));
        const x = left - 2 - (others - i) * step, under = foot + 2 + i * Math.min(3, 6 / Math.max(1, others)), out = k.left - 4;
        // One cable to each box, however much it moves in there.
        const ends = new Map(m.moves.flatMap((to) => {
          const t = rowsOf.find((o) => o.id === to.track), node = t ? lineOf(t, to.node) : -1, n = node < 0 ? undefined : boxAt(to.track, node);
          return n ? [[`${to.track} ${n.left}`, { track: to.track, n }] as const] : [];
        }));
        for (const to of ends.values()) {
          const n = to.n;
          const y = gap(to.track, m.id), end = n.left + n.width / 2;
          if (end < left) continue; // it would come down over the browser
          found.push({ kind: "control", from: { x: k.left - 1, y: middle }, by: [{ x: out, y: middle }, { x: out, y: under }, { x, y: under }, { x, y }, { x: end, y }], to: { x: end, y: n.top },
            state: pointed === undefined ? (to.track === selected ? "high" : undefined) : moving.has(m.id) ? "high" : "faded" });
        }
      });
      for (const t of rowsOf) {
        const drawn = new Set<string>(); // one cable from each track to each box
        for (const { of: heard, at } of listening.get(t.id)!) {
          const n = boxAt(t.id, lineOf(t, at)), out = part(heard.id, ".out");
          if (!n || !out || drawn.has(`${heard.id} ${n.left}`)) continue;
          drawn.add(`${heard.id} ${n.left}`);
          const x = out.left - 14 - listened.indexOf(heard) * 4, y = gap(t.id, heard.id), end = n.right - 12;
          if (Math.min(x, end) < left) continue; // the same, at either end
          found.push({ kind: "trigger", track: heard.colour, state: pointed !== undefined ? "faded" : sounding(heard, now.beat()) ? undefined : "silent",
            from: { x, y: out.top + out.height / 2 }, by: [{ x, y }, { x: end, y }], to: { x: end, y: n.top } });
        }
      }
      set(found.sort((a, b) => Number(a.state === "high") - Number(b.state === "high"))); // bright ones on top
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(rows);
    watch.observe(scrolls);
    rows.addEventListener("fitted", measure);
    addEventListener("scroll", measure, true); // whichever part scrolls: the tracks, the pinned row or the window
    void document.fonts.ready.then(measure);
    return () => {
      watch.disconnect();
      rows.removeEventListener("fitted", measure);
      removeEventListener("scroll", measure, true);
    };
  }, [song.macros, song.tracks, song.master, selected, macroAt, now, playing, pointed, pinned]);
  return <svg ref={svg} className="cables" aria-hidden>{cables.map((c, i) => <Cable key={i} {...c} />)}</svg>;
}
