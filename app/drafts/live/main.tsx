// Live playing: the states app/views doesn't draw yet, with the real controls. The words and rules are on issue #5.
// Run in app/: npx vite drafts/live --port 5312 --strictPort. Take a part out when its screen is built.
import { useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { Actions, Button, Choices, Field, Heading, Knob, List, Menu, Notice, Row, type Action } from "../../look/index.ts";
import "../../views/views.css";
import { moss, pico, you } from "../../gallery/song.ts";
import "./live.css";

const nothing = () => {};
const act = (name: string, what: string): Action => ({ name, label: `${name}: ${what}`, onPress: nothing });
const Part = ({ title, children }: { title: string; children: ReactNode }) => <section><h2 className="title">{title}</h2><div className="states">{children}</div></section>;
const Is = ({ says, wide, children }: { says: string; wide?: "macros" | "side" | "box"; children: ReactNode }) => <div className="is"><p className="dim">{says}</p><div className={wide && `as-${wide}`}>{children}</div></div>;

function RampBox({ what = "Energy", unit = "%", to = "90", over = "4", wrong, wrongOver, children }: { what?: string; unit?: string; to?: string; over?: string; wrong?: string; wrongOver?: string; children?: ReactNode }) {
  const [v, set] = useState({ what, to, over });
  return (
    <div className="ramp-box stacked">
      <Heading>Ramp</Heading>
      <Menu label="What to ramp" options={["Energy", "Dirt", "Space", "Bass: Cutoff"]} value={v.what} onChoose={(w) => set({ ...v, what: w })} />
      <div className="pair"><Field label="to" unit={unit} value={v.to} onChange={(t) => set({ ...v, to: t })} /><Field label="over" unit="bars" value={v.over} onChange={(o) => set({ ...v, over: o })} /></div>
      {(wrong ?? wrongOver) && <p className="problem" role="alert">{wrong ?? wrongOver}</p>}
      <Button>Start</Button>
      {children}
    </div>
  );
}

function KeepBox({ title, bars, where, from, says, jumped }: { title: string; bars: string; where: "Where I heard them" | "From a bar"; from: string; says: ReactNode; jumped?: boolean }) {
  const [v, set] = useState({ bars, where, from });
  return (
    <div className="keep-box" role="group" aria-label={title}>
      <Heading>{title}</Heading>
      <Field label="How many" unit="bars" value={v.bars} onChange={(b) => set({ ...v, bars: b })} />
      {!jumped && <Choices label="Where" options={["Where I heard them", "From a bar"] as const} value={v.where} onChoose={(w) => set({ ...v, where: w })} />}
      {v.where === "From a bar" && <Field label="From bar" value={v.from} onChange={(f) => set({ ...v, from: f })} />}
      <p className="dim">{says}</p>
      <span className="buttons"><Button kind="main">Keep</Button><Button kind="quiet">Cancel</Button></span>
    </div>
  );
}

const knob = { size: "large" as const, start: 0, onTurn: nothing };

function Live() {
  return (
    <main className="draft">
      <Part title="Ramp">
        <Is says="A setting that isn’t a macro" wide="macros"><RampBox what="Bass: Cutoff" unit="Hz" to="2000" /></Is>
        <Is says="Ordinary" wide="macros"><RampBox /></Is>
        <Is says="Refused" wide="macros"><RampBox to="140" wrong="Use 0 to 100." /></Is>
        <Is says="Refused" wide="macros"><RampBox over="2.5" wrongOver="Use whole bars, 1 or more." /></Is>
        <Is says="Already there" wide="macros"><RampBox to="35" wrong="Energy is already at 35 %." /></Is>
        <Is says="Three running, under the box" wide="macros"><RampBox>
          <List label="Ramps running">
            <Row who={you} what="Energy to 90 %, 3 bars left" actions={[act("Stop", "Energy")]} />
            <Row who={moss} what="Bass: Cutoff to 2 kHz, 11 bars left" actions={[act("Stop", "Bass: Cutoff")]} />
            <Row who={pico} what="Space to 0 %, 1 bar left" actions={[act("Stop", "Space")]} />
          </List>
        </RampBox></Is>
        <Is says="Waiting for the bar" wide="macros"><Knob {...knob} name="Energy" value={0.35} text="35 %" waiting={{ who: you, text: "to 90 %, next bar" }} /></Is>
        <Is says="Waiting for Play" wide="macros"><Knob {...knob} name="Energy" value={0.35} text="35 %" waiting={{ who: you, text: "to 90 %, on Play" }} /></Is>
        <Is says="Running" wide="macros"><Knob {...knob} name="Energy" value={0.6} text="60 %" ramp={{ to: 0.9, text: "to 90 %, 2 bars left" }} /></Is>
        <Is says="Finished or stopped" wide="macros"><Knob {...knob} name="Energy" value={0.9} text="90 %" held={{ text: "Held", back: "Back to 35 %", onBack: nothing }} /></Is>
        <Is says="Held over a curve" wide="macros"><Knob {...knob} name="Energy" value={0.6} text="60 %" held={{ text: "Held", back: "Back to automation", onBack: nothing }} /></Is>
      </Part>

      <Part title="About to land">
        <Is says="A person’s own, and what something waits for" wide="side">
          <Heading count={5}>About to land</Heading>
          <List label="About to land">
            <Row who={you} what="Launch row 2" when="next bar" actions={[act("Cancel", "Launch row 2")]} />
            <Row who={you} what="Energy to 90 %, over 4 bars" when="next bar" actions={[act("Cancel", "Energy to 90 %")]} />
            <Row who={moss} what={<>Drive: listen to Echo<br /><span className="dim">Waits for “Remove the echo”, by Pico</span></>} when="in 2 bars" actions={[act("Cancel", "Drive: listen to Echo")]} />
            <Row who={pico} what={<>Perc: add a rain loop<br /><span className="dim">Waits for rain.wav to load</span></>} when="in 2 bars" actions={[act("Cancel", "Perc: add a rain loop")]} />
            <Row who={moss} what="Start Hat variations on Hats" when="in 4 bars" actions={[act("Cancel", "Start Hat variations")]} />
          </List>
        </Is>
        <Is says="Landed under the pointer, and beaten by a person’s launch" wide="side">
          <Heading count={1}>About to land</Heading>
          <List label="About to land, held still">
            <Row who={moss} what="Bass: swap to “Rolling”" when="Landed" past />
            <Row who={moss} what="Launch “Stabs” on Chords" when="Replaced by yours" past />
            <Row who={pico} what="Hats: open the filter a little" when="in 2 bars" actions={[act("Cancel", "Hats: open the filter")]} />
          </List>
        </Is>
        <Is says="Cancel refused" wide="side">
          <Heading>About to land</Heading>
          <List label="About to land, refused">
            <Row who={moss} what="Bass: swap to “Rolling”" when="Landed" refusal={{ text: "Too late. It landed at bar 23.", actions: [act("Undo", "Bass: swap to “Rolling”")], onClose: nothing }} />
            <Row who={pico} what="Hats: a new pattern" when="in 2 bars" actions={[act("Cancel", "Hats: a new pattern")]} refusal={{ text: "Not cancelled. You changed the same clip after this.", onClose: nothing }} />
          </List>
        </Is>
        <Is says="Paused" wide="side">
          <Heading count={1}>About to land</Heading>
          <List label="About to land, paused"><Row who={moss} what="Launch “Rolling” on Bass" when="on Play" actions={[act("Cancel", "Launch “Rolling”")]} /></List>
        </Is>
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

      <Part title="Keep what I’m hearing">
        <Is says="After one press">
          <Notice actions={[act("Undo", "Keep"), act("Change", "Keep")]}>Kept the last 8 bars as bars 15–22.</Notice>
          <Notice actions={[act("Undo", "Keep"), act("Change", "Keep")]}>Kept the last 8 bars as bars 15–22. They replaced 3 clips. You’re still hearing Clips.</Notice>
          <Notice>Nothing to keep yet. Play at least one full bar.</Notice>
          <Notice>That was the song as written, so there’s nothing new to keep.</Notice>
        </Is>
        <Is says="Change, as it opens" wide="box"><KeepBox title="Change what was kept" bars="8" where="Where I heard them" from="65" says="Bars 15–22. Replaces 3 clips on Bass, Hats and Perc." /></Is>
        <Is says="Another place" wide="box"><KeepBox title="Change what was kept" bars="16" where="From a bar" from="33" says="Bars 33–48. Nothing is there now." /></Is>
        <Is says="The song jumped, so the press asks" wide="box"><KeepBox jumped title="Where should these 8 bars go?" bars="8" where="From a bar" from="65" says="Bars 65–72, the end of the song. The song jumped while you played, so they have no place of their own." /></Is>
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
