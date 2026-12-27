// The mixer for the panel below, under Song and Sound: a column for each track and one for Master, with the names of the
// sends once, at the left. The bar above it has what the panel shows. Who holds the panel says what a press on a name or
// on one of Master's devices opens.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { Amount, failed, Level, Mute, Solo, trackVars, useMenu } from "../../look/index.ts";
import { AddPanel } from "../addnode.tsx";
import { useConnects } from "../connecting.tsx";
import { WhereItGoes } from "../goes.tsx";
import { cancelItem, Goes, saidLeaving, useLeavingMenu } from "../leaving.tsx";
import { drawn, notYet, reachesNothing, typing, wayBack, whyLeaving, type Act, type Master, type Node, type Now, type Song, type Track } from "../model.ts";
import { nameAloud, TrackName } from "../trackname.tsx";
import { lettersOf } from "./letters.ts";
import { Lettered, Send, Sidechains } from "./sends.tsx";
import "./panel.css";

export type Shows = "track" | "mixer";
export interface Panel { shown: Shows; open: boolean; onShow: (shown: Shows, open: boolean) => void }

/** The panel's bar: the chosen track's name, "Mixer", and "Show" or "Hide" at the right. Pressing what's open shuts the
 *  panel. Under Sound there's no name, as the track's graph is above. */
export function PanelBar({ shown, open, onShow, track }: Panel & { track?: { name: string; colour?: number } }) {
  const toggle = (what: Shows, name: string, style?: CSSProperties) => {
    const on = open && shown === what;
    return <button type="button" data-shows={what} aria-pressed={on} style={style} onClick={() => onShow(what, !on)}>{name}</button>;
  };
  return (
    <div className="mx-bar">
      <div role="group" aria-label="Below">
        {track && toggle("track", track.name, track.colour === undefined ? undefined : { ...trackVars(track.colour), color: "var(--track)" })}
        {toggle("mixer", "Mixer")}
      </div>
      <button type="button" className="button small quiet" onClick={() => onShow(shown, !open)}>{open ? "Hide" : "Show"}</button>
    </div>
  );
}

/** X shows or hides the mixer, and Escape shuts the panel once nothing is open over it. */
export function usePanelKeys({ shown, open, onShow }: Panel) {
  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.repeat || e.altKey || e.metaKey || e.ctrlKey || (e.target as Element).matches("input, textarea, select")) return;
      let what: [Shows, boolean];
      if (e.key.toLowerCase() === "x") what = ["mixer", !(open && shown === "mixer")];
      else if (e.key === "Escape" && open && !document.querySelector(":popover-open")) what = [shown, false];
      else return;
      e.preventDefault();
      // What has the keyboard may go with the panel.
      if (document.activeElement?.closest(".mx")) document.querySelector<HTMLElement>(`.mx-bar [data-shows="${what[0]}"]`)?.focus();
      onShow(...what);
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  });
}

interface Given { song: Song; now: Now; act: Act; /** A track was pressed, or with `device` one of its devices. */ onPress: (track: string, device?: string) => void }

/** `selected`: the chosen track, or "main". `device`: the one of Master's that's chosen. */
export function Mixer({ song, now, act, selected, device, onPress }: Given & { selected?: string; device?: string }) {
  const tracks = drawn(song), letters = lettersOf(song);
  const sends = tracks.filter((t) => letters.has(t.id));
  return (
    <div className="mx" data-mixer-view style={{ "--sends": sends.length } as CSSProperties}>
      <div className="mx-column mx-names">
        <span />
        <span className="dim">Output</span>
        {sends.map((t) => (
          <button key={t.id} type="button" className="mx-to" data-drop-track={t.id} title={t.name} aria-label={`${letters.get(t.id)}: ${t.name}`} style={trackVars(t.colour)} onClick={() => onPress(t.id)}>
            <b className="send-letter">{letters.get(t.id)}</b> <span>{t.name}</span>
          </button>
        ))}
        <span className="dim">Pan</span>
        <span className="dim">Level</span>
      </div>
      <div className="mx-tracks">
        {tracks.map((t) => <Strip key={t.id} {...{ song, now, act, onPress }} track={t} sends={sends} letters={letters} selected={selected === t.id} />)}
      </div>
      {song.master && <MasterStrip {...{ song, now, act, onPress }} master={song.master} selected={selected === "main"} device={selected === "main" ? device : undefined} />}
    </div>
  );
}

