// One track's column of the mixer under Clips: its level, Mute, Solo, pan and output.
import { Amount, BackButton, Button, Level, Mute, Solo, trackVars } from "../../look/index.ts";
import { useConnects } from "../connecting.tsx";
import { Goes } from "../leaving.tsx";
import { heardSays } from "../listens.tsx";
import { everyMacro, listeners, notYet, reachesNothing, typing, wayBack, whyLeaving, type Act, type Now, type Song, type Track } from "../model.ts";
import { WhereItGoes } from "./goes.tsx";

export function Strip({ song, now, act, track: t, onListens }: { song: Song; now: Now; act: Act; track: Track; onListens: (box: string) => void }) {
  const connects = useConnects(), why = whyLeaving(t);
  // Each thing it listens to once, with the first box that does.
  const heard = new Map<string, string>();
  for (const { node, hears } of listeners(t)) if (hears.from.length) { const name = heardSays(song, hears.from); if (!heard.has(name)) heard.set(name, node.id); }
  /** Why one of them can't be turned. It's said to whoever points at it, and to a screen reader. */
  const stays = (still: boolean | undefined, what: "level" | "pan") => {
    const says = still ? `Something else had this ${what}, so it can’t be turned before ${t.name} goes.` : undefined;
    return says ? { className: "still", title: says, role: "group", "aria-label": says } : { className: "stands" };
  };
  return (
    <div className={"strip" + (why ? " leaving" : t.coming?.whole ? " coming" : "")} data-drop-track={t.id} style={trackVars(t.colour)}>
      {/* What's still heard can be turned down and panned, unless something else has had it: see `Strip` in going.ts. */}
      <div {...stays(t.levelStill, "level")}><div className="stands" inert={t.levelStill}><Level name={`${t.name} level`} value={t.level} at={t.levelAt} says={t.levelSays} mover={t.levelMover} coming={t.levelComing} text={t.levelText} movedBy={t.levelBy} back={wayBack(act, t.levelBack)} noMark meter={now.meter?.(t.id)} muted={t.muted || t.hushed || reachesNothing(t)} peaks={now.peaks?.(t.id)} peaksUnsaid={now.playing} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "level" })} /></div></div>
      <div>
        <span className="two"><Mute track={t.name} on={!!t.muted} back={wayBack(act, t.muteBack)} coming={t.muteComing} cannot={why} onPress={() => act.mute(t.id)} /><Solo track={t.name} on={!!t.soloed} cannot={notYet(act, "solo")} onPress={() => act.solo(t.id)} /></span>
        <div {...stays(t.panStill, "pan")}><div className="stands" inert={t.panStill}><Amount name={`${t.name} pan`} value={t.pan ?? 0.5} at={t.panAt} says={t.panSays} mover={t.panMover} coming={t.panComing} text={t.panText ?? "Centre"} movedBy={t.panBy} back={wayBack(act, t.panBack)} start={0.5} showText={false} onTurn={(v) => act.pan(t.id, v)} onType={typing(t.panRead, (v, exact) => act.pan(t.id, v, exact))} menu={why ? undefined : connects.menu({ track: t.id, setting: "pan" })} /></div></div>
        {why ? <Goes track={t} act={act} /> : <WhereItGoes song={song} act={act} track={t} />}
        {/* The fourth line: "Held, go back" has it until it's pressed. */}
        {!why && !t.levelBack && [...heard].map(([name, box]) => <Button key={name} small kind="quiet" label={`Sidechain: ${name}, ${t.name}. Show where`} onPress={() => onListens(box)}>Sidechain: {name}</Button>)}
        {t.levelBack && <BackButton name={`Overridden, go back: ${t.name} level, ${t.levelBack.held === undefined ? "automation off" : `to ${t.levelBack.held}`}`} words="Overridden, go back" back={wayBack(act, t.levelBack)!} home=".strip" />}
        {!why && t.levelBy && !heard.size && !t.levelBack && <span className="dim by" aria-hidden>{t.levelBy === "automation" ? "Automated" : `${everyMacro(song).some((m) => m.name === t.levelBy) ? "Mapped" : "Moved"}: ${t.levelBy}`}</span>}
      </div>
    </div>
  );
}
