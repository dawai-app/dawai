// Under a track in the mixer: its output, and a round knob for each track that something is sent to. A send stands at the same
// place on every track. A new one is made by the first turn of its knob.
import { useEffect, useRef, type ReactNode } from "react";
import { Button, NoKnob, RoundKnob, trackVars } from "../../look/index.ts";
import { useConnects } from "../connecting.tsx";
import { WhereItGoes } from "./goes.tsx";
import { heardSays } from "../listens.tsx";
import { listeners, typing, wayBack, type Act, type Setting, type Song, type Track } from "../model.ts";
import { wayRound, waySays } from "../round.ts";
import { lettersOf } from "./letters.ts";
import "./mixer.css";

/** As many as fit. With more, the last place says how many aren't shown. */
const FIT = 4;

/** Which of the tracks that are sent to have a place, and which are behind "+2". */
export const fitted = (all: readonly string[]) => (all.length > FIT ? { shown: all.slice(0, FIT - 1), hidden: all.slice(FIT - 1) } : { shown: all, hidden: [] as readonly string[] });

/** Something is sent, or moves it, or is about to: then it isn't unused, though it may stand at nothing. */
const inUse = (level?: Setting) => !!level && (level.value > 0 || !!level.movedBy || !!level.moved || !!level.mover?.() || !!level.coming?.() || (level.at?.() ?? 0) > 0);
/** The send from `t` to `to`, or the plain connection there. */
const goesTo = (t: Track, to: string) => t.goes?.find((g) => g.to === to && g.send) ?? t.goes?.find((g) => g.to === to);

/** A track's name with its letter before it, if it has one. */
export const Lettered = ({ letter, colour, children }: { letter?: string; colour: number; children: ReactNode }) => (
  <>{letter && <b className="send-letter" style={trackVars(colour)}>{letter}</b>}{children}</>
);

interface Given { song: Song; act: Act; track: Track; onOpen: (track: string) => void }

/** Each thing a track follows once, with the first box that does. */
function heardBy(song: Song, t: Track) {
  const heard = new Map<string, string>();
  for (const { node, hears } of listeners(t)) if (hears.from.length) { const name = heardSays(song, hears.from); if (!heard.has(name)) heard.set(name, node.id); }
  return heard;
}

/** What the output panel says about them. `onListens`: shows the box that follows another track. */
export const Sidechains = ({ song, track: t, onListens }: { song: Song; track: Track; onListens?: (box: string) => void }) => (
  <>{[...heardBy(song, t)].map(([name, box]) => (onListens
    ? <Button key={name} small kind="quiet" label={`Sidechain: ${name}, ${t.name}. Show where`} onPress={() => onListens(box)}>Sidechain: {name}</Button>
    : <p key={name} className="dim">Sidechain: {name}</p>))}</>
);

/** `chosen`: its unused sends show, as they do while it's pointed at or has the keyboard. `onListens`: shows the box that
 *  follows another track. */
export function Sends({ chosen, onListens, ...p }: Given & { chosen?: boolean; onListens?: (box: string) => void }) {
  const { song, act, track: t } = p, at = useRef<HTMLDivElement>(null);
  const letters = lettersOf(song), all = [...letters.keys()], { shown, hidden } = fitted(all);
  usePointed(at, t.id);
  if (t.leaving) return null;
  const track = (id: string) => song.tracks.find((o) => o.id === id)!;
  const cell = (to: string, named?: boolean) => <Send key={to} {...p} to={track(to)} letter={letters.get(to)!} named={named} />;
  const panel = (
    <>
      {/* Only where some have no place under the track, and there each has its track's name. */}
      {hidden.length > 0 && <div className="send-knobs all" role="group" aria-label={`Sends of ${t.name}`}>{all.map((to) => cell(to, true))}</div>}
      <Sidechains song={song} track={t} onListens={onListens} />
    </>
  );
  return (
    <div ref={at} className="track-sends" data-chosen={chosen || undefined}>
      <WhereItGoes song={song} act={act} track={t} arrow>{panel}</WhereItGoes>
      {all.length > 0 && (
        <div className="send-knobs" role="group" aria-label={`Sends of ${t.name}`}>
          {shown.map((to) => cell(to))}
          {hidden.length > 0 && <span className={"send-more" + (anyUsed(t, hidden) ? "" : " idle")}>
            <Button small kind="quiet" label={`+${hidden.length} more sends of ${t.name}`} title={namesOf(song, t, hidden)}
              onPress={() => at.current?.querySelector<HTMLElement>(".where > button")?.click()}>+{hidden.length}</Button>
          </span>}
        </div>
      )}
    </div>
  );
}

const anyUsed = (t: Track, to: readonly string[]) => to.some((id) => inUse(goesTo(t, id)?.send?.level));
/** "E Tape -12 dB, F Room": what's behind "+2". */
const namesOf = (song: Song, t: Track, to: readonly string[]) => {
  const letters = lettersOf(song);
  return to.map((id) => { const level = goesTo(t, id)?.send?.level; return `${letters.get(id)} ${song.tracks.find((o) => o.id === id)!.name}${inUse(level) ? ` ${level!.text}` : ""}`; }).join(", ");
};

