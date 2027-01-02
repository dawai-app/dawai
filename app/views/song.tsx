// Song: every track's clips along the song, and below it the panel with the selected track's editors, while it's open.
import { useEffect, useLayoutEffect, useRef, useSyncExternalStore } from "react";
import { flushSync } from "react-dom";
import { Button, trackVars } from "../look/index.ts";
import { ClipLane, Spoken, useClips, type Lanes } from "./clips.tsx";
import { Editor, ShutPanel, useEscape } from "./editor.tsx";
import { saidLeaving } from "./leaving.tsx";
import { MixerPanel } from "./mixer/below.tsx";
import { lettersOf } from "./mixer/letters.ts";
import { MasterRow } from "./mixer/masterrow.tsx";
import { fitted, SongSends } from "./mixer/sends.tsx";
import { drawn, hasBox, notYet, playedThrough, type Track } from "./model.ts";
import { openSound, useBox } from "./tabs/sound.tsx";
import { Head, type HeadOf } from "./head.tsx";
import { clipAt, roomAt, type Picked } from "./picked.ts";
import { useReorder } from "./reorder.ts";
import { Corner, Ruler } from "./ruler.tsx";
import { useScrolling } from "./scroll.ts";
import type { LanePart, Slots } from "./slot.ts";
import type { Timeline } from "./timeline.ts";
import { NoTracks, type ViewProps, type WithEditor } from "./views.tsx";

