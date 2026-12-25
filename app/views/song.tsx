// Song: every track's clips along the song, and what's inside the one that's open.
import { useLayoutEffect, useRef } from "react";
import { Button, trackVars } from "../look/index.ts";
import { ClipLane, Spoken, useClips, type Lanes } from "./clips.tsx";
import { useBusy } from "./editor.tsx";
import { clipId } from "./kept.ts";
import { nearest, notYet, placedAt, unheard } from "./model.ts";
import { Head, type HeadOf } from "./head.tsx";
import type { Picked } from "./picked.ts";
import { useReorder } from "./reorder.ts";
import { LaneRow, Guard } from "./row.tsx";
import { Corner, Ruler } from "./ruler.tsx";
import { useScrolling } from "./scroll.ts";
import { forTrack, type LanePart, type Slots, type TabPart } from "./slot.ts";
import { useSeen, type Timeline } from "./timeline.ts";
import { NoTracks, type ViewProps } from "./views.tsx";

/** The track that's open. `at`: at the clip that starts there, not the one that's playing. */
export interface OpenTrack { track: string; at?: number }

export function SongView({ slots, part, keeping, selected, onSelect, opened, open, onOpen, line, picked, naming, onNaming }: ViewProps & { slots: Slots; open?: OpenTrack; onOpen: (open?: OpenTrack) => void; line: Timeline; picked: Picked;
  naming?: { id: string; group?: string }; onNaming: (naming?: { id: string }) => void }) { // the track whose name is being typed. `group`: it's new
  const page = useRef<HTMLDivElement>(null), { song } = part;
  useScrolling(page, line, () => page.current!.querySelector(".ruler-strip")!.getBoundingClientRect().left, !!song.tracks.length);
  /** At the clip there, or without a beat, opens or closes it. */
  const opens = (track: string, at?: number) => {
    const isOpen = open?.track === track;
    onSelect(track);
    if (at === undefined && isOpen) return onOpen();
    if (!isOpen) line.open(at);
    else if (!line.shows(at!)) {
      line.reveal(at!);
      if (!line.shows(part.now.beat())) line.following = false;
    }
    onOpen({ track, at });
  };
  const lanes = useClips({ page, part, line, picked, selected, onOpen: opens });
  const ids = song.tracks.map((t) => t.id);
  // The keyboard goes to this track's name once the list has changed: a row that moves or goes drops it.
  const next = useRef<string>(undefined);
  useLayoutEffect(() => {
    const id = next.current;
    next.current = undefined;
    if (id && (document.activeElement === document.body || !document.activeElement)) page.current?.querySelector<HTMLElement>(`[data-track-name="${CSS.escape(id)}"]`)?.focus();
  }, [ids.join()]);
  /** Before which of the tracks it goes, as they are now. */
  const move = (id: string, to: number) => {
    const from = ids.indexOf(id), rest = ids.filter((x) => x !== id), at = to > from ? to - 1 : to;
    if (from < 0 || at === from) return;
    next.current = id;
    void part.act.moveTrack(id, at ? { after: rest[at - 1]! } : "first");
  };
  const reorder = useReorder(page, move);
  if (!song.tracks.length) return <NoTracks act={part.act} />;
  return (
    <div className="song scrolls" ref={page}>
      <div className="pair-row ruler">
        <Corner line={line} snap={part} />
        <Ruler song={song} now={part.now} act={part.act} line={line} picked={picked} />
      </div>
      {song.tracks.map((t, i) => {
        const isOpen = open?.track === t.id, m = reorder.moving, from = m ? ids.indexOf(m.id) : -1, there = m && m.to !== from && m.to !== from + 1 ? m.to : undefined;
        const head: HeadOf = {
          track: t, now: part.now, act: part.act, open: isOpen, selected: t.id === selected, naming: naming?.id === t.id ? naming : undefined, above: ids[i - 1], below: ids[i + 1],
          onOpen: () => opens(t.id), onRename: () => onNaming({ id: t.id }), onName: () => onNaming(undefined),
          onDrag: (e) => reorder.press(t.id, e), dragged: reorder.dragged,
          onMove: (up) => move(t.id, up ? i - 1 : i + 2),
          onRemove: () => { next.current = ids[i + 1] ?? ids[i - 1]; void part.act.removeTrack(t.id); },
        };
        return <SongTrack key={t.id} slots={slots} lanes={lanes} open={isOpen ? open : undefined} head={head} showClip={(from) => opens(t.id, from)}
          onClose={() => { onOpen(); page.current!.querySelector<HTMLElement>(`[data-track-name="${CSS.escape(t.id)}"]`)?.focus(); }} onSelect={() => onSelect(t.id)} opened={opened?.track === t.id ? opened : undefined}
          moved={(m?.id === t.id ? " moving" : "") + (there === i ? " drop-before" : there === ids.length && i === there - 1 ? " drop-after" : "")}
          part={(slot) => ({ ...part, track: t, line, kept: keeping.of(slot, t.id) })} />;
      })}
      <div className="pair-row add-track"><Button small cannot={notYet(part.act, "addTrack")} onPress={() => void part.act.addTrack()}>Add a track</Button><span /></div>
      <Spoken song={song} picked={picked} />
      {lanes.menu}
    </div>
  );
}