/** A column's name, which opens the track. One that goes can be cancelled from it. */
function Name({ act, track: t, letter, selected, onPress }: { act: Act; track: Track; letter?: string; selected: boolean; onPress: () => void }) {
  const { props, menu } = useLeavingMenu(act, t);
  return (<>
    <button type="button" className="mx-name" data-drop-track={t.id} aria-pressed={selected} aria-label={`${letter ? `${letter}, ` : ""}${nameAloud(t)}${t.leaving ? `, ${saidLeaving(t.leaving)}` : ""}`} title={t.name} onClick={onPress} {...props}>
      <Lettered letter={letter} colour={t.colour}>{t.changed ? <TrackName track={t} /> : <span className="cut">{t.name}</span>}</Lettered>
    </button>
    {menu}
  </>);
}

function Strip({ song, now, act, track: t, sends, letters, selected, onPress }: Given & { track: Track; sends: Track[]; letters: ReadonlyMap<string, string>; selected: boolean }) {
  const connects = useConnects(), why = whyLeaving(t);
  /** Why one of them can't be turned. */
  const still = (stays: boolean | undefined, what: "level" | "pan") => {
    const says = stays ? `Something else had this ${what}, so it can’t be turned before ${t.name} goes.` : undefined;
    return says ? { title: says, role: "group", "aria-label": says } : {};
  };
  return (
    <div className={"mx-column mx-strip" + (why ? " leaving" : t.coming?.whole ? " coming" : "")} data-drop-track={t.id} style={trackVars(t.colour)}>
      <Name act={act} track={t} letter={letters.get(t.id)} selected={selected} onPress={() => onPress(t.id)} />
      <div className="mx-out">{why ? <Goes track={t} act={act} /> : <WhereItGoes song={song} act={act} track={t} arrow><Sidechains song={song} track={t} onListens={(box) => onPress(t.id, box)} /></WhereItGoes>}</div>
      {sends.map((to) => <div key={to.id} className="mx-send">{!why && <Send song={song} act={act} track={t} to={to} letter={letters.get(to.id)!} amount onOpen={onPress} />}</div>)}
      <div className="mx-pan" {...still(t.panStill, "pan")}><div inert={t.panStill}><Amount name={`${t.name} pan`} value={t.pan ?? 0.5} at={t.panAt} says={t.panSays} mover={t.panMover} coming={t.panComing} text={t.panText ?? "Centre"} movedBy={t.panBy} back={wayBack(act, t.panBack)} start={0.5} showText={false} onTurn={(v) => act.pan(t.id, v)} onType={typing(t.panRead, (v, exact) => act.pan(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "pan" })} /></div></div>
      <div className="mx-foot">
        <div {...still(t.levelStill, "level")}><div inert={t.levelStill}><Level name={`${t.name} level`} value={t.level} at={t.levelAt} says={t.levelSays} mover={t.levelMover} coming={t.levelComing} text={t.levelText} movedBy={t.levelBy} back={wayBack(act, t.levelBack)} meter={now.meter?.(t.id)} muted={t.muted || t.hushed || reachesNothing(t)} peaks={now.peaks?.(t.id)} peaksUnsaid={now.playing} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "level" })} /></div></div>
        <div className="mx-two">
          <Mute track={t.name} on={!!t.muted} back={wayBack(act, t.muteBack)} coming={t.muteComing} cannot={why} onPress={() => act.mute(t.id)} />
          <Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} />
        </div>
      </div>
    </div>
  );
}

/** Master has no output, sends, pan or Solo: those places stay empty, so its level stands level with the others. Its devices
 *  stand beside it. */
function MasterStrip({ song, now, act, master: m, selected, device, onPress }: Given & { master: Master; selected: boolean; device?: string }) {
  const connects = useConnects();
  return (
    <div className="mx-column mx-master">
      <button type="button" className="mx-name" aria-pressed={selected} aria-label="Master: show its sound" onClick={() => onPress("main")}>Master</button>
      {m.muted && <div className="mx-mute"><Mute track="Master" on back={wayBack(act, m.muteBack)} coming={m.muteComing} onPress={() => act.mute("main")} /></div>}
      <div className="mx-level"><Level name="Master level" value={m.level} at={m.levelAt} says={m.levelSays} mover={m.levelMover} coming={m.levelComing} text={m.levelText} movedBy={m.levelBy} back={wayBack(act, m.levelBack)} meter={now.meter?.("main")} muted={m.muted || m.hushed} clipped={m.clipped} onSeen={act.clearClipped} onTurn={(v) => act.level("main", v)} onType={typing(m.levelRead, (v, exact) => act.level("main", v, exact))} menu={connects.menu({ track: "main", setting: "level" })} /></div>
      <Devices song={song} act={act} master={m} chosen={device} onPress={(id) => onPress("main", id)} />
    </div>
  );
}

