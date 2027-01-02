// The buttons of the notices at the bottom: what each can show, play or change, while that's still there.
import { goingTo } from "../agents.tsx";
import type { KeepAsked } from "../keep.tsx";
import { channels, type Act, type Said, type Song, type Trouble, type View } from "../model.ts";
import type { Put } from "../picked.ts";
import { openSound } from "../tabs/sound.tsx";
import { openAutomation } from "../tabs/automation.tsx";
import type { Open, Opened } from "../slot.ts";
import type { Timeline } from "../timeline.ts";
import { toTile } from "./adding.ts";
import { askSaveAs } from "../songs.tsx";

export function noticeActions({ song, act, trouble, line, selected, onSaid, openTab, chose, select, setTab, setOpened, setView, setSlot, toClip, intoSight, showPanel, want, openPut, openKeep, showRack }: { song: Song; act: Act; trouble?: Trouble; line: Timeline; selected?: string; onSaid: (id: string) => void; openTab: Open; chose: (...what: ("track" | "box")[]) => void; select: (track: string) => void; setTab: (tab: string) => void; setOpened: (what: Opened) => void; setView: (view: View) => void; setSlot: (slot: number) => void; toClip: (id: string) => void; intoSight: (track: string) => void; showPanel: (tab: "Agents") => void; want: (what: { line: string }) => void; openPut: (put: Put) => void; openKeep: (asked: Omit<KeepAsked, "n">) => void; showRack: (saved: number) => void }) {
  // A notice about a Capture has Change for as long as that Capture's line does. One about a clip that's in the grid has Show it for
  // as long as that's there.
  const shows = (m: Said) => {
    const track = trouble || m.clip === undefined ? undefined : song.tracks.find((t) => t.clips.some((c) => c?.id === m.clip));
    if (!track) return [];
    return [{ name: "Show it", onPress: () => { onSaid(m.id); setView("Clips"); select(track.id); setSlot(track.clips.findIndex((c) => c?.id === m.clip)); toTile(); } }];
  };
  const inSong = (m: Said) => (trouble || m.show === undefined ? [] : [{ name: "Show it", onPress: () => { onSaid(m.id); toClip(m.show!); } }]);
  // "Show it" on the notice after recording. A macro is on no track, and every one shows its lane, as Master does.
  const inLane = (m: Said) => (trouble || !m.lane ? [] : [{ name: "Show it", onPress: () => {
    const { id, track } = m.lane!, all = channels(song), on = all.find((t) => t.id === track) ?? all.find((t) => t.id === selected) ?? song.tracks[0];
    onSaid(m.id);
    if (on) openAutomation(openTab, on.id, id);
  } }]);
  // The sound of a track that a notice is about, in the view that's shown.
  const toSound = (m: Said) => {
    const track = trouble || m.track === undefined ? undefined : [...song.tracks, ...(song.master ? [song.master] : [])].find((t) => t.id === m.track);
    if (track && m.box !== undefined) return [{ name: "Show it", onPress: () => { chose("track", "box"); select(track.id); setTab("sound"); setOpened({ tab: "sound", track: track.id, at: { box: m.box, unfold: true } }); setView("Sound"); intoSight(track.id); } }];
    // A long name would leave no room for the words beside it.
    return track ? [{ ...(track.name.length > 16 ? { name: "Show it", label: `Show it: ${track.name}` } : { name: `Show ${track.name}` }), onPress: () => { openSound(openTab, track.id); intoSight(track.id); } }] : [];
  };
  // "Play" on the notice after a Keep or "Put in the song": Song with those bars in sight, and it plays from the first.
  const hear = (from: number, to: number) => {
    setView("Song");
    line.reveal(to - 0.001); // the last of them first, so that the first is what's sure to be seen
    line.reveal(from);
    void act.hearIt!(from).then((done) => { if (done) line.following = true; });
  };
  /** Where what a notice is about is now, while it's still there. */
  const heard = (m: Said) => {
    if (m.put) {
      const ids = new Set(m.put.copies.map((c) => c.id)), there = song.tracks.flatMap((t) => t.placed.filter((p) => ids.has(p.clip.id!)));
      return there.length ? { from: Math.min(...there.map((p) => p.from)), to: Math.max(...there.map((p) => p.from + p.beats)) } : undefined;
    }
    const line = song.happened.find((e) => e.id === m.kept);
    return line && line.keep !== undefined && !line.undone ? m.bars : undefined;
  };
  const hears = (m: Said) => {
    const at = trouble || !act.hearIt || act.cannot?.has("seek") || act.cannot?.has("play") ? undefined : heard(m);
    return at ? [{ name: "Play", label: m.put ? "Play what was added to Song" : "Play what was captured", onPress: () => hear(at.from, at.to) }] : [];
  };
  // To what's in the way of an undo that was refused. A line is in the Agents panel, which may not be the one shown.
  const inWay = (m: Said) => {
    const go = !trouble && m.way && goingTo(song, act, m.way, (line) => { showPanel("Agents"); want({ line }); });
    return go ? [{ name: "Show it", label: `Show it: ${m.way!.text}`, onPress: () => { onSaid(m.id); go(); } }] : [];
  };
  const changes = (m: Said) => {
    const put = !trouble && m.put;
    if (put) return [{ name: "Change", label: "Change where it goes", onPress: () => { onSaid(m.id); openPut(put); } }];
    const line = !trouble && song.happened.find((e) => e.id === m.kept);
    return line && line.keep !== undefined && !line.undone ? [{ name: "Change", label: "Change what was captured", onPress: () => { onSaid(m.id); openKeep({ of: line.id, bars: line.keep!, newest: line.newest, beside: true }); } }] : [];
  };
  // "Show it" after "Save to browser": the browser, at that row, while it's in the list.
  const inBrowser = (m: Said) => {
    const saved = m.rack, list = song.savedRacks;
    if (trouble || saved === undefined || list?.how !== "read" || !list.racks.some((r) => r.saved === saved)) return [];
    return [{ name: "Show it", onPress: () => { onSaid(m.id); showRack(saved); } }];
  };
  // "Save as…" where it says that saving fails: another disk, folder or name is often the way out.
  const elsewhere = (m: Said) => (trouble || m.id !== "not saved" || !act.saveAs ? [] : [{ name: "Save as…", onPress: askSaveAs }]);
  return (m: Said) => [...elsewhere(m), ...hears(m), ...toSound(m), ...(m.actions ?? []), ...inBrowser(m), ...changes(m), ...shows(m), ...inSong(m), ...inLane(m), ...inWay(m)];
}
