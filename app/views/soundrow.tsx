// A track in Sound: its name, its boxes, and its level at the end.
import { useLayoutEffect, useRef, useState } from "react";
import { Box, Drawing, LEAST, Level, Mute, colours, drawNotes, failed, fit, trackPaint, trackVars, useArrows, type Fit, type Width } from "../look/index.ts";
import { acrossBoxes, boxMenu, useBoxActs } from "./boxmenu.ts";
import { useTaking } from "./taking.tsx";
import { useChangeTo } from "./changeto.tsx";
import { useConnects } from "./connecting.tsx";
import { WhereItGoes } from "./mixer/goes.tsx";
import { lettersOf } from "./mixer/letters.ts";
import { Lettered } from "./mixer/sends.tsx";
import type { Kept } from "./kept.ts";
import { Goes, GoesBox, saidLeaving, useLeavingMenu } from "./leaving.tsx";
import { closes, lineOf, whyLeaving, onLine, onRows, pitches, reachesNothing, sounding, typing, wayBack, type Act, type Channel, type Clip, type Lack, type Node, type Now, type Song, type Track, withGone } from "./model.ts";
import { useBox } from "./tabs/sound.tsx";
import { nameAloud, TrackName } from "./trackname.tsx";

/** `onSelect` without a box: the track itself. `panel`: its whole panel, below. `keys`: the keyboard goes along to the box. */
export function SoundRow({ song, now, act, track: channel, selected, kept, onSelect }: { song: Song; now: Now; act: Act; track: Channel; selected: boolean; kept: Kept; onSelect: (box?: string, panel?: boolean, keys?: boolean) => void }) {
  const t = channel as Track; // Master is one without a colour, which is looked for before it's used
  const [renaming, rename] = useState<string>(), [{ box }, choose] = useBox(kept), connects = useConnects();
  const why = whyLeaving(t), leaving = useLeavingMenu(act, t), main = t.id === "main", level = main ? "Master level" : `${t.name} level`;
  const letter = lettersOf(song).get(t.id);
  const clip: Clip | undefined = sounding(t, now.beat()), arrows = useArrows<HTMLDivElement>("row"), paint = trackPaint(t.colour ?? 0)[clip ? "lit" : "rest"];
  // A plain send's `feed` is in "To …", so it has no box here, unless there's something to see on it.
  const sends = new Set(t.goes?.flatMap((g) => (g.send?.plain ? [g.send.node] : [])));
  const boxes = onLine(t).map(({ node, at, inside }) => ({ node, at, state: node.state ?? failedIn(inside), lack: node.lack, moved: song.macros.some((m) => m.moves.some((v) => v.track === t.id && lineOf(t, v.node) === at)) })).filter(({ node, state, moved }) => !sends.has(node.id) || !!state || moved);
  const { shown, gap, width } = useFit(arrows.ref, boxes), away = boxes.slice(shown), out = useRef<HTMLDivElement>(null), run = useBoxActs(act, t.id, arrows.ref);
  const swaps = useChangeTo(song, t, act, arrows.ref, (id) => onSelect(id)), taking = useTaking(song, t.id, act, arrows.ref);
  return (
    <div className={"sound-row" + (selected ? " selected" : "") + (main ? " master" : (clip ? "" : " silent") + (why ? " leaving" : t.coming?.whole ? " coming" : ""))} style={t.colour === undefined ? undefined : trackVars(t.colour)} data-track={t.id} data-drop-track={main ? undefined : t.id}>
      {!t.unreached && <i className="wire" />}
      <button type="button" className={"source" + (clip ? " playing" : "")} aria-pressed={selected} aria-label={main ? "Master: show its sound" : `${letter ? `${letter}, ` : ""}${nameAloud(t)}: ${clip ? clip.name : "silent"}${t.leaving ? `, ${saidLeaving(t.leaving)}` : ""}`} onClick={() => { choose({}); onSelect(); }} {...(!main && leaving.props)}>
        <b>{main ? t.name : <Lettered letter={letter} colour={t.colour}><TrackName track={t} /></Lettered>}</b>
        {!main && <Drawing moves={() => [clip && now.clipAt(t, clip)]} draw={(c, w, h) => {
          if (!clip) return;
          drawNotes(c, onRows(t, clip.notes), { x: 0, y: 0, w, h }, [0, clip.beats], pitches(t, clip.notes), paint);
          c.fillStyle = colours.dark;
          c.fillRect(now.clipAt(t, clip) * (w - 2), 0, 2, h);
        }} />}
      </button>
      <div className="row-nodes" role="group" aria-label={`${t.name}: sound`} {...arrows} style={{ gap }} title={why}>
        {withGone(boxes.map(({ node: n, at: i, state, moved }, k) => { const hidden = k >= shown, max = width(k); return { id: n.id, is: (
          <div key={n.id} data-box data-box-id={n.id} data-node={hidden ? undefined : i} className={hidden ? "away" : undefined} inert={hidden || !!why} style={{ maxWidth: hidden ? undefined : max }}>
            <Box selected={selected && box === n.id} onOpen={() => onSelect(n.id, true)} menu={boxMenu(act, n, { take: taking.take, across: acrossBoxes(act, song, t, n, (does) => run(n.id, does)), open: () => onSelect(n.id, true), ...(n.ways && act.sendSound && { send: () => connects.send(n.id) }), change: swaps.of(n), rename: () => rename(n.id), run: (does) => run(n.id, does) })}
              onRename={renaming === n.id ? (name) => closes(name && name !== n.name ? act.renameBox(t.id, n.id, name) : undefined, () => rename(undefined)) : undefined}
              name={n.name} hint={n.lack?.why ?? (max === undefined ? undefined : n.name)} label={n.lack && `${n.name}, ${n.state}. ${n.lack.why}`} track={t.colour} state={state} coming={t.coming?.boxes.get(n.id)} bad={n.lack?.wrong} progress={n.progress} moved={moved} pick={connects.picking === undefined ? undefined : connects.takes(n.id) ? "can" : "cannot"} onPress={() => onSelect(n.id)} />
          </div>) }; }), t.lingeringBoxes ?? [], (b) => <div key={b.node.id} className="goes-box"><GoesBox box={b} track={t.colour} act={act} /></div>)}
        {away.length > 0 && <div data-nodes={away.map((b) => b.at).join(" ")} inert={!!why}>
          <Box name={`${away.length} more`} state={wrong(away)} bad={away.some(isBad)} track={t.colour} selected={selected && away.some((b) => b.node.id === box)} moved={away.some((b) => b.moved)}
            hint={away.map((b) => b.node.name).join(", ")} label={`${away.length} more on ${t.name}: ${away.map((b) => (isBad(b) ? `${b.node.name}, ${b.state!.toLowerCase()}` : b.node.name)).join(", ")}`}
            onPress={() => onSelect(away[0]!.node.id, false, true)} />
        </div>}
        {/* To measure how wide “3 more” would be. */}
        <div className="away probe" aria-hidden><div className="node"><span><b /><span className="state" /></span></div></div>
      </div>
      <div ref={out} className={"out" + (t.muted ? " muted" : "")}>
        {t.muted && <Mute track={t.name} on back={wayBack(act, t.muteBack)} coming={t.muteComing} cannot={why} onPress={() => { out.current!.querySelector<HTMLElement>("[role=slider]")?.focus(); act.mute(t.id); }} />}
        {why ? <Goes track={t} act={act} /> : <><Level along="right" name={level} value={t.level} at={t.levelAt} says={t.levelSays} mover={t.levelMover} coming={t.levelComing} text={t.levelText} movedBy={t.levelBy} back={wayBack(act, t.levelBack)} meter={now.meter?.(t.id)} muted={t.muted || t.hushed || reachesNothing(t as Track)} peaks={now.peaks?.(t.id)} peaksUnsaid={now.playing} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} menu={connects.menu({ track: t.id, setting: "level" })} {...(main && { clipped: song.master?.clipped, onSeen: act.clearClipped })} />
        {!main && <WhereItGoes song={song} act={act} track={t as Track} />}</>}
      </div>
      {swaps.panel}
      {taking.menu}
      {!main && leaving.menu}
    </div>
  );
}

