import "./gallery.css";
import { useCallback, useState, type ReactNode } from "react";
import {
  Actions, ActionsAt, Amount, Arrivals, Blank, Box, Button, Cable, Choices, ClipTile, ControlHeads, ControlRow, ControlRows, CopyBox, Day, DragNumber, Drawing, DropHere, Field, Heading, Holds, IconButton, Knob, Launch, Level, List, LiveList, Mark, Menu, Mute, Names, NoKnob, Notice,
  PastLine, PickBar, Popover, Progress, Reading, Rename, RoundKnob, Row, SettingRow, Solo, TextBox, Stop, WaitingLabel, Waveform, Who, colours, drawGrid, drawNotes, drawPlace, drawPlayhead, evenBars,
  drawSelected, keys, trackColours, trackPaint, trackVars, useArrows, type KnobProps,
} from "../look/index.ts";
import { bass, beat, chords, hats, kick, moss, pico, still, you } from "./song.ts";
import { Envelope, Eq, Filter, Slices } from "./shapes.tsx";

const nothing = () => {};
const Item = ({ says, wide, children }: { says?: string; wide?: boolean; children: ReactNode }) => (
  <div className={"item" + (wide ? " side" : "")}>{children}{says && <small>{says}</small>}</div>
);
/** A way back that goes when it's taken. */
function useBack(more: { since?: string } = {}) {
  const [on, set] = useState(true);
  return on ? { ...more, onBack: () => set(false) } : undefined;
}
/** Every place at once: with room for the words, and where an "A" stands for them. */
function Off() {
  const knob = useBack(), ramped = useBack({ since: "Moss’s ramp" }), played = useBack({ since: "Pico’s player" }), small = useBack({ since: "Moss’s ramp" });
  const lying = useBack(), upright = useBack(), pan = useBack(), mute = useBack(), send = useBack();
  const [level, set] = useState(0.6), [at, turn] = useState(0.3), [amount, give] = useState(0.7), [muted, hush] = useState(false);
  return (<>
    <Item says="A knob, moved by a hand"><Dial name="Cutoff" first={0.6} words={hz} back={knob} /></Item>
    <Item says="After a ramp"><Dial name="Space" size="large" first={0.4} back={ramped} /></Item>
    <Item says="While a player runs"><Dial name="Grain" first={0.5} movedBy={played && "Pico"} back={played} /></Item>
    <Item says="A small knob"><Dial name="Drive" size="small" first={0.5} back={small} /></Item>
    <Item says="A level lying down"><div style={{ width: 128 }}><Level along="right" name="Sub level" value={level} text="−8.0 dB" meter={() => 0.2} back={lying} onTurn={set} /></div></Item>
    <Item says="An upright level, as Master’s"><div style={{ width: 44 }}><Level name="Out level" value={level} text="0.0 dB" meter={() => 0.6} back={upright} onTurn={set} /></div></Item>
    <Item says="A pan"><Amount name="Top pan" value={at} text="40 left" showText={false} back={pan} onTurn={turn} /></Item>
    <Item says="Mute"><Mute track="Kick" on={muted} back={mute} onPress={() => hush(!muted)} /></Item>
    <Item says="A send has room for the words"><Amount name="Echo send" value={amount} text="70 %" back={send} onTurn={give} /></Item>
  </>);
}

/** What's heard, and where an agent's change will put it. The mark is gone once a hand has turned it. */
function Later() {
  const to = (value: number, words: (v: number) => string) => ({ coming: () => ({ change: 1, to: value, text: words(value) }) }), db = (v: number) => (v * 36 - 30).toFixed(1) + " dB";
  const arrives = useCallback(() => ({ who: moss, when: "at bar 20" }), []);
  return (<Arrivals value={arrives}>
    <Item says="A big knob, louder"><Dial name="Grit" size="large" first={0.2} {...to(0.6, percent)} /></Item>
    <Item says="And quieter"><Dial name="Space" size="large" first={0.8} {...to(0.3, percent)} /></Item>
    <Item says="A small knob, louder"><Dial name="Drive" size="small" first={0.2} {...to(0.7, percent)} /></Item>
    <Item says="And quieter"><Dial name="Reso" size="small" first={0.7} {...to(0.3, percent)} /></Item>
    <Item says="Too close for dashes"><Dial name="Decay" size="small" first={0.5} {...to(0.55, percent)} /></Item>
    <Item says="Energy moves it too"><Dial name="Cutoff" size="small" first={0.3} live={0.42} movedBy="Energy" {...to(0.6, percent)} /></Item>
    <Item says="Levels, louder, quieter and close"><div className="shelf" style={{ gap: 14 }}>{[[0.3, 0.83], [0.83, 0.3], [0.7, 0.75]].map(([from, then], i) => <div key={i} style={trackVars(i)}><Fader name={`Strip ${i + 1} level`} first={from} loud={hit(1, 1)} {...to(then!, db)} /></div>)}</div></Item>
    <Item says="Lying down, louder and quieter">{[[0.3, 0.83], [0.83, 0.3]].map(([from, then], i) => <div key={i} style={{ width: 128, ...trackVars(3 + i) }}><Fader along="right" name={`Row ${i + 1} level`} first={from} loud={hit(1, 1)} {...to(then!, db)} /></div>)}</Item>
    <Item says="A pan"><Signed name="Hat pan" first={0.5} words={leftRight} ends={["L", "R"]} {...to(0.2, leftRight)} /></Item>
    <Item says="How far a macro moves something"><Signed name="How far Rise moves Tone" first={0.6} words={(v) => signed(v * 48 - 24, "st")} {...to(0.9, (v) => signed(v * 48 - 24, "st"))} /></Item>
  </Arrivals>);
}

