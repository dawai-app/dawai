// The Sounds tab: dawai's instruments and effects and the song's recordings, each with Add. It says where one will go.
// dawai does the searching: the window only drops what can't be added here, and what the menu hides.
import { useEffect, useRef, useState, type Dispatch, type KeyboardEvent, type SetStateAction } from "react";
import { Blank, Day, Field, List, Menu, Row } from "../look/index.ts";
import type { Act, Given, Song } from "./model.ts";

const ONLY = ["All", "Instruments", "Effects", "Recordings"] as const;
export interface Search { text: string; only: (typeof ONLY)[number] }
/** A row, before it's drawn. `group`: what the menu calls it. `kind`: what a search's row says it is. */
interface Item { id: string; name: string; about: string; kind: string; group: Search["only"]; what: Given }

/** `selected`: the track that's chosen, if any. `onBack`: the keyboard goes back to where it was. `onAdded`: a new track.
 *  `onEffect`: a new box, last on a track. `search`: what's typed and what the menu shows. */
export function SoundsPanel({ song, selected, act, search: [{ text, only }, setSearch], onBack, onAdded, onEffect }: { song: Song; selected?: string; act: Act; search: [Search, Dispatch<SetStateAction<Search>>]; onBack: () => void; onAdded: (track: string) => void; onEffect: (track: string, box: string) => void }) {
  const on = song.tracks.find((t) => t.id === selected), to = on?.free ? on : undefined; // an effect goes on any track
  const [refused, setRefused] = useState<{ row: string; text: string }>();
  const add = async (row: string, what: Given, effect: boolean) => {
    setRefused(undefined);
    const track = effect ? on : to, made = await act.addSound(what, track?.id);
    if (made?.wrong) setRefused({ row, text: `${made.wrong} Nothing was added.` });
    else if (!made?.id) return;
    else if (effect) onEffect(track!.id, made.id);
    else if (!track) onAdded(made.id);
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
  const more = searching && "more" in answer ? answer.more : 0;
  const row = (i: Item) => {
    const effect = i.group === "Effects";
    // What it is, then what it does, unless that only says the same.
    const about = searching && i.about !== i.kind ? `${i.kind} · ${i.about}` : i.about;
    return (
      <Row key={i.id} flat title="" what={<><span className={"sound" in i.what ? "name own" : "name"} title={i.name}>{i.name}</span><span className="dim" title={about}>{about}</span></>}
        refusal={refused?.row === i.id ? { text: refused.text, onClose: () => setRefused(undefined) } : undefined}
        actions={[{ name: "Add", label: `Add ${i.name}`, cannot: effect && !on ? "Select a track first." : undefined, onPress: () => void add(i.id, i.what, effect) }]} />
    );
  };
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
  const where = on ? `At the end of ${on.name}` : "Select a track first.";
  return (
    <div className="sounds" onKeyDown={keys}>
      <div className="sounds-top">
        {act.find && <div className="finds">
          <Field search hideLabel label="Find a sound or effect" placeholder="Find a sound or effect" value={text} problem={searching && "wrong" in answer ? answer.wrong : undefined} onChange={(text) => setSearch({ text, only })} />
          <Menu small label="Show" options={ONLY} value={only} onChoose={(only) => setSearch({ text, only })} />
        </div>}
        <p className="goes" role="status">{to ? `Adds to ${to.name}` : "Adds a new track"}</p>
        {found.some((i) => i.group === "Effects") && <p className="effects-go" role="status">{on ? `Effects go at the end of ${on.name}` : "Effects: select a track first."}</p>}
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
          {only === "All" && own.length > 0 && <Day>In this song</Day>}
          {own.map(row)}
        </List>
      )}
    </div>
  );
}
