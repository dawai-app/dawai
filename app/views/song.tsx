// Song: every track's clips along the song, and what's inside the one that's open.
import { useLayoutEffect, useRef } from "react";
import { Launch, Level, Mute, Solo, trackVars, useArrows } from "../look/index.ts";
import { clipId } from "./kept.ts";
import { Lane, says } from "./lane.tsx";
import { nearest, notYet, placedAt, unheard, type Placed, type Track } from "./model.ts";
import { LaneRow, Guard } from "./row.tsx";
import { Corner, Ruler } from "./ruler.tsx";
import { useScrolling } from "./scroll.ts";
import { forTrack, type LanePart, type Slots, type TabPart } from "./slot.ts";
import { useSeen, type Timeline } from "./timeline.ts";
import { NoTracks, type ViewProps } from "./views.tsx";

/** The track that's open. `at`: at the clip that starts there, not the one that's playing. */
export interface OpenTrack { track: string; at?: number }

export function SongView({ slots, part, keeping, selected, onSelect, opened, open, onOpen, line }: ViewProps & { slots: Slots; open?: OpenTrack; onOpen: (open?: OpenTrack) => void; line: Timeline }) {
  const page = useRef<HTMLDivElement>(null), { song } = part;
  useScrolling(page, line, () => page.current!.querySelector(".ruler-strip")!.getBoundingClientRect().left, !!song.tracks.length);
  if (!song.tracks.length) return <NoTracks act={part.act} />;
  return (
    <div className="song scrolls" ref={page}>
      <div className="pair-row ruler">
        <Corner line={line} snap={part} />
        <Ruler song={song} now={part.now} act={part.act} line={line} />
      </div>
      {song.tracks.map((t) => {
        const isOpen = open?.track === t.id;
        return <SongTrack key={t.id} slots={slots} open={isOpen ? open : undefined} selected={t.id === selected} onSelect={() => onSelect(t.id)} opened={opened?.track === t.id ? opened : undefined}
          part={(slot) => ({ ...part, track: t, line, kept: keeping.of(slot, t.id) })}
          onOpen={(at) => {
            onSelect(t.id);
            if (at === undefined && isOpen) return onOpen();
            if (!isOpen) line.open(at);
            else if (!line.shows(at!)) {
              line.reveal(at!);
              if (!line.shows(part.now.beat())) line.following = false;
            }
            onOpen({ track: t.id, at });
          }} />;
      })}
    </div>
  );
}

/** `part`: for one slot, by its name. `onOpen`: opens it at the clip there, or without a beat, opens or closes it. */
function SongTrack({ slots, part, open, selected, opened, onSelect, onOpen }: { slots: Slots; part: (slot: string) => LanePart; open?: OpenTrack; selected: boolean; opened: TabPart["opened"]; onSelect: () => void; onOpen: (at?: number) => void }) {
  const p = part("over"), { track: t, now, act, line } = p, playing = typeof t.launched === "number" ? t.launched : -1, arrows = useArrows<HTMLDivElement>("row");
  return (
    <section className={"song-track" + (open ? " open" : "") + (selected ? " selected" : "")} style={trackVars(t.colour)} aria-label={t.name}
      onClick={(e) => { if (!(e.target as Element).closest(".head")) onSelect(); }} // by keyboard, the name does
      onDoubleClick={(e) => {
        const lane = (e.target as Element).closest(".timeline"), clip = lane && clipThere(t, line.beatAt(e.clientX - lane.getBoundingClientRect().left));
        if (clip) onOpen(clip.from);
      }}>
      <div className="pair-row">
        <div className="head">
          <button type="button" className="track-name" aria-expanded={!!open} aria-current={selected || undefined} onClick={() => onOpen()}>{t.name}</button>
          <div className="launches" role="group" aria-label={`${t.name} clips`} {...arrows}>
            {t.clips.slice(0, 3).map((c, i) => c && <Launch key={i} track={t.colour} label={`Launch ${c.name}`} playing={playing === i} unheard={unheard(t)} waiting={t.waiting?.slot === i} cannot={notYet(act, "launch")} onPress={() => act.launch(t.id, i)}>{i + 1}</Launch>)}
          </div>
          <div className="mix">
            <Level along="right" name={`${t.name} level`} value={t.level} at={t.levelAt} text={t.levelText} meter={now.meter?.(t.id)} muted={t.muted} clipped={t.clipped} onSeen={() => act.seen(t.id)} onTurn={(v) => act.level(t.id, v)} />
            <span className="two"><Mute track={t.name} on={!!t.muted} onPress={() => act.mute(t.id)} /><Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} /></span>
          </div>
        </div>
        <div className="timeline" onPointerMove={(e) => { // pointing at a clip says in full what may not fit on it
          const on = clipThere(t, line.beatAt(e.clientX - e.currentTarget.getBoundingClientRect().left))?.clip, words = on && says(on);
          e.currentTarget.title = words ? `${on.name}: ${words}` : "";
        }}>
          <Lane part={p} over={slots.over} />
        </div>
      </div>
      {open && <Inside slots={slots} part={part} at={open.at} opened={opened} />}
    </section>
  );
}

