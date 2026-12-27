// Loudness and the limiter, at the top of the Master tab: the song's aim, how loud the whole song was last measured, and the
// limiter on Master. Its knobs are the ones on its box, so they move together. dawai finds how far to turn Push for the aim.
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Blank, Button, Choices, Field, Heading, Knob, Menu, Progress, Refusal } from "../look/index.ts";
import { useConnects } from "./connecting.tsx";
import type { Done } from "./measured.ts";
import { typing, wayBack, type Act, type Song } from "./model.ts";

const AIMS = [{ aim: -14, name: "−14 LUFS, streaming" }, { aim: -9, name: "−9 LUFS, club" }, { aim: -7, name: "−7 LUFS, loud" }];
const OTHER = "Another number", UNSET = "Not set";
const fixed = (n: number) => String(+n.toFixed(1)).replace("-", "−");

/** A number of the person's own. It's sent with Enter, or when the field is left. */
function Own({ aim, act }: { aim?: number; act: Act }) {
  const [text, setText] = useState(aim === undefined ? "" : fixed(aim)), [wrong, setWrong] = useState<string>();
  const send = async () => {
    const to = Number(text.trim().replace("−", "-"));
    if (!text.trim() || to === aim) return setWrong(undefined);
    if (!(to >= -60 && to <= 0)) return setWrong("A number from −60 to 0.");
    setWrong((await act.setAim(to)) || undefined);
  };
  return <div onBlur={() => void send()}><Field label="Loudness to aim for" unit="LUFS" value={text} problem={wrong} onChange={setText} onEnter={() => void send()} /></div>;
}

function Loudness({ song, act, measured }: { song: Song; act: Act; measured?: Done }) {
  const { aim } = song, preset = AIMS.find((a) => a.aim === aim);
  const [other, setOther] = useState(false), own = other || (aim !== undefined && !preset);
  const choose = (name: string) => {
    const to = AIMS.find((a) => a.name === name);
    setOther(name === OTHER);
    if (to && to.aim !== aim) void act.setAim(to.aim);
  };
  const loud = measured?.found.loudness, stale = !!measured && (song.measuring?.newest ?? 0) > measured.after;
  const off = loud == null || aim === undefined ? undefined : Math.round((loud - aim) * 10) / 10;
  return (
    <section>
      <Heading>Loudness</Heading>
      <div className="pair"><span className="dim" aria-hidden>Aim for</span><Menu label="Aim for" options={[...(aim === undefined && !other ? [UNSET] : []), ...AIMS.map((a) => a.name), OTHER]} value={own ? OTHER : preset?.name ?? UNSET} onChoose={choose} /></div>
      {own && <Own key={aim} aim={aim} act={act} />}
      <div className="pair"><span className="dim">Whole song</span>{!measured ? <span className="dim">Not measured yet</span> : <span>
        <b>{loud != null ? `${fixed(loud)} LUFS` : measured.found.peak === null ? "Silent" : "Too quiet to say"}</b>
        {(stale || off !== undefined) && <><br /><span className="dim">{stale ? "before a change" : off ? `${fixed(Math.abs(off!))} ${off! < 0 ? "below" : "above"} the aim` : "at the aim"}</span></>}
      </span>}</div>
    </section>
  );
}

/** The button that looks for Push, or the line that takes its place. When it goes with the keyboard on it, `onGo` is told. */
function Place({ onGo, children }: { onGo: () => void; children: ReactNode }) {
  const at = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const here = at.current!;
    return () => { if (here.contains(document.activeElement)) onGo(); };
  }, []);
  return <div ref={at} className="push-place">{children}</div>;
}

function Limiter({ song, act }: { song: Song; act: Act }) {
  const master = song.master!, connects = useConnects(), [adding, setAdding] = useState(false), [refused, setRefused] = useState<string>();
  const at = master.nodes.findIndex((n) => n.id === song.limiter?.box), node = master.nodes[at];
  const add = async () => {
    setAdding(true);
    setRefused(undefined);
    const came = await act.addNode!("limiter", "Limiter", { after: master.end! }, "Master");
    setAdding(false);
    if (came?.wrong) setRefused(came.wrong);
  };
  const [asking, setAsking] = useState(false), push = song.measuring?.push, finding = push?.how === "waiting" || push?.how === "going" ? push : undefined;
  const measuring = song.measuring?.now?.how === "waiting" || song.measuring?.now?.how === "going"; // one at a time
  // The button isn't switched off while it's asked, or the keyboard would be gone before the line with Cancel is there.
  const find = async () => {
    if (asking) return;
    setAsking(true);
    await act.setPush!();
    setAsking(false);
  };
  // The keyboard goes from the button to Cancel, and back to the button afterwards.
  const place = useRef<HTMLElement>(null), had = useRef(false), keep = () => { had.current = true; };
  useLayoutEffect(() => {
    if (!had.current) return;
    had.current = false;
    place.current?.querySelector<HTMLElement>(".push-place button")?.focus({ focusVisible: true } as FocusOptions);
  }, [!!finding]);
  const knobs = node ? [song.limiter!.push, "ceiling"].map((id) => node.settings.findIndex((s) => s.id === id)).filter((i) => i >= 0) : [];
  return (
    <section ref={place}>
      <Heading action={node && <Choices label="Limiter" options={["On", "Off"] as const} value={node.off ? "Off" : "On"} onChoose={(v) => { if ((v === "Off") !== !!node.off) void act.box("main", node.id, "switch"); }} />}>Limiter</Heading>
      {node ? <div className="knobs">
        {knobs.map((i) => { const s = node.settings[i]!; return <Knob key={s.name} name={s.name} value={s.value} at={s.at} says={s.says} mover={s.mover} coming={s.coming} live={s.live} notches={s.notches} text={s.text} movedBy={s.movedBy} disabled={node.off} changed={song.justSet?.get(`${node.id} ${s.id}`)} menu={connects.menu({ box: node.id, setting: i }, s.fixed)} back={wayBack(act, s.back)} onTurn={(v) => act.setting("main", at, i, v)} onType={typing(s.read, (v, exact) => act.setting("main", at, i, v, false, exact))} />; })}
      </div> : null}
      {node && (finding ? <Place key="finding" onGo={keep}><Progress name={`Finding Push for ${fixed(finding.aim)}`} done={finding.how === "going" ? finding.done : 0} text={finding.how === "going" ? `try ${finding.try}` : "Waiting"} onCancel={() => act.cancelMeasure?.(finding.measuring)} /></Place>
        : act.setPush && song.measuring && song.aim !== undefined && <Place key="set" onGo={keep}><Button disabled={node.off || measuring} onPress={() => void find()}>{`Set Push to reach ${fixed(song.aim)}`}</Button></Place>)}
      {!node && <>
        <p>There’s no limiter on Master, so loud moments can clip.</p>
        {act.addNode && master.end && <span><Button disabled={adding} onPress={() => void add()}>Add a limiter</Button></span>}
      </>}
      {refused && <Refusal text={`Couldn’t add a limiter. ${refused}`} onClose={() => setRefused(undefined)} />}
    </section>
  );
}

export function Mastering({ song, act, measured }: { song: Song; act: Act; measured?: Done }) {
  if (!song.tracks.length) return <Blank title="Nothing to master yet">Add a track first.</Blank>;
  return (
    <div className="mastering">
      <Loudness song={song} act={act} measured={measured} />
      {song.master && <Limiter song={song} act={act} />}
    </div>
  );
}
