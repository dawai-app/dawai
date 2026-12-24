// Live playing: the states app/views doesn't draw yet, with the real controls. The words and rules are on issue #5.
// Run in app/: npx vite drafts/live --port 5312 --strictPort. Take a part out when its screen is built.
import { useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { Actions, Button, Field, Heading, Knob, List, Menu, Notice, Row, type Action } from "../../look/index.ts";
import "../../views/views.css";
import { moss, pico, you } from "../../gallery/song.ts";
import "./live.css";

const nothing = () => {};
const act = (name: string, what: string): Action => ({ name, label: `${name}: ${what}`, onPress: nothing });
const Part = ({ title, children }: { title: string; children: ReactNode }) => <section><h2 className="title">{title}</h2><div className="states">{children}</div></section>;
const Is = ({ says, wide, children }: { says: string; wide?: "macros" | "side"; children: ReactNode }) => <div className="is"><p className="dim">{says}</p><div className={wide && `as-${wide}`}>{children}</div></div>;

function RampBox() {
  const [v, set] = useState({ what: "Bass: Cutoff", to: "2000", over: "4" });
  return (
    <div className="ramp-box">
      <Heading>Ramp</Heading>
      <Menu label="What to ramp" options={["Energy", "Dirt", "Space", "Bass: Cutoff"]} value={v.what} onChoose={(what) => set({ ...v, what })} />
      <Field label="to" unit="Hz" value={v.to} onChange={(to) => set({ ...v, to })} />
      <Field label="over" unit="bars" value={v.over} onChange={(over) => set({ ...v, over })} />
      <Button>Start</Button>
    </div>
  );
}

const knob = { size: "large" as const, start: 0, onTurn: nothing };

function Live() {
  return (
    <main className="draft">
      <Part title="Ramp">
        <Is says="A setting that isn’t a macro" wide="macros"><RampBox /></Is>
        <Is says="Waiting for the bar" wide="macros"><Knob {...knob} name="Energy" value={0.35} text="35 %" waiting={{ who: you, text: "to 90 %, next bar" }} /></Is>
        <Is says="Waiting for Play" wide="macros"><Knob {...knob} name="Energy" value={0.35} text="35 %" waiting={{ who: you, text: "to 90 %, on Play" }} /></Is>
        <Is says="Running" wide="macros"><Knob {...knob} name="Energy" value={0.6} text="60 %" ramp={{ to: 0.9, text: "to 90 %, 2 bars left" }} /></Is>
        <Is says="Finished or stopped" wide="macros"><Knob {...knob} name="Energy" value={0.9} text="90 %" held={{ text: "Held", back: "Back to 35 %", onBack: nothing }} /></Is>
        <Is says="Held over a curve" wide="macros"><Knob {...knob} name="Energy" value={0.6} text="60 %" held={{ text: "Held", back: "Back to automation", onBack: nothing }} /></Is>
      </Part>

      <Part title="Players running">
        <Is says="On a clip, a setting and the whole song" wide="side">
          <Heading action={<Actions small button="Add player" label="Add a player" items={[{ heading: "On “Offbeat”, Hats", name: "Vary the notes", onPress: nothing }, { name: "Repeat some notes", onPress: nothing }]} />}>Players running</Heading>
          <List label="Players running">
            <Row who={pico} what="Hat variations on Hats: Offbeat" when="every loop" actions={[act("Stop", "Hat variations")]}><Button small label="Keep as notes: Hat variations">Keep as notes</Button></Row>
            <Row who={moss} what="Drifting grains on Dust: Position" when="every 4 bars" actions={[act("Stop", "Drifting grains")]} />
            <Row who={you} what="Slow build on the whole song" when="every 4 bars" actions={[act("Stop", "Slow build")]} />
          </List>
        </Is>
        <Is says="Late, failed, stopped" wide="side">
          <Heading action={<Actions small button="Add player" label="Add a player" items={[{ name: "Open a clip first, then add a player to it.", disabled: true, onPress: nothing }]} />}>Players running</Heading>
          <List label="Players, not well">
            <Row who={pico} what={<>Hat variations on Hats: Offbeat<br /><span className="dim">Late. The written notes played.</span></>} when="every loop" actions={[act("Stop", "Hat variations")]} />
            <Row who={moss} what={<>Busy bells on Lead: Reply<br /><span className="problem">Failed: it took too long.</span></>} actions={[act("Start", "Busy bells"), act("Remove", "Busy bells")]} />
            <Row who={moss} what="Drifting grains on Dust: Position" when="Stopped" past actions={[act("Start", "Drifting grains"), act("Remove", "Drifting grains")]} />
          </List>
        </Is>
        <Is says="After Keep as notes"><Notice actions={[act("Undo", "Kept as notes")]}>Kept as notes in “Offbeat”. Hat variations has stopped.</Notice></Is>
      </Part>

      <Part title="Stop agents">
        <Is says="What it says">
          <Notice>Stopped 2 players and 1 ramp, and cancelled 3 changes. Clips keep playing.</Notice>
          <Notice>Cancelled 2 changes. 1 change stays, because you built on it. Clips keep playing.</Notice>
          <Notice>Agents had nothing running.</Notice>
        </Is>
      </Part>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<Live />);