const Section = ({ name, children }: { name: string; children: ReactNode }) => <section><h2>{name}</h2><div className="shelf">{children}</div></section>;

const hz = (v: number) => {
  const f = 40 * 400 ** v;
  return f > 999 ? (f / 1000).toFixed(1) + " kHz" : Math.round(f) + " Hz";
};
const percent = (v: number) => Math.round(v * 100) + " %";
const signed = (n: number, unit: string) => `${n < 0 ? "−" : "+"}${Math.abs(Math.round(n))} ${unit}`;

const leftRight = (v: number) => { const n = Math.round(Math.abs(v - 0.5) * 100); return n ? `${n} ${v < 0.5 ? "left" : "right"}` : "middle"; };

function Dial({ first, words = percent, ...p }: Omit<KnobProps, "value" | "text" | "onTurn"> & { first: number; words?: (v: number) => string }) {
  const [value, set] = useState(first);
  const live = value + (p.live === undefined ? 0 : p.live - first);
  const type = (text: string) => {
    const n = parseFloat(text);
    if (!(n >= 0 && n <= 100)) return "0 to 100";
    set(n / 100);
  };
  return <Knob start={first} {...p} coming={value === first ? p.coming : undefined} value={value} live={live} text={words(live)} onTurn={set} onType={type} />;
}

/** The sends of a track: one in use, one with nothing in it, and one that can't be. */
function Rounds() {
  const [value, set] = useState(0.6);
  return <div style={{ display: "flex", gap: 16 }}>
    <RoundKnob colour={3} name="Bass to Room" value={value} text={(value * 66 - 60).toFixed(1) + " dB"} onTurn={set} />
    <RoundKnob colour={6} unused name="Bass to Echo" value={0} text="off" onTurn={nothing} />
    <NoKnob name="Room to Bass" why="Would make a feedback loop: Bass already goes to Room." />
  </div>;
}

function Fader({ first = 0.72, clip, loud, ...p }: { first?: number; name: string; along?: "up" | "right"; live?: number; movedBy?: string; coming?: KnobProps["coming"]; muted?: boolean; clip?: boolean; loud?: () => number }) {
  const [value, set] = useState(first), [seen, setSeen] = useState(false);
  return <Level {...p} coming={value === first ? p.coming : undefined} value={value} start={0.72} text={value < 0.01 ? "off" : (value * 36 - 30).toFixed(1) + " dB"} meter={loud && (() => loud() * value)} onTurn={set}
    clipped={clip && !seen} onSeen={() => setSeen(true)} />;
}

function Signed({ first, name, words, ends, ...p }: { first: number; name: string; words: (v: number) => string; ends?: [string, string]; live?: number; movedBy?: string; coming?: KnobProps["coming"] }) {
  const [value, set] = useState(first);
  return <Amount {...p} coming={value === first ? p.coming : undefined} name={name} value={value} text={words(value)} ends={ends} showText={!ends} onTurn={set} />;
}

function Pick<T extends string>({ label, options, tabs, keys }: { label: string; options: readonly T[]; tabs?: boolean; keys?: string[] }) {
  const [value, set] = useState(options[0]!);
  return <Choices label={label} options={options} value={value} tabs={tabs} keys={keys} onChoose={set} />;
}

function OnOff({ kind }: { kind: "mute" | "solo" | "record" }) {
  const [on, set] = useState(false);
  const p = { on, onPress: () => set(!on) };
  if (kind === "mute") return <Mute track="Bass" {...p} />;
  if (kind === "solo") return <Solo track="Bass" {...p} />;
  return <Button kind="alarm" {...p}>{on ? "Recording" : "Record automation"}</Button>;
}

function Name() {
  const [name, set] = useState("Bass"), [editing, edit] = useState(false), [menu, open] = useState<{ x: number; y: number }>();
  return <div style={{ width: 120, minHeight: 24 }} onContextMenu={(e) => { e.preventDefault(); open({ x: e.clientX, y: e.clientY }); }}>
    {menu && <ActionsAt at={menu} label={`Track ${name}`} onClose={() => open(undefined)} items={[{ name: "Rename", keys: "⌘R", onPress: () => edit(true) }, { name: "Duplicate", keys: "⌘D", onPress: nothing }]} />}
    {editing ? <Rename label="Track name" name={name} onDone={(n) => { if (n === "Kick") return "There’s a Kick already."; if (n) set(n); edit(false); }} /> : <button type="button" className="button" onDoubleClick={() => edit(true)} onKeyDown={(e) => e.key === "Enter" && edit(true)}>{name}</button>}
  </div>;
}

function Macro() {
  const [name, set] = useState("Energy"), [renaming, rename] = useState(false);
  return <Dial name={name} size="large" first={0.35} menu={[{ name: "Rename", keys: "⌘R", onPress: () => rename(true) }, { name: "Fade to…", onPress: nothing }]} onRename={renaming ? (n) => { if (n) set(n); rename(false); } : undefined} />;
}

const hit = (every: number, tail: number) => () => Math.max(0, 1 - ((beat() % every) / every) * tail);

