// Where a box's sound goes, in its panel: one row for each way, which can be changed or removed, and "+ Send it to…".
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button } from "../look/index.ts";
import { Line } from "./racks/moves.tsx";
import type { Act, Node, SoundWay } from "./model.ts";

/** A way that moves no setting, so there's no amount. Why it couldn't be removed stands under it. */
function Plain({ way, how, act, onRemove, onChange, cannot }: { cannot?: string; way: SoundWay; how: string; act: Act; onRemove: () => void; onChange: () => void }) {
  const [wrong, refuse] = useState<string>();
  return (
    <div className="move" data-link={way.id}>
      <span className="what">{way.says}</span>
      {!way.stays && <span className="does">
        <Button small kind="quiet" label={`Change: ${how}`} onPress={onChange}>Change…</Button>
        <Button small kind="quiet" label={`Remove: ${how}`} cannot={cannot} onPress={() => { refuse(undefined); onRemove(); void Promise.resolve(act.unlink(way.id)).then((no) => refuse(no || undefined)); }}>Remove</Button>
      </span>}
      {wrong && <p className="problem" role="alert">{wrong}</p>}
    </div>
  );
}

/** `first`: the row the keyboard goes to, and `n` another number each time it's asked for. `onSend`: picks where the sound
 *  should go, or with a way's cable, where that way should go instead. `kept`: why a way can't be removed. */
export function Ways({ node, act, first, onSend, kept }: { kept: (way: SoundWay) => string | undefined; node: Node; act: Act; first?: { link: string; n: number }; onSend: (was?: string) => void }) {
  const at = useRef<HTMLDivElement>(null), went = useRef(0), removed = useRef<{ id: string; place: number }>(undefined);
  const ways = node.ways!;
  // Only at a row that was asked for, once that's in the song.
  useLayoutEffect(() => {
    if (!first || went.current === first.n) return;
    const of = `[data-link="${CSS.escape(first.link)}"]`, row = at.current!.querySelector<HTMLElement>(`${of} [role=slider]`) ?? at.current!.querySelector<HTMLElement>(`${of} button`);
    if (!row) return;
    went.current = first.n;
    row.focus();
  });
  // A row that's gone leaves the keyboard to the next one, or the one before.
  useEffect(() => {
    const was = removed.current;
    if (!was || ways.some((w) => w.id === was.id)) return;
    removed.current = undefined;
    const rows = at.current!.querySelectorAll(".move"), row = rows[Math.min(was.place, rows.length - 1)];
    (row ?? at.current!).querySelector("button")?.focus();
  });
  const removing = (id: string) => { removed.current = { id, place: ways.findIndex((w) => w.id === id) }; };
  return (
    <div ref={at} className="moves ways">
      <h3>Output</h3>
      {ways.map((w) => {
        const how = `${node.name} goes to ${w.says}`;
        return w.knob
          ? <Line key={w.id} link={w.knob} says={w.says} how={how} act={act} onChange={() => onSend(w.id)} onRemove={() => { removing(w.id); void act.unlink(w.id); }} />
          : <Plain key={w.id} way={w} how={how} cannot={kept(w)} act={act} onChange={() => onSend(w.id)} onRemove={() => removing(w.id)} />;
      })}
      {!ways.length && !node.sends && <p className="dim">Nowhere, so it can’t be heard.</p>}
      <div className="buttons"><Button small onPress={() => onSend()}>+ Add send…</Button></div>
    </div>
  );
}
