// The recordings a node plays, in its panel. A Sampler has a row for each, with the chosen one's settings under them.
// Grains has one, which is a setting.
import { useState, type KeyboardEvent } from "react";
import { Actions, Button, Heading, Knob, Menu } from "../look/index.ts";
import { typing, type Act, type Node, type Recording, type Setting, type Song } from "./model.ts";
import { Slices } from "./slices.tsx";

const keys = (r: Recording) => {
  const [low, high] = ["lowest", "highest"].map((id) => r.settings.find((s) => s.id === id)?.text);
  return r.low === 0 && r.high === 127 ? "All keys" : r.low === r.high ? low! : `${low} to ${high}`;
};

/** The song's recordings for a menu. It goes by name, so two with the same one are told apart. */
const menuOf = (all: NonNullable<Song["recordings"]>) => all.map((r, i) => { const before = all.slice(0, i).filter((x) => x.name === r.name).length; return { id: r.id, name: before ? `${r.name} (${before + 1})` : r.name }; });

const NoRecordings = ({ act }: { act: Act }) => <p className="dim">There are no samples in this song yet. <Button small onPress={act.findSound}>Search sounds</Button></p>;

const CHOOSE = "Choose a sample";

/** A recording that's a setting of its own. */
export function Plays({ song, node, setting, act }: { song: Song; node: Node; setting: Setting; act: Act }) {
  const named = menuOf(song.recordings ?? []);
  if (!named.length) return <div className="plays"><NoRecordings act={act} /></div>;
  // A slice that an agent chose isn't in the menu, so it's added for as long as it's there.
  const id = setting.recording!.id, now = named.find((x) => x.id === id)?.name ?? (id ? setting.text : CHOOSE);
  return (
    <div className="plays">
      <span>Plays</span>
      <Menu small label="Plays" options={named.some((x) => x.name === now) ? named.map((x) => x.name) : [now, ...named.map((x) => x.name)]} value={now}
        onChoose={(name) => { const to = named.find((x) => x.name === name); if (to) act.useRecording?.(node.id, to.id); }} />
    </div>
  );
}

export function Recordings({ song, node, act }: { song: Song; node: Node; act: Act }) {
  const rows = node.recordings!, all = song.recordings ?? [];
  const [picked, choose] = useState<string>();
  const at = Math.max(0, rows.findIndex((r) => r.id === picked)), chosen = rows[at];
  const sliced = all.find((x) => x.id === chosen?.sample || x.cuts?.some((c) => c.id === chosen?.sample));
  const named = menuOf(all);
  const add = async (sample: string) => { const made = await act.addRecording?.(node.id, sample); if (made) choose(made); };
  const move = (e: KeyboardEvent<HTMLUListElement>) => {
    const by = e.key === "ArrowUp" ? -1 : e.key === "ArrowDown" ? 1 : 0, from = (e.target as Element).closest("button.pick");
    if (!by || !from) return;
    e.preventDefault();
    const picks = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("button.pick")], to = picks[picks.indexOf(from as HTMLButtonElement) + by];
    to?.focus();
    to?.click();
  };
  return (
    <section className="recordings">
      <Heading count={rows.length || undefined}>Samples</Heading>
      {!rows.length && node.state !== "No sample" && <p className="dim">No sample</p>}
      {rows.length > 0 && <div className="control-rows"><ul aria-label="Samples" onKeyDown={move}>
        {rows.map((r, i) => {
          // A slice that an agent chose isn't in the menu, so it's added for as long as it's there.
          const now = named.find((x) => x.id === r.sample)?.name ?? r.plays;
          return (
            <li key={r.id} className={"control-row" + (r === chosen ? " chosen" : "")} aria-current={r === chosen || undefined} onPointerDown={() => choose(r.id)} onFocus={() => choose(r.id)}>
              <div className="what">
                <button type="button" className="pick" aria-label={`${keys(r)}, ${now}`} onClick={() => choose(r.id)}>{keys(r)}</button>
                <Menu small label={`Plays, row ${i + 1}`} options={named.some((x) => x.name === now) ? named.map((x) => x.name) : [now, ...named.map((x) => x.name)]} value={now}
                  onChoose={(name) => { const to = named.find((x) => x.name === name); if (to) act.useRecording?.(r.id, to.id); }} />
              </div>
              <Button small kind="quiet" label={`Remove ${now}`} onPress={() => act.removeRecording?.(node.id, r.id)}>Remove</Button>
            </li>
          );
        })}
      </ul></div>}
      {all.length ? <Actions small button="+ Add sample" label="Add sample" items={named.map((r) => ({ name: r.name, onPress: () => void add(r.id) }))} />
        : <NoRecordings act={act} />}
      {chosen && <div className="all" role="group" aria-label={`Settings of ${chosen.plays}, ${keys(chosen)}`}>
        {chosen.settings.map((s) => <Knob key={`${chosen.id} ${s.id}`} name={s.name} value={s.value} notches={s.notches} steps={s.steps} round={s.round} text={s.text} disabled={s.id === "loop_from" && !chosen.loops} changed={song.justSet?.get(`${chosen.id} ${s.id}`)} onTurn={(v) => act.setRecording?.(chosen.id, s.id!, v)} onType={typing(s.read, (v, exact) => act.setRecording?.(chosen.id, s.id!, v, exact))} />)}
      </div>}
      {sliced && <Slices key={sliced.id} sample={sliced} node={node.id} plays={sliced.id === chosen!.sample ? undefined : chosen!.sample} act={act} />}
    </section>
  );
}
