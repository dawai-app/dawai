// The strips under Clips, Mute and Solo in Song, the end of a track in Sound, and the panel that says where a track goes.
import { useRef, useState } from "react";
import { Actions, Amount, Button, Choices, Heading, Launch, Level, Mute, Popover, Refusal, Solo, Who, trackVars, type MenuItem } from "../../look/index.ts";
import { is, nothing, signed } from "./state.ts";

interface Send { to: string; level: number; before?: boolean }
interface Track { name: string; level: number; pan: number; sounds: number; master: boolean; sends: Send[]; muted?: boolean; soloed?: boolean; listens?: string; peak?: string; by?: string; now?: number; held?: boolean }

const more = "Hats, the second take/Clap/Toms/Shaker/Sub/Pad/Stabs/Bells/Arp/Rain/Vinyl/Voice/Choir/Breath/Riser/Impact/Drone/Guitar/Piano/Strings/Noise/Echo".split("/");
const names = is("empty") ? [] : ["Kick", "Hats", "Perc", "Bass", "Chords", "Lead", "Dust", "Room", ...(is("full") ? more : [])].filter((n) => !(is("deleted") && n === "Room"));
const usual = (name: string): Send[] => {
  if (is("loop") && name === "Kick") return [{ to: "Bass", level: 0.5 }];
  if (is("deleted")) return [];
  if (name === "Bass") return [{ to: "Room", level: 0.35, before: true }];
  return ["Perc", "Chords", "Lead"].includes(name) ? [{ to: "Room", level: 0.5 }] : [];
};
// What moves a level, and where that has taken it. In `early` the window can't know where, so only the first is shown.
const moved: Record<string, { by: string; now: number }> = { Hats: { by: "Energy", now: 0.72 }, Perc: { by: "Energy", now: 0.8 }, Bass: { by: "3 things", now: 0.55 }, Lead: { by: "automation", now: 0.68 }, Room: { by: "Energy", now: 0.8 } };
const first: Track[] = names.map((name, i) => ({
  name, sends: usual(name), listens: ["Bass", "Chords"].includes(name) ? "Kick" : undefined,
  level: [0.82, 0.6, 0.65, 0.72, 0.62, 0.5, 0.48, 0.7][i % 8]!, pan: [0.5, 0.4, 0.62, 0.5, 0.5, 0.57, 0.3, 0.5][i % 8]!, sounds: [0.6, 0.35, 0.3, 0.5, 0.3, 0.2, 0.25, 0.15][i % 8]!,
  master: !(name === "Dust" && is("nowhere")) && !(name === "Perc" && is("stems")), peak: name === "Kick" ? "+2.1 dB" : undefined, muted: name === "Hats" && is("mixer", "early", "moved", "stems"), soloed: name === "Bass" && is("soloed"),
  ...(is("early", "moved") && moved[name]), held: is("held") && ["Bass", "Lead"].includes(name),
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

function Goes({ t, all, change }: { t: Track; all: Track[]; change: (t: Partial<Track>) => void }) {
  const by = is("early", "moved") && t.name === "Perc" ? ", moved by Energy" : "";
  const [refused, refuse] = useState(is("loop")), [told, tell] = useState(is("deleted"));
  const places = [...(t.master ? ["Master"] : []), ...t.sends.map((s) => s.to)], coming = all.filter((o) => o.sends.some((s) => s.to === t.name));
  const panel = useRef<HTMLDivElement>(null);
  // The button that was pressed goes away, so the keyboard moves to the one that adds.
  const remove = (by: Partial<Track>) => { change(by); requestAnimationFrame(() => panel.current?.querySelector<HTMLElement>("[popovertarget]")?.focus()); };
  const send = (to: string, by: Partial<Send>) => change({ sends: t.sends.map((s) => (s.to === to ? { ...s, ...by } : s)) });
  const add = (to: string) => change({ sends: [...t.sends, { to, level: 0.55 }] });
  const items: MenuItem[] = [
    ...(t.master ? [] : [{ name: "Master", onPress: () => change({ master: true }) }]),
    { name: "New track", onPress: () => add("New track") },
    ...all.filter((o) => o !== t && !places.includes(o.name)).map((o, i) => {
      const loop = way(all, o.name, t.name, true), sent = loop && o.sends.some((s) => s.to === loop[1]);
      const why = loop && (sent || loop.length > 2 ? `already goes to ${loop.slice(1).join(", then ")}` : `${t.name} already listens to it`);
      return { name: loop ? `${o.name}: ${why}` : o.name, heading: i ? undefined : "Tracks", disabled: !!loop, onPress: () => add(o.name) };
    }),
  ];
  return (
    <Popover kind="quiet" small label={`Where ${t.name} goes`} button={places.length ? `To ${places[0]}${places.length > 1 ? ` +${places.length - 1}` : ""}` : <b className="nowhere">To nowhere</b>}>
      <div className="goes" ref={panel}>
        <Heading>Where {t.name} goes</Heading>
        {told && t.name === "Bass" && <Refusal text="Pico deleted Room, so Bass doesn’t go there any more." actions={[{ name: "Undo", onPress: nothing }]} onClose={() => tell(false)} />}
        {!places.length && <p>Nowhere, so nobody hears it. Other tracks can still listen to it.</p>}
        {t.master && <div className="place"><div className="top"><b>Master</b><Button small kind="quiet" label={`Stop sending ${t.name} to Master`} onPress={() => remove({ master: false })}>Remove</Button></div></div>}
        {t.sends.map((s) => (
          <div key={s.to} className={"place no-meter" + (by && " left-at")}>
            <div className="top"><b>{s.to}</b><span className="dim">{dB(s.level)}</span><Button small kind="quiet" label={`Stop sending ${t.name} to ${s.to}`} onPress={() => remove({ sends: t.sends.filter((o) => o !== s) })}>Remove</Button></div>
            <Level along="right" name={`${t.name} to ${s.to}`} value={s.level} text={dB(s.level) + by} start={0.85} onTurn={(level) => send(s.to, { level })} />
            {by && <span className="dim by" aria-hidden>Moved by Energy</span>}
            <Choices label={`${t.name} to ${s.to}, taken`} options={["After its level", "Before"] as const} value={s.before ? "Before" : "After its level"} onChoose={(v) => send(s.to, { before: v === "Before" })} />
          </div>
        ))}
        {refused && t.name === "Bass" && <Refusal text="Bass can’t go to Kick. Pico just sent Kick to Bass, and sound can’t go in a circle." onClose={() => refuse(false)} />}
        <Actions small button="Send it to…" label={`Send ${t.name} to`} items={items} />
        {coming.length > 0 && <p className="dim">Coming in: {coming.map((c) => c.name).join(", ")}</p>}
      </div>
    </Popover>
  );
}

export function Mixer() {
  const [tracks, set] = useState(first), [master, setMaster] = useState(0.85), solo = tracks.filter((t) => t.soloed);
  const parts = tracks.map((t, i) => {
    const change = (by: Partial<Track>) => set((all) => all.map((o) => (o.name === t.name ? { ...o, ...by } : o)));
    const panBy = is("early", "moved") && t.name === "Dust" ? "Space" : undefined;
    const quiet = solo.length > 0 && !solo.some((o) => way(tracks, o.name, t.name) || way(tracks, t.name, o.name));
    return {
      t, i, quiet,
      level: (along: "up" | "right") => <Level along={along} name={`${t.name} level`} value={t.level} text={dB(t.level) + (t.peak && !is("early") ? `, peaks at ${t.peak}` : "") + (t.by ? `, moved by ${t.by}` : "") + (t.held ? ", held" : "")} live={is("moved") ? t.now : undefined} start={0.85} muted={t.muted} meter={is("early") ? undefined : () => (quiet ? 0 : t.sounds)} onTurn={(level) => change({ level })} />,
      goes: <Goes t={t} all={tracks} change={change} />,
      pan: <span className={"pan" + (panBy ? " pan-left-at" : "")}><Amount name={`${t.name} pan`} value={t.pan} text={side(t.pan) + (panBy ? `, moved by ${panBy}` : "")} showText={false} onTurn={(pan) => change({ pan })} /></span>,
      two: <span className="two"><Mute track={t.name} on={!!t.muted} onPress={() => change({ muted: !t.muted })} /><Solo track={t.name} on={!!t.soloed} onPress={() => change({ soloed: !t.soloed })} /></span>,
      back: () => change({ held: false, by: "automation" }),
      unmute: () => change({ muted: false }),
      how: (is("early") ? " no-meter" : "") + (t.by ? " left-at" : ""),
    };
  });
  const some = parts.slice(0, 4);
  return (
    <>
      <section>
        <Heading>Clips: under the clips</Heading>
        <div className="scrolls strip-row">
          <div className={"master-cell" + (is("early") ? " no-meter" : "")}><span>Master</span><Level name="Master level" value={master} text={dB(master)} start={0.85} meter={is("early") ? undefined : () => (is("empty") ? 0 : 0.8)} clipped={is("limiter-off", "no-limiter")} onSeen={nothing} onTurn={setMaster} /></div>
          {parts.map((p) => (
            <div key={p.t.name} className={"column" + p.how} style={trackVars(p.i)}>
              <b className="track-name">{p.t.name}</b>
              <div className="strip">{p.level("up")}<div>{p.two}{p.pan}{p.goes}{p.t.held && <Button small kind="quiet" label={`Held, go back: ${p.t.name} level, back to automation`} onPress={p.back}>Held, go back</Button>}{p.t.listens && !p.t.held && <Button small kind="quiet" label={`${p.t.name}: Listens to ${p.t.listens}. Show where`}>Listens to {p.t.listens}</Button>}{p.t.by && !p.t.listens && <span className="dim by" aria-hidden>{p.t.by === "automation" ? "Automated" : `Moved: ${p.t.by}`}</span>}</div></div>
            </div>
          ))}
          {!parts.length && <p className="none">No tracks yet. Their levels show up here.</p>}
        </div>
      </section>
      {some.length > 0 && <div className="slots">
        <section>
          <Heading>Song: a track’s header</Heading>
          {some.map((p) => <div key={p.t.name} className={"song-track" + p.how} style={trackVars(p.i)}><div className="head with-mixer">
            <button type="button" className="track-name">{p.t.name}</button>
            <div className="launches">{[1, 2, 3].map((n) => <Launch key={n} track={p.i} label={`Launch ${p.t.name} ${n}`} onPress={nothing}>{n}</Launch>)}</div>
            <div className="mix">{p.level("right")}{p.two}</div>
          </div></div>)}
        </section>
        <section>
          <Heading>Sound: the end of a track</Heading>
          {some.map((p) => <div key={p.t.name} className={"sound-end" + (p.t.muted || p.quiet ? " silent" : "") + p.how} style={trackVars(p.i)}><i /><div className="end"><div className={p.t.muted ? "both" : undefined}>{p.t.muted && <Mute track={p.t.name} on onPress={p.unmute} />}{p.level("right")}</div>{p.goes}</div></div>)}
        </section>
      </div>}
      {solo.length > 0 && <section>
        <Heading>The top bar, in every view</Heading>
        <div className="solo-note"><b>Only {solo.map((t) => t.name).join(" and ")} {solo.length > 1 ? "are" : "is"} heard</b><Who who={{ name: "Moss", shape: 1 }} /><Button onPress={() => set((all) => all.map((t) => ({ ...t, soloed: false })))}>Clear solo</Button></div>
      </section>}
    </>
  );
}
