// The editor below Clips and Sound: one tab at a time.
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { Blank, Button, Choices, Edge, trackVars, useFrame } from "../look/index.ts";
import { clipBars, clipId, type Keeping } from "./kept.ts";
import { changeBar } from "./bars.ts";
import { runs, sounding, type Clip, type Tall, type Track } from "./model.ts";
import { Guard } from "./row.tsx";
import { useKeeps } from "./ruler.tsx";
import { PAUSE, zoomKey } from "./scroll.ts";
import { forTrack, type Opened, type Part, type Slots, type TabPart } from "./slot.ts";
import { useSeen, useWide } from "./timeline.ts";
import { LoopLength } from "./typed.tsx";

const USUAL = 344, LEAST = 180, ABOVE = 230; // pixels. ABOVE: what the view above it always keeps, with the space round it

/** In Clips it edits the clip that's open, and in Sound whatever is playing. */
export function Editor({ part, tabs, keeping, track, clip, tab, onTab, opened, tall }: { part: Omit<Part, "track" | "kept">; tabs: Slots["tabs"]; keeping: Keeping; track?: Track; clip?: Clip; tab: string; onTab: (tab: string) => void; opened?: Opened; tall: Tall }) {
  const { song, now } = part, lane = useRef<HTMLElement>(null), [most, setMost] = useState(USUAL + 100);
  useLayoutEffect(() => {
    const around = lane.current!.parentElement!, measure = () => setMost(Math.max(LEAST + 20, around.clientHeight - ABOVE));
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(around);
    return () => watch.disconnect();
  }, []);
  // What's playing can change by itself, but not under a hand.
  const busy = useBusy(lane), last = useRef<{ track: string; id: string }>(undefined), was = track && busy() && last.current?.track === track.id ? last.current.id : undefined;
  const shown = track && (clip ?? (was === undefined ? undefined : allOf(track).find((c) => clipId(track, c) === was)) ?? runs(track, now.beat()) ?? track.clips.find((c) => c));
  last.current = track && shown && { track: track.id, id: clipId(track, shown) };
  const whole = keeping.clip(song, track, shown), near = keeping.near(song, now.beat());
  const zoomed = useSeen(whole, () => whole.zoomed), keeps = useKeeps(zoomed, () => lane.current!.querySelector<HTMLElement>(".notes .rows") ?? lane.current!);
  useLayoutEffect(() => { whole.clip = clipBars(song, shown); });
  const step = () => { keeping.step(song, now.beat()); if (track && shown) whole.step(now.clipAt(track, shown) * shown.beats, now.playing && runs(track, now.beat()) === shown); };
  useLayoutEffect(step, []); // the playhead may have gone on while this was away
  useFrame(step);
  useWide(lane, near);
  const high = Math.min(most, Math.max(LEAST, tall.tall ?? USUAL)), share = (px: number) => (Math.min(most, px) - LEAST) / (most - LEAST);
  const edge = <Edge name="Height of the editor" value={share(high)} start={share(USUAL)} text={`${Math.round(share(high) * 100)} %`} reach={most - LEAST} onTurn={(v) => tall.onTall(v === share(USUAL) ? undefined : Math.round(LEAST + v * (most - LEAST)))} />;
  if (!track) return <section ref={lane} className="editor" aria-label="Editor" style={{ height: high }}>{edge}<Blank title="Nothing selected">Select a track to see its notes and its sound.</Blank></section>;
  const mine = forTrack(tabs, track), names = mine.map((t) => t.name(track)), on = mine.find((t) => t.id === tab) ?? mine[0]!;
  const p: TabPart = {
    ...part, track, kept: keeping.of(on.id, track.id), openTrack: false, inSong: { line: near, at: now.beat }, opened: opened?.tab === on.id && opened.track === track.id ? opened : undefined,
    inClip: shown && { clip: shown, id: clipId(track, shown), line: whole, at: () => now.clipAt(track, shown) * shown.beats, from: 0, until: shown.beats, into: 0, heard: () => sounding(track, now.beat()) === shown },
  };
  return (
    <section ref={lane} className="editor" aria-label={`${track.name} editor`} style={{ ...trackVars(track.colour), height: high }}
      onKeyDown={(e) => {
        if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || !on.ofClip || !shown || (e.target as HTMLElement).matches("input, textarea, select")) return;
        if (zoomKey(e.key, whole)) e.preventDefault();
      }}>
      {edge}
      <div className="bar" {...keeps}>
        <b className="track-name">{track.name}</b>
        <Choices tabs label="What to edit" options={names} value={on.name(track)} onChoose={(name) => onTab(mine[names.indexOf(name)]!.id)} />
        {on.ofClip && shown && <span className="clip-name" title={shown.name}>{shown.name}</span>}
        {on.ofClip && shown && <LoopLength key={clipId(track, shown)} song={song} clip={shown} act={p.act} />}
        <span className="gap" />
        {on.ofClip && shown && zoomed && <Button small onPress={() => whole.whole()}>Whole clip</Button>}
        {on.ofClip && clip && <Button onPress={() => void p.act.putInSong(clip.id!, changeBar(song, now.beat(), true).at)}>Put in the song</Button>}
      </div>
      {on.Tools && <Guard key={`${on.id} ${track.id} tools`} small name="Tools"><on.Tools {...p} /></Guard>}
      <Guard key={`${on.id} ${track.id}`} name={on.name(track)}><on.Show {...p} /></Guard>
    </section>
  );
}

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
