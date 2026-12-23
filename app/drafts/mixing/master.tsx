// The Master tab: loudness and the limiter, export, and measurements.
import { useState } from "react";
import { Blank, Button, Choices, Field, Heading, Knob, List, Menu, Progress, Reading, Refusal, Row } from "../../look/index.ts";
import { is, nothing, signed } from "./state.ts";

const AIMS = ["−14 LUFS, streaming", "−9 LUFS, club", "−7 LUFS, loud", "Another number"] as const;
const known = is("measured", "first", "stale", "short", "export", "stems", "exporting", "agent-exporting", "done", "export-failed");

function Loudness() {
  const [aim, setAim] = useState<(typeof AIMS)[number]>("−9 LUFS, club"), [number, setNumber] = useState("−10"), [push, setPush] = useState(is("short") ? 1 : 0.43), [ceiling, setCeiling] = useState(0.8);
  const target = aim === "Another number" ? number : aim.split(" ")[0]!, off = is("limiter-off"), short = is("short");
  return (
    <section className="stack">
      <Heading>Loudness</Heading>
      <div className="pair"><span aria-hidden>Aim for</span><Menu label="Aim for" options={AIMS} value={aim} onChoose={setAim} /></div>
      {aim === "Another number" && <Field label="Loudness to aim for" unit="LUFS" value={number} onChange={setNumber} />}
      <div className="pair"><span>Whole song</span>{known ? <span><b>{short ? "−9.8" : "−10.8"} LUFS</b><br /><span className="dim">{is("stale") ? "before a change" : `${short ? "0.8" : "1.8"} below the aim`}</span></span> : <span className="dim">Not measured yet</span>}</div>
      <div className="pair"><span>Right now</span><span>−11.2 LUFS</span></div>
      <Heading action={is("no-limiter") ? undefined : <Choices label="Limiter" options={["On", "Off"] as const} value={off ? "Off" : "On"} onChoose={nothing} />}>Limiter</Heading>
      {is("no-limiter") ? <><p>There’s no limiter on Master, so loud moments can clip.</p><span><Button>Add a limiter</Button></span></> : <>
        <div className="knobs">
          <Knob name="Push" value={push} text={signed(push * 36 - 12)} start={1 / 3} disabled={off} onTurn={setPush} />
          <Knob name="Ceiling" value={ceiling} text={signed(ceiling * 5 - 5)} start={0.8} disabled={off} onTurn={setCeiling} />
          <Reading name="Takes off" text={off ? "Off" : "2.1 dB"} meter={() => (off ? 0 : 0.22)} from="right" />
        </div>
        {is("pushing") ? <Progress name={`Finding Push for ${target}`} text="try 2" onCancel={nothing} /> : <span><Button disabled={off}>{`Set Push to reach ${target}`}</Button></span>}
        {short && <Refusal text="With Push all the way up, the song reaches −9.8 LUFS, not −9." actions={[{ name: "Undo", onPress: nothing }]} onClose={nothing} />}
      </>}
    </section>
  );
}

function ExportForm({ stems }: { stems: boolean }) {
  const [what, setWhat] = useState("Whole song"), [name, setName] = useState("Rain song"), [bits, setBits] = useState("24-bit"), [rate, setRate] = useState("48 kHz"), [from, setFrom] = useState("17"), [to, setTo] = useState("32");
  return (
    <>
      <div className="pair"><span aria-hidden>Bars</span><Menu label="Bars" options={["Whole song", "Some bars"]} value={what} onChoose={setWhat} /></div>
      {what === "Some bars" && <><div className="halves"><Field label="From bar" value={from} onChange={setFrom} /><Field label="To the end of bar" value={to} onChange={setTo} /></div><p className="dim">It’s cut at the last bar line, so it loops.</p></>}
      <div className="pair"><span aria-hidden>Quality</span><span className="halves"><Menu label="Bits" options={["24-bit", "16-bit", "32-bit"]} value={bits} onChoose={setBits} /><Menu label="Sample rate" options={["48 kHz", "44.1 kHz"]} value={rate} onChoose={setRate} /></span></div>
      <Field label={stems ? "Folder name" : "File name"} value={name} onChange={setName} />
      <div className="pair"><span aria-hidden>In</span><Button label="In the folder Exports, with your songs. Change">Songs / Exports</Button></div>
      {what === "Whole song" && <p className="dim">It ends when the last echo has gone.</p>}
      {stems && <><p>6 files, one for each track. Hats is muted, so it has none. Perc only goes to Room, so it’s in Room’s file.</p><p className="dim">Together they make the mix as it is before Master’s level and limiter.</p></>}
      <p className="dim">The song as written. Launched clips and players are left out until you keep them. Solo is ignored.</p>
      <span className="buttons"><Button kind="main">{stems ? "Export 6 files" : "Export"}</Button><Button kind="quiet">Cancel</Button></span>
    </>
  );
}

