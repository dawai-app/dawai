// A track's head in Song: its name, what can be done with the track, its clips' buttons and its mixing. The name is also
// what a track is dragged by.
import { useRef, useState } from "react";
import { Actions, ActionsAt, Button, Launch, Level, Mute, Rename, Solo, useArrows, useMenu, type MenuItem } from "../look/index.ts";
import { useConnects } from "./connecting.tsx";
import { cancelItem, Goes, saidLeaving } from "./leaving.tsx";
import { Lettered } from "./mixer/sends.tsx";
import { closes, notYet, reachesNothing, unheard, typing, wayBack, whyLeaving, type Act, type Now, type Track } from "./model.ts";
import { nameAloud, TrackName } from "./trackname.tsx";
import { useTrackSelect } from "./trackselect.ts";

/** Where this track stands among the others, and what opens it, drags it and names it. */
export interface HeadOf {
  track: Track; letter?: string; now: Now; act: Act; open: boolean; selected: boolean; // `letter`: something is sent to it
  naming?: { group?: string }; // its name is being typed. `group`: it's new
  above?: string; higher?: string; below?: string; // the one above, the one above that, and the one below
  onOpen: () => void;
  onName: (name?: string) => void; // the name field was closed, and this was typed
  onRename: () => void;
  onDrag: (press: React.PointerEvent) => void;
  dragged: () => boolean; // the click that follows is a drag's end
  onMove: (up: boolean) => void;
  onRemove: () => void;
}

export function Head({ children, ...p }: HeadOf & { children?: React.ReactNode }) { // `children`: its sends, at the right
  const connects = useConnects();
  const { track: t, now, act } = p, playing = typeof t.launched === "number" ? t.launched : -1;
  const why = whyLeaving(t), cannot = why; // one that's only still heard can't be changed
  const several = useTrackSelect(t);
  const own: MenuItem[] = [
    { name: "Open", onPress: () => { if (!p.open) p.onOpen(); } },
    ...(t.leaving ? [cancelItem(act, t.leaving)] : []),
    ...(t.launched !== undefined ? [{ name: "Back to Song", cannot: notYet(act, "backToSong"), onPress: () => act.backToSong(t.id) }] : []),
    { name: "Rename", keys: "⌘R", cannot, onPress: p.onRename },
    ...(several.line ? [several.line] : []),
    { name: "Duplicate", keys: "⌘D", cannot, onPress: () => void act.duplicateTrack(t.id) },
    { name: "Add track below", keys: "⌘T", cannot, onPress: () => void act.addTrack(t.id) },
    { name: "Move up", keys: "⌥↑", cannot, disabled: !p.above && !why, onPress: () => p.onMove(true) },
    { name: "Move down", keys: "⌥↓", cannot, disabled: !p.below && !why, onPress: () => p.onMove(false) },
    { name: "Remove", keys: "⌫", cannot, onPress: p.onRemove },
  ];
  const items = several.all ?? own;
  const { props, menu } = useMenu(t.name, items);
  return (
    // A level has a menu of its own.
    <div className="head" onContextMenu={(e) => { if (!e.defaultPrevented) props?.onContextMenu(e); }}>
      {p.naming && !t.leaving
        ? <Rename label={`Name of ${t.name}`} name={t.name} onDone={(name) => closes(name && name !== t.name ? act.renameTrack(t.id, name, p.naming?.group) : undefined, () => p.onName(name))} />
        // The keys are the name's alone: on a level, Delete means something else.
        : <button type="button" className="track-name" data-track-name={t.id} aria-expanded={p.open} aria-current={p.selected || undefined} aria-label={[p.letter, nameAloud(t), t.leaving && saidLeaving(t.leaving)].filter(Boolean).join(", ")} onKeyDownCapture={props?.onKeyDownCapture}
          {...several.attrs}
          onPointerDown={t.leaving ? undefined : p.onDrag} onClick={(e) => { if (!e.detail || !p.dragged()) several.press(e, p.onOpen); }}><Lettered letter={p.letter} colour={t.colour}><TrackName track={t} /></Lettered></button>}
      <span className="more-button" data-keeps><Actions small button={<span aria-label={`${t.name} menu`}>⋯</span>} label={`${t.name} menu`} items={items} /></span>
      <Launches track={t} playing={playing} act={act} />
      <div className="mix">
        {t.leaving ? <Goes track={t} act={act} />
          : <Level along="right" select={`level:${t.id}`} name={`${t.name} level`} value={t.level} start={t.levelStart} round={t.levelRound} at={t.levelAt} cabled={t.levelCabled} says={t.levelSays} mover={t.levelMover} coming={t.levelComing} text={t.levelText} movedBy={t.levelBy} meter={now.meter?.(t.id)} muted={t.muted || t.hushed || reachesNothing(t)} peaks={now.peaks?.(t.id)} peaksUnsaid={now.playing} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} back={wayBack(act, t.levelBack)} menu={connects.menu({ track: t.id, setting: "level" })} />}
        <span className="two"><Mute track={t.name} on={!!t.muted} back={wayBack(act, t.muteBack)} coming={t.muteComing} cannot={why} onPress={() => act.mute(t.id)} /><Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} /></span>
      </div>
      {children}
      {menu}
    </div>
  );
}

/** A button for each of up to three clips. With more, two and then "…", which lists them all. The one that's playing and
 *  the one that's waiting always have a button, and clips from the top fill what's left. */
function Launches({ track: t, playing, act }: { track: Track; playing: number; act: Act }) {
  const arrows = useArrows<HTMLDivElement>("row"), [at, open] = useState<{ x: number; y: number }>(), dots = useRef<HTMLSpanElement>(null);
  const all = t.clips.flatMap((c, slot) => (c ? [{ slot, name: c.name }] : [])), more = all.length > 3, stops = notYet(act, "launch");
  const sure = all.filter((c) => c.slot === playing || c.slot === t.waiting?.slot);
  const shown = more ? [...sure, ...all.filter((c) => !sure.includes(c))].slice(0, 2).sort((a, b) => a.slot - b.slot) : all;
  const why = whyLeaving(t), cannot = why ?? stops;
  const items: MenuItem[] = [
    ...all.map((c) => ({ name: `${c.slot + 1}\u2002${c.name}`, ticked: c.slot === playing, cannot, onPress: () => act.launch(t.id, c.slot) })),
    { name: `Stop ${t.name}`, disabled: t.launched === "stopped", cannot: stops, onPress: () => act.launch(t.id, "stop") },
  ];
  return (<>
    <div className="launches" role="group" aria-label={`${t.name} clips`} {...arrows}>
      {shown.map(({ slot, name }) => <Launch key={slot} track={t.colour} label={`Launch ${name}`} playing={playing === slot} unheard={unheard(t)} waiting={t.waiting?.slot === slot} cannot={cannot} onPress={() => act.launch(t.id, slot)}>{slot + 1}</Launch>)}
      {more && <span ref={dots}><Button small data-item label={`All clips on ${t.name}`} onPress={() => { const r = dots.current!.getBoundingClientRect(); open({ x: r.left, y: r.bottom + 4 }); }}>…</Button></span>}
    </div>
    {at && <ActionsAt at={at} label={`${t.name} clips`} items={items} onClose={() => open(undefined)} />}
  </>);
}
