// Measurements, at the end of the Loudness panel: loudness, balance and clashes in numbers, with what they were before. The numbers
// are dawai's, as `hear` has them. Nothing here changes the song.
import { useState } from "react";
import { TICKS_PER_QUARTER as TICKS } from "../time/map.ts";
import { Button, Heading, List, Menu, Progress, Reading, Refusal, Row } from "../look/index.ts";
import type { Clash, MeasuredTrack } from "../link/messages.ts";
import { barAt, startOf } from "./bars.ts";
import { was, type Done, type MeasureState } from "./measured.ts";
import type { Act, Song } from "./model.ts";

const WHAT = { song: "Whole song", "4 bars": "Playing now, 4 bars" } as const;
const WHATS = Object.values(WHAT);
const BANDS = ["Sub, 20–60 Hz", "Bass, 60–250 Hz", "Low mids, 250–500 Hz", "Mids, 500 Hz–2 kHz", "High mids, 2–6 kHz", "Highs, above 6 kHz"];
const QUIETEST = -24; // the left end of a band's line, in dB against all of the sound

const and = (all: string[]) => (all.length < 2 ? all.join("") : `${all.slice(0, -1).join(", ")} and ${all.at(-1)}`);
const fixed = (n: number, digits: number) => n.toFixed(digits).replace(/^-(?=0(\.0*)?$)/, "").replace("-", "−");
const loud = (d: Done) => (d.found.loudness === null ? (d.found.peak === null ? "silent" : "too quiet to say") : fixed(d.found.loudness, 1));
const peak = (d: Done) => (d.found.peak === null ? "none" : fixed(d.found.peak, 1));
const clipping = (d: Done) => (d.found.over ? `${d.found.over} ${d.found.over === 1 ? "sample" : "samples"}` : "none");
const first = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
const hz = ({ from, to }: Clash["hz"]) => {
  const kilo = (n: number) => +(n / 1000).toFixed(1);
  if (from >= 1000) return `${kilo(from)}–${kilo(to)} kHz`;
  return to >= 1000 ? `${Math.round(from)} Hz–${kilo(to)} kHz` : `${Math.round(from)}–${Math.round(to)} Hz`;
};

/** Where a clash is: the beats of the bar it starts on. One that goes on for a bar or more is told by where it first is. */
function when(song: Song, at: Clash["at"]) {
  const beats = at.map(({ from, to }) => {
    const bar = barAt(song, from), line = song.time.bars(Math.round(startOf(song, bar) * TICKS), Math.round(startOf(song, bar + 1) * TICKS))[0]!;
    return { bar, long: to - from >= line.length - 0.001, beat: 1 + (from - line.at) / line.beat };
  });
  if (!beats.length) return "";
  if (beats.some((b) => b.long)) return `, from bar ${beats[0]!.bar}`;
  const all = [...new Set(beats.map((b) => +b.beat.toFixed(2)))].sort((a, b) => a - b).map(String);
  const named = all.length > 4 ? [...all.slice(0, 3), `${all.length - 3} more`] : all;
  return `, on ${all.length > 1 ? "beats" : "beat"} ${and(named)}`;
}

const Line = ({ name, value, before }: { name: string; value: string; before?: string }) => (
  <div className="number"><span>{name}</span><b>{value}</b>{before !== undefined && <span className="dim">was {before}</span>}</div>
);

type Set = (change: (was: MeasureState) => MeasureState) => void;