export function SongView({ slots, tabs, tab, onTab, tall, part, keeping, selected, onSelect, opened, open, onOpen, mixer, line, picked, naming, onNaming }: ViewProps & WithEditor & { slots: Slots; line: Timeline; picked: Picked;
  naming?: { id: string; group?: string }; onNaming: (naming?: { id: string }) => void }) { // the track whose name is being typed. `group`: it's new
  const page = useRef<HTMLDivElement>(null), { song } = part, tracks = drawn(song), shown = tracks.find((t) => t.id === selected);
  useScrolling(page, line, () => page.current!.querySelector(".ruler-strip")!.getBoundingClientRect().left, !!tracks.length);
  const [{ box }] = useBox(keeping.of("sound", "main"));
  const nameOf = (track: string) => page.current?.querySelector<HTMLElement>(`[data-track-name="${CSS.escape(track)}"]`);
  /** At the clip that starts there, in Notes, or without a beat, opens or closes the panel on that track. */
  const opens = (track: string, at?: number) => {
    const isOpen = open && selected === track;
    onSelect(track);
    if (at === undefined && isOpen) return onOpen(false);
    const there = at === undefined ? undefined : clipAt(song.tracks.find((t) => t.id === track), at)?.clip.id;
    if (there !== undefined) picked.ask(there);
    if (at !== undefined) onTab("notes");
    onOpen(true);
  };
  const lanes = useClips({ page, part, line, picked, selected, onOpen: opens });
  // The clip on the shown track that was last selected by itself.
  const asked = useSyncExternalStore(picked.watch, () => shown && picked.asked(shown));
  // A track that's newly shown is brought into sight, once the panel has made the page lower. One that was clicked on its
  // lane is in sight already, and moving it would put a second click on another track.
  const clicked = useRef<string>(undefined), was = useRef<boolean>(false);
  useEffect(() => {
    const opening = open && !was.current, lane = clicked.current === selected;
    was.current = open;
    clicked.current = undefined;
    if (!open || !selected || (lane && !opening)) return;
    // Also once the fonts are in: a font that arrives moves text by a pixel, and the browser, to keep that text where it was,
    // then scrolls a pixel on. So the list would come to rest at one of two places.
    let gone = false;
    const frame = requestAnimationFrame(() => void document.fonts.ready.then(() => { if (!gone) nameOf(selected)?.closest("section")!.scrollIntoView({ block: "nearest" }); }));
    return () => { gone = true; cancelAnimationFrame(frame); };
  }, [open, selected]);
  const adding = useRef(false);
  /** On the timeline, in the first free place from the playhead's bar. */
  const addClip = async () => {
    const room = shown && !shown.leaving && roomAt(song, shown, part.now.beat());
    if (!room || adding.current) return;
    adding.current = true;
    const made = await part.act.newClip(shown.id, room);
    adding.current = false;
    if (made) picked.choose([made]);
  };
  const close = () => {
    flushSync(() => onOpen(false));
    if (selected) nameOf(selected)?.focus();
  };
  // Escape from outside the panel first lets go of what's selected on the timeline.
  useEscape(open && !!tracks.length, (at) => { if (!at.closest(".editor") && (picked.clips.size || picked.bars)) picked.choose([]); else close(); });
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
  if (!tracks.length) return <NoTracks act={part.act} />;
  const letters = lettersOf(song), sends = fitted([...letters.keys()]), columns = sends.shown.length + (sends.hidden.length ? 1 : 0);
  /** A send's letter was pressed: that track, below. Pressed again it stays. */
  const openSend = (id: string) => {
    document.querySelector<HTMLElement>(".song-sends .popover:popover-open")?.hidePopover(); // a letter in "+2" is pressed in one
    onSelect(id);
    onOpen(true);
  };
  /** Master's name, or without a device its sound: with one, that device. The same name again shuts the panel. */
  const openMaster = (box?: string) => {
    if (box !== undefined) return openSound(part.open, "main", { box });
    const isOpen = open && selected === "main";
    onSelect("main"); // the panel shows Master’s sound where the tab that was open isn’t one of its own
    onOpen(!isOpen);
  };
  // Before anyone has chosen, it's the first track's name, and pressing it chooses it.
  // Master is chosen in the mixer: it has no row here, and the panel shows its sound.
  const below = selected === "main" ? song.master : shown;
  const named = below ?? tracks[0]!, openNamed = () => { onSelect(named.id); onOpen(true); };
  return (<>
    <div className="song scrolls" ref={page} data-sends={columns || undefined} data-mixer-view>
      <div className="pair-row ruler">
        <Corner line={line} snap={part}>
          {columns > 0 && <span className="send-names">
            {sends.shown.map((id) => { const to = song.tracks.find((t) => t.id === id)!; return <button key={id} type="button" className="send-letter" style={trackVars(to.colour)} aria-label={`${letters.get(id)}: open ${to.name}`} onClick={() => openSend(id)}>{letters.get(id)}</button>; })}
            {sends.hidden.length > 0 && <span />}
          </span>}
        </Corner>
        <Ruler song={song} now={part.now} act={part.act} line={line} picked={picked} />
      </div>
      {tracks.map((t) => {
        const i = ids.indexOf(t.id), m = reorder.moving, from = m ? ids.indexOf(m.id) : -1, there = m && m.to !== from && m.to !== from + 1 ? m.to : undefined;
        const head: HeadOf = {
          track: t, letter: letters.get(t.id), now: part.now, act: part.act, open: open && t.id === selected, selected: t.id === selected, naming: naming?.id === t.id ? naming : undefined, above: ids[i - 1], below: ids[i + 1],
          onOpen: () => opens(t.id), onRename: () => onNaming({ id: t.id }), onName: () => onNaming(undefined),
          onDrag: (e) => reorder.press(t.id, e), dragged: reorder.dragged,
          onMove: (up) => move(t.id, up ? i - 1 : i + 2),
          onRemove: () => { next.current = ids[i + 1] ?? ids[i - 1]; void part.act.removeTrack(t.id); },
        };
        return <SongTrack key={t.id} slots={slots} lanes={lanes} head={head} sends={columns > 0 && <SongSends song={song} act={part.act} track={t} onOpen={openSend} />} onSelect={() => { clicked.current = t.id === selected ? undefined : t.id; onSelect(t.id); }}
          moved={(m?.id === t.id ? " moving" : "") + (t.leaving ? "" : there === i ? " drop-before" : there === ids.length && i === there - 1 ? " drop-after" : "")}
          part={{ ...part, track: t, line, kept: keeping.of("over", t.id) }} />;
      })}
      <div className="pair-row add-track"><Button small label="Add a track" cannot={notYet(part.act, "addTrack")} onPress={() => void part.act.addTrack()}>+ Track</Button><span /></div>
      {/* The mixer has a column for Master. */}
      {song.master && !mixer?.shown && <MasterRow part={part} master={song.master} selected={selected === "main"} open={open && selected === "main"} chosen={open && selected === "main" ? box : undefined} onOpen={openMaster} />}
      <Spoken song={song} picked={picked} />
      {lanes.menu}
    </div>
    {song.master && !mixer?.shown && <i className="master-at" />}
    {mixer?.shown ? <MixerPanel under="Song" part={part} keeping={keeping} selected={selected} onPress={mixer.press} onHide={mixer.hide} />
      : open ? <Editor part={part} tabs={tabs} keeping={keeping} track={below} tab={tab} onTab={onTab} opened={opened} tall={tall} inSong={{ line, asked, addClip: () => void addClip() }} panel={{ onHide: close, onName: () => onOpen(false) }} onMixer={mixer?.show} />
      : <ShutPanel track={named} letter={letters.get(named.id)} onOpen={openNamed} onShow={mixer?.last ? mixer.show : openNamed} onMixer={mixer?.show} />}
  </>);
}

/** It has a sound that plays notes, and no clip anywhere. */
const noClips = (t: Track) => hasBox(t) && !t.noNotes && !t.leaving && !t.placed.length && !t.clips.some(Boolean) && !t.lingering?.length;

function SongTrack({ slots, lanes, part: p, onSelect, head, sends, moved }: { slots: Slots; lanes: Lanes; part: LanePart; onSelect: () => void; head: HeadOf; sends: React.ReactNode; moved: string }) {
  const t = p.track;
  return (
    <section className={"song-track" + (head.selected ? " selected" : "") + (t.leaving ? " leaving" : t.coming?.whole ? " coming" : "") + moved} style={trackVars(t.colour)} aria-label={t.leaving ? `${t.name}, ${saidLeaving(t.leaving)}` : t.name} data-drop-track={t.id}
      onClick={(e) => { if (!(e.target as Element).closest(".head")) onSelect(); }}> {/* by keyboard, the name does */}
      <div className="pair-row">
        <Head {...head}>{sends}</Head>
        <div className="lane-of">
          <ClipLane lanes={lanes} part={p} over={slots.over} />
          {!hasBox(t) && !t.placed.length && <p className="none">{playedThrough(p.song, t) ?? "No sound yet."}</p>}
          {noClips(t) && <p className="none">No clips yet. Double-click to add one.</p>}
        </div>
      </div>
    </section>
  );
}
