// The button with a track's output, and the panel it opens: where a track's sound goes and what comes in. Each send has its amount, where it's
// taken, and Remove.
import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { Actions, BackButton, Button, Choices, Heading, HeardNumber, LeftAt, Level, Popover, Refusal, type MenuItem } from "../../look/index.ts";
import { useConnects } from "../connecting.tsx";
import { typing, wayBack, type Act, type Goes, type SentOn, type Song, type Tap, type Track } from "../model.ts";
import { wayRound, waySays } from "../round.ts";

/** Where it goes, Master first and then as the tracks stand. */
const inOrder = (song: Pick<Song, "tracks">, goes: readonly Goes[]) => {
  const at = (to: string) => (to === "main" ? -1 : song.tracks.findIndex((t) => t.id === to));
  return [...goes].sort((a, b) => at(a.to) - at(b.to));
};
const nameOf = (song: Pick<Song, "tracks">, to: string) => (to === "main" ? "Master" : (song.tracks.find((t) => t.id === to)?.name ?? "Track"));

/** `arrow`: the button names only where its output goes, as "→ Drum bus", for where the sends stand under it. `children`: what
 *  else the panel says. */
export function WhereItGoes({ song, act, track: t, arrow, more: other, children }: { song: Song; act: Act; track: Track; arrow?: boolean; children?: ReactNode;
  more?: { button: string; label: string; hint: string } }) { // the same panel behind a button that says something else, such as "+2"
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
  // With no plain way anywhere, a send to Master is its output too, and with none there, all its sends: that's all that's heard.
  const all = inOrder(song, t.goes), plain = all.filter((g) => !g.send), main = all.filter((g) => g.to === "main");
  const outs = plain.length ? plain : main.length ? main : all;
  const [to, ...rest] = arrow ? outs : [first, ...more];
  const says = to ? `${nameOf(song, to.to)}${rest.length ? ` +${rest.length}` : ""}` : "No output";
  return (
    <span ref={at} className="where" data-where={id}>
      <Popover kind="quiet" small button={other ? other.button : arrow && to ? `→ ${says}` : says} hint={other ? `${other.label}: ${other.hint}` : `Output of ${t.name}: ${says}`} label={`Output of ${t.name}`}>
        {open && <Panel song={song} act={act} track={t}>{children}</Panel>}
      </Popover>
    </span>
  );
}

function Panel({ song, act, track: t, children }: { song: Song; act: Act; track: Track; children?: ReactNode }) {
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
  // The keyboard goes to what's new, or to what someone else put there first: its amount, and Remove if it has none. Both it
  // and why not are worked out here, once the song that came with the answer has been drawn.
  const [sent, answered] = useState<SentOn & { asked: string }>(), [no, setNo] = useState<string>();
  useEffect(() => {
    if (!sent) return;
    const to = "to" in sent ? sent.to : sent.asked, row = [...panel.current!.querySelectorAll<HTMLElement>(".place")].find((e) => e.dataset.to === to);
    if ("to" in sent && !row) return; // not drawn yet
    answered(undefined);
    (row?.querySelector<HTMLElement>("[role=slider]") ?? row?.querySelector<HTMLElement>("button"))?.focus();
    if (!("refused" in sent)) return;
    const name = (id: string) => nameOf(song, id), by = sent.who, way = sent.refused === "loop" ? wayRound(song, sent.asked, t.id) : undefined;
    if (sent.refused === "there") setNo(`${t.name} already goes to ${name(to)}.${by ? ` ${by} just sent it there.` : ""}`);
    else if (way) setNo(`${t.name} can’t go to ${name(to)}. ${by && way.length === 1 && !way[0]!.listens ? `${by} just sent ${name(to)} to ${t.name}` : `${name(to)}: ${waySays(way, name)}`}, and sound can’t go in a circle.`);
    else setNo(sent.text);
  }, [sent, song.tracks]);
  const ask = async (asked: string, answer: () => Promise<SentOn | void>) => {
    setNo(undefined);
    const why = await answer();
    if (why) answered({ ...why, asked });
  };
  // On top of what's heard it mustn't jump out. As the only way out it's at the track's own level.
  const send = (to: string, effect?: "room" | "echo") => void ask(to, () => act.sendOn(t.id, to, to === "main" ? undefined : places.length ? -12 : 0, effect));
  const move = (to: string) => void ask(to, () => act.moveOn(t.id, to));
  /** The tracks in a list, those that would go round greyed with the way. */
  const tracks = (not: (o: Track) => boolean, press: (to: string) => void) => song.tracks.filter((o) => o.id !== t.id && !not(o)).map((o, i) => {
    const way = wayRound(song, o.id, t.id);
    return { name: way ? `${o.name}: ${waySays(way, (id) => nameOf(song, id))}` : o.name, heading: i ? undefined : "Tracks", disabled: !!way, onPress: () => press(o.id) };
  });
  const items: MenuItem[] = [
    ...(places.some((p) => p.to === "main") ? [] : [{ name: "Master", onPress: () => send("main") }]),
    { name: "New track", onPress: () => send("new") },
    ...(["room", "echo"] as const).flatMap((effect) => {
      const sound = song.sounds?.find((s) => s.id === effect);
      return sound ? [{ name: `New track with ${sound.name}`, onPress: () => send("new", effect) }] : [];
    }),
    ...tracks((o) => places.some((p) => p.to === o.id), send),
  ];
  // Only while it goes straight to Master. A track it sends to already is offered too: the send becomes the plain connection.
  const moves: MenuItem[] | undefined = places.some((p) => p.to === "main" && !p.send) ? [{ name: "New track", onPress: () => move("new") }, ...tracks(() => false, move)] : undefined;
  return (
    <div ref={panel} className="goes" data-read onFocus={() => (had.current = true)}
      onBlur={(e) => { if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) had.current = false; }}>
      <Heading>Output of {t.name}</Heading>
      {gone && !song.tracks.some((o) => o.id === gone.to) && <Refusal text={`${gone.who} removed ${gone.name}, so ${t.name} doesn’t go there any more.`}
        actions={gone.undo ? [{ name: "Undo", onPress: gone.undo }] : []} onClose={() => set(undefined)} />}
      {!places.length && <p>No output, so nobody hears it. Other tracks can still use it as a sidechain.</p>}
      {places.map((p) => <Place key={p.id} act={act} track={t.id} from={t.name} to={nameOf(song, p.to)} goes={p}
        onRemove={() => panel.current!.querySelector<HTMLElement>(":scope > [popovertarget]")?.focus()} />)}
      {no && <Refusal text={no} onClose={() => setNo(undefined)} />}
      {children}
      <div className="ways">
        <Actions small button="Add send…" label={`Send ${t.name} to`} items={items} />
        {moves && <Actions small button="Change output…" says={`Change output from Master to another track: ${t.name}`} label={`Move ${t.name} to`} items={moves} />}
      </div>
      {coming.length > 0 && <p className="dim">Coming in: {coming.map((o) => o.name).join(", ")}</p>}
    </div>
  );
}

