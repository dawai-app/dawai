// The whole song: a card for each track with its name and devices, the tracks that others go into to their right, and
// Master last. Thick cables are outputs and thin ones sends. A card says and does what the track's row in Sound does,
// except for its level and its output, which are in the Level box of the track's own graph.
import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import { Box, Mute, failed, trackVars, useArrows } from "../../look/index.ts";
import { acrossBoxes, boxMenu, useBoxActs } from "../boxmenu.ts";
import { useChangeTo } from "../changeto.tsx";
import { useConnects } from "../connecting.tsx";
import type { Kept } from "../kept.ts";
import { Goes, GoesBox, saidLeaving } from "../leaving.tsx";
import { boxReading } from "../turnsdown.tsx";
import { closes, lineOf, onLine, wayBack, whyLeaving, withGone, withWhat, type Act, type Channel, type Node, type Rack, type Song, type Track } from "../model.ts";
import { useTaking } from "../taking.tsx";
import { openSound, useBox } from "../tabs/sound.tsx";
import { lettersOf } from "../mixer/letters.ts";
import { Lettered } from "../mixer/sends.tsx";
import { nameAloud, TrackName } from "../trackname.tsx";
import { useNameMenu } from "../trackselect.ts";
import type { ViewProps } from "../views.tsx";
import { Cables, usePointing } from "./wholecables.tsx";
import { columns, heardTracks } from "./wholeplaces.ts";
import { rackMenu, rackState } from "./rack.tsx";
import { useMoves } from "./move.tsx";
import { LoudnessButton } from "../loudness.tsx";
import "./whole.css";

/** `onGraph`: a track's name was pressed. `macroAt`: a macro's knob, so what it moves lights up while it's pointed at. */
export function WholeSong({ part: { song, now, act, open }, keeping, tracks, selected, onSelect, onGraph, macroAt }: ViewProps & { tracks: Track[]; onGraph: (track: string) => void; macroAt: (id: string) => HTMLElement | null | undefined }) {
  const all: readonly Channel[] = song.master ? [...tracks, song.master] : tracks;
  const heard = heardTracks(tracks, now.beat()), { rows, hubs } = columns(tracks);
  const content = useRef<HTMLDivElement>(null), frame = useMore(content), point = usePointing(content, song, selected, macroAt);
  const moves = useMoves(content, { song, act, onMoved: (to, box) => { keeping.of("sound", to).set("box", { box }); onSelect(to); } });
  const card = (t: Channel, hub: boolean) => (
    <Card key={t.id} {...{ song, act, hub }} track={t} chosen={t.id === selected} playing={heard.get(t.id)} kept={keeping.of("sound", t.id)}
      onGraph={() => onGraph(t.id)} now={now} onDevice={(box, panel, keys = true) => openSound(open, t.id, { box, panel, keys })} />
  );
  return (
    <div ref={frame} className="song-frame">
    <div className="song-graph scrolls">
      <div ref={content} className="song-cards" {...point} {...moves.on}>
        <Cables song={song} channels={all} heard={heard} />
        <div className="song-rows">{rows.map((t) => card(t, false))}</div>
        {hubs.map((column, i) => <div key={i} className="song-hubs">{column.map((t) => card(t, true))}</div>)}
        {song.master && <div className="song-master">{card(song.master, true)}</div>}
      </div>
      {moves.drawn}
    </div>
    <i className="song-shade left" aria-hidden />
    <i className="song-shade right" aria-hidden />
    </div>
  );
}

/** Marks the frame with each side that the whole song goes on beyond, for the shade there. */
export function useMore(content: RefObject<HTMLDivElement | null>) {
  const frame = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const at = content.current!.parentElement!;
    const look = () => {
      frame.current!.toggleAttribute("data-more-left", at.scrollLeft > 1);
      frame.current!.toggleAttribute("data-more-right", at.scrollWidth - at.clientWidth - at.scrollLeft > 1);
    };
    const watch = new ResizeObserver(look);
    watch.observe(at);
    watch.observe(content.current!);
    at.addEventListener("scroll", look);
    look();
    return () => { watch.disconnect(); at.removeEventListener("scroll", look); };
  }, []);
  return frame;
}