const clipThere = (t: Track, beat: number): Placed | undefined => t.placed.find((p) => beat >= p.from && beat < p.from + p.beats);

/** The rows of an open track: every tab, and the lanes among them. */
function Inside({ slots, part, at, opened }: { slots: Slots; part: (slot: string) => LanePart; at?: number; opened: TabPart["opened"] }) {
  const { track: t, now, line } = part("over"), end = useSeen(line, () => line.end), box = useRef<HTMLDivElement>(null);
  // Only what the lane above shows: the clip it was opened at while that's in sight, then one playing from Clips, then the
  // one in sight that's nearest the playhead.
  const asked = t.placed.find((p) => p.from === at), seen = useSeen(line, () => !!asked && asked.from < line.view[1] && asked.from + asked.beats > line.view[0]);
  const launched = !seen && typeof t.launched === "number" ? t.clips[t.launched] : undefined; // it goes on for as long as there's song
  const near = useSeen(line, () => nearest(t, now.beat(), line.view)?.from ?? -1), here = seen ? asked : launched ? undefined : t.placed.find((p) => p.from === near && !p.waiting);
  const clip = launched ?? here?.clip;
  useLayoutEffect(() => { if (opened) box.current!.querySelector(`[data-tab="${opened.tab}"]`)?.scrollIntoView({ block: "nearest" }); }, [opened]);
  const along = { line, at: now.beat };
  const rows = [
    ...forTrack(slots.tabs, t).map((tab) => ({ order: tab.row?.order ?? tab.order, id: tab.id, show: () => {
      const name = tab.row?.name ?? tab.name(t), p: TabPart = {
        ...part(tab.id), openTrack: true, inSong: along, opened: opened?.tab === tab.id ? opened : undefined,
        inClip: clip && { ...along, clip, id: clipId(t, clip), from: here?.from ?? 0, until: here ? here.from + here.beats : end, into: here?.into ?? 0,
          heard: () => !unheard(t) && (!here || (t.launched === undefined && placedAt(t, now.beat()) === here)) }, // without `here` it's the one playing from Clips
      };
      return <LaneRow name={name} head={<><h3>{name}</h3>{tab.Tools && <Guard small name="Tools"><tab.Tools {...p} /></Guard>}</>}><tab.Show {...p} /></LaneRow>;
    } })),
    ...forTrack(slots.lanes, t).map((lanes) => ({ order: lanes.order, id: `lanes/${lanes.id}`, show: () => <Guard name={lanes.name}><lanes.Show {...part(`lanes/${lanes.id}`)} /></Guard> })),
  ].sort((a, b) => a.order - b.order);
  return <div className="inside" ref={box}>{rows.map((r) => <div key={r.id} data-tab={r.id} className="row-of">{r.show()}</div>)}</div>;
}