/** A number and its line are only read. */
const heardOnly = () => {};
const TAPS: Record<Tap, string> = { after: "Post-fader", before: "Pre-fader", raw: "Ignore mute" };

function Place({ act, track, from, to, goes, onRemove }: { act: Act; track: string; from: string; to: string; goes: Goes; onRemove: () => void }) {
  const { send } = goes, called = `${from} to ${to}`, level = send?.level, back = level && wayBack(act, level.back), connects = useConnects();
  return (
    <div className="place" data-to={goes.to}>
      <div className="top">
        <b>{to}</b>
        {level && <HeardNumber {...level} name={called} back={back} onTurn={heardOnly} />}
        <Button small kind="quiet" label={`Remove: stop sending ${from} to ${to}`} onPress={() => { onRemove(); act.stopSending(goes.id, called); }}>Remove</Button>
      </div>
      {send && level && (<>
        {/* A send is never metered, so it's the plain line. It says it's off in words below, and so has no "A". */}
        <Level along="right" noMark select={`send:${track}:${goes.to}`} name={called} value={level.value} start={level.start} round={level.round} text={level.text} at={level.at} cabled={level.cabled} says={level.says} mover={level.mover} coming={level.coming} movedBy={level.movedBy} back={back} menu={connects.menu({ box: send.node, setting: "level" })} onTurn={(v) => act.sendLevel(send.node, v, called)} onType={typing(level.read, (v, exact) => act.sendLevel(send.node, v, called, exact))} />
        <LeftAt {...level} name={called} back={back} onTurn={heardOnly} />
        {back && <div className="off"><span className="dim">{back.held !== undefined ? "Overridden" : back.again ? `Automation back ${back.again}` : "Automation off"}</span>
          <BackButton name={`${back.held === undefined ? "Re-enable" : `Back to ${back.held}`}: ${called}`} words={back.held === undefined ? "Re-enable" : `Back to ${back.held}`} back={back} home=".place" /></div>}
        {/* A third one only for what an agent connected so. */}
        {send.tap && <Choices label={`${called}, taken`} options={[TAPS.after, TAPS.before, ...(send.tap === "raw" ? [TAPS.raw] : [])]} value={TAPS[send.tap]}
          onChoose={(v) => act.sendTap(send.cables, (Object.keys(TAPS) as Tap[]).find((x) => TAPS[x] === v)!, called)} />}
      </>)}
    </div>
  );
}