/** `part`: for one slot, by its name. */
function SongTrack({ slots, lanes, part, open, opened, onSelect, head, moved, showClip, onClose }: { showClip: (from: number) => void; onClose: () => void; slots: Slots; lanes: Lanes; part: (slot: string) => LanePart; open?: OpenTrack; opened: TabPart["opened"]; onSelect: () => void; head: HeadOf; moved: string }) {
  const p = part("over"), { track: t } = p;
  return (
    <section className={"song-track" + (open ? " open" : "") + (head.selected ? " selected" : "") + moved} style={trackVars(t.colour)} aria-label={t.name}
      onClick={(e) => { if (!(e.target as Element).closest(".head")) onSelect(); }}> {/* by keyboard, the name does */}
      <div className="pair-row">
        <Head {...head} />
        <div className="lane-of">
          <ClipLane lanes={lanes} part={p} over={slots.over} />
          {!t.nodes.length && !t.placed.length && <p className="none">No sound yet.</p>}
        </div>
      </div>
      {open && <Inside slots={slots} part={part} at={open.at} opened={opened} showClip={showClip} onClose={onClose} />}
    </section>
  );
}

/** The rows of an open track: every tab, and the lanes among them. */
function Inside({ slots, part, at, opened, showClip, onClose }: { slots: Slots; part: (slot: string) => LanePart; at?: number; opened: TabPart["opened"]; showClip: (from: number) => void; onClose: () => void }) {
  const { track: t, now, line } = part("over"), end = useSeen(line, () => line.end), box = useRef<HTMLDivElement>(null);
  // Only what the lane above shows: the clip it was opened at while that's in sight, then one playing from Clips, then the
  // one in sight that's nearest the playhead.
  const asked = t.placed.find((p) => p.from === at), seen = useSeen(line, () => !!asked && asked.from < line.view[1] && asked.from + asked.beats > line.view[0]);
  const launched = !seen && typeof t.launched === "number" ? t.clips[t.launched] : undefined; // it goes on for as long as there's song
  const near = useSeen(line, () => nearest(t, now.beat(), line.view)?.from ?? -1), found = seen ? asked : launched ? undefined : t.placed.find((p) => p.from === near && !p.waiting);
  // While something is dragged in these rows, they stay on the clip they're on.
  const busy = useBusy(box, false), last = useRef<string>(undefined);
  const held = busy() ? last.current : undefined, stays = held === undefined ? undefined : t.placed.find((p) => clipId(t, p.clip) === held);
  const grid = held === undefined || stays ? undefined : t.clips.find((c) => c && clipId(t, c) === held);
  const here = stays ?? (grid ? undefined : found), clip = here?.clip ?? grid ?? launched;
  last.current = clip && clipId(t, clip);
  useLayoutEffect(() => { if (opened) box.current!.querySelector(`[data-tab="${opened.tab}"]`)?.scrollIntoView({ block: "nearest" }); }, [opened]);
  const along = { line, at: now.beat };
  const rows = [
    ...forTrack(slots.tabs, t).map((tab) => ({ order: tab.row?.order ?? tab.order, id: tab.id, show: () => {
      const name = tab.row?.name ?? tab.name(t), p: TabPart = {
        ...part(tab.id), openTrack: true, inSong: along, showClip, opened: opened?.tab === tab.id ? opened : undefined,
        inClip: clip && { ...along, clip, id: clipId(t, clip), from: here?.from ?? 0, until: here ? here.from + here.beats : end, into: here?.into ?? 0,
          heard: () => !unheard(t) && (!here || (t.launched === undefined && placedAt(t, now.beat()) === here)) }, // without `here` it's the one playing from Clips
      };
      if (tab.Rows) return <Guard name={name}><tab.Rows {...p} /></Guard>;
      return <LaneRow name={name} head={<><h3>{name}</h3>{tab.Tools && <Guard small name="Tools"><tab.Tools {...p} /></Guard>}</>}><tab.Show {...p} /></LaneRow>;
    } })),
    ...forTrack(slots.lanes, t).map((lanes) => ({ order: lanes.order, id: `lanes/${lanes.id}`, show: () => <Guard name={lanes.name}><lanes.Show {...part(`lanes/${lanes.id}`)} /></Guard> })),
  ].sort((a, b) => a.order - b.order);
  return <div className="inside" ref={box} onKeyDown={(e) => { // only if nothing in the rows took it
    // A menu that's open takes Escape, also in the moment before the keyboard has gone into it.
    if (e.key !== "Escape" || e.defaultPrevented || (e.target as Element).matches("input, textarea, select") || document.querySelector(":popover-open")) return;
    e.preventDefault();
    onClose();
  }}>{rows.map((r) => <div key={r.id} data-tab={r.id} className="row-of">{r.show()}</div>)}</div>;
}
