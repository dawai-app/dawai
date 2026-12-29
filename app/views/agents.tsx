// The Agents panel: upcoming changes, players and history.
import { useRef, useState, type ReactElement } from "react";
import { ActionsAt, Button, LiveList, PanelUnder, PastLine, Row } from "../look/index.ts";
import { playerMenu } from "./clipmenu.ts";
import { ConnectAgent } from "./connect.tsx";
import { History } from "./history.tsx";
import { notYet, type Act, type Change, type Event as Line, type Song, type Way } from "./model.ts";
import { running } from "./upcoming.tsx";

export const changeRow = (id: string) => `change-${id}`; // where a waiting change is in the Agents panel
export const happenedRow = (id: string) => `happened-${id}`; // and where one that's been made is

const focus = (row: HTMLElement) => row.focus({ focusVisible: true } as FocusOptions);
/** To a line of What's happened, with the keyboard. A list that's being used holds newer lines back, so they're asked for. */
export function toHappened(id: string) {
  const row = () => document.getElementById(happenedRow(id)), there = row();
  if (there) return focus(there);
  document.querySelector<HTMLElement>('[aria-label$="new in History. Show"]')?.click();
  requestAnimationFrame(() => { const shown = row(); if (shown) focus(shown); });
}

/** Where "Show it" goes, or nothing if the line isn't in the list or the thing is gone. */
export function goingTo(song: Song, act: Act, { line, at }: Way, onLine = toHappened): (() => void) | undefined {
  if (line !== undefined) {
    // With older lines to be had, it's everyone's list that's gone to, and the line may have to be loaded first.
    const load = song.paged && act.showHistory;
    if (load) return () => void load(line).then((found) => { if (found !== undefined) onLine(found); });
    return song.happened.some((e) => e.id === line) ? () => onLine(line) : undefined;
  }
  const track = at && song.tracks.find((t) => t.id === at.track), show = act.showInSong;
  return show && track && (at.clip === undefined || track.placed.some((p) => p.clip.id === at.clip)) ? () => show(at) : undefined;
}

/** The clip that's open in the editor, if one is. */
export type OpenClip = () => { id: string; name: string; track: string } | undefined;

/** "Add player", beside the list's heading. Which clip is open is asked when it's pressed. */
function AddPlayer({ act, openClip }: { act: Act; openClip: OpenClip }) {
  const [menu, setMenu] = useState<{ x: number; y: number; clip: ReturnType<OpenClip> }>(), place = useRef<HTMLSpanElement>(null);
  const open = () => { const r = place.current!.getBoundingClientRect(); setMenu({ x: r.left, y: r.bottom, clip: openClip() }); };
  // The menu isn't inside what opens it, or a press on one of its lines would open it again.
  return <><span ref={place}><Button small cannot={notYet(act, "addPlayer")} onPress={open}>Add player</Button></span>
    {menu && (menu.clip ? <ActionsAt at={menu} label="Add player" onClose={() => setMenu(undefined)} items={playerMenu(act, menu.clip.id, `On “${menu.clip.name}”, ${menu.clip.track}`)} />
      // Nothing to choose, so it isn't a menu. The keyboard goes to the words, which reads them out.
      : <PanelUnder under={place.current!.querySelector("button")!} label="Add player" onClose={() => setMenu(undefined)}><p tabIndex={-1}>Open a clip first, then add a player to it.</p></PanelUnder>)}
  </>;
}