/** A track's row in Song: a knob for each, under the letters that stand once above the tracks. "+2" opens them all. */
export function SongSends({ song, act, track: t, onOpen }: Given) {
  const letters = lettersOf(song), all = [...letters.keys()], { shown, hidden } = fitted(all);
  if (t.leaving) return null;
  const cell = (to: string, named?: boolean) => <Send key={to} song={song} act={act} track={t} onOpen={onOpen} to={song.tracks.find((o) => o.id === to)!} letter={letters.get(to)!} named={named} bare={!named} />;
  return (
    <div className="song-sends" role="group" aria-label={`Sends of ${t.name}`}>
      {shown.map((to) => cell(to))}
      {hidden.length > 0 && <span className={"send-more" + (anyUsed(t, hidden) ? "" : " idle")}>
        <WhereItGoes song={song} act={act} track={t} more={{ button: `+${hidden.length}`, label: `+${hidden.length} more sends of ${t.name}`, hint: namesOf(song, t, hidden) }}>
          <div className="send-knobs all" role="group" aria-label={`All sends of ${t.name}`}>{all.map((to) => cell(to, true))}</div>
        </WhereItGoes>
      </span>}
    </div>
  );
}

/** Marks what's in a track's column while that track is pointed at (`data-pointed`) or has the keyboard (`data-keys`): its
 *  name, a clip or what's under them. */
export function usePointed(ref: { current: HTMLElement | null }, track: string) {
  useEffect(() => {
    const e = ref.current, around = e?.closest("[data-mixer-view]");
    if (!e || !around) return;
    const its = (x: Event) => { const at = (x.target as Element).closest<HTMLElement>("[data-drop-track], [data-column]"); return (at?.dataset.dropTrack ?? at?.dataset.column) === track; };
    const over = (x: Event) => e.toggleAttribute("data-pointed", its(x)), out = () => e.removeAttribute("data-pointed");
    const keys = (x: Event) => e.toggleAttribute("data-keys", its(x)), left = () => e.removeAttribute("data-keys");
    const on = { pointerover: over, pointerleave: out, focusin: keys, focusout: left };
    for (const [name, does] of Object.entries(on)) around.addEventListener(name, does);
    return () => { for (const [name, does] of Object.entries(on)) around.removeEventListener(name, does); };
  });
}

/** One track's send to another, with its letter. `amount`: its amount stands beside it instead, for where the letters
 *  stand once for all tracks. `named`: the track's name stands after the letter. `bare`: only the knob. */
export function Send({ song, act, track: t, to, letter, amount, named, bare, onOpen }: Given & { to: Track; letter: string; amount?: boolean; named?: boolean; bare?: boolean }) {
  const connects = useConnects(), name = `${t.name} to ${to.name}`;
  const goes = goesTo(t, to.id), send = goes?.send, level = send?.level;
  // A hand that began where there was no send goes on making it, also once it's there: so it's all one thing to undo.
  const fresh = useRef(false);
  const begins = () => { fresh.current = !send; };
  /** The track it goes to stands out while this is pointed at or has the keyboard. */
  const brings = (cell: Element, on: boolean) => cell.closest("[data-mixer-view]")?.querySelectorAll(`[data-drop-track="${CSS.escape(to.id)}"]`).forEach((x) => x.toggleAttribute("data-brought", on));
  const way = to.id !== t.id && !goes ? wayRound(song, to.id, t.id) : undefined;
  const why = to.id === t.id ? "A track can’t send to itself." : goes && !send ? `Its output already goes to ${to.name}.`
    : way && `Would make a feedback loop: ${to.name} ${waySays(way, (id) => song.tracks.find((o) => o.id === id)?.name ?? "Master")}.`;
  const unsent = act.unsent();
  const turn = (v: number, exact?: number) => (fresh.current || !send ? act.sendNew(t.id, to.id, v, name, exact) : act.sendLevel(send.node, v, name, exact));
  return (
    <span className={"send" + (why || !inUse(level) ? " empty" : "")} data-to={to.id} onPointerEnter={(e) => brings(e.currentTarget, true)} onPointerLeave={(e) => brings(e.currentTarget, false)}
      onFocus={(e) => brings(e.currentTarget, true)} onBlur={(e) => brings(e.currentTarget, false)} onPointerDownCapture={begins} onKeyDownCapture={(e) => { if (!e.repeat) begins(); }}>
      {why ? <NoKnob name={name} why={why} /> : level ? (
        <RoundKnob select={`send:${t.id}:${to.id}`} colour={to.colour} unused={!inUse(level)} name={name} value={level.value} start={level.start} round={level.round} text={level.text} at={level.at} cabled={level.cabled} says={level.says} mover={level.mover} coming={level.coming} movedBy={level.movedBy}
          back={wayBack(act, level.back)} menu={connects.menu({ box: send!.node, setting: "level" })} onTurn={(v) => turn(v)} onType={typing(level.read, (v, exact) => turn(v, exact))} />
      ) : (
        <RoundKnob select={`send:${t.id}:${to.id}`} colour={to.colour} unused name={name} value={unsent.value} round={unsent.round} text={unsent.text} onTurn={(v) => turn(v)} onType={typing(unsent.read, (v, exact) => turn(v, exact))} />
      )}
      {bare ? null : amount ? <span className="send-amount" aria-hidden>{!why && level?.text}</span>
        : <button type="button" className="send-letter" style={trackVars(to.colour)} aria-label={`${letter}: open ${to.name}`} onClick={() => onOpen(to.id)}>{letter}{named && <span>{to.name}</span>}</button>}
    </span>
  );
}
