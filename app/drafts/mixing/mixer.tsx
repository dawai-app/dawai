// The strips under Clips.
import { useState } from "react";
import { Amount, Button, Heading, Level, Mute, Solo, Who, trackVars } from "../../look/index.ts";
import { is, nothing, signed } from "./state.ts";

interface Send { to: string; level: number }
interface Track { name: string; level: number; pan: number; sounds: number; master: boolean; sends: Send[]; muted?: boolean; soloed?: boolean; listens?: string; peak?: string; by?: string; now?: number }

const more = "Hats, the second take/Clap/Toms/Shaker/Sub/Pad/Stabs/Bells/Arp/Rain/Vinyl/Voice/Choir/Breath/Riser/Impact/Drone/Guitar/Piano/Strings/Noise/Echo".split("/");
const names = is("empty") ? [] : ["Kick", "Hats", "Perc", "Bass", "Chords", "Lead", "Dust", "Room", ...(is("full") ? more : [])];
const usual = (name: string): Send[] => {
  if (name === "Bass") return [{ to: "Room", level: 0.35 }];
  return ["Perc", "Chords", "Lead"].includes(name) ? [{ to: "Room", level: 0.5 }] : [];
};
// What moves a level, and where that has taken it. In `early` the window can't know where, so only the first is shown.
const moved: Record<string, { by: string; now: number }> = { Hats: { by: "Energy", now: 0.72 }, Perc: { by: "Energy", now: 0.8 }, Bass: { by: "3 things", now: 0.55 }, Lead: { by: "automation", now: 0.68 }, Room: { by: "Energy", now: 0.8 } };
const first: Track[] = names.map((name, i) => ({
  name, sends: usual(name), listens: ["Bass", "Chords"].includes(name) ? "Kick" : undefined,
  level: [0.82, 0.6, 0.65, 0.72, 0.62, 0.5, 0.48, 0.7][i % 8]!, pan: [0.5, 0.4, 0.62, 0.5, 0.5, 0.57, 0.3, 0.5][i % 8]!, sounds: [0.6, 0.35, 0.3, 0.5, 0.3, 0.2, 0.25, 0.15][i % 8]!,
  master: !(name === "Perc" && is("stems")), peak: name === "Kick" ? "+2.1 dB" : undefined, muted: name === "Hats" && is("mixer", "early", "moved", "stems"), soloed: name === "Bass" && is("soloed"),
  ...(is("early", "moved") && moved[name]),
}));

const dB = (v: number) => (v < 0.01 ? "Off" : signed(v * 40 - 34));
const side = (v: number) => (Math.abs(v - 0.5) < 0.005 ? "Centre" : `${Math.round(Math.abs(v - 0.5) * 200)} % ${v < 0.5 ? "left" : "right"}`);

/** The way from one track to another along what they send, if there is one. For loops, listening counts too. */
function way(all: Track[], from: string, to: string, listening = false, been: string[] = []): string[] | undefined {
  if (from === to) return [from];
  if (been.includes(from)) return undefined;
  for (const next of [...(all.find((t) => t.name === from)?.sends ?? []).map((s) => s.to), ...(listening ? all.filter((t) => t.listens === from).map((t) => t.name) : [])]) {
    const rest = way(all, next, to, listening, [...been, from]);
    if (rest) return [from, ...rest];
  }
  return undefined;
}

export function Mixer() {
  const [tracks, set] = useState(first), [master, setMaster] = useState(0.85), solo = tracks.filter((t) => t.soloed);
  const parts = tracks.map((t, i) => {
    const change = (by: Partial<Track>) => set((all) => all.map((o) => (o.name === t.name ? { ...o, ...by } : o)));
    const panBy = is("early", "moved") && t.name === "Dust" ? "Space" : undefined;
    const quiet = solo.length > 0 && !solo.some((o) => way(tracks, o.name, t.name) || way(tracks, t.name, o.name));
    return {
      t, i, quiet,
      level: (along: "up" | "right") => <Level along={along} name={`${t.name} level`} value={t.level} text={dB(t.level) + (t.peak && !is("early") ? `, peaks at ${t.peak}` : "") + (t.by ? `, moved by ${t.by}` : "")} live={is("moved") ? t.now : undefined} start={0.85} muted={t.muted} meter={is("early") ? undefined : () => (quiet ? 0 : t.sounds)} onTurn={(level) => change({ level })} />,
      goes: <Button small kind="quiet" label={`Where ${t.name} goes`}>{t.sends.length + +t.master ? (t.master ? "To Master" : `To ${t.sends[0]!.to}`) : <b className="nowhere">To nowhere</b>}</Button>,
      pan: <span className={"pan" + (panBy ? " pan-left-at" : "")}><Amount name={`${t.name} pan`} value={t.pan} text={side(t.pan) + (panBy ? `, moved by ${panBy}` : "")} showText={false} onTurn={(pan) => change({ pan })} /></span>,
      two: <span className="two"><Mute track={t.name} on={!!t.muted} onPress={() => change({ muted: !t.muted })} /><Solo track={t.name} on={!!t.soloed} onPress={() => change({ soloed: !t.soloed })} /></span>,
      how: (is("early") ? " no-meter" : "") + (t.by ? " left-at" : ""),
    };
  });
  return (
    <>
      <section>
        <Heading>Clips: under the clips</Heading>
        <div className="scrolls strip-row">
          <div className={"master-cell" + (is("early") ? " no-meter" : "")}><span>Master</span><Level name="Master level" value={master} text={dB(master)} start={0.85} meter={is("early") ? undefined : () => (is("empty") ? 0 : 0.8)} clipped={is("limiter-off", "no-limiter")} onSeen={nothing} onTurn={setMaster} /></div>
          {parts.map((p) => (
            <div key={p.t.name} className={"column" + p.how} style={trackVars(p.i)}>
              <b className="track-name">{p.t.name}</b>
              <div className="strip">{p.level("up")}<div>{p.two}{p.pan}{p.goes}{p.t.listens && <Button small kind="quiet" label={`${p.t.name}: Listens to ${p.t.listens}. Show where`}>Listens to {p.t.listens}</Button>}{p.t.by && !p.t.listens && <span className="dim by" aria-hidden>{p.t.by === "automation" ? "Automated" : `Moved: ${p.t.by}`}</span>}</div></div>
            </div>
          ))}
          {!parts.length && <p className="none">No tracks yet. Their levels show up here.</p>}
        </div>
      </section>
      {solo.length > 0 && <section>
        <Heading>The top bar, in every view</Heading>
        <div className="solo-note"><b>Only {solo.map((t) => t.name).join(" and ")} {solo.length > 1 ? "are" : "is"} heard</b><Who who={{ name: "Moss", shape: 1 }} /><Button onPress={() => set((all) => all.map((t) => ({ ...t, soloed: false })))}>Clear solo</Button></div>
      </section>}
    </>
  );
}
