// The editor: one tab at a time. In Song and Clips it's the panel below, which opens and shuts, and there's a bar at the foot
// of the window also while it's shut. In Sound it's always there.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from "react";
import { flushSync } from "react-dom";
import { Blank, Button, Choices, Edge, trackVars, useFrame } from "../look/index.ts";
import { clipBars, clipId, type Keeping } from "./kept.ts";
import { changeBar } from "./bars.ts";
import { cancelItem } from "./leaving.tsx";
import { lettersOf } from "./mixer/letters.ts";
import { Lettered } from "./mixer/sends.tsx";
import { playedOf } from "./notes.ts";
import { channels, nearest, placedAt, runs, sounding, unheard, whyLeaving, type Channel, type Clip, type Tall, type Track } from "./model.ts";
import { Guard, LaneRow } from "./row.tsx";
import { useKeeps } from "./ruler.tsx";
import { PAUSE, useScrolling, zoomKey } from "./scroll.ts";
import { forTrack, type Opened, type Part, type Slots, type TabPart } from "./slot.ts";
import { CopyToClips } from "./tabs/notes.tsx";
import { useSeen, useWide, type Timeline } from "./timeline.ts";
import { DoubleLoop, LoopLength } from "./typed.tsx";

const LEAST = 180; // pixels: as low as it can be dragged
export const OPENS = 240; // it opens at least this high, and the view above scrolls
const USUAL = 344, ABOVE = 230; // pixels. ABOVE: what the view above it always keeps, with the space round it
export const AROUND = 20; // the view's padding above, and the margin above the editor
/** How high the editor is when `wanted`, in a view that high. */
export const heightIn = (around: number, wanted: number) => Math.min(Math.max(OPENS, around - ABOVE), Math.max(LEAST, wanted));

/** What's different in Song. `line`: the timeline above. `asked`: the clip on this track that was last selected there. */
export interface InSong { line: Timeline; asked?: string; addClip: () => void }

/** What it has as the panel below. `onHide`: "Hide". `onName`: the track's name in its bar. `onMixer`: the button that
 *  brings back the mixer, where the panel has taken its room. */
export interface AsPanel { onHide: () => void; onName: () => void; onMixer?: () => void }

/** A press that draws the bar anew: the keyboard goes to what stands there now. */
export const andOn = (change: () => void, to: "name" | "toggle" | "mixer") => {
  flushSync(change);
  document.querySelector<HTMLElement>(to === "toggle" ? "[data-panel=toggle] button" : `button[data-panel=${to}]`)?.focus();
};

/** The chosen track's name in the bar, in its colour, with its letter if something is sent to it. It opens and shuts the
 *  panel. */
export function PanelName({ track, letter, open, onPress }: { track: Channel; letter?: string; open: boolean; onPress: () => void }) {
  const colour = track.id === "main" ? undefined : (track as Track).colour; // Master has none
  return <button type="button" className="track-name" data-panel="name" aria-expanded={open} aria-label={`${letter ? `${letter}, ` : ""}${track.name}: panel`} style={colour === undefined ? undefined : trackVars(colour)} onClick={() => andOn(onPress, "name")}>
    {colour === undefined ? track.name : <Lettered letter={letter} colour={colour}>{track.name}</Lettered>}
  </button>;
}

/** "Mixer" in the bar, in Song and in Sound. It's pressed while the mixer is what the panel shows. */
export const MixerButton = ({ open = false, onPress }: { open?: boolean; onPress: () => void }) => (
  <button type="button" className="panel-mixer" data-panel="mixer" aria-expanded={open} onClick={onPress}>Mixer</button>
);

export const Toggle = ({ open, onPress }: { open: boolean; onPress: () => void }) => (
  // "Hide" leaves the keyboard to what shuts the panel: it goes back to the track's name in the view.
  <span data-panel="toggle"><Button small onPress={() => (open ? onPress() : andOn(onPress, "toggle"))}>{open ? "Hide" : "Show"}</Button></span>
);

/** The panel while it's shut: a bar with the chosen track's name, and in Song "Mixer". `onShow`: "Show", where it opens
 *  something else than the track. */
export function ShutPanel({ track, letter, onOpen, onShow = onOpen, onMixer }: { track: Channel; letter?: string; onOpen: () => void; onShow?: () => void; onMixer?: () => void }) {
  return (
    <section className="panel-shut" aria-label="Panel below">
      <PanelName track={track} letter={letter} open={false} onPress={onOpen} />
      {onMixer && <MixerButton onPress={() => andOn(onMixer, "mixer")} />}
      <span className="gap" />
      <Toggle open={false} onPress={onShow} />
    </section>
  );
}

