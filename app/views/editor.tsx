// The editor below Clips and Sound: one tab at a time.
import { useLayoutEffect, useRef, useState } from "react";
import { Blank, Button, Choices, Edge, trackVars, useFrame } from "../look/index.ts";
import { clipId, type Keeping } from "./kept.ts";
import { notYet, sounding, type Clip, type Tall, type Track } from "./model.ts";
import { Guard } from "./row.tsx";
import { forTrack, type Opened, type Part, type Slots, type TabPart } from "./slot.ts";
import { useWide } from "./timeline.ts";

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
  const shown = track && (clip ?? sounding(track, now.beat()) ?? track.clips.find((c) => c));
  const whole = keeping.clip(song, track, shown), near = keeping.near(song, now.beat());
  const step = () => keeping.step(song, now.beat());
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
    <section ref={lane} className="editor" aria-label={`${track.name} editor`} style={{ ...trackVars(track.colour), height: high }}>
      {edge}
      <div className="bar">
        <b className="track-name">{track.name}</b>
        <Choices tabs label="What to edit" options={names} value={on.name(track)} onChoose={(name) => onTab(mine[names.indexOf(name)]!.id)} />
        {on.ofClip && shown && <span>{shown.name}</span>}
        <span className="gap" />
        {on.ofClip && clip && <Button cannot={notYet(p.act, "putInSong")}>Put in the song</Button>}
      </div>
      {on.Tools && <Guard key={`${on.id} ${track.id} tools`} small name="Tools"><on.Tools {...p} /></Guard>}
      <Guard key={`${on.id} ${track.id}`} name={on.name(track)}><on.Show {...p} /></Guard>
    </section>
  );
}
