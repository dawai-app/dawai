// A made-up patch, with everything that can be in one: two frames, boxes in every condition, and all kinds of cable.
import { useState } from "react";
import { ActionsAt, Amount, Board, Button, Heading, Knob, PanelUnder, type BoardBox, type BoardCable, type End, type MenuItem } from "../look/index.ts";
import { moss, pico } from "./song.ts";

const nothing = () => {};
const SETTINGS: Record<string, string[]> = { saw: ["Shape", "Width"], filter: ["Cutoff", "Resonance", "Drive", "Track", "Slope", "Mix"], phaser: ["Centre", "Depth"], echo: ["Time", "Mix"], compressor: ["Threshold", "Ratio"], envelope: ["Attack", "Decay"], lfo: ["Rate"] };
const Dial = ({ name, first }: { name: string; first: number }) => { const [v, set] = useState(first); return <Knob name={name} size="small" value={v} text={`${Math.round(v * 100)} %`} start={first} onTurn={set} />; };
const dials = (...names: string[]) => names.map((n, i) => <Dial key={n} name={n} first={0.3 + ((i * 7) % 5) / 10} />);
const outside = (name: string) => (frame?: string) => (frame ? `${name} works on the whole track, so it can’t go inside Notes.` : undefined);

type Thing = BoardBox & { off?: boolean };
const CONTROLS = ["envelope", "lfo"], ENDS = ["mixer", "listens"];
const START: Thing[] = [
  { id: "notes", name: "Notes", frame: "Nothing in here yet.", hint: "Runs once for each note." },
  { id: "saw", in: "notes", name: "Saw", children: dials("Shape", "Width") },
  { id: "filter", in: "notes", name: "Filter", moved: true, more: 4, children: dials("Cutoff", "Resonance", "Drive", "Track", "Slope", "Mix") },
  { id: "envelope", in: "notes", name: "Envelope", children: dials("Attack", "Decay") },
  { id: "click", name: "Click", frame: "Nothing in here yet.", hint: "Runs once for each note." },
  { id: "phaser", name: "Phaser", state: "Failed, switched off", children: dials("Centre", "Depth") },
  { id: "lfo", name: "LFO", children: dials("Rate") },
  { id: "echo", name: "Echo", refuses: outside("Echo"), going: { who: moss, text: "Goes at bar 25" }, children: dials("Time", "Mix") },
  { id: "room", name: "Room", refuses: outside("Room"), coming: { who: pico, text: "bar 27" } },
  { id: "compressor", name: "Compressor", waiting: { who: moss, text: "bar 25" }, children: dials("Threshold", "Ratio") },
  { id: "listens", name: "Listens to Kick" },
  { id: "mixer", name: "Mixer" },
];
const sound = (from: string, to: string, says = `Sound from ${from} to ${to}`): BoardCable => ({ id: `${from}>${to}`, kind: "sound", from, to, track: 3, says });
const CABLES: BoardCable[] = [
  sound("saw", "filter"), sound("filter", "notes"), sound("notes", "phaser"), sound("click", "phaser"), sound("phaser", "echo"), sound("echo", "room"), sound("room", "compressor"), sound("echo", "compressor"), sound("compressor", "mixer"),
  { id: "e>f", kind: "control", from: "envelope", to: "filter", setting: "Cutoff", says: "Envelope moves Cutoff, +24 semitones" },
  { id: "l>p", kind: "control", from: "lfo", to: "phaser", setting: "Centre", says: "LFO moves Centre, +20 %" },
  { id: "k>c", kind: "trigger", from: "listens", to: "compressor", track: 0, says: "Compressor listens to Kick" },
];

