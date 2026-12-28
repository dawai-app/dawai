// A recording's slices, under the settings of the sampler's line that plays it: where it's cut, and what to do about that.
// The cuts are the recording's, so they're the same wherever it's used.
import { useState } from "react";
import { Actions, Button, DragNumber, Heading } from "../look/index.ts";
import { roundEvery } from "../link/units.ts";
import type { Act, Sample } from "./model.ts";
import { useHeldSlice } from "./tried.ts";

const PARTS = [2, 4, 8, 16, 32];

/** `plays`: the slice that the chosen line plays, if it plays one. */
export function Slices({ sample, node, plays, act }: { sample: Sample; node: string; plays?: string; act: Act }) {
  const cuts = sample.cuts ?? [], long = sample.frames || 1;
  const [at, look] = useState<string>();
  const held = useHeldSlice((n) => act.trySlice?.(cuts[n]!.id));
  // The one that's heard, or was looked at last, or that the line plays.
  const shown = held.down !== undefined ? cuts[held.down]?.id : cuts.some((c) => c.id === at) ? at : plays;
  const others = (sample.users ?? []).filter((u) => u.id !== node).map((u) => u.name);
  /** A typed start, in the unit the cuts are written in. It stops at its neighbours, as a drag does. */
  const type = (cut: string, text: string) => {
    const unit = sample.unit ?? "second", n = Number(text.trim().replace(/\s*(beats?|seconds?|s)$/, "").replace(",", "."));
    if (!text.trim() || !(n >= 0)) return `Type a number of ${unit}s, such as 1.5.`;
    act.moveCut?.(sample.id, cut, n / (sample.long || 1));
  };
  return (
    <div className="slices" role="group" aria-label={`Slices of ${sample.name}`}>
      <Heading count={cuts.length || undefined}>Slices</Heading>
      {others.length > 0 && <p className="dim">Also used by {[...new Set(others)].join(", ")}. Cuts change there too.</p>}
      {!cuts.length && <p className="dim">Not cut yet.</p>}
      {cuts.length > 0 && <>
        <div className="slice-strip" aria-hidden>
          {cuts.map((c, i) => <span key={c.id} className={c.id === shown ? "shown" : undefined} style={{ left: `${(c.at / long) * 100}%`, width: `${(((cuts[i + 1]?.at ?? long) - c.at) / long) * 100}%` }} />)}
        </div>
        <div className="control-rows"><ul aria-label="Slices">
          {cuts.map((c, i) => (
            <li key={c.id} className="control-row" onPointerDown={() => look(c.id)} onFocus={() => look(c.id)}>
              <div className="what"><span aria-hidden>Slice {i + 1}</span><DragNumber name={`Slice ${i + 1}`} value={c.at / long} round={sample.seconds ? roundEvery(0.01 / sample.seconds) : undefined} text={c.text} onTurn={(to) => act.moveCut?.(sample.id, c.id, to)} onType={(text) => type(c.id, text)} /></div>
              <button type="button" className="button small" aria-label={`Play slice ${i + 1}`} aria-pressed={held.down === i}
                onPointerDown={(e) => { if (e.button === 0) held.press(e.pointerId, i, 100); }}
                // A key on the keyboard comes as a click that no pointer made.
                onClick={(e) => { if (e.detail === 0) held.tap(i, 100); }}>Play</button>
              <Button small kind="quiet" label={`Remove cut, slice ${i + 1}`} onPress={() => void act.removeCut?.(c.id)}>Remove</Button>
            </li>
          ))}
        </ul></div>
      </>}
      <div className="slice-buttons">
        <Actions small button="Cut into equal parts" menu label="Cut into equal parts" items={PARTS.map((n) => ({ name: `${n} parts`, onPress: () => void act.cutSample?.(sample.id, n) }))} />
        <Button small onPress={() => void act.cutSample?.(sample.id, "hits")}>Cut at each hit</Button>
        <Button small onPress={() => act.addCut?.(sample.id)}>+ Add a cut</Button>
      </div>
      {cuts.length > 0 && <>
        <Button small onPress={() => void act.putOnKeys?.(node, sample.id)}>Put on keys</Button>
        <p className="dim">One key each from C2. Replaces the samples listed here.</p>
      </>}
    </div>
  );
}