/** `hub`: its devices stand under its name, not beside it. */
function Card({ song, now, act, track: channel, hub, chosen, playing, kept, onGraph, onDevice }: {
  song: Song; now: ViewProps["part"]["now"]; act: Act; track: Channel; hub: boolean; chosen: boolean; playing?: string; kept: Kept;
  onGraph: () => void; onDevice: (box: string, panel?: boolean, keys?: boolean) => void;
}) {
  const t = channel as Track, main = t.id === "main"; // Master is one without a colour
  const [renaming, rename] = useState<string>(), [{ box }, choose] = useBox(kept), connects = useConnects();
  const why = whyLeaving(t), named = useNameMenu(act, t);
  const arrows = useArrows<HTMLDivElement>(hub ? "list" : "row"), line = arrows.ref, name = useRef<HTMLButtonElement>(null);
  const run = useBoxActs(act, t.id, line), swaps = useChangeTo(song, t, act, line, (id) => onDevice(id)), taking = useTaking(song, t.id, act, line);
  // A plain send's `feed` has no device, unless there's something to see on it. It's the thin cable.
  const sends = new Set(t.goes?.flatMap((g) => (g.send?.plain ? [g.send.node] : [])));
  // A rack is one device here, where its first one stands.
  const racks = new Map((song.racks ?? []).filter((r) => r.track === t.id).map((r) => [r.id, r]));
  const knobs = [...song.macros, ...[...racks.values()].flatMap((r) => r.knobs)];
  const devices = onLine(t).map(({ node, at, inside }) => ({ node, at, state: node.state ?? failedIn(inside), moved: knobs.some((m) => m.moves.some((v) => v.track === t.id && lineOf(t, v.node) === at)) || t.controls.some((k) => k.is === "macro" && [k.moves?.node, ...(k.also ?? [])].some((v) => v !== undefined && lineOf(t, v) === at)) }))
    .filter(({ node, state, moved }) => !sends.has(node.id) || !!state || moved);
  // `data-holds`: the places of what's in it, so a cable or a macro that ends at one of them finds the rack.
  const rackBox = (rack: Rack) => {
    const inside = t.nodes.filter((n) => n.rack === rack.id), names = inside.filter((n) => !inside.some((x) => x.id === n.inside)).map((n) => n.name).join(", ");
    const { state, bad } = rackState(rack, inside, false), coming = inside.every((n) => t.coming?.boxes.has(n.id)) ? t.coming?.boxes.get(inside[0]!.id) : undefined;
    // Only some of it new: the edge stays whole, and a small dashed mark stands after the name.
    const some = coming ? [] : inside.flatMap((n) => { const by = t.coming?.boxes.get(n.id); return by ? [`new in it: ${n.name}, ${by.who.name}: ${by.text}`] : []; });
    return (
      <div key={rack.id} data-box data-box-id={rack.id} data-rack data-some-new={some.length ? "" : undefined} data-holds={t.nodes.flatMap((n, at) => (n.rack === rack.id ? [at] : [])).join(" ")} inert={!!why}>
        <Box selected={chosen && box === rack.id} name={rack.name} hint={`Rack: ${names}`} label={[rack.name, "rack", state, `with ${names}`, ...some].filter(Boolean).join(", ")} track={t.colour} state={state} bad={bad} coming={coming}
          moved={inside.some((n) => knobs.some((m) => m.moves.some((v) => v.track === t.id && t.nodes[v.node]?.id === n.id)))}
          menu={rackMenu(rack, () => rename(rack.id), (what) => run(rack.id, `rack ${what}`), undefined, act.saveRack && (() => act.saveRack!(rack.id)))} onPress={() => onDevice(rack.id)} onOpen={() => onDevice(rack.id)}
          onRename={renaming === rack.id ? (to) => closes(to && to !== rack.name ? act.renameRack?.(rack.id, to) : undefined, () => rename(undefined)) : undefined} />
      </div>
    );
  };
  const letter = lettersOf(song).get(t.id), said = main ? `Master${song.master?.clipped ? " clipped" : ""}: show its sound` : `${letter ? `${letter}, ` : ""}${nameAloud(t)}: ${playing ?? "silent"}${t.leaving ? `, ${saidLeaving(t.leaving)}` : ""}`;
  return (
    <section className={"song-card" + (hub ? " hub" : "") + (main ? " master" : "") + (t.leaving ? " leaving" : t.coming?.whole ? " coming" : "")}
      style={t.colour === undefined ? undefined : trackVars(t.colour)} aria-label={main ? "Master" : t.name} data-track={t.id} data-drop-track={main ? undefined : t.id}>
      <div className="song-head">
        {/* "track-name": it's where a press still goes while something is being picked. */}
        <button ref={name} type="button" className={"track-name" + (playing !== undefined ? " playing" : "")} aria-pressed={chosen} aria-label={said}
          onClick={(e) => named.press(e, () => { choose({}); onGraph(); })} {...(!main && named.props)}>
          <Lettered letter={letter} colour={t.colour}>{t.changed ? <TrackName track={t} /> : <span className="cut">{t.name}</span>}</Lettered>
          {main && song.master?.clipped ? <span className="clipped-word">clipped</span> : null}
        </button>
        {main && <LoudnessButton now={now} />}
        {t.muted && <Mute track={t.name} on back={wayBack(act, t.muteBack)} coming={t.muteComing} cannot={why} onPress={() => { name.current!.focus(); act.mute(t.id); }} />}
        {why && <Goes track={t} act={act} />}
        {!main && !why && t.goes?.length === 0 && <span className="dim">No output</span>}
      </div>
      <div className="song-devices" role="group" aria-label={`${t.name}: sound`} {...arrows} data-hint={why}>
        {withGone(devices.flatMap(({ node: n, at, state, moved }, i) => {
          const rack = n.rack === undefined ? undefined : racks.get(n.rack);
          if (rack) return devices.findIndex((d) => d.node.rack === rack.id) === i ? [{ id: n.id, is: rackBox(rack) }] : [];
          return [{ id: n.id, is: (
            <div key={n.id} data-box data-box-id={n.id} data-node={at} inert={!!why}>
              <Box {...boxReading(n)} selected={chosen && box === n.id} onOpen={() => onDevice(n.id, true)} menu={boxMenu(act, n, { take: taking.take, across: acrossBoxes(act, song, t, n, (does) => run(n.id, does)), open: () => onDevice(n.id, true), ...(n.ways && act.sendSound && { send: () => connects.send(n.id) }), change: swaps.of(n), pickTrack: (what) => connects.pickTrack(n.id, what), rename: () => rename(n.id), run: (does) => run(n.id, does) })}
                onRename={renaming === n.id ? (to) => closes(to && to !== n.name ? act.renameBox(t.id, n.id, to) : undefined, () => rename(undefined)) : undefined}
                name={n.name} what={n.what} hint={[withWhat(n), n.lack?.why].filter(Boolean).join(". ")} label={n.lack && `${withWhat(n)}, ${n.state}. ${n.lack.why}`} track={t.colour} state={state} coming={t.coming?.boxes.get(n.id)} bad={n.lack?.wrong} progress={n.progress} moved={moved}
                pick={connects.picking === undefined ? undefined : connects.takes(n.id) ? "can" : "cannot"} onPress={() => onDevice(n.id)} />
            </div>) }];
        }), t.lingeringBoxes ?? [], (b) => <div key={b.node.id} className="goes-box"><GoesBox box={b} track={t.colour} act={act} /></div>)}
      </div>
      {swaps.panel}
      {taking.menu}
      {!main && named.menu}
    </section>
  );
}

/** What's wrong in a Notes box, when what's in it isn't there to say so. */
const failedIn = (inside: Node[]) => { const many = inside.filter((n) => failed(n.state)).length; return many ? `${many} failed` : undefined; };