/** `many`: a hundred boxes, to see how it holds up. */
export function Patch({ many }: { many?: boolean }) {
  const [boxes, set] = useState<Thing[]>(() => (many ? lots() : START)), [cables, setCables] = useState(() => (many ? lotsOfCables() : CABLES)), [selected, select] = useState<string[]>([many ? "b60" : "filter"]);
  const [cable, choose] = useState<{ id: string; at: HTMLElement }>(), [open, setOpen] = useState<string>(), [renaming, rename] = useState<string>(), [amount, setAmount] = useState(0.7), [steps, count] = useState(0);
  const change = (f: (b: Thing) => Thing) => { count((n) => n + 1); set((o) => o.map(f)); };
  const remove = (ids: string[]) => { count((n) => n + 1); set((o) => o.filter((b) => !ids.includes(b.id) && !(b.in && ids.includes(b.in)))); setCables((o) => o.filter((c) => !ids.includes(c.from) && !ids.includes(c.to))); };
  Object.assign(window, { agent: (f: (boxes: Thing[]) => Thing[]) => set(f) }); // for the tests: someone else changes it
  // A stand-in for what the core will say. Sound stays on its side of a frame, or leaves it. A control goes in and out of one.
  const can = (from: string, to: End): boolean | string => {
    const a = boxes.find((b) => b.id === from)!, b = boxes.find((b) => b.id === to.id)!, control = CONTROLS.includes(from), way = (at: string): string[] | undefined => (at === from ? [at] : cables.filter((c) => c.from === at).map((c) => way(c.to)).find((w) => w)?.toSpliced(0, 0, at));
    if (to.id === "listens" || (to.setting !== undefined && !control) || (!control && CONTROLS.includes(to.id)) || (control && (b.frame !== undefined || b.id === "mixer"))) return false;
    if (cables.some((c) => c.from === from && c.to === to.id && c.setting === to.setting)) return "already connected";
    if (!control && a.in !== b.in && b.id !== a.in) return a.in ? "stays inside Notes" : "is inside Notes";
    if (b.frame !== undefined && b.id !== a.in) return "makes its own sound";
    const loop = b.id === a.in ? undefined : way(to.id);
    return loop ? `would make a loop: ${[...loop, to.id].map((id) => boxes.find((o) => o.id === id)?.name).join(" > ")}` : true;
  };
  const join = (from: string, to: End) => {
    const name = (id: string) => boxes.find((b) => b.id === id)?.name;
    count((n) => n + 1);
    setCables((o) => [...o, to.setting === undefined ? { ...sound(from, to.id), says: `Sound from ${name(from)} to ${name(to.id)}` } : { id: `${from}>${to.id}.${to.setting}`, kind: "control", from, to: to.id, setting: to.setting, says: `${name(from)} moves ${to.setting}, +25 %` }]);
  };
  const [asks, ask] = useState<{ from: string; to: string; settings: string[]; at: HTMLElement }>();
  const menu = (b: Thing): MenuItem[] => {
    const mine = selected.includes(b.id) ? selected : [b.id];
    if (b.id === "mixer") return [{ name: "Open", keys: "↩", onPress: () => setOpen(b.id) }];
    return [
      { name: "Open", keys: "↩", onPress: () => setOpen(b.id) }, { name: "Rename", keys: "⌘R", onPress: () => rename(b.id) },
      { name: b.off ? "Switch on" : "Switch off", keys: "0", onPress: () => change((x) => (x.id === b.id ? { ...x, off: !x.off, state: x.off ? undefined : "Off" } : x)) },
      { name: "Connect to…", keys: "C", onPress: nothing }, { name: "Duplicate", keys: "⌘D", onPress: nothing },
      ...(b.frame === undefined ? [{ name: b.in ? "Move out" : "Move into Notes", disabled: !b.in && !!b.refuses?.("notes"), onPress: () => change((x) => (x.id === b.id ? { ...x, in: x.in ? undefined : "notes", x: undefined, y: undefined } : x)) }] : []),
      { name: "Turn into a sample", onPress: nothing }, { name: "Remove", keys: "⌫", onPress: () => remove(mine) },
    ];
  };
  if (open) return <div className="opened"><Button kind="quiet" onPress={() => setOpen(undefined)}>‹ Bass’s sound</Button><Heading>{boxes.find((b) => b.id === open)?.name}</Heading><p className="dim">Its full panel goes here.</p></div>;
  return <>
    <Board label="Bass’s sound" boxes={boxes.map((b) => ({ ...b, track: 3, gives: ENDS.includes(b.id) ? undefined : CONTROLS.includes(b.id) ? "control" : "sound", menu: menu(b), onRename: renaming === b.id ? (name) => { if (name && name !== b.name) change((x) => (x.id === b.id ? { ...x, name } : x)); rename(undefined); } : undefined }))} cables={cables.map((c) => ({ ...c, menu: [{ name: "Disconnect", keys: "⌫", onPress: () => setCables((o) => o.filter((k) => k.id !== c.id)) }] }))}
      connect={{ can, make: (from, to, at) => (to.setting === undefined && CONTROLS.includes(from) ? ask({ from, to: to.id, settings: SETTINGS[to.id] ?? ["Mix"], at }) : join(from, to)) }}
      selected={selected} cable={cable?.id} tools={<><Button small>Add</Button><Button small onPress={() => change((b) => ({ ...b, x: undefined, y: undefined }))}>Tidy</Button></>}
      onSelect={(ids) => { select(ids); choose(undefined); }} onCable={(id, at) => choose(id && at ? { id, at } : undefined)} onOpen={setOpen}
      onMove={(moves) => change((b) => { const m = moves.find((x) => x.id === b.id); return m ? { ...b, ...m } : b; })} />
    {cable && !cable.id.includes("k>") && cables.find((c) => c.id === cable.id)?.kind === "control" && <PanelUnder under={cable.at} label="How far it moves it" onClose={() => choose(undefined)}>
      <Heading>{cables.find((c) => c.id === cable.id)?.says.split(",")[0]}</Heading><Amount name="Moves it by" value={amount} text={`${amount < 0.5 ? "−" : "+"}${Math.abs(Math.round((amount - 0.5) * 100))} %`} onTurn={setAmount} />
    </PanelUnder>}
    {asks && <ActionsAt label="Which setting" at={{ x: asks.at.getBoundingClientRect().left, y: asks.at.getBoundingClientRect().bottom + 4 }} onClose={() => ask(undefined)}
      items={asks.settings.map((name, i) => { const no = can(asks.from, { id: asks.to, setting: name }); return { name: typeof no === "string" ? `${name} (${no})` : name, disabled: no !== true, heading: i ? undefined : `What should ${boxes.find((b) => b.id === asks.from)?.name} move?`, onPress: () => join(asks.from, { id: asks.to, setting: name }) }; })} />}
    <small className="dim steps">{`Steps to undo: ${steps}`}</small>
  </>;
}

const lots = (): Thing[] => Array.from({ length: 100 }, (_, i) => ({ id: "b" + i, name: ["Saw", "Filter", "Drive", "Chorus", "Two oscillators"][i % 5]!, children: dials(...["Cutoff", "Resonance", "Mix"].slice(0, (i % 3) + 1)) }));
const lotsOfCables = (): BoardCable[] => Array.from({ length: 100 }, (_, i) => i).filter((i) => i % 20 !== 19).map((i) => sound("b" + i, "b" + (i + 1)));
