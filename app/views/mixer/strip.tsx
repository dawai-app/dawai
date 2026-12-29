// One track's column of the mixer under Clips: its output and sends, its level, Mute, Solo and pan.
import { useRef } from "react";
import { Amount, BackButton, Level, Mute, Solo, trackVars } from "../../look/index.ts";
import { useConnects } from "../connecting.tsx";
import { Goes } from "../leaving.tsx";
import { everyMacro, notYet, reachesNothing, typing, wayBack, whyLeaving, type Act, type Now, type Song, type Track } from "../model.ts";
import { Sends, usePointed } from "./sends.tsx";

/** `onOpen`: a send's letter was pressed. `onListens`: shows the box that follows another track, from the output's panel. */
export function Strip({ song, now, act, track: t, chosen, onOpen, onListens }: { song: Song; now: Now; act: Act; track: Track; chosen: boolean; onOpen: (track: string) => void; onListens: (box: string) => void }) {
  const connects = useConnects(), why = whyLeaving(t), at = useRef<HTMLDivElement>(null);
  usePointed(at, t.id);
  /** Why one of them can't be turned. It's said to whoever points at it, and to a screen reader. */
  const stays = (still: boolean | undefined, what: "level" | "pan") => {
    const says = still ? `Something else had this ${what}, so it can’t be turned before ${t.name} goes.` : undefined;
    return says ? { className: "still", "data-hint": says, role: "group", "aria-label": says } : { className: "stands" };
  };
  return (
    <div className={"strip" + (why ? " leaving" : t.coming?.whole ? " coming" : "")} ref={at} data-drop-track={t.id} data-chosen={chosen || undefined} style={trackVars(t.colour)}>
      <div className="top">{why ? <Goes track={t} act={act} /> : <Sends song={song} act={act} track={t} chosen={chosen} onOpen={onOpen} onListens={(box) => { document.querySelector<HTMLElement>(".strip .popover:popover-open")?.hidePopover(); onListens(box); }} />}</div>
      {/* What's still heard can be turned down and panned, unless something else has had it: see `Strip` in going.ts. */}
      <div {...stays(t.levelStill, "level")}><div className="stands" inert={t.levelStill}><Level select={`level:${t.id}`} name={`${t.name} level`} value={t.level} start={t.levelStart} round={t.levelRound} at={t.levelAt} cabled={t.levelCabled} says={t.levelSays} mover={t.levelMover} coming={t.levelComing} text={t.levelText} movedBy={t.levelBy} back={wayBack(act, t.levelBack)} noMark meter={now.meter?.(t.id)} muted={t.muted || t.hushed || reachesNothing(t)} peaks={now.peaks?.(t.id)} peaksUnsaid={now.playing} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "level" })} /></div></div>
      <div className="rest">
        <span className="two"><Mute track={t.name} on={!!t.muted} back={wayBack(act, t.muteBack)} coming={t.muteComing} cannot={why} onPress={() => act.mute(t.id)} /><Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} /></span>
        <div {...stays(t.panStill, "pan")}><div className="stands" inert={t.panStill}><Amount select={`pan:${t.id}`} name={`${t.name} pan`} value={t.pan ?? 0.5} at={t.panAt} cabled={t.panCabled} says={t.panSays} mover={t.panMover} coming={t.panComing} text={t.panText ?? "Centre"} movedBy={t.panBy} back={wayBack(act, t.panBack)} start={0.5} round={t.panRound} showText={false} onTurn={(v) => act.pan(t.id, v)} onType={typing(t.panRead, (v, exact) => act.pan(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "pan" })} /></div></div>
        {/* The third line: "Held, go back" has it until it's pressed. */}
        {t.levelBack && <BackButton name={`Overridden, go back: ${t.name} level, ${t.levelBack.held === undefined ? "automation off" : `to ${t.levelBack.held}`}`} words="Overridden, go back" back={wayBack(act, t.levelBack)!} home=".strip" />}
        {!why && t.levelBy && !t.levelBack && <span className="dim by" aria-hidden>{t.levelBy === "automation" ? "Automated" : `${everyMacro(song).some((m) => m.name === t.levelBy) ? "Mapped" : "Moved"}: ${t.levelBy}`}</span>}
      </div>
    </div>
  );
}