/** Escape shuts the panel from anywhere in the view, also from outside it. It's listened for on the document: after whatever
 *  has the keyboard, and before the window, where a notice listens. */
export function useEscape(open: boolean, escape: (at: Element) => void) {
  const latest = useRef(escape);
  latest.current = escape;
  useEffect(() => {
    if (!open) return;
    const press = (e: KeyboardEvent) => {
      // A menu that's open takes it, also in the moment before the keyboard has gone into it, and so does picking.
      if (e.key !== "Escape" || e.defaultPrevented || (e.target as Element).matches("input, textarea, select, [contenteditable=true]") || document.querySelector(":popover-open, dialog:modal, .about-bar.ask")) return;
      e.preventDefault();
      latest.current(e.target as Element);
    };
    document.addEventListener("keydown", press);
    return () => document.removeEventListener("keydown", press);
  }, [open]);
}

/** Master has no notes and nothing to stutter, and neither has a send or a bus without a clip of its own. */
function tabsFor(tabs: Slots["tabs"], song: Part["song"], channel: Channel) {
  const track = channel as Track;
  const bare = track.id === "main" || (!!track.noNotes && !track.placed.length && !track.clips.some(Boolean) && song.tracks.some((t) => t.goes?.some((g) => g.to === track.id)));
  const all = forTrack(tabs, track);
  return bare ? all.filter((t) => t.id !== "notes" && t.id !== "fills") : all;
}
/** The one that was chosen, or else the first: the choice stays for a track that has it. */
const openOf = (mine: Slots["tabs"], tab: string) => mine.find((t) => t.id === tab) ?? mine[0]!;
/** The id of the tab that shows for the selected track. */
export function shownTab(tabs: Slots["tabs"], song: Part["song"], selected: string | undefined, tab: string) {
  const track = channels(song).find((t) => t.id === selected);
  return track ? openOf(tabsFor(tabs, song, track), tab).id : tab;
}