export function AgentsPanel({ song, playing = true, act, agents, onConnect, onChangeKeep, openClip }: { song: Song; playing?: boolean; act: Act; agents: boolean; onConnect: () => void; onChangeKeep?: (of: string, bars: number, newest?: true) => void; openClip?: OpenClip }) {
  const refusal = (id: string, text?: string) => text && act.closeRefusal ? { text, onClose: () => act.closeRefusal!(id) } : undefined;
  const inBars = (n: number) => (n <= 1 ? (playing ? "next bar" : "on Play") : `in ${Math.ceil(n)} bars`);
  const barsLeft = (n: number) => (n <= 1 ? "1 bar left" : `${Math.ceil(n)} bars left`);
  const when = (c: Change) => (c.loading ? "when loaded" : c.when ?? (running(c) ? barsLeft(c.bar + c.long!) : inBars(c.bar)));
  // Why a change couldn't be cancelled. When other waiting changes need it, "Show it" goes to their lines.
  const stays = (c: Change) => {
    const said = refusal(c.id, c.refused);
    const causes = c.needs?.flatMap((id) => song.coming.filter((o) => o.id === id)).map((o) => ({
      text: `${o.text}, by ${o.who.shape === 0 ? "you" : o.who.name}`,
      onShow: () => document.getElementById(changeRow(o.id))?.focus({ focusVisible: true } as FocusOptions),
    }));
    if (!said || !causes?.length) return said;
    return causes.length > 1 ? { ...said, causes } : { ...said, actions: [{ name: "Show it", label: `Show it: ${causes[0]!.text}`, onPress: causes[0]!.onShow }] };
  };
  // Why a change couldn't be undone, with "Show it" to each thing that's in the way.
  const notUndone = ({ id, refused, ways = [] }: Line) => {
    const said = refusal(id, refused), causes = ways.flatMap((way) => { const onShow = goingTo(song, act, way); return onShow ? [{ text: way.text, onShow }] : []; });
    if (!said || !causes.length) return said;
    return causes.length > 1 ? { ...said, causes } : { ...said, actions: [{ name: "Show it", label: `Show it: ${causes[0]!.text}`, onPress: causes[0]!.onShow }] };
  };
  // What opening a line shows: what it did, in dawai's words, and the way there.
  const details = ({ text, lines, show }: Line) => {
    const way = show && act.showInSong;
    return (lines || way) && <>
      {lines?.map((line, i) => <p key={i}>{line}</p>)}
      {way && <Button small label={`Show in the song: ${text}`} onPress={() => now.current.act.showInSong!(show)}>Show in the song</Button>}
    </>;
  };
  // History can have 2,000 lines, and the song changes all the time. A line that looks as it did is the one drawn before, so
  // React passes it by. What its buttons do is read when they're pressed.
  const now = useRef({ act, onChangeKeep });
  now.current = { act, onChangeKeep };
  const drawn = useRef(new Map<string, { as: string; line: ReactElement }>());
  const historyLine = (e: Line) => {
    const cannot = notYet(act, "undo"), keeps = !!onChangeKeep && !notYet(act, "keep"), as = JSON.stringify([e, cannot, keeps, !!act.showInSong]), was = drawn.current.get(e.id);
    // One that was refused has ways that depend on the song.
    if (was && was.as === as && !e.refused) return was.line;
    const line = e.edit
      ? <Row key={e.id} id={happenedRow(e.id)} who={e.who} on={e.on} details={details(e)} what={e.text} when={e.undone ? `undone by ${e.undone}` : e.when} past={!!e.undone} refusal={notUndone(e)} actions={[{ name: e.undone ? "Redo" : "Undo", cannot, label: `${e.undone ? "Redo" : "Undo"}: ${e.text}`, onPress: () => now.current.act.undo(e.id) },
        ...(keeps && e.keep !== undefined && !e.undone ? [{ name: "Change", label: `Change: ${e.text}`, onPress: () => now.current.onChangeKeep!(e.id, e.keep!, e.newest) }] : [])]} />
      : <PastLine key={e.id} who={e.who}>{e.text}</PastLine>;
    drawn.current.set(e.id, { as, line });
    return line;
  };
  return (
    <>
      {act.connect && !agents && <ConnectAgent onConnect={onConnect} />}
      <section>
        <LiveList heading="Upcoming changes" count={song.coming.filter((c) => !c.undone).length} empty="Nothing is waiting to land." gone="No longer waiting">
          {song.coming.map((c) => {
            if (c.undone) return <Row key={c.id} id={changeRow(c.id)} who={c.who} on={c.on} what={c.text} when={`undone by ${c.undone}`} past hint="Stays until the undo lands, though you may hear it sooner." />;
            const does = running(c) ? "Stop" : "Cancel";
            return <Row key={c.id} id={changeRow(c.id)} who={c.who} on={c.on} what={c.text} refusal={stays(c)} when={when(c)} actions={[{ name: does, cannot: notYet(act, "cancel"), label: `${does}: ${c.text}`, onPress: () => act.cancel(c.id) }]}>
              {c.waits && <span className="waits">Waits for {c.waits}</span>}
            </Row>;
          })}
        </LiveList>
      </section>
      <section>
        <LiveList heading="Players" action={openClip && <AddPlayer act={act} openClip={openClip} />} empty="No players yet." gone={(id) => (song.playerWaits?.includes(id) ? "Upcoming changes" : "No longer listed")}>
          {song.players.map((p) => <Row key={p.id} who={p.who} when={p.when} past={!p.running && !p.note}
            what={p.text}
            actions={[...(p.gone && !p.running ? [] : [{ name: p.running ? "Stop" : "Start", cannot: notYet(act, "player"), label: `${p.running ? "Stop" : "Start"}: ${p.text}`, onPress: () => act.player(p.id) }]),
              ...(p.running || p.gone ? [] : [{ name: "Remove", label: `Remove: ${p.text}`, onPress: () => act.removePlayer(p.id) }])]}>
            {/* Below the two lines a row has for its text, so that all of it can be read. */}
            {p.note && <span className={p.failed ? "problem" : "dim"}>{p.note}</span>}
            {p.unheard && <span className="dim">{p.unheard}</span>}
            {/* At the end of its own line, next to what it puts right, so that Stop never moves. */}
            {p.still && <span className="dim" data-hint={p.still.names}>{p.still.text}{p.still.names && <span className="spoken"> {p.still.names}</span>}
              {p.still.again && <> <Button label={`Restart: ${p.text}`} cannot={notYet(act, "player")} onPress={() => act.startPlayer(p.id)}>Restart</Button></>}</span>}
            {p.onClip && <Button small label={`Convert to notes: ${p.text}`} cannot={notYet(act, "keepNotes")} onPress={() => act.keepNotes(p.id)}>Convert to notes</Button>}
          </Row>)}
        </LiveList>
      </section>
      <section>
        <History song={song} act={act} row={historyLine} />
      </section>
    </>
  );
}
