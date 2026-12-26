// The Sounds tab: dawai's instruments and effects and the song's recordings, each with Add. An instrument or a
// recording also has Use, which puts it in place of the chosen track's sound. It says where one will go.
// dawai does the searching: the window only drops what can't be added here, and what the menu hides.
import { useEffect, useRef, useState, type Dispatch, type KeyboardEvent, type SetStateAction } from "react";
import { Blank, Button, Day, Field, List, Menu, Progress, Refusal, Row } from "../look/index.ts";
import type { Act, Arriving, Given, Importing, Song } from "./model.ts";

const ONLY = ["All", "Instruments", "Effects", "Recordings"] as const;
export interface Search { text: string; only: (typeof ONLY)[number] }
/** A row, before it's drawn. `group`: what the menu calls it. `kind`: what a search's row says it is. */
interface Item { id: string; name: string; about: string; kind: string; group: Search["only"]; what: Given }

/** `selected`: the track that's chosen, if any. `onBack`: the keyboard goes back to where it was. `onAdded`: a new track.
 *  `onEffect`: a new box, last on a track. `search`: what's typed and what the menu shows. `importing`: the files on their way
 *  in, which stand under "In this song". */
export function SoundsPanel({ song, selected, act, search: [{ text, only }, setSearch], onBack, onAdded, onEffect, importing }: { song: Song; selected?: string; act: Act; search: [Search, Dispatch<SetStateAction<Search>>]; onBack: () => void; onAdded: (track: string) => void; onEffect: (track: string, box: string) => void; importing?: Importing }) {
  // An effect goes on any track, and on Master. Anything else makes a new track rather than go on Master.
  const master = selected === "main" ? song.master : undefined, track = song.tracks.find((t) => t.id === selected), on = master ?? track, to = track?.free ? track : undefined;
  const end = on && `the end of ${on.name}${master?.limited ? ", before the limiter" : ""}`;
  const [refused, setRefused] = useState<{ row: string; text: string }>();
  const has = track && !track.free ? track : undefined; // it has a sound, which another can take the place of
  const add = async (row: string, what: Given, effect: boolean, instead = false) => {
    setRefused(undefined);
    const at = effect ? on : instead ? has : to, made = await act.addSound(what, at?.id, instead);
    if (made?.wrong) setRefused({ row, text: `${made.wrong} Nothing was ${instead ? "changed" : "added"}.` });
    else if (!made?.id) return;
    else if (effect) onEffect(at!.id, made.id);
    else if (!at) onAdded(made.id);
  };
  const asked = act.find && text.trim() ? text : undefined;
  // The last answer to what was typed at the time. Its rows stay while the next is on its way.
  const [answer, setAnswer] = useState<NonNullable<Awaited<ReturnType<NonNullable<Act["find"]>>>> & { for: string }>();
  const typed = useRef(asked);
  typed.current = asked;
  useEffect(() => {
    if (asked === undefined) return setAnswer(undefined);
    void (async () => {
      const got = await act.find!(asked);
      if (got && typed.current === asked) setAnswer({ ...got, for: asked });
    })();
  }, [asked]);
  const recordings = song.recordings ?? [];
  const items: Item[] = [
    ...(song.sounds ?? []).map((s): Item => ({ id: s.id, name: s.name, about: s.about, kind: s.sort === "effect" ? "Effect" : s.sort === "drum" ? "Drum" : "Instrument", group: s.sort === "effect" ? "Effects" : "Instruments", what: { sound: s.id } })),
    ...recordings.map((r): Item => ({ id: r.id, name: r.name, about: "Recording", kind: "Recording", group: "Recordings", what: { sample: r.id } })),
  ];
  const shows = (i: Item) => only === "All" || i.group === only;
  const searching = asked !== undefined && answer !== undefined;
  const found = searching && "found" in answer ? answer.found.flatMap((f) => items.filter((i) => i.id === f.id && shows(i))) : [];
  // dawai cuts off each thing the menu shows alone at 50. So with fewer of the chosen one, all of it is here.
  const more = searching && "more" in answer && (only === "All" || found.length >= 50) ? answer.more : 0;
  const row = (i: Item) => {
    const effect = i.group === "Effects";
    // What it is, then what it does, unless that only says the same.
    const about = searching && i.about !== i.kind ? `${i.kind} · ${i.about}` : i.about;
    return (
      <Row key={i.id} flat title="" what={<><span className="name" title={i.name}>{i.name}</span><span className="dim" title={about}>{about}</span></>}
        refusal={refused?.row === i.id ? { text: refused.text, onClose: () => setRefused(undefined) } : undefined}
        actions={[
          { name: "Add", label: `Add ${i.name}`, cannot: effect && !on ? "Select a track first." : undefined, onPress: () => void add(i.id, i.what, effect) },
          ...(has && !effect ? [{ name: "Use", label: `Use ${i.name} on ${has.name}`, hint: `Use ${i.name} on ${has.name}`, onPress: () => void add(i.id, i.what, false, true) }] : []),
        ]} />
    );
  };
  const arriving = importing?.rows ?? [], chooser = useRef<HTMLInputElement>(null), here = useRef<HTMLDivElement>(null);
  // New ones are brought into sight, under all that dawai comes with, and so is the whole row of one that's refused.
  // The keyboard stays where it was.
  const had = useRef(0), refusedSeen = useRef(new Set<number>());
  useEffect(() => {
    const newest = Math.max(0, ...arriving.map((r) => r.id));
    if (newest > had.current) here.current?.querySelector(`[data-arriving="${arriving.find((r) => r.id > had.current)!.id}"]`)?.scrollIntoView({ block: "center" });
    had.current = Math.max(had.current, newest);
    for (const r of arriving) if (r.refused && !refusedSeen.current.has(r.id)) {
      refusedSeen.current.add(r.id);
      here.current?.querySelector(`[data-arriving="${r.id}"]`)?.scrollIntoView({ block: "nearest" });
    }
  }, [arriving]);
  /** A row's button takes the row away. The keyboard goes to the next one, or to the one before, or else to Import. */
  const goes = (away: () => void) => {
    const at = document.activeElement?.closest<HTMLElement>("[data-arriving]");
    const next = at && [at.nextElementSibling, at.previousElementSibling].find((e) => e?.matches("[data-arriving]"))?.getAttribute("data-arriving");
    away();
    if (at) requestAnimationFrame(() => (here.current?.querySelector<HTMLElement>(`[data-arriving="${next}"]`) ?? here.current?.querySelector<HTMLElement>(".import button"))?.focus({ focusVisible: true } as FocusOptions));
  };
  const coming = (r: Arriving) => (
    <li key={`in ${r.id}`} className="line arriving" data-item data-arriving={r.id} tabIndex={-1}>
      {r.refused ? <><div className="what"><span className="name" title={r.name}>{r.name}</span></div><Refusal failed={r.unsure ? undefined : "Not imported."} text={r.refused} onClose={() => goes(() => importing!.close(r.id))} /></>
        : <Progress name={r.name} done={r.waits ? 0 : r.done === 1 ? undefined : r.done} text={r.waits ? "Waiting" : r.done === 1 ? "Reading" : `${Math.round((r.done ?? 0) * 100)} %`} onCancel={r.landing ? undefined : () => goes(() => importing!.cancel(r.id))} />}
    </li>
  );
  // Among the song's own recordings. While something else is shown, they're under it.
  const among = !searching && (only === "All" || only === "Recordings");
  const field = (within: HTMLElement) => within.closest(".sounds")!.querySelector<HTMLInputElement>("input");
  const keys = (e: KeyboardEvent) => {
    const at = e.target as HTMLElement;
    if (e.defaultPrevented) return;
    if (e.key === "Escape") {
      e.preventDefault();
      if (!act.find || !text) return onBack();
      setSearch({ text: "", only });
      field(at)!.focus();
    }
    // Down from the field to the first row, and up from there back.
    if (e.key === "ArrowDown" && at.matches("input")) { e.preventDefault(); at.closest(".sounds")!.querySelector<HTMLElement>("[data-item]")?.focus(); }
    if (e.key === "ArrowUp" && act.find && at.closest("[data-item]") && at.closest("[data-item]") === at.closest(".sounds")!.querySelector("[data-item]")) { e.preventDefault(); field(at)!.focus(); }
    // On a row itself. On its button, the button does it.
    if (e.key === "Enter" && at.matches("[data-item]")) { e.preventDefault(); if (!e.repeat) at.querySelector("button")!.click(); }
  };
  const group = (name: Search["only"]) => items.filter((i) => i.group === name && shows(i));
  const instruments = group("Instruments"), effects = group("Effects"), own = group("Recordings");
  const where = end ? `At ${end}` : "Select a track first.";
  return (
    <div className="sounds" onKeyDown={keys} ref={here}>
      <div className="sounds-top">
        {act.find && <div className="finds">
          <Field search hideLabel label="Find a sound or effect" placeholder="Find a sound" value={text} problem={searching && "wrong" in answer ? answer.wrong : undefined} onChange={(text) => setSearch({ text, only })} />
          <Menu small label="Show" options={ONLY} value={only} onChoose={(only) => setSearch({ text, only })} />
        </div>}
        <p className="goes" role="status">{to ? `Adds to ${to.name}` : has ? `Use puts it on ${has.name}. Add makes a new track.` : "Adds a new track"}</p>
        {importing && <p className="import">
          <Button small onPress={() => chooser.current!.click()}>Import a file…</Button>
          <input ref={chooser} type="file" multiple hidden onChange={(e) => {
            const files = [...e.target.files!].map((file) => ({ file }));
            e.target.value = ""; // or the same one can't be chosen again
            if (files.length) importing.add(files);
          }} />
        </p>}
        {found.some((i) => i.group === "Effects") && <p className="effects-go" role="status">{end ? `Effects go at ${end}` : "Effects: select a track first."}</p>}
      </div>
      {searching ? "found" in answer && <>
        {found.length > 0 ? <div className="found"><List label="Sounds">{found.map(row)}</List></div>
          : <Blank title={`Nothing here fits “${answer.for.trim()}”.`} action={only === "All" ? undefined : { name: "Look in everything", onPress: () => setSearch({ text, only: "All" }) }} />}
        {more > 0 && <p className="dim">Type more to narrow it down.</p>}
      </> : (
        <List label="Sounds" empty={only === "Recordings" ? "There are no recordings in this song yet." : "There are no sounds to add yet."}>
          {only === "All" && instruments.length > 0 && <Day>Instruments</Day>}
          {instruments.map(row)}
          {effects.length > 0 && <Day>{only === "All" && "Effects"}<span className="where" role="status">{where}</span></Day>}
          {effects.map(row)}
          {only === "All" && (own.length > 0 || arriving.length > 0) && <Day>In this song</Day>}
          {own.map(row)}
          {among && arriving.map(coming)}
        </List>
      )}
      {!among && arriving.length > 0 && <List label="Coming into this song"><Day>In this song</Day>{arriving.map(coming)}</List>}
    </div>
  );
}
