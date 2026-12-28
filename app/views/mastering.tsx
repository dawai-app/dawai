// Loudness, at the top of the panel of that name: how loud the whole song was last measured, the song's aim, and the button
// that has dawai find how far to turn the Push of Master's limiter for the aim. The limiter itself is a box in Master's Sound tab.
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

/** Which bars the whole song's number is of, and when the window got it, if it saw that. */
const of = ({ bars: { first, last } }: Done, at?: number) => `${first === last ? `Bar ${first}` : `Bars ${first}–${last}`}${at === undefined ? "" : `, at ${new Date(at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}`}`;

/** "Measure again", once the song has changed. It goes once that's done, and then `onGo` is told if it had the keyboard. */
function Again({ song, act, onGo }: { song: Song; act: Act; onGo: () => void }) {
  const now = song.measuring?.now, push = song.measuring?.push, busy = [now?.how, push?.how].some((how) => how === "waiting" || how === "going");
  const [sending, setSending] = useState(false), [refused, setRefused] = useState<string>();
  const measure = async () => {
    if (sending) return;
    setSending(true);
    setRefused(undefined);
    const why = await act.measure?.("song");
    setSending(false);
    if (why) setRefused(why);
  };
  return <Place onGo={onGo}>
    <Button small cannot={busy ? "Something is being measured." : undefined} onPress={() => void measure()}>Measure again</Button>
    {refused && <Refusal text={`Couldn’t measure. ${refused}`} onClose={() => setRefused(undefined)} />}
  </Place>;
}

function Loudness({ song, act, measured, at, note }: { song: Song; act: Act; measured?: Done; at?: number; note?: ReactNode }) {
  const { aim } = song, preset = AIMS.find((a) => a.aim === aim);
  const [other, setOther] = useState(false), own = other || (aim !== undefined && !preset);
  const choose = (name: string) => {
    const to = AIMS.find((a) => a.name === name);
    setOther(name === OTHER);
    if (to && to.aim !== aim) void act.setAim(to.aim);
  };
  const loud = measured?.found.loudness, stale = !!measured && (song.measuring?.newest ?? 0) > measured.after;
  const off = loud == null || aim === undefined ? undefined : Math.round((loud - aim) * 10) / 10;
  const aimed = useRef<HTMLDivElement>(null);
  return (
    <section>
      <Heading>Loudness</Heading>
      {note}
      <div className="pair"><span className="dim">Whole song</span>{!measured ? <span className="dim">Not measured yet</span> : <span>
        <b>{loud != null ? `${fixed(loud)} LUFS` : measured.found.peak === null ? "Silent" : "Too quiet to say"}</b>
        <br /><span className="dim">{of(measured, at)}</span>
        {(stale || off !== undefined) && <><br /><span className="dim">{stale ? "before a change" : off ? `${fixed(Math.abs(off!))} ${off! < 0 ? "below" : "above"} target` : "at target"}</span></>}
      </span>}</div>
      {stale && song.measuring && <Again song={song} act={act} onGo={() => aimed.current?.querySelector<HTMLElement>("select")?.focus({ focusVisible: true } as FocusOptions)} />}
      <div ref={aimed} className="pair"><span className="dim" aria-hidden>Target</span><Menu label="Target" options={[...(aim === undefined && !other ? [UNSET] : []), ...AIMS.map((a) => a.name), OTHER]} value={own ? OTHER : preset?.name ?? UNSET} onChoose={choose} /></div>
      {own && <Own key={aim} aim={aim} act={act} />}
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
  const nodes = song.master!.nodes, node = nodes.find((n) => n.id === song.limiter?.box);
  const has = nodes.some((n) => n.is === "limiter"); // wherever it is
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
      {has && (finding ? <Place key="finding" onGo={keep}><Progress name={`Finding Push for ${fixed(finding.aim)}`} done={finding.how === "going" ? finding.done : 0} text={finding.how === "going" ? `try ${finding.try}` : "Waiting"} onCancel={() => act.cancelMeasure?.(finding.measuring)} /></Place>
        : act.setPush && song.measuring && song.aim !== undefined && <Place key="set" onGo={keep}><Button title="Turns Push on the Limiter." aria-description="Turns Push on the Limiter." cannot={!node ? "This needs a limiter after Master’s level, with all of the sound going through it." : node.off ? "The Limiter is off." : undefined} disabled={measuring} onPress={() => void find()}>{`Match ${fixed(song.aim)} LUFS`}</Button></Place>)}
    </div>
  );
}

export function Mastering({ song, act, measured, at, note }: { song: Song; act: Act; measured?: Done; at?: number; note?: ReactNode }) {
  if (!song.tracks.length) return <>{note}<Blank title="Nothing to master yet">Add a track first.</Blank></>;
  return (
    <div className="mastering">
      <Loudness song={song} act={act} measured={measured} at={at} note={note} />
    </div>
  );
}