function Tiles() {
  const arrows = useArrows<HTMLDivElement>({ columns: 5 });
  const through = (n: number) => () => (beat() % n) / n;
  const tiles: [string, ReactNode][] = [
    ["At rest", <ClipTile name="Four floor" track={0} trackName="Kick" notes={kick} pitches={[0, 1]} onPress={nothing} onOpen={nothing} menu={[{ name: "Launch", keys: "↩", onPress: nothing }, { name: "Open without launching", keys: "⌥↩", onPress: nothing }]} />],
    ["Playing", <ClipTile name="Sixteens" track={1} trackName="Hats" notes={hats} pitches={[0, 1]} playing at={through(4)} onPress={nothing} />],
    ["Waiting to start", <ClipTile name="Answer" track={3} trackName="Bass" notes={bass} length={16} waiting={{ who: you, text: "Next bar" }} onPress={nothing} />],
    ["Playing, and will stop", <ClipTile name="Four chords" track={4} trackName="Chords" notes={chords} length={16} pitches={[0, 18]} playing at={through(16)} waiting={{ who: moss, text: "Stops next bar" }} onPress={nothing} />],
    ["Open in the editor", <ClipTile name="Bell line" track={5} trackName="Lead" notes={bass} length={16} open onPress={nothing} />],
    ["A player varies it", <ClipTile name="Offbeat" track={6} trackName="Hats" notes={hats} pitches={[0, 1]} playing at={through(4)} note="Varied by a player" onPress={nothing} />],
    ["Loading", <ClipTile name="Rain on tin" track={7} trackName="Dust" loading onPress={nothing} />],
    ["Something’s wrong", <ClipTile name="Chop" track={8} trackName="Voice" problem="Sample missing" onPress={nothing} />],
    ["A name that’s too long", <ClipTile name="The one from Tuesday, slower" track={9} trackName="Lead" notes={bass} length={16} onPress={nothing} />],
    ["Empty", <ClipTile track={0} trackName="Kick" onPress={nothing} />],
    ["An agent will start it", <ClipTile name="Reply" track={5} trackName="Lead" notes={bass} length={16} waiting={{ who: pico, text: "In 3 bars" }} onPress={nothing} />],
  ];
  return <div {...arrows} style={{ display: "grid", gridTemplateColumns: "repeat(5, 150px)", gap: 14 }}>
    {tiles.map(([says, tile]) => <Item key={says} says={says}><div style={{ width: 150, height: 104 }}>{tile}</div></Item>)}
  </div>;
}

function Lists() {
  const [playing, setPlaying] = useState(false);
  const [refused, setRefused] = useState(true);
  const act = (name: string, what: string) => ({ name, label: `${name}: ${what}`, onPress: nothing });
  return <>
    <Item wide says="Up and down go between rows, right and left to a row’s buttons.">
      <Heading count={2}>Upcoming changes</Heading>
      <List label="Upcoming changes">
        <Row who={moss} what="Bass: swap to “Rolling”" when="in 2 bars" actions={[act("Cancel", "swap Bass to Rolling")]} />
        <Row who={pico} what="Hats: open the filter a little, and close it again after the drop" when="next bar" actions={[act("Cancel", "open the Hats filter")]} />
      </List>
      <Heading>Players</Heading>
      <List label="Players">
        <Row who={pico} what="Hat variations on Hats" when="every 4 bars" actions={[act("Stop", "Hat variations")]}><Button small>Convert to notes</Button></Row>
        <Row who={moss} what="Drifting grains on Dust" when={playing ? "every loop" : "Stopped"} past={!playing} actions={[{ ...act(playing ? "Stop" : "Start", "Drifting grains"), onPress: () => setPlaying(!playing) }]} />
      </List>
    </Item>
    <Item wide says="Only edits have Undo. Enter opens a row that has details.">
      <Heading action={<Menu small label="Whose changes" options={["Everyone", "You", "Moss", "Pico"]} value="Everyone" onChoose={nothing} />}>History</Heading>
      <List label="History">
        <Day>Today</Day>
        <PastLine who={you}>launched row 1 at bar 18</PastLine>
        <Row who={moss} what="made the bass answer the kick" when="bars 17–32" actions={[act("Undo", "made the bass answer the kick")]} details="Bass, clip “Answer”: 12 notes removed, 16 added." />
        <Day>Yesterday</Day>
        <Row who={pico} what="wrote “Offbeat” for Hats" when="undone by you" past actions={[act("Redo", "wrote Offbeat for Hats")]} />
        <Row who={you} what="turned the bass cutoff down" when="bar 9" actions={[act("Undo", "turned the bass cutoff down")]}
          refusal={refused ? { text: "Not undone. Pico changed the bass cutoff after this.", actions: [{ name: "Show it", label: "Show Pico’s change to the bass cutoff", onPress: nothing }], onClose: () => setRefused(false) } : undefined} />
      </List>
    </Item>
    <div className="item" style={{ width: 560, justifyItems: "stretch", gridTemplateColumns: "minmax(0, 1fr)" }}>
      <List label="Waiting in the editor"><Row flat who={moss} what="Thin out the low notes: 2 new, 2 going" when="in 2 bars" actions={[act("Cancel", "thin out the low notes")]} /></List>
      <List label="Waiting in the editor, a long one"><Row flat who={pico} what="Hats: open the filter a little, then close it again after the drop, and leave the last bar as it was" when="next bar" actions={[act("Cancel", "open the Hats filter")]} /></List>
      <small>All on one line, at the top of an editor</small>
    </div>
    <Item wide says="Sounds, and a list with nothing in it.">
      <Field label="Find" hideLabel search placeholder="Search sounds" value="" onChange={nothing} />
      <List label="Sounds">
        <Row title="Tin rain" when="granular" actions={[act("Try", "Tin rain"), act("Add", "Tin rain")]} />
        <Row title="Vinyl clap" when="playing" actions={[act("Stop", "Vinyl clap"), act("Add", "Vinyl clap")]} />
      </List>
      <Heading>Upcoming changes</Heading>
      <List label="Nothing waiting" empty="Nothing is waiting to land." />
    </Item>
  </>;
}

