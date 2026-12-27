// Loudness, at the top of the Master tab: the song's aim, how loud the whole song was last measured, and the button that has
// dawai find how far to turn the Push of Master's limiter for the aim. The limiter itself is a box in Master's Sound tab.
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Blank, Button, Field, Heading, Menu, Progress, Refusal } from "../look/index.ts";
import type { Done } from "./measured.ts";
import type { Act, Song } from "./model.ts";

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
  return <div onBlur={() => void send()}><Field label="Target loudness" unit="LUFS" value={text} problem={wrong} onChange={setText} onEnter={() => void send()} /></div>;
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
      <div className="pair"><span className="dim" aria-hidden>Target</span><Menu label="Target" options={[...(aim === undefined && !other ? [UNSET] : []), ...AIMS.map((a) => a.name), OTHER]} value={own ? OTHER : preset?.name ?? UNSET} onChoose={choose} /></div>
      {own && <Own key={aim} aim={aim} act={act} />}
      <div className="pair"><span className="dim">Whole song</span>{!measured ? <span className="dim">Not measured yet</span> : <span>
        <b>{loud != null ? `${fixed(loud)} LUFS` : measured.found.peak === null ? "Silent" : "Too quiet to say"}</b>
        {(stale || off !== undefined) && <><br /><span className="dim">{stale ? "before a change" : off ? `${fixed(Math.abs(off!))} ${off! < 0 ? "below" : "above"} target` : "at target"}</span></>}
      </span>}</div>
      {song.master && <Limiter song={song} act={act} />}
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

/** What goes under Loudness for the limiter, which is turned in Master's Sound tab: the button that finds its Push. */
function Limiter({ song, act }: { song: Song; act: Act }) {
  const master = song.master!, [adding, setAdding] = useState(false), [refused, setRefused] = useState<string>();
  const node = master.nodes.find((n) => n.id === song.limiter?.box);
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
  const place = useRef<HTMLDivElement>(null), had = useRef(false), keep = () => { had.current = true; };
  useLayoutEffect(() => {
    if (!had.current) return;
    had.current = false;
    place.current?.querySelector<HTMLElement>(".push-place button")?.focus({ focusVisible: true } as FocusOptions);
  }, [!!finding]);
  return (
    <div ref={place} className="limiter-find">
      {master.limiter && (finding ? <Place key="finding" onGo={keep}><Progress name={`Finding Push for ${fixed(finding.aim)}`} done={finding.how === "going" ? finding.done : 0} text={finding.how === "going" ? `try ${finding.try}` : "Waiting"} onCancel={() => act.cancelMeasure?.(finding.measuring)} /></Place>
        : act.setPush && song.measuring && song.aim !== undefined && <Place key="set" onGo={keep}><Button title="Turns Push on the Limiter." aria-description="Turns Push on the Limiter." cannot={!node ? "This needs a limiter after Master’s level, with all of the sound going through it." : node.off ? "The Limiter is off." : undefined} disabled={measuring} onPress={() => void find()}>{`Match ${fixed(song.aim)} LUFS`}</Button></Place>)}
      {!master.limiter && <>
        <p>No limiter on Master, so loud moments can clip.</p>
        {act.addNode && master.end && <span><Button disabled={adding} onPress={() => void add()}>Add a limiter</Button></span>}
      </>}
      {refused && <Refusal text={`Couldn’t add a limiter. ${refused}`} onClose={() => setRefused(undefined)} />}
    </div>
  );
}

export function Mastering({ song, act, measured }: { song: Song; act: Act; measured?: Done }) {
  if (!song.tracks.length) return <Blank title="Nothing to master yet">Add a track first.</Blank>;
  return (
    <div className="mastering">
      <Loudness song={song} act={act} measured={measured} />
    </div>
  );
}