/** In Clips it edits the clip that's open, in Sound whatever is playing, and in Song the clip that was asked for, or else that. */
export function Editor({ part, tabs, keeping, track: channel, clip, tab, onTab, opened, tall, inSong, panel, onMixer, keeps: wants = 0 }: { part: Omit<Part, "track" | "kept">; tabs: Slots["tabs"]; keeping: Keeping; track?: Channel; clip?: Clip; tab: string; onTab: (tab: string) => void; opened?: Opened; tall: Tall; inSong?: InSong; panel?: AsPanel;
  onMixer?: () => void; // "Mixer", in Song and in Sound
  keeps?: number }) { // what the view above wants to be whole. In a low window the editor begins lower for it
  // Master has no colour, and no tab of its own asks for one.
  const track = channel as Track | undefined, main = track?.id === "main";
  const { song, now } = part, lane = useRef<HTMLElement>(null), [most, setMost] = useState(USUAL + 100), [usual, setUsual] = useState(USUAL);
  const [barEnd, setBarEnd] = useState<Element | null>(null);
  useLayoutEffect(() => {
    const around = lane.current!.parentElement!, measure = () => {
      setMost(Math.max(OPENS, around.clientHeight - ABOVE));
      if (wants) setUsual(Math.max(OPENS, Math.min(USUAL, around.clientHeight - AROUND - wants)));
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(around);
    return () => watch.disconnect();
  }, [wants]);
  // What's playing can change by itself, but not under a hand.
  const busy = useBusy(lane), last = useRef<{ track: string; id: string }>(undefined), was = track && busy() && last.current?.track === track.id ? last.current.id : undefined;
  const held = track && was !== undefined ? allOf(track).find((c) => clipId(track, c) === was) : undefined;
  // In Song a clip from the grid only shows while it's launched.
  const shown = track && (clip ?? held ?? (inSong && track.placed.find((p) => p.clip.id === inSong.asked)?.clip) ?? ofSong(track, runs(track, now.beat()))
    // With nothing but clips that still wait for their bar, the first of those, which is on the timeline already.
    ?? (inSong ? (nearest(track, now.beat(), [0, Infinity]) ?? track.placed[0])?.clip : track.clips.find((c) => c)));
  last.current = track && shown && { track: track.id, id: clipId(track, shown) };
  const whole = keeping.clip(song, track, shown), near = keeping.near(song, now.beat());
  const zoomed = useSeen(whole, () => whole.zoomed), stays = useKeeps(zoomed, () => lane.current!.querySelector<HTMLElement>(".notes .rows") ?? lane.current!);
  useLayoutEffect(() => { whole.clip = clipBars(song, shown); keeping.shown = track && shown && clipId(track, shown); });
  const step = () => { keeping.step(song, now.beat()); if (track && shown) whole.step(now.clipAt(track, shown) * shown.beats, now.playing && runs(track, now.beat()) === shown); };
  useLayoutEffect(step, []); // the playhead may have gone on while this was away
  useFrame(step);
  useWide(lane, near);
  const end = useSeen(inSong?.line ?? whole, () => inSong?.line.end ?? 0);
  const high = Math.min(most, Math.max(LEAST, tall.tall ?? usual)), share = (px: number) => (Math.min(most, px) - LEAST) / (most - LEAST);
  const edge = <Edge name="Height of the editor" value={share(high)} start={share(usual)} text={`${Math.round(share(high) * 100)} %`} reach={most - LEAST} onTurn={(v) => tall.onTall(v === share(usual) ? undefined : Math.round(LEAST + v * (most - LEAST)))} />;
  const hide = panel && <Toggle open onPress={panel.onHide} />;
  const toMixer = onMixer ? () => andOn(onMixer, "mixer") : panel?.onMixer, mixer = toMixer && <MixerButton onPress={toMixer} />;
  const letters = lettersOf(song);
  const whose = (t: Channel) => (panel ? <PanelName track={t} letter={letters.get(t.id)} open onPress={panel.onName} />
    : <b className="track-name">{t.name}</b>);
  const kind = panel ? "editor panel-open" : "editor";
  if (!track) {
    return (
      <section ref={lane} className={kind} aria-label="Editor" style={{ height: high }}>
        {edge}
        {(hide || mixer) && <div className="bar">{mixer}<span className="gap" />{hide}</div>}
        <Blank title="Nothing selected">Select a track to see its notes and its sound.</Blank>
      </section>
    );
  }
  if (track.leaving) {
    return (
      <section ref={lane} className={kind} aria-label={`${track.name} editor`} style={{ ...trackVars(track.colour), height: high }}>
        {edge}
        <div className="bar">{whose(track)}{mixer}<span className="gap" />{hide}</div>
        <Blank title={`${whyLeaving(track)!.slice(0, -1)}, so it can’t be changed.`} action={cancelItem(part.act, track.leaving)} />
      </section>
    );
  }
  const mine = tabsFor(tabs, song, track), names = mine.map((t) => t.name(track)), on = openOf(mine, tab);
  const placed = inSong && shown ? track.placed.find((p) => p.clip === shown) : undefined;
  const along = inSong && on.along !== undefined ? { line: inSong.line, at: now.beat } : undefined;
  const p: TabPart = {
    ...part, track, barEnd, kept: keeping.of(on.id, track.id), alongSong: !!along, opened: opened?.tab === on.id && opened.track === track.id ? opened : undefined,
    addClip: inSong?.addClip ?? (() => void part.act.addClip(track.id)),
    inSong: along ?? { line: near, at: now.beat },
    inClip: shown && (along
      // Where the clip is in the song. One from the grid plays for as long as there's song.
      ? { ...along, clip: shown, id: clipId(track, shown), from: placed?.from ?? 0, until: placed ? placed.from + placed.beats : end, into: placed?.into ?? 0,
        heard: () => !unheard(track) && (!placed || (track.launched === undefined && placedAt(track, now.beat()) === placed)) }
      : { clip: shown, id: clipId(track, shown), line: whole, at: () => now.clipAt(track, shown) * shown.beats, from: 0, until: shown.beats, into: 0, heard: () => sounding(track, now.beat()) === shown,
        played: placed && playedOf(placed.into ?? 0, placed.beats, shown.beats) }),
  };
  const name = on.name(track);
  return (
    <section ref={lane} className={kind} aria-label={`${track.name} editor`} style={{ ...(!main && trackVars(track.colour)), height: high }}
      onKeyDown={(e) => {
        if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || !on.ofClip || !shown || (e.target as HTMLElement).matches("input, textarea, select")) return;
        if (zoomKey(e.key, whole)) e.preventDefault();
      }}>
      {edge}
      <div className="bar" {...stays}>
        {whose(track)}{mixer}
        <Choices tabs label="What to edit" options={names} value={name} onChoose={(name) => onTab(mine[names.indexOf(name)]!.id)} />
        {/* In the panel "+ Add" stands after the tabs, and in Sound at the end. */}
        {panel && <span className="bar-end" ref={setBarEnd} />}
        {on.ofClip && shown && <ClipName name={shown.name} />}
        {on.ofClip && shown && <LoopLength key={clipId(track, shown)} song={song} clip={shown} at={placed?.from} act={p.act} />}
        {on.ofClip && shown && <DoubleLoop song={song} clip={shown} at={placed?.from} act={p.act} />}
        <span className="gap" />
        {on.ofClip && shown && zoomed && <Button small onPress={() => whole.whole()}>Show all</Button>}
        {on.ofClip && clip && <Button onPress={() => void p.act.putInSong(clip.id!, changeBar(song, now.beat(), true).at)}>Add to Song</Button>}
        {inSong && on.ofClip && shown && <CopyToClips {...p} />}
        {!panel && <span className="bar-end" ref={setBarEnd} />}
        {hide}
      </div>
      {along ? (
        <AlongSong key={`${on.id} ${track.id}`} id={on.id} line={along.line}>
          {on.Rows ? <Guard name={name}><on.Rows {...p} /></Guard>
            : <LaneRow name={on.along!} head={<><h3>{on.along}</h3>{on.Tools && <Guard small name="Tools"><on.Tools {...p} /></Guard>}</>}><on.Show {...p} /></LaneRow>}
        </AlongSong>
      ) : (<>
        {on.Tools && <Guard key={`${on.id} ${track.id} tools`} small name="Tools"><on.Tools {...p} /></Guard>}
        <Guard key={`${on.id} ${track.id}`} name={name}><on.Show {...p} /></Guard>
      </>)}
    </section>
  );
}