/** Press "Agent" while something in the list has the keyboard: nothing moves until it's left. */
function Changing() {
  const [ids, set] = useState([1, 2, 3]), what = ["Kick", "Hats", "Bass", "Chords", "Lead"];
  return <Item wide says="It changes by itself. While you’re using it no row moves, and new ones wait">
    <LiveList heading="Waiting" count={ids.length} empty="Nothing is waiting." gone="No longer waiting" action={<Menu small label="Waiting on" options={["Every track", "Hats, the second take, slower"]} value="Hats, the second take, slower" onChoose={nothing} />}>
      {ids.map((i) => <Row key={i} who={i % 2 ? moss : pico} what={`${what[i % 5]}: change number ${i}`} when="in 2 bars" actions={[{ name: "Cancel", label: `Cancel number ${i}`, onPress: () => set(ids.filter((x) => x !== i)) }]} />)}
    </LiveList>
    <span className="buttons"><Button small onPress={() => setTimeout(() => set((o) => [Math.max(...o, 0) + 1, ...o.slice(0, -1)]), still ? 300 : 2000)}>Agent changes it soon</Button></span>
  </Item>;
}

const Refused = () => {
  const [on, set] = useState(true), cause = (text: string) => ({ text, onShow: nothing });
  return <Item wide says="Several things stand in the way">
    <List label="Several causes"><Row who={you} what="removed the Bass" when="bar 9" actions={[{ name: "Undo", label: "Undo: removed the Bass", onPress: () => set(true) }]}
      refusal={on ? { text: "Not undone. These came after it:", causes: [cause("Moss moved the Bass clip “Answer”"), cause("Pico drew automation on its filter"), cause("You renamed it"), cause("a"), cause("b"), cause("c")], onClose: () => set(false) } : undefined} /></List>
  </Item>;
};

/** Drum rows, and a sampler's recordings. */
function DrumRows() {
  const [rows, set] = useState([["Kick", "C1", "Nothing"], ["Closed", "F♯1", "Group 1"], ["Open", "A♯1", "Group 1"]]), [editing, edit] = useState<number>();
  const heads = [{ name: "Note", wide: 64 }, { name: "Cuts off", wide: 104 }], put = (i: number, k: number, v: string) => set(rows.map((r, j) => (j === i ? r.map((x, n) => (n === k ? v : x)) : r)));
  return <div style={{ width: 460 }}><ControlRows label="Rows" add={<Button small onPress={() => set([...rows, [`Row ${rows.length + 1}`, "D1", "Nothing"]])}>Add a row</Button>}>
    <ControlHeads name="Row" controls={heads} />
    {rows.map(([name, note, cuts], i) => <ControlRow key={i} onChoose={() => edit(i)} onRemove={() => set(rows.filter((_, j) => j !== i))}
      name={editing === i ? <Rename label="Row name" name={name!} onDone={(n) => { if (n) put(i, 0, n); edit(undefined); }} /> : name!}
      controls={[{ ...heads[0]!, control: <Field label={`${name}: note`} hideLabel value={note!} onChange={(v) => put(i, 1, v)} /> }, { ...heads[1]!, control: <Menu small label={`${name} cuts off`} options={["Nothing", "Group 1", "Group 2"]} value={cuts!} onChoose={(v) => put(i, 2, v)} /> }]} />)}
  </ControlRows></div>;
}
function Numbers() {
  const [at, set] = useState([1.5, 2, 2.5]), said = (x: number) => `${x} beat${x === 1 ? "" : "s"}`;
  return <div style={{ display: "flex", gap: 12 }}>{at.map((x, i) => <DragNumber key={i} name={`Slice ${i + 1}`} value={x / 4} text={said(x)} disabled={i === 2} onTurn={(v) => set(at.map((y, k) => (k === i ? Math.round(v * 400) / 100 : y)))}
    onType={(text) => { const n = Number.parseFloat(text); if (!(n >= 0 && n <= 4)) return "Type a number of beats, such as 1.5."; set(at.map((y, k) => (k === i ? n : y))); }} />)}</div>;
}
function Recordings() {
  const [chosen, choose] = useState(0), heads = [{ name: "Lowest", wide: 56 }, { name: "Highest", wide: 56 }, { name: "Follow", wide: 58 }, { name: "Trim", wide: 78 }];
  return <div style={{ width: 620 }}><ControlRows label="Recordings" add={<Button small>Add a sample</Button>}>
    <ControlHeads name="Recording" controls={heads} />
    {[["rain on tin", "C1", "B3"], ["rain on tin, slice 3", "C4", "C4"], ["Hat", "F♯1", "F♯1", "No sample"]].map(([name, low, high, state], i) => <ControlRow key={name} name={name!} state={state} chosen={chosen === i} action={{ name: "Use another…", label: `Use another recording instead of ${name}`, onPress: nothing }} onChoose={() => choose(i)} onRemove={nothing}
      controls={[{ ...heads[0]!, control: <Field label={`${name}: lowest note`} hideLabel value={low!} onChange={nothing} /> }, { ...heads[1]!, control: <Field label={`${name}: highest note`} hideLabel value={high!} onChange={nothing} /> },
        { ...heads[2]!, control: <Button small on={i === 0} label={`${name}: follow the note`} onPress={nothing}>{i === 0 ? "On" : "Off"}</Button> }, { ...heads[3]!, control: <Field label={`${name}: trim`} hideLabel unit="dB" value={i ? "0" : "−3"} onChange={nothing} /> }]} />)}
  </ControlRows></div>;
}

