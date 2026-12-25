// "To Master", and the panel it opens: where a track's sound goes and what comes in. Each send has its amount, where it's
// taken, and Remove.
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { BackButton, Button, Choices, Heading, HeardNumber, LeftAt, Level, Popover, Refusal } from "../look/index.ts";
import { useConnects } from "./connecting.tsx";
import { wayBack, type Act, type Goes, type Song, type Tap, type Track } from "./model.ts";

/** Where it goes, Master first and then as the tracks stand. */
const inOrder = (song: Pick<Song, "tracks">, goes: readonly Goes[]) => {
  const at = (to: string) => (to === "main" ? -1 : song.tracks.findIndex((t) => t.id === to));
  return [...goes].sort((a, b) => at(a.to) - at(b.to));
};
const nameOf = (song: Pick<Song, "tracks">, to: string) => (to === "main" ? "Master" : (song.tracks.find((t) => t.id === to)?.name ?? "Track"));

export function WhereItGoes({ song, act, track: t }: { song: Song; act: Act; track: Track }) {
  // The panel is only there while it's open, so it starts afresh each time, and costs nothing until then.
  const [open, set] = useState(false), at = useRef<HTMLSpanElement>(null), id = useId();
  useEffect(() => {
    const e = at.current?.querySelector<HTMLElement>(":scope > .popover");
    if (!e) return;
    // In it just before it opens, so there's something to give the keyboard to. Gone just after, when the button has it back.
    const before = (x: ToggleEvent) => { if (x.target === e && x.newState === "open") flushSync(() => set(true)); }, after = (x: ToggleEvent) => { if (x.target === e && x.newState === "closed") set(false); };
    e.addEventListener("beforetoggle", before);
    e.addEventListener("toggle", after);
    return () => {
      e.removeEventListener("beforetoggle", before);
      e.removeEventListener("toggle", after);
    };
  }, [!!t.goes]);
  if (!t.goes) return null;
  const [first, ...more] = inOrder(song, t.goes);
  const says = first ? `To ${nameOf(song, first.to)}${more.length ? ` +${more.length}` : ""}` : "To nowhere";
  return (
    <span ref={at} className="where" data-where={id}>
      <Popover kind="quiet" small button={says} hint={`${t.name}: ${says}`} label={`Where ${t.name} goes`}>
        {open && <Panel song={song} act={act} track={t} />}
      </Popover>
    </span>
  );
}

function Panel({ song, act, track: t }: { song: Song; act: Act; track: Track }) {
  const places = inOrder(song, t.goes!), coming = song.tracks.filter((o) => o.goes?.some((g) => g.to === t.id));
  const panel = useRef<HTMLDivElement>(null), had = useRef(false);
  // What had the keyboard can go, by Remove or by someone else. It then goes to what's first here now.
  useLayoutEffect(() => {
    const e = panel.current!;
    if (had.current && !e.contains(document.activeElement)) (e.querySelector<HTMLElement>("button, [role=slider]") ?? e).focus();
    had.current = e.contains(document.activeElement);
  });
  // A place that goes because someone else deleted the track there is said, with the way to have it back.
  const [gone, set] = useState<{ to: string; name: string; who: string; undo?: () => void }>(), was = useRef<{ to: string; name: string }[]>([]);
  useEffect(() => {
    const lost = was.current.find((p) => p.to !== "main" && !song.tracks.some((o) => o.id === p.to));
    was.current = places.map((p) => ({ to: p.to, name: nameOf(song, p.to) }));
    const by = lost && act.whoRemoved(lost.to, lost.name);
    if (lost && by) set({ ...lost, ...by });
  }, [song.tracks]);
  return (
    <div ref={panel} className="goes" tabIndex={places.length || gone ? undefined : -1} data-read onFocus={() => (had.current = true)}
      onBlur={(e) => { if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) had.current = false; }}>
      <Heading>Where {t.name} goes</Heading>
      {gone && !song.tracks.some((o) => o.id === gone.to) && <Refusal text={`${gone.who} deleted ${gone.name}, so ${t.name} doesn’t go there any more.`}
        actions={gone.undo ? [{ name: "Undo", onPress: gone.undo }] : []} onClose={() => set(undefined)} />}
      {!places.length && <p>Nowhere, so nobody hears it. Other tracks can still listen to it.</p>}
      {places.map((p) => <Place key={p.id} act={act} from={t.name} to={nameOf(song, p.to)} goes={p} />)}
      {coming.length > 0 && <p className="dim">Coming in: {coming.map((o) => o.name).join(", ")}</p>}
    </div>
  );
}

/** A number and its line are only read. */
const heardOnly = () => {};
const TAPS: Record<Tap, string> = { after: "After its level", before: "Before", raw: "Even when muted" };

function Place({ act, from, to, goes }: { act: Act; from: string; to: string; goes: Goes }) {
  const { send } = goes, called = `${from} to ${to}`, level = send?.level, back = level && wayBack(act, level.back), connects = useConnects(), shows = send && connects.shows({ box: send.node, setting: "level" });
  return (
    <div className="place">
      <div className="top">
        <b>{to}</b>
        {level && <HeardNumber {...level} name={called} back={back} onTurn={heardOnly} />}
        <Button small kind="quiet" label={`Stop sending ${from} to ${to}`} onPress={() => act.stopSending(goes.id, called)}>Remove</Button>
      </div>
      {send && level && (<>
        {/* A send is never metered, so it's the plain line. It says it's off in words below, and so has no "A". */}
        <Level along="right" noMark name={called} value={level.value} text={level.text} at={level.at} says={level.says} mover={level.mover} movedBy={level.movedBy} back={back} menu={shows?.length ? shows : undefined} onTurn={(v) => act.sendLevel(send.node, v, called)} />
        <LeftAt {...level} name={called} back={back} onTurn={heardOnly} />
        {back && <div className="off"><span className="dim">{back.held === undefined ? "Automation off" : "Held"}</span>
          <BackButton name={`${back.held === undefined ? "Turn back on" : `Back to ${back.held}`}: ${called}`} words={back.held === undefined ? "Turn back on" : `Back to ${back.held}`} back={back} home=".place" /></div>}
        {/* A third one only for what an agent connected so. */}
        {send.tap && <Choices label={`${called}, taken`} options={[TAPS.after, TAPS.before, ...(send.tap === "raw" ? [TAPS.raw] : [])]} value={TAPS[send.tap]}
          onChoose={(v) => act.sendTap(send.cables, (Object.keys(TAPS) as Tap[]).find((x) => TAPS[x] === v)!, called)} />}
      </>)}
    </div>
  );
}