/** What “3 more” says when some of what it stands for can't be heard. */
const wrong = (boxes: Said[]) => {
  const bad = boxes.filter(isBad), missing = bad.filter((b) => /missing/i.test(b.state!)).length, broke = bad.filter((b) => /fail|not working/i.test(b.state!)).length;
  return !bad.length ? undefined : missing === bad.length ? `${missing} missing` : broke === bad.length && !bad.some((b) => b.lack) ? `${broke} failed` : `${bad.length} not working`;
};
type Said = { state?: string; lack?: Lack };
const isBad = (b: Said) => !!b.lack?.wrong || failed(b.state);

/** How many boxes the row shows, the gap between them, and how wide each may be. It measures what's written in the boxes,
 *  which doesn't change when they're cut, after every render and when the row or the font changes. The keyboard doesn't stay
 *  on a box that's now in “3 more”. */
function useFit(row: { current: HTMLDivElement | null }, boxes: Said[]) {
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
      state.textContent = wrong(boxes.slice(shown)) ?? "";
      return probe.offsetWidth;
    };
    const taken = [...e.querySelectorAll<HTMLElement>(":scope > .goes-box")].reduce((all, x) => all + x.offsetWidth + 14, 0); // those aren't shrunk or hidden
    const next = { ...fit(sizes, e.clientWidth - taken, more), least: sizes.map((s) => s.least) };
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