function Wave() {
  const [at, set] = useState([0.12, 0.86, 0.4]), [steps, setSteps] = useState(0);
  const peaks = Array.from({ length: 300 }, (_, i) => Math.abs(Math.sin(i * 0.7) * Math.sin(i * 0.031 + 0.2)) * Math.exp(-i / 260));
  return <div style={{ width: 460 }}>
    <Waveform name="Rain on tin" track={6} peaks={peaks} handles={at.map((v, i) => ({ name: ["Start", "End", "Loop"][i]!, at: v, text: (v * 7.8).toFixed(2) + " s" }))}
      at={() => at[0]! + ((beat() / 8) % 1) * (at[1]! - at[0]!)} onMove={(i, v) => set(at.map((x, k) => (k === i ? v : x)))} onDone={() => setSteps(steps + 1)} />
    <span className="dim">{`Steps to undo: ${steps}`}</span>
  </div>;
}

function Picking() {
  const [picking, set] = useState(true);
  return <div style={{ width: 400 }}>{picking ? <PickBar onStop={() => set(false)}>Pick what Energy should move</PickBar> : <Button onPress={() => set(true)}>Connect Energy</Button>}</div>;
}

const Drawn = () => <div style={{ width: 460, height: 190, background: colours.well, borderRadius: 3 }}>
  <Drawing label="Bass notes: one selected, and the keyboard’s place" moves={() => []} draw={(c, w, h) => {
    const all = { x: 0, y: 0, w, h }, row = h / 16, step = w / 16;
    drawGrid(c, all, [0, 16], evenBars([0, 16]));
    drawNotes(c, bass, all, [0, 16], [0, 15], trackPaint(3).editor);
    drawNotes(c, bass.filter((n) => n.at <= 5.6 && n.at + n.long > 5.6), all, [0, 16], [0, 15], { ...trackPaint(3).editor, note: trackColours[3] });
    drawSelected(c, { x: 10.75 * step - 2, y: 7 * row - 1, w: 0.6 * step + 3, h: row + 2 });
    drawPlace(c, { x: 8 * step, y: 10 * row, w: step / 2, h: row });
    drawPlayhead(c, 5.6 * step, 0, h);
  }} />
</div>;