const bad = (n: Node) => !!n.lack?.wrong || failed(n.state);

/** Master's devices as a list. With more than fit, "+3 more" scrolls it, red if one of those isn't working. */
function Devices({ song, act, master: m, chosen, onPress }: { song: Song; act: Act; master: Master; chosen?: string; onPress: (device: string) => void }) {
  const list = useRef<HTMLDivElement>(null), room = useRef<HTMLDivElement>(null), plus = useRef<HTMLSpanElement>(null);
  const [adding, setAdding] = useState<HTMLElement>(), [added, setAdded] = useState<string>(), [under, setUnder] = useState({ over: false, more: 0, bad: false });
  const devices = m.nodes.filter((n) => !n.inside);
  const measure = () => {
    const e = list.current!, rows = [...e.querySelectorAll<HTMLElement>(":scope > button")], foot = e.scrollTop + e.clientHeight;
    const hidden = rows.flatMap((r, i) => (r.offsetTop + r.offsetHeight > foot + 1 ? [i] : []));
    // Against the box they're both in, so showing "+3 more" doesn't change the answer.
    const next = { over: e.scrollHeight > room.current!.clientHeight + 1, more: hidden.length, bad: hidden.some((i) => devices[i] && bad(devices[i])) };
    setUnder((was) => (was.over === next.over && was.more === next.more && was.bad === next.bad ? was : next));
  };
  const latest = useRef(measure);
  latest.current = measure;
  useLayoutEffect(() => { latest.current(); });
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => latest.current());
    watch.observe(room.current!);
    return () => watch.disconnect();
  }, []);
  // The keyboard goes to what was just added, once it's drawn, and after the panel has given it back to "+ Add".
  useEffect(() => {
    const e = added === undefined ? undefined : list.current!.querySelector<HTMLElement>(`[data-device="${CSS.escape(added)}"]`);
    if (!e) return;
    e.focus();
    setAdded(undefined);
  });
  return (
    <div className="mx-devices">
      <div ref={room} className="mx-room">
        <div ref={list} className="mx-list" role="group" aria-label="Master’s devices" onScroll={measure}>
          {devices.map((n) => (
            <button key={n.id} type="button" data-device={n.id} className={(bad(n) ? "bad" : "") + (m.coming?.boxes.has(n.id) ? " coming" : "")} aria-pressed={chosen === n.id}
              aria-label={[n.name, n.state, n.lack?.why].filter(Boolean).join(", ")} title={n.lack?.why ?? (n.state ? `${n.name}, ${n.state}` : n.name)} onClick={() => onPress(n.id)}>
              <b>{n.name}</b>{n.state && <span>{n.state}</span>}
            </button>
          ))}
          {m.lingeringBoxes?.map((b) => <Gone key={b.node.id} act={act} box={b} />)}
        </div>
        {under.over && <button type="button" className={"mx-more" + (under.bad ? " bad" : "")} style={{ visibility: under.more ? undefined : "hidden" }}
          aria-label={`+${under.more} more on Master${under.bad ? ", not all working" : ""}. Scroll to them`} onClick={() => { list.current!.scrollTop += list.current!.clientHeight - 8; }}>+{under.more} more</button>}
      </div>
      {!!act.addNode && !!song.modules?.length && <span ref={plus} className="mx-add"><button type="button" className="button small quiet" aria-label="+ Add to Master" onClick={() => setAdding(plus.current!.querySelector("button")!)}>+ Add</button></span>}
      {adding && <AddPanel under={adding} song={song} track={m} act={act} chosen={chosen} onClose={() => setAdding(undefined)} onAdded={(id) => { setAdding(undefined); setAdded(id); }} />}
    </div>
  );
}

/** A device that's removed and still heard: looked at, and cancelled. */
function Gone({ act, box: { node, leaving } }: { act: Act; box: NonNullable<Master["lingeringBoxes"]>[number] }) {
  const why = whyLeaving({ name: node.name, leaving })!, { props, menu } = useMenu(node.name, [cancelItem(act, leaving)]);
  return (<><button type="button" className="going" title={why} aria-label={`${node.name}, ${why}`} {...props}><b>{node.name}</b><span>{leaving.words}</span></button>{menu}</>);
}
