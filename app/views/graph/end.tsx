// The end of a track's graph: its level, pan, Mute, Solo and where it goes. It stands where the patch has its mixer, so the
// last cable runs into it and sound can be sent to it.
import { createContext, useLayoutEffect, useRef, type ReactNode } from "react";
import { Amount, BackButton, Level, Mute, Solo } from "../../look/index.ts";
import { useConnects } from "../connecting.tsx";
import { LoudnessButton } from "../loudness.tsx";
import { WhereItGoes } from "../mixer/goes.tsx";
import { notYet, reachesNothing, typing, wayBack, type Act, type Channel, type Now, type Song, type Track } from "../model.ts";
import "./end.css";

/** What the patch draws in place of its mixer. `pick`: sound that's being sent can go there. Without it, the mixer's box. */
export const EndOfGraph = createContext<((pick?: "can") => ReactNode) | undefined>(undefined);

export function GraphEnd({ song, now, act, track: channel, pick }: { song: Song; now: Now; act: Act; track: Channel; pick?: "can" }) {
  const t = channel as Track, main = channel.id === "main", connects = useConnects(); // Master has no colour, pan, mute or output
  const name = main ? "Master level" : `${t.name} level`;
  const at = useStaysOpen();
  return (
    <section ref={at} className="graph-end" data-whole aria-label={main ? "Master: level" : `${t.name}: level, pan and output`}>
      <header>
        {pick ? <button type="button" data-item>Level</button> : <b>Level</b>}
        <span className="dim">{t.levelText}</span>
      </header>
      <Level along="right" select={`level:${t.id}`} name={name} value={t.level} start={t.levelStart} round={t.levelRound} at={t.levelAt} cabled={t.levelCabled} says={t.levelSays} mover={t.levelMover} coming={t.levelComing} text={t.levelText} movedBy={t.levelBy} back={wayBack(act, t.levelBack)} meter={now.meter?.(t.id)} muted={t.muted || t.hushed || (!main && reachesNothing(t))} peaks={main ? undefined : now.peaks?.(t.id)} peaksUnsaid={now.playing} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} menu={connects.menu({ track: t.id, setting: "level" })} {...(main && { clipped: song.master?.clipped, onSeen: act.clearClipped })} />
      {main && <LoudnessButton now={now} />}
      {!main && (<>
        <div className="pan"><Amount select={`pan:${t.id}`} name={`${t.name} pan`} value={t.pan ?? 0.5} at={t.panAt} cabled={t.panCabled} says={t.panSays} mover={t.panMover} coming={t.panComing} text={t.panText ?? "Centre"} movedBy={t.panBy} back={wayBack(act, t.panBack)} start={0.5} round={t.panRound} onTurn={(v) => act.pan(t.id, v)} onType={typing(t.panRead, (v, exact) => act.pan(t.id, v, exact))} menu={connects.menu({ track: t.id, setting: "pan" })} /></div>
        <div className="two"><Mute track={t.name} on={!!t.muted} back={wayBack(act, t.muteBack)} coming={t.muteComing} onPress={() => act.mute(t.id)} /><Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} /></div>
        <WhereItGoes song={song} act={act} track={t} />
      </>)}
      {t.levelBack && <BackButton name={`Overridden, go back: ${t.name} level, ${t.levelBack.held === undefined ? "automation off" : `to ${t.levelBack.held}`}`} words="Overridden, go back" back={wayBack(act, t.levelBack)!} home=".graph-end" />}
    </section>
  );
}

/** The patch can move this in the page, as when an undo brings a send back. The browser then shuts the output's panel without
 *  a word of it, so it's opened again, with the keyboard where it was. What was open is read while the page is as it was. */
function useStaysOpen() {
  const at = useRef<HTMLElement>(null);
  const open = at.current?.querySelector<HTMLElement>(".popover:popover-open"), held = open?.contains(document.activeElement) ? (document.activeElement as HTMLElement) : undefined;
  useLayoutEffect(() => {
    // Not at once: opening it draws it anew, which can't be done from here.
    if (open) queueMicrotask(() => { if (open.isConnected && !open.matches(":popover-open")) { open.showPopover(); held?.focus({ preventScroll: true }); } });
  });
  return at;
}
