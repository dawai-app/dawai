// A track in Sound: its name, its boxes, and its level at the end.
import { useLayoutEffect, useRef, useState } from "react";
import { Box, Drawing, LEAST, Level, Mute, colours, drawNotes, failed, fit, trackPaint, trackVars, useArrows, type Fit, type MenuItem, type Width } from "../look/index.ts";
import type { Kept } from "./kept.ts";
import { closes, lineOf, notYet, onLine, onRows, pitches, sounding, wayBack, type Act, type Clip, type Node, type Now, type Song, type Track } from "./model.ts";
import { useBox } from "./tabs/sound.tsx";

/** `onSelect` without a box: the track itself. `panel`: its whole panel, below. `keys`: the keyboard goes along to the box. */
export function SoundRow({ song, now, act, track: t, selected, kept, onSelect }: { song: Song; now: Now; act: Act; track: Track; selected: boolean; kept: Kept; onSelect: (box?: string, panel?: boolean, keys?: boolean) => void }) {
  const [renaming, rename] = useState<string>(), [{ box }, choose] = useBox(kept);
  const clip: Clip | undefined = sounding(t, now.beat()), arrows = useArrows<HTMLDivElement>("row"), paint = trackPaint(t.colour)[clip ? "lit" : "rest"];
  const boxes = onLine(t).map(({ node, at, inside }) => ({ node, at, state: node.state ?? failedIn(inside), moved: song.macros.some((m) => m.moves.some((v) => v.track === t.id && lineOf(t, v.node) === at)) }));
  const { shown, gap, width } = useFit(arrows.ref, boxes), away = boxes.slice(shown), out = useRef<HTMLDivElement>(null);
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
      <div className="row-nodes" role="group" aria-label={`${t.name}: sound`} {...arrows} style={{ gap }}>
        {boxes.map(({ node: n, at: i, state, moved }, k) => { const hidden = k >= shown, max = width(k); return (
          <div key={n.id} data-box data-node={hidden ? undefined : i} className={hidden ? "away" : undefined} inert={hidden} style={{ maxWidth: hidden ? undefined : max }}>
            <Box selected={selected && box === n.id} onOpen={() => onSelect(n.id, true)} menu={boxMenu(act, t.id, n, () => onSelect(n.id, true), () => rename(n.id))}
              onRename={renaming === n.id ? (name) => closes(name && name !== n.name ? act.renameBox(t.id, n.id, name) : undefined, () => rename(undefined)) : undefined}
              name={n.name} hint={max === undefined ? undefined : n.name} track={t.colour} state={state} progress={n.progress} moved={moved} onPress={() => onSelect(n.id)} />
          </div>); })}
        {away.length > 0 && <div data-nodes={away.map((b) => b.at).join(" ")}>
          <Box name={`${away.length} more`} state={wrong(away.map((b) => b.state))} track={t.colour} selected={selected && away.some((b) => b.node.id === box)} moved={away.some((b) => b.moved)}
            hint={away.map((b) => b.node.name).join(", ")} label={`${away.length} more on ${t.name}: ${away.map((b) => (failed(b.state) ? `${b.node.name}, ${b.state!.toLowerCase()}` : b.node.name)).join(", ")}`}
            onPress={() => onSelect(away[0]!.node.id, false, true)} />
        </div>}
        {/* To measure how wide “3 more” would be. */}
        <div className="away probe" aria-hidden><div className="node"><span><b /><span className="state" /></span></div></div>
      </div>
      <div ref={out} className={"out" + (t.muted ? " muted" : "")}>
        {t.muted && <Mute track={t.name} on back={wayBack(act, t.muteBack)} onPress={() => { out.current!.querySelector<HTMLElement>("[role=slider]")?.focus(); act.mute(t.id); }} />}
        <Level along="right" name={`${t.name} level`} value={t.level} at={t.levelAt} says={t.levelSays} mover={t.levelMover} text={t.levelText} movedBy={t.levelBy} back={wayBack(act, t.levelBack)} meter={now.meter?.(t.id)} muted={t.muted || t.hushed} clipped={t.clipped} onSeen={() => act.seen(t.id)} onTurn={(v) => act.level(t.id, v)} />
      </div>
    </div>
  );
}

/** What “3 more” says when some of what it stands for can't be heard. */
const wrong = (states: (string | undefined)[]) => {
  const bad = states.filter(failed), missing = bad.filter((s) => /missing/i.test(s!)).length, broke = bad.length - missing;
  return !bad.length ? undefined : missing && broke ? `${bad.length} not working` : missing ? `${missing} missing` : `${broke} failed`;
};

/** How many boxes the row shows, the gap between them, and how wide each may be. It measures what's written in the boxes,
 *  which doesn't change when they're cut, after every render and when the row or the font changes. The keyboard doesn't stay
 *  on a box that's now in “3 more”. */
function useFit(row: { current: HTMLDivElement | null }, boxes: { state?: string }[]) {
  const [now, set] = useState<Fit & { least: number[] }>({ gap: 14, shown: Infinity, least: [] });
  const measure = () => {
    const e = row.current!, probe = e.querySelector<HTMLElement>(":scope > .probe .node")!, pad = 22; // the box's own, left and right
    if (e.querySelector(":scope > [data-box] .renaming")) return; // its field may be wider than the box, which stays where it is
    const sizes: Width[] = [...e.querySelectorAll<HTMLElement>(":scope > [data-box]")].map((wrap) => {
      const said = Math.max(0, ...[...wrap.querySelectorAll<HTMLElement>(".state, .wait")].map((x) => x.scrollWidth + 1 + pad)), full = Math.max(said, (wrap.querySelector("b")?.scrollWidth ?? 0) + 1 + pad);
      return { full, least: Math.max(said, Math.min(full, LEAST)) };
    });
    const more = (shown: number) => {
      const [name, state] = [probe.querySelector("b")!, probe.querySelector<HTMLElement>(".state")!];
      name.textContent = `${sizes.length - shown} more`;
      state.textContent = wrong(boxes.slice(shown).map((b) => b.state)) ?? "";
      return probe.offsetWidth;
    };
    const next = { ...fit(sizes, e.clientWidth, more), least: sizes.map((s) => s.least) };
    set((was) => (JSON.stringify(was) === JSON.stringify(next) ? was : next));
  };
  const latest = useRef(measure);
  latest.current = measure;
  useLayoutEffect(() => { latest.current(); });
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => latest.current());
    watch.observe(row.current!);
    void document.fonts.ready.then(() => row.current && latest.current());
    return () => watch.disconnect();
  }, []);
  // The cables have to find the boxes again.
  useLayoutEffect(() => {
    const e = row.current!;
    if (e.querySelector(":scope > .away :focus")) e.querySelector<HTMLElement>(":scope > [data-nodes] button")?.focus();
    e.dispatchEvent(new Event("fitted", { bubbles: true }));
  }, [now]);
  return { shown: now.shown, gap: now.gap, width: (k: number) => (now.cap === undefined ? undefined : Math.max(now.least[k] ?? 0, now.cap)) };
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
