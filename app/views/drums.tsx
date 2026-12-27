// A Notes box's drums, in its panel: one line each, with its name, its note and what it cuts off. With rows, its track is
// edited as steps.
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Button, ControlHeads, Field, Heading, Menu } from "../look/index.ts";
import { noteNames, read, written } from "../link/units.ts";
import { freeNote, type Act, type Drum, type Node, type Song, type Track } from "./model.ts";
import { Typed } from "./typed.tsx";

const PITCH = { unit: "pitch", moves: "evenly", low: 0, high: 127 } as const;
const GROUPS = ["Off", ...Array.from({ length: 16 }, (_, i) => `Choke group ${i + 1}`)];
const COLUMNS = [{ name: "Note", wide: 64 }, { name: "Chokes", wide: 104 }];

export function Drums({ song, track, node, act }: { song: Song; track: Track; node: Node; act: Act }) {
  const rows = node.drums!, used = (track.rows ?? []).map((r) => r.note), note = freeNote(node.range!, used);
  const names = noteNames(song.key ?? "No key"), key = (n: number) => written(PITCH, n, names);
  const at = useRef<HTMLElement>(null), [made, setMade] = useState<string>();
  // The keyboard goes to a new drum's name, once it's here.
  useEffect(() => {
    const field = made && at.current!.querySelector<HTMLInputElement>(`[data-drum="${CSS.escape(made)}"] .drum-name input`);
    if (!field) return;
    field.focus();
    field.select();
    setMade(undefined);
  }, [made, rows]);
  const add = async () => {
    const taken = new Set((track.rows ?? []).map((r) => r.name));
    let n = 1;
    while (taken.has(`Drum ${n}`)) n++;
    const id = await act.addDrum?.(node.id, note!, `Drum ${n}`);
    if (id) setMade(id);
  };
  const move = (row: Drum, to: number) => {
    if (to === row.note) return;
    const other = (track.rows ?? []).find((r) => r.note === to), [low, high] = node.range!;
    if (other) return `${other.name} already plays on ${key(to)}.`;
    // A box that plays only this note goes along. A wider one stays, and the drum would be silent outside it.
    if (!(low === row.note && high === row.note) && (to < low || to > high)) return `This device only plays ${key(low)} to ${key(high)}.`;
    return act.moveDrum?.(row.id, to);
  };
  return (
    <section className="drums" ref={at}>
      <Heading count={rows.length || undefined}>Drums</Heading>
      {!rows.length && <p className="dim">Add a row for each drum to get a step grid.</p>}
      {rows.length > 0 && <div className="control-rows"><ul aria-label="Drums">
        <ControlHeads name="Name" controls={COLUMNS} />
        {rows.map((r) => (
          <li key={r.id} data-drum={r.id} className="control-row">
            <div className="what drum-name"><Name name={r.name} onName={(name) => act.setDrum?.(r.id, "name", name)} /></div>
            <div className="controls">
              <span style={{ width: 64 }} onKeyDown={(e: KeyboardEvent) => {
                const by = e.key === "ArrowUp" ? 1 : e.key === "ArrowDown" ? -1 : 0, to = r.note + by;
                if (!by || e.metaKey || e.ctrlKey || e.altKey || to < 0 || to > 127) return;
                e.preventDefault();
                void Promise.resolve(move(r, to)).then((wrong) => wrong && act.drumRefused?.(wrong));
              }}><Typed label={`Note of ${r.name}`} value={r.note} as={key(r.note)} read={(text) => read(PITCH, text, names)} onSend={(to) => move(r, to)} /></span>
              <span style={{ width: 104 }}><Menu small label={`${r.name} chokes`} options={GROUPS} value={GROUPS[r.choke] ?? "Off"} onChoose={(g) => act.setDrum?.(r.id, "choke", GROUPS.indexOf(g))} /></span>
            </div>
            <Button small kind="quiet" label={`Remove ${r.name}`} onPress={() => void act.removeDrum?.(r.id)}>Remove</Button>
          </li>
        ))}
      </ul></div>}
      {rows.length > 0 && <p className="dim">Drums in the same group stop each other, like a closed hat stops an open one.</p>}
      <Button small cannot={note === undefined ? "This device’s Lowest–Highest has no free note." : undefined} onPress={() => void add()}>+ Add drum</Button>
    </section>
  );
}

/** A name that's changed on Enter or on leaving the field. Escape puts it back. */
function Name({ name, onName }: { name: string; onName: (name: string) => void }) {
  const [text, setText] = useState<string>(), typed = useRef<string>(undefined);
  const type = (to?: string) => { typed.current = to; setText(to); };
  const send = () => {
    const to = typed.current?.trim();
    type(undefined);
    if (to && to !== name) onName(to);
  };
  return (
    <div onBlur={send} onKeyDown={(e) => {
      if (e.key !== "Escape" || typed.current === undefined) return;
      e.preventDefault();
      e.stopPropagation();
      type(undefined);
    }}>
      <Field label={`Name of ${name}`} hideLabel value={text ?? name} onChange={type} onEnter={send} />
    </div>
  );
}