function Numbers({ song, done, state, selected, onShow, set }: { song: Song; done: Done; state: MeasureState; selected?: string; onShow: (track: string, beat?: number) => void; set: Set }) {
  const then = was(state, done), found = done.found, tracks = [...song.tracks];
  const name = (id: string) => tracks.find((t) => t.id === id)?.name ?? "A track that’s gone";
  // Why is only said of the end: it was set for the whole song, and is easily forgotten.
  const silent = (d: Done) => {
    const all = d.found.tracks.filter((t) => t.silent), late = all.filter((t) => t.silent === "after_the_end");
    if (all.length > 1 && late.length === all.length) return `${and(all.map((t) => name(t.id)))} (${all.length > 2 ? "all" : "both"} after the end marker)`;
    return and(all.map((t) => (t.silent === "after_the_end" ? `${name(t.id)} (after the end marker)` : name(t.id)))) || "none";
  };
  const of = (d: Done | undefined): MeasuredTrack | undefined => d?.found.tracks.find((t) => t.id === selected);
  const own = of(done), bars = done.bars.first === done.bars.last ? `bar ${done.bars.first}` : `bars ${done.bars.first}–${done.bars.last}`;
  const pinned = state.pinned[done.what]?.measuring === done.measuring;
  return <>
    {(song.measuring?.newest ?? 0) > done.after && <p><b>The song has changed since.</b></p>}
    <p className="dim">{done.what === "song" ? `Whole song, ${bars}` : first(bars)}</p>
    <div>
      <Line name="Loudness" value={found.loudness === null ? first(loud(done)) : `${loud(done)} LUFS`} before={then && loud(then)} />
      <Line name="Highest peak" value={found.peak === null ? "None" : `${peak(done)} dB`} before={then && peak(then)} />
      <Line name="Clipping" value={first(clipping(done))} before={then && clipping(then)} />
      <Line name="Silent tracks" value={first(silent(done))} before={then && silent(then)} />
      {own?.on_kick !== undefined && <Line name={`${name(own.id)} notes on a kick`} value={`${own.on_kick} of ${own.notes}`} before={of(then)?.on_kick?.toString()} />}
    </div>
    <div className="bands">
      <h3>Balance, against the whole mix</h3>
      {found.balance.map((db, i) => {
        const earlier = then?.found.balance[i], at = (n: number) => Math.max(0, Math.min(1, 1 - n / QUIETEST));
        return <Reading key={BANDS[i]} name={BANDS[i]!} text={db === null ? "None" : `${fixed(db, 0)} dB`} value={db === null ? 0 : at(db)}
          was={earlier === undefined ? undefined : { at: earlier === null ? 0 : at(earlier), text: earlier === null ? "none" : fixed(earlier, 0) }} />;
      })}
    </div>
    {found.clashes && <div>
      <h3>Worst clashes</h3>
      <List label="Worst clashes" empty="No clashes among the loudest sounds.">
        {found.clashes.map((c) => {
          const two = `${name(c.tracks[0])} and ${name(c.tracks[1])}`, there = tracks.some((t) => t.id === c.tracks[0]);
          return <Row key={`${c.tracks} ${c.hz.from}`} title={two} what={hz(c.hz) + when(song, c.at)}
            actions={there ? [{ name: "Show", label: `Show ${two}`, onPress: () => onShow(c.tracks[0], c.at[0]?.from) }] : []} />;
        })}
      </List>
    </div>}
    <span><Button disabled={pinned} onPress={() => set((s) => ({ ...s, pinned: { ...s.pinned, [done.what]: done } }))}>Compare with this</Button></span>
    {pinned && <p className="dim" role="status">Comparing with this</p>}
  </>;
}

export function Measure({ song, act, state, set, selected, onShow }: { song: Song; act: Act; state: MeasureState; set: Set; selected?: string; onShow: (track: string, beat?: number) => void }) {
  const now = song.measuring?.now, going = now?.how === "waiting" || now?.how === "going" ? now : undefined;
  const push = song.measuring?.push, finding = push?.how === "waiting" || push?.how === "going"; // Push, which takes its turn here
  const [sending, setSending] = useState(false), [refused, setRefused] = useState<string>();
  const measure = async () => {
    setSending(true);
    setRefused(undefined);
    const why = await act.measure?.(state.what);
    setSending(false);
    if (why) setRefused(why);
  };
  const failed = now?.how === "failed" && state.closed !== now.measuring ? now : undefined;
  // While one is going, or failed, there are no numbers. After a cancelled one, or once Push was found, the last ones are back.
  const done = now?.how === "done" ? now : !now || now.how === "cancelled" ? state.last : undefined;
  const count = going ? going.bars.last - going.bars.first + 1 : 0;
  const broke = failed?.broke, track = broke?.track === undefined ? undefined : song.tracks.find((t) => t.id === broke.track);
  return (
    <section className="measurements" aria-label="Measurements">
      <Heading>Measurements</Heading>
      <div className="ask">
        <Menu label="What to measure" options={WHATS} value={WHAT[state.what]} onChoose={(v) => set((s) => ({ ...s, what: v === WHAT.song ? "song" : "4 bars" }))} />
        <Button disabled={sending || !!going || finding} onPress={() => void measure()}>Measure</Button>
      </div>
      {state.what === "4 bars" && song.tracks.some((t) => t.launched !== undefined) && <p className="dim">Measures Song, not launched clips.</p>}
      {going && <Progress name="Measuring" done={going.how === "going" ? going.done : 0} onCancel={() => act.cancelMeasure?.(going.measuring)}
        text={going.how === "waiting" ? "Waiting" : `bar ${Math.min(count, Math.floor(going.done * count) + 1)} of ${count}`} />}
      {refused && <Refusal text={`Couldn’t measure. ${refused}`} onClose={() => setRefused(undefined)} />}
      {failed && <Refusal text={broke ? `Couldn’t measure. ${broke.name}${track ? `, on ${track.name},` : ""} has failed. Restart it, then measure.` : `Couldn’t measure. ${first(failed.why)}.`}
        actions={track ? [{ name: `Show ${track.name}`, onPress: () => onShow(track.id) }] : []} onClose={() => set((s) => ({ ...s, closed: failed.measuring }))} />}
      {done && <Numbers song={song} done={done} state={state} selected={selected} onShow={onShow} set={set} />}
      <p className="unseen" role="status">{now?.how === "done" ? "Measured." : ""}</p>
    </section>
  );
}