export function Controls() {
  return <main className="page">
    <h1>dawai’s shared controls</h1>
    <p>Colour says which track. Brightness says it’s sounding. Shape says who. Dashes say it hasn’t happened yet.</p>

    <Section name="Colour">
      {trackColours.map((c, i) => <Item key={c} says={`${i + 1}`}><div style={{ display: "flex", fontWeight: 620 }}>
        <div style={{ background: c, color: colours.dark, padding: "14px 9px" }}>Lit</div>
        <div style={{ background: trackPaint(i).rest.fill, padding: "14px 9px" }}>Rest</div></div></Item>)}
      {(["well", "ground", "raised", "lifted", "ink", "dim", "alarm"] as const).map((k) => <Item key={k} says={k}><div style={{ width: 62, height: 40, background: colours[k], boxShadow: `0 0 0 1px ${colours.line}` }} /></Item>)}
    </Section>

    <Section name="Lettering">
      <Item says="The position: 22, wide, and nothing else that size"><span style={{ fontSize: 22, fontWeight: 620, fontStretch: "110%" }}>21.3</span></Item>
      <Item says="Track names: 14, wide"><b style={{ fontSize: 14, fontStretch: "110%", color: trackColours[3] }}>Bass</b></Item>
      <Item says="Everything else: 13"><span>made the bass answer the kick</span></Item>
      <Item says="Values and notes: 12, the smallest"><span style={{ fontSize: 12, color: colours.dim }}>420 Hz, bars 17–32</span></Item>
    </Section>

    <Section name="Buttons, choices and fields">
      <Item says="One bright button in each area"><Button kind="main" keys="Space">Play</Button></Item>
      <Item says="Ordinary"><Button>Back to Song</Button></Item>
      <Item says="Quiet, in lists"><Button kind="quiet" small>Undo</Button></Item>
      <Item says="Can’t be used now"><Button disabled>Export WAV</Button></Item>
      <Item says="dawai can’t do it yet. Pointing at it says so, and VoiceOver when the keyboard reaches it"><Button cannot="dawai can’t do this yet.">Bounce</Button><Button kind="quiet" cannot="dawai can’t do this yet.">Freeze</Button></Item>
      <Item says="On and off: try them"><span className="buttons"><OnOff kind="mute" /><OnOff kind="solo" /></span></Item>
      <Item says="Muted, and soloed"><span className="buttons"><Mute track="Kick" on onPress={nothing} /><Solo track="Kick" on onPress={nothing} /></span></Item>
      <Item says="Recording is red, with a word"><span className="buttons"><OnOff kind="record" /><Button kind="alarm" on>Recording</Button></span></Item>
      <Item says="Only an icon: shut, and open with a number"><span className="buttons"><IconButton icon="browser" label="Browser" hint="Browser: sounds, effects and samples" pressed={false} onPress={nothing} /><IconButton icon="agents" label="Agents" hint="Agents: upcoming changes, players and history" count={2} counted="2 upcoming changes" pressed onPress={nothing} /><IconButton icon="stop" label="Stop agents" hint="Stop agents (⌘.)" onPress={nothing} /></span></Item>
      <Item says="Tabs"><Pick label="View" options={["Song", "Clips", "Sound"]} tabs keys={["1", "2", "3"]} /></Item>
      <Item says="A choice of a few"><Pick label="Filter kind" options={["Low", "Band", "High"]} /></Item>
      <Item says="A choice of many"><Menu label="Aim for" options={["−14 LUFS, streaming", "−9 LUFS, club"]} value="−9 LUFS, club" onChoose={nothing} /></Item>
      <Item says="A number"><Field label="Over" unit="bars" value="16" onChange={nothing} /></Item>
      <Item says="Some can’t be chosen, and say why"><Menu label="Listens to" options={["Its own sound", "Kick", { name: "Chords", not: "would make a loop" }]} value="Kick" onChoose={nothing} /></Item>
      <Item says="A name that’s taken"><Field label="Name" value="Pico" problem="Pico is taken. Pick another name." onChange={nothing} /></Item>
      <Item says="Several lines, which keep every key to themselves"><TextBox label="About this song" value={"A slow build for late at night.\nTried a swing on the hats, dropped it."} note="200 characters left" onChange={nothing} /></Item>
      <Item says="Double-click, Enter or its right-click menu renames it"><Name /></Item>
      <Item says="A panel from a button"><Popover button="Capture" label="Capture"><Heading>Capture</Heading><span className="buttons"><Button>4 bars</Button><Button>8 bars</Button><Button>16 bars</Button></span></Popover></Item>
      <Item says="Things to do, with their keys"><Actions button="Answer" label="Clip Answer" items={[
        { name: "Rename", keys: "⌘R", onPress: nothing }, { name: "Duplicate", keys: "⌘D", onPress: nothing }, { name: "Split", keys: "⌘E", disabled: true, onPress: nothing },
        { heading: "While it plays", name: "Loop", ticked: true, onPress: nothing }, { name: "Follow the song", ticked: false, onPress: nothing }]} /></Item>
    </Section>

    <Section name="Knobs">
      <Item says="A macro. Right-click or Cmd Enter for its menu"><Macro /></Item>
      <Item says="Pale: where you left it. Grey: what Energy adds"><Dial name="Dirt" size="large" first={0.2} live={0.36} movedBy="Energy" /></Item>
      <Item says="Ramping to a mark"><Dial name="Space" size="large" first={0.3} ramp={{ to: 0.9, text: "to 90 %, 3 bars left" }} /></Item>
      <Item says="Held by hand. It has no automation, and the song has another value"><Dial name="Energy" size="large" first={0.6} back={{ held: "35 %", onBack: nothing }} /></Item>
      <Item says="Ordinary"><Dial name="Cutoff" first={0.6} words={hz} /></Item>
      <Item says="Zero in the middle"><Dial name="Pitch" first={0.7} centre words={(v) => signed(v * 24 - 12, "st")} /></Item>
      <Item says="Moss just changed it"><Dial name="Drive" first={0.4} changed={{ by: moss, what: "Moss: made the filter darker, bar 21" }} /></Item>
      <Item says="Can be picked"><Dial name="Depth" first={0.5} pick="can" /></Item>
      <Item says="Can’t be used"><Dial name="Width" first={0.5} disabled /></Item>
      <Item says="Holds a recording: nothing to turn"><Holds name="Sample" text="Break 1" /></Item>
      <Item says="On a node"><Dial name="Reso" size="small" first={0.45} live={0.6} movedBy="LFO" /></Item>
      <Item says="Sends: round, in the colour of the track they go to"><Rounds /></Item>
    </Section>

    <Section name="Automation off"><Off /></Section>

    <Section name="A change waits for its bar"><Later /></Section>

    <Section name="Levels, amounts and readings">
      <Item says="Colour is the sound, the pale handle is the level"><div className="shelf" style={{ gap: 14, paddingTop: 26 }}>
        {[0, 1, 3, 4].map((t, i) => <div key={t} style={trackVars(t)}><Fader name={`Track ${t + 1} level`} first={0.8 - i * 0.12} loud={hit(1 + (i % 2), 1.2)} clip={i === 0} live={i === 3 ? 0.62 : undefined} /></div>)}
        <div style={trackVars(5)}><Fader name="Lead level" muted loud={hit(1, 1)} /></div></div></Item>
      <Item says="Nobody knows how loud it is, so there’s no meter. The second is muted"><div className="shelf" style={{ gap: 14, paddingTop: 26 }}>
        <span style={trackVars(3)}><Fader name="Pad level" /></span><span style={trackVars(3)}><Fader name="Choir level" muted /></span><div style={{ width: 180, ...trackVars(3) }}><Fader name="Strings level" along="right" /></div>
      </div></Item>
      <Item says="Hollow: where you left it. The bright line: what’s heard. Without a line, dawai can’t say. The third is muted"><div className="shelf" style={{ gap: 14, paddingTop: 26 }}>
        <span style={trackVars(3)}><Fader name="Hum level" movedBy="Energy" live={0.5} /></span><span style={trackVars(3)}><Fader name="Drone level" movedBy="Energy" live={0.5} loud={hit(1, 1.2)} /></span><span style={trackVars(3)}><Fader name="Hiss level" movedBy="Energy" live={0.5} muted loud={hit(1, 1)} /></span><span style={trackVars(3)}><Fader name="Rain level" movedBy="Energy" loud={hit(1, 1.2)} /></span>
        <Signed name="Pan Hum" first={0.38} live={0.7} movedBy="Energy" ends={["L", "R"]} words={leftRight} /><Signed name="Pan Rain" first={0.38} movedBy="Energy" ends={["L", "R"]} words={leftRight} />
      </div></Item>
      <Item says="On its side"><div style={{ width: 180, ...trackVars(3) }}><Fader name="Bass level" along="right" loud={hit(1, 1.2)} /></div></Item>
      <Item says="Pan"><Signed name="Pan Bass" first={0.38} ends={["L", "R"]} words={leftRight} /></Item>
      <Item says="How far a macro moves something"><Signed name="Energy moves Cutoff by" first={0.68} words={(v) => signed((v - 0.5) * 48, "semitones")} /></Item>
      <Item says="A reading that grows from the right"><div style={{ width: 170 }}><Reading name="Limiter takes off" text="2.1 dB" meter={() => 0.3 * hit(1, 1)()} from="right" /></div></Item>
      <Item says="Before and after"><div style={{ width: 170 }}><Reading name="Low end" text="−10.8" value={0.62} was={{ at: 0.45, text: "−12.1" }} /></div></Item>
    </Section>

    <Section name="Clips">
      <Tiles />
      <div style={{ display: "grid", gap: 26 }}>
        <Item says="Small launch buttons: at rest, playing, waiting"><span className="buttons">
          <Launch track={3} label="Launch Answer" onPress={nothing}>1</Launch><Launch track={3} label="Launch Rolling" playing onPress={nothing}>2</Launch><Launch track={3} label="Launch Long notes" waiting onPress={nothing}>3</Launch></span></Item>
        <Item says="On the strip of the next 8 bars"><div style={{ display: "grid", gap: 8, justifyItems: "start", maxWidth: 220 }}>
          <WaitingLabel who={moss} track={3} text="Bass: swap to “Rolling”" /><WaitingLabel who={you} track={4} text="Four chords" /><WaitingLabel text="+3 more" /><WaitingLabel who={pico} track={1} text="Hats: open the filter a little, then close it" /></div></Item>
        <Item says="A ramp there is as long as it takes"><div style={{ width: 260 }}><WaitingLabel lasts who={you} text="Energy to 90 %" /></div></Item>
        <Item says="A loop in the top bar: off, on, waiting to start"><span className="buttons"><Button hollow on={false} onPress={nothing}>Loop 17–20</Button><Button hollow on onPress={nothing}>Looping 17–20</Button><Button hollow waiting on={false} onPress={nothing}>Loop 33–40</Button></span></Item>
        <Item says="Stopping a track: ready, on its way, done"><span className="buttons"><Stop track="Bass" onPress={nothing} /><Stop track="Lead" waiting={{ who: moss, text: "Stops next bar" }} onPress={nothing} /><Stop track="Voice" stopped onPress={nothing} /></span></Item>
      </div>
      <Item says="Drawn notes: the one sounding is brightest, a solid edge is selected, corners are the keyboard’s place"><Drawn /></Item>
    </Section>

    <Section name="Nodes and cables">
      <Item says="Ordinary"><Box name="Saw" /></Item>
      <Item says="Selected"><Box name="Filter" track={3} selected /></Item>
      <Item says="Moved by a macro"><Box name="Drive" moved /></Item>
      <Item says="Switched off by hand"><Box name="Phaser" state="Off" /></Item>
      <Item says="Failed"><Box name="Echo" state="Failed, switched off" /></Item>
      <Item says="Sample missing"><Box name="Sampler" state="Sample missing" /></Item>
      <Item says="Loading"><Box name="Grains" progress={0.4} /></Item>
      <Item says="Moss’s change is waiting"><Box name="Filter" waiting={{ who: moss, text: "bar 25" }} /></Item>
      <Item says="On its way: a new box, and one that goes"><span className="buttons" style={{ gap: 14 }}><Box name="Echo" coming={{ who: moss, text: "bar 25" }} /><Box name="Room" going={{ who: moss, text: "Goes at bar 25" }} /></span></Item>
      <Item says="More controls than fit"><Box name="Filter" track={3} more={4} onOpen={nothing}><Dial name="Cutoff" size="small" first={0.34} /><Dial name="Reso" size="small" first={0.45} /></Box></Item>
      <Item says="All its controls in its panel"><Box name="Notes box" track={3} more={11} onOpen={nothing} /></Item>
      <Item says="Picking: can, cannot"><span className="buttons" style={{ gap: 14 }}><Box name="Filter" pick="can" /><Box name="Clipper" pick="cannot" /></span></Item>
      <Item says="In a patch"><Box name="Filter" track={3}><Dial name="Cutoff" size="small" first={0.34} live={0.5} words={hz} /><Dial name="Reso" size="small" first={0.45} /></Box></Item>
      <Item says="Sound, silent, control, trigger, being drawn, refused"><svg width="300" height="96" role="img" aria-label="Six kinds of cable">
        <Cable kind="sound" track={3} from={{ x: 4, y: 8 }} to={{ x: 90, y: 40 }} /><Cable kind="sound" track={3} state="silent" from={{ x: 4, y: 50 }} to={{ x: 90, y: 82 }} />
        <Cable kind="control" from={{ x: 110, y: 6 }} to={{ x: 160, y: 88 }} /><Cable kind="trigger" track={0} from={{ x: 150, y: 6 }} to={{ x: 200, y: 88 }} />
        <Cable kind="control" state="drawing" from={{ x: 190, y: 6 }} to={{ x: 240, y: 88 }} /><Cable kind="control" state="refused" from={{ x: 230, y: 6 }} to={{ x: 280, y: 88 }} /></svg></Item>
    </Section>

    <Section name="Samples and settings">
      <Item says="Handles work with the arrow keys"><Wave /></Item>
      <Item wide says="No sample yet"><Waveform name="Empty" peaks={[]} track={0} handles={[]} state={{ text: "Drop a sound here, or find one", action: <Button>Search sounds</Button> }} onMove={nothing} /></Item>
      <Item wide says="A setting in a node’s panel"><SettingRow name="Release" help="How long it takes to let go." control={<Dial name="Release" first={0.4} words={(v) => Math.round(5 + v * v * 2000) + " ms"} />} movedBy={<Button small kind="quiet">Energy adds 20 %</Button>} /></Item>
    </Section>

    <Section name="Shapes and slices">
      <Item says="An envelope. Drag a point, or go to it with arrows and move it with Option"><Envelope /></Item>
      <Item says="All its times at their shortest"><Envelope first={[0, 0, 0.6, 0.1]} /></Item>
      <Item says="A filter an LFO moves: bright is now, faint is where you left it"><Filter moved /></Item>
      <Item says="Five bands. There’s no room for all they say, so each says it when it’s used"><Eq /></Item>
      <Item says="Cuts. Double-click adds one, Delete removes it"><Slices /></Item>
      <Item says="64 slices"><Slices many /></Item>
    </Section>

    <Section name="Lines with controls">
      <Item says="A drum’s rows. Pressing the name changes it"><DrumRows /></Item>
      <Item says="A sampler’s recordings. Pressing the name chooses it"><Recordings /></Item>
      <Item says="Numbers to drag or type, the last one off. Tab to one for the keyboard’s place, and press it or type a digit to type"><Numbers /></Item>
    </Section>

    <Section name="Who">
      <Item says="Working now"><Who who={{ ...moss, is: "working" }} presence /></Item>
      <Item says="Here"><Who who={{ ...pico, is: "here" }} presence /></Item>
      <Item says="Nothing for ten minutes"><Who who={{ name: "Fern", shape: 3, is: "quiet" }} presence /></Item>
      <Item wide says="In the top bar. Each opens a panel. When there’s little room the names give way, and the button after them never does"><div style={{ display: "flex", gap: 12 }}><Names people={[you, { ...moss, is: "working" }, { ...pico, is: "here" }, { name: "Fern", shape: 3, is: "quiet" }, { name: "Otter", shape: 4, is: "here" }, { name: "Juniper", shape: 5, is: "here" }]} about={(p) => <><Who who={p} /><span>What it’s doing now.</span></>} add={<Popover hint="Connect an agent" button="+" label="Connect an agent">The steps go here.</Popover>} /></div></Item>
      <Item says="The shapes, in the order agents get them. Then they repeat"><span style={{ display: "flex", gap: 12 }}>{[0, 1, 2, 3, 4, 5, 6, 7].map((i) => <Mark key={i} who={{ name: "", shape: i }} />)}</span></Item>
    </Section>

    <Section name="Lists"><Lists /><Changing /><Refused /></Section>

    <Section name="Messages">
      <Item says="At the bottom of the window"><Notice actions={[{ name: "Undo", onPress: nothing }, { name: "Change", onPress: nothing }]}>Put “Rolling” in the song, bars 22 to 25</Notice></Item>
      <Item wide says="Work that takes a while"><Progress name="Exporting stems" done={0.4} text="4 of 10" onCancel={nothing} /><Progress name="Measuring" /></Item>
      <Item wide says="Text to copy"><CopyBox label="Command to connect an agent" text="claude mcp add --transport http dawai http://localhost:PORT/mcp" /></Item>
      <Item wide says="Copies the whole key, but only shows its end"><CopyBox label="Key" text="••••••••4f2a" copies="made-up-key-4f2a" /></Item>
      <Item says="Choosing what to connect"><Picking /></Item>
    </Section>

    <Section name="Empty, loading and failed">
      <Blank title="No tracks yet" action={{ name: "Add a track", onPress: nothing }}>Add one, or ask an agent to start something.</Blank>
      <Blank title="Opening Rain song"><Progress name="Loading samples" done={0.6} text="12 of 20" /></Blank>
      <Blank failed title="Can’t reach the sound" action={{ name: "Start it again", onPress: nothing }}>The part of dawai that plays has stopped. Your song is saved.</Blank>
      <Item wide says="A file dragged over the window"><DropHere text="Drop to add it to Dust" /><DropHere refused text="dawai can’t open .mp4 files" /></Item>
    </Section>

    <Section name="Keys">
      {Object.entries(keys).map(([where, list]) => <div key={where} className="item" style={{ width: 380 }}><h3>{where}</h3>
        {list.map((k) => <div key={k.keys} style={{ display: "grid", gridTemplateColumns: "150px 1fr" }}><b>{k.keys}</b><span className="dim">{k.does}</span></div>)}</div>)}
    </Section>
  </main>;
}