function Export() {
  const form = is("export", "stems");
  return (
    <section className="stack">
      <Heading>{is("stems") ? "Export stems" : is("export") ? "Export WAV" : "Export"}</Heading>
      {form && <ExportForm stems={is("stems")} />}
      {is("exporting", "agent-exporting") && <Progress name={is("exporting") ? "Rain song.wav" : "Moss: Rain song.wav"} done={0.62} text="bar 40 of 64" onCancel={nothing} />}
      {is("done") && <List label="Exported"><Row title="Rain song 2.wav" when="Done" what="2:06, −9.0 LUFS, highest peak −1.0 dB. Bars 1–4 are silent."><Button small>Show in Finder</Button><Button small kind="quiet">Close</Button></Row></List>}
      {is("export-failed") && <Refusal text="Export failed. The disk is full: it needs 38 MB, and 12 MB is free. No file was left behind." actions={[{ name: "Try again", onPress: nothing }, { name: "Choose a folder", onPress: nothing }]} onClose={nothing} />}
      {is("export-none") && <Refusal text="There’s nothing in the song yet, only in Clips. Put clips in the song, or use “Keep what I’m hearing”. Then export." onClose={nothing} />}
      {!form && !is("exporting", "agent-exporting") && <span className="buttons"><Button>Export WAV…</Button><Button>Export stems…</Button></span>}
    </section>
  );
}

const BANDS = [["Sub", -9, -7, "20–60 Hz"], ["Bass", -4, -5, "60–250 Hz"], ["Low mids", -11, -9, "250–500 Hz"], ["Mids", -10, -10, "500 Hz–2 kHz"], ["High mids", -14, -15, "2–6 kHz"], ["Highs", -19, -18, "above 6 kHz"]] as const;
const Line = ({ name, value, was }: { name: string; value: string; was: string }) => <div className="number"><span>{name}</span><b>{value}</b>{!is("first") && <span className="dim">was {was}</span>}</div>;

function Measurements() {
  const [what, setWhat] = useState("Whole song");
  return (
    <section className="stack">
      <Heading>Measurements</Heading>
      <div className="measure"><Menu label="What to measure" options={["Whole song", "Playing now, 4 bars"]} value={what} onChoose={setWhat} /><Button disabled={is("measuring")}>Measure</Button></div>
      {is("measuring") && <Progress name="Measuring" done={0.4} text="bar 26 of 64" onCancel={nothing} />}
      {is("measure-failed") && <Refusal text="Couldn’t measure. Grains, on Dust, has failed. Start it again, then measure." actions={[{ name: "Show Dust", onPress: nothing }]} onClose={nothing} />}
      {!known && !is("measuring", "measure-failed") && <p className="none">Loudness, balance and clashes, in numbers. Agents get the same ones.</p>}
      {known && <>
        {is("stale") && <p><b>The song has changed since.</b></p>}
        <div>
          <Line name="Loudness" value={is("short") ? "−9.8 LUFS" : "−10.8 LUFS"} was="−12.1" /><Line name="Highest peak" value="−1.0 dB" was="−2.3" /><Line name="Clipping" value="None" was="none" />
          <Line name="Silent tracks" value="None" was="Dust" /><Line name="Bass notes on a kick" value="0 of 16" was="12" />
        </div>
        <div className="bands">
          <h3>Balance, against the whole mix</h3>
          {BANDS.map(([name, now, was, hz]) => <Reading key={name} name={`${name}, ${hz}`} text={`−${-now} dB`} value={(now + 24) / 24} was={is("first") ? undefined : { at: (was + 24) / 24, text: `−${-was}` }} />)}
        </div>
        <div>
          <h3>Worst clashes</h3>
          <List label="Worst clashes" empty="No two tracks clash.">
            <Row title="Kick and Bass" what="45–90 Hz, on beats 1, 2.5 and 4" actions={[{ name: "Show", label: "Show Kick and Bass", onPress: nothing }]} />
            <Row title="Chords and Lead" what="400–900 Hz, on beat 3" actions={[{ name: "Show", label: "Show Chords and Lead", onPress: nothing }]} />
          </List>
        </div>
        <span><Button>Compare with this from now on</Button></span>
        <p className="dim">Agents also get each track’s brightness, width and timing.</p>
      </>}
    </section>
  );
}

export const MasterTab = () => (is("empty") ? <Blank title="Nothing to master yet">Add a track first.</Blank> : <><Loudness /><Export /><Measurements /></>);
