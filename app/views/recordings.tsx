// A Sampler's recordings, in its panel: a row for each, and the chosen one's settings under them.
import { useState, type KeyboardEvent } from "react";
import { Actions, Button, Heading, Knob, Menu } from "../look/index.ts";
import type { Act, Node, Recording, Song } from "./model.ts";
import { Slices } from "./slices.tsx";

const keys = (r: Recording) => {
  const [low, high] = ["lowest", "highest"].map((id) => r.settings.find((s) => s.id === id)?.text);
  return r.low === 0 && r.high === 127 ? "All keys" : r.low === r.high ? low! : `${low} to ${high}`;
};

export function Recordings({ song, node, act }: { song: Song; node: Node; act: Act }) {
  const rows = node.recordings!, all = song.recordings ?? [];
  const [picked, choose] = useState<string>();
  const at = Math.max(0, rows.findIndex((r) => r.id === picked)), chosen = rows[at];
  const sliced = all.find((x) => x.id === chosen?.sample || x.cuts?.some((c) => c.id === chosen?.sample));
  // The menu goes by name, so two with the same one are told apart.
  const named = all.map((r, i) => { const before = all.slice(0, i).filter((x) => x.name === r.name).length; return { id: r.id, name: before ? `${r.name} (${before + 1})` : r.name }; });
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
      <Heading count={rows.length || undefined}>Recordings</Heading>
      {!rows.length && <p className="dim">No recording</p>}
      {rows.length > 0 && <div className="control-rows"><ul aria-label="Recordings" onKeyDown={move}>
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
      {all.length ? <Actions small button="+ Add a recording" label="Add a recording" items={named.map((r) => ({ name: r.name, onPress: () => void add(r.id) }))} />
        : <p className="dim">There are no recordings in this song yet. <Button small onPress={act.findSound}>Find a sound</Button></p>}
      {chosen && <div className="all" role="group" aria-label={`Settings of ${chosen.plays}, ${keys(chosen)}`}>
        {chosen.settings.map((s) => <Knob key={`${chosen.id} ${s.id}`} name={s.name} value={s.value} text={s.text} disabled={s.id === "loop_from" && !chosen.loops} changed={song.justSet?.get(`${chosen.id} ${s.id}`)} onTurn={(v) => act.setRecording?.(chosen.id, s.id!, v)} />)}
      </div>}
      {sliced && <Slices key={sliced.id} sample={sliced} node={node.id} plays={sliced.id === chosen!.sample ? undefined : chosen!.sample} act={act} />}
    </section>
  );
}