/** With room for less than about four letters of it, it isn't shown at all. */
function ClipName({ name }: { name: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const e = ref.current!, look = () => { e.style.visibility = e.scrollWidth > e.clientWidth && e.clientWidth < 4 * parseFloat(getComputedStyle(e).fontSize) * 0.6 ? "hidden" : ""; };
    const watch = new ResizeObserver(look);
    watch.observe(e);
    look();
    return () => watch.disconnect();
  }, [name]);
  return <span ref={ref} className="clip-name" data-hint={name}>{name}</span>;
}

/** What runs along the song, below Song: as wide as the lanes above, and scrolled and zoomed with them. */
function AlongSong({ id, line, children }: { id: string; line: Timeline; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null), wide = useSeen(line, () => line.wide);
  // Left of the lanes: the column under the tracks' names, and the gap.
  useScrolling(ref, line, () => ref.current!.querySelector(".lane")!.getBoundingClientRect().left, true);
  return <div className="along-song scrolls" ref={ref} data-tab={id} style={{ "--wide": `${wide}px` } as CSSProperties}>{children}</div>;
}

/** The clip, unless it's one that's only still heard: that one can't be edited. */
const ofSong = (t: Track, clip?: Clip) => (clip && allOf(t).includes(clip) ? clip : undefined);
const allOf = (t: Track) => [...t.clips, ...t.placed.map((p) => p.clip)].filter((c) => c !== undefined);

/** Whether a drag, or with `scrolls` a scroll or a pinch, is under way in it. What asks is drawn again once that has ended. A pinch that nothing
 *  in it took does nothing: the browser would make the whole page bigger. */
export function useBusy(ref: RefObject<HTMLElement | null>, scrolls = true) {
  const [hand] = useState({ down: false, scrolls: false }), [, look] = useState(0);
  useEffect(() => {
    const e = ref.current!;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const down = () => { hand.down = true; };
    const up = () => { if (hand.down) { hand.down = false; look((n) => n + 1); } };
    const wheel = () => {
      hand.scrolls = true;
      clearTimeout(timer);
      timer = setTimeout(() => { hand.scrolls = false; look((n) => n + 1); }, PAUSE);
    };
    const last = (w: WheelEvent) => { if (w.ctrlKey || w.metaKey) w.preventDefault(); };
    const ups = ["pointerup", "pointercancel", "blur"];
    e.addEventListener("pointerdown", down, true);
    if (scrolls) {
      e.addEventListener("wheel", wheel, { capture: true, passive: true });
      e.addEventListener("wheel", last, { passive: false });
    }
    ups.forEach((u) => addEventListener(u, up));
    return () => {
      clearTimeout(timer);
      e.removeEventListener("pointerdown", down, true);
      e.removeEventListener("wheel", wheel, { capture: true });
      e.removeEventListener("wheel", last);
      ups.forEach((u) => removeEventListener(u, up));
    };
  }, [hand]);
  return () => hand.down || hand.scrolls;
}
