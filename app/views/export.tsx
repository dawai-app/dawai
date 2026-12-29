// Export, in the Loudness panel: two buttons, a form in their place, and under them how each file that was asked for went.
import { useEffect, useId, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { Button, Field, Heading, hinted, List, Menu, Progress, Refusal, Row } from "../look/index.ts";
import type { Asks, Bars, Depth, Exporting } from "../link/messages.ts";
import { startOf } from "./bars.ts";
import { endWords } from "./end.ts";
import type { Act, Apart, SaveIn, Song, Stems } from "./model.ts";

/** What's kept while another tab is shown. `asked`: what this window sent for each of its exports, for "Try again".
 *  `closed`: the ended ones that the person has put away. */
export interface ExportState { form?: Form; asked: ReadonlyMap<number, Asks["export"]>; closed: ReadonlySet<number> }
interface Form { stems: boolean; some: boolean; first: string; last: string; name?: string; depth: Depth; rate: 44100 | 48000; wrong?: { text: string; field?: string } }
export const NO_EXPORT: ExportState = { asked: new Map(), closed: new Set() };

const WHAT = ["Whole song", "Some bars"] as const, DEPTHS = ["24-bit", "16-bit", "32-bit float"] as const, RATES = ["48 kHz", "44.1 kHz"] as const;

const and = (all: string[]) => (all.length < 2 ? all.join("") : `${all.slice(0, -1).join(", ")} and ${all.at(-1)}`);
const count = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
const barsIn = ({ first, last }: Bars) => (first === last ? `${first}` : `${first}–${last}`);
const clock = (seconds: number) => { const s = Math.round(seconds); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };

export function stemWords({ files, without }: Stems) {
  const why = (w: Stems["without"][number]) => (w.why === "muted" ? `${w.name} is muted, so it has none.` : w.why === "silent" ? `${w.name} is silent, so it has none.`
    : w.why === "nowhere" ? `${w.name} goes nowhere, so it has none.` : `${w.name} only goes to ${and(w.into!)}, so it’s in ${w.into!.length > 1 ? "their files" : `${w.into![0]}’s file`}.`);
  return [files ? `${count(files, "file")}, one for each track.` : "No track would get a file.", ...without.map(why)].join(" ");
}

const NAMED = 3; // so many settings are named. Of more, the first two
const some = (all: string[]) => (all.length > NAMED ? `${all[0]}, ${all[1]} and ${all.length - 2} more` : and(all));
const OFF = ["Automation is off on ", ", but the file follows it. Re-enable it to hear what the file will have."] as const;
const movedEnd = (all: Apart[]) => (all.length === 1 ? ` was moved while playing, and that isn’t in the song. The file has ${all[0]!.has}.` : " were moved while playing, and that isn’t in the song. The file has them as the song does.");

const KEEP = "“Capture”";
const runEnd = (n: number) => ` ${n === 1 ? "is" : "are"} running. The file only has what ${n === 1 ? "it gives" : "they give"} where you’ve captured it. To have ${n === 1 ? "it" : "them"} there, use ${KEEP} first.`;
const ranEnd = (n: number) => ` ${n === 1 ? "was" : "were"} running. The file only has what ${n === 1 ? "it" : "they"} gave where that was captured. Use ${KEEP}, then export again to have ${n === 1 ? "it" : "them"} there.`;

/** Some names in a sentence. With many, the rest are behind a button. */
function Named({ all, onAll }: { all: string[]; onAll: () => void }) {
  const [open, setOpen] = useState(false);
  if (open || all.length <= NAMED) return <>{and(all)}</>;
  return <>{all[0]}, {all[1]} and <button type="button" className="more" onClick={() => { setOpen(true); onAll(); }}>{all.length - 2} more</button></>;
}

/** Above Export: what the file will have otherwise than what's heard now. When the button for it goes, or "3 more" does, the
 *  keyboard goes to Export. `onChange` gets the words once they're others than when the form was opened. */
function Differs({ all, players, id, onBack, onChange }: { all: readonly Apart[]; players: string[]; id: string; onBack: () => void; onChange: (words: string) => void }) {
  const off = all.filter((a) => a.has === undefined).map((a) => a.name), moved = all.filter((a) => a.has !== undefined), names = moved.map((a) => a.name);
  const words = [off.length && OFF[0] + some(off) + OFF[1], moved.length && some(names) + movedEnd(moved), players.length && some(players) + runEnd(players.length)].filter(Boolean).join(" ");
  const told = useRef(words);
  useEffect(() => { if (told.current !== words) onChange((told.current = words)); }, [words]);
  return <>
    {off.length > 0 && <p id={`${id}off`}>{OFF[0]}<Named all={off} onAll={toExport} />{OFF[1]}</p>}
    {off.length > 0 && <BackOn onPress={onBack} />}
    {moved.length > 0 && <p id={`${id}moved`}><Named all={names} onAll={toExport} />{movedEnd(moved)}</p>}
    {players.length > 0 && <p id={`${id}players`}><Named all={players} onAll={toExport} />{runEnd(players.length)}</p>}
  </>;
}
const toExport = () => document.querySelector<HTMLElement>(".export-form .buttons .main:not(:disabled), .export-form .buttons .quiet")?.focus({ focusVisible: true } as FocusOptions);

function BackOn({ onPress }: { onPress: () => void }) {
  const at = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const here = at.current!;
    return () => { if (here.contains(document.activeElement)) toExport(); };
  }, []);
  return <span ref={at} className="back-on"><Button kind="quiet" onPress={onPress}>Re-enable automation</Button></span>;
}

/** What the "Done" row says. */
function doneWords(e: Extract<Exporting, { how: "done" }>) {
  const silent = e.silent?.map(barsIn) ?? [], one = silent.length === 1 && e.silent![0]!.first === e.silent![0]!.last;
  return [
    `${clock(e.seconds)}.`,
    e.files !== undefined && `${count(e.files, "file")}. Master’s effects aren’t in them.`,
    silent.length > 0 && `${one ? "Bar" : "Bars"} ${and(silent)} ${one ? "is" : "are"} silent.`,
    e.bars && `${e.bars.first === e.bars.last ? `Bar ${e.bars.first} loops` : `Bars ${barsIn(e.bars)} loop`}, with no tail.`,
    e.over > 0 && `${count(e.over, "sample")} went over 0 dB and ${e.over === 1 ? "was" : "were"} clipped.`,
    e.still_sounding && "It never went quiet, so it fades out 30 s after the last clip.",
    !!e.broke?.length && `${and(e.broke)} broke on the way, and ${e.broke.length > 1 ? "are" : "is"} missing from there on.`,
    !!e.off?.length && `Automation was off on ${some(e.off)}. The file follows it.`,
    !!e.moved?.length && `${some(e.moved)} had been moved while playing. The file has ${e.moved.length > 1 ? "them" : "it"} as the song does.`,
    !!e.players?.length && some(e.players) + ranEnd(e.players.length),
    e.folder === undefined ? "In Exports, with your songs." : `In ${e.folder}.`,
  ].filter(Boolean).join(" ");
}

const named = (e: Exporting) => (e.by_name ? `${e.by_name}: ${e.name}` : e.name);
const isGoing = (e: Exporting) => e.how === "waiting" || e.how === "going";
const OPEN = ".open-export button, .export-form select", CHOOSE = ".export-form [data-choose]";
const EXPORTS: ReturnType<SaveIn["state"]> = { picking: false }, never = () => () => {};

export function Export({ song, act, state, set }: { song: Song; act: Act; state: ExportState; set: (change: (was: ExportState) => ExportState) => void }) {
  const all = song.exports ?? [], { form, asked, closed } = state, at = useRef<HTMLElement>(null);
  const [sending, setSending] = useState(false), [focus, setFocus] = useState<string>();
  const saveIn = act.saveIn, { chosen, picking } = useSyncExternalStore(saveIn?.watch ?? never, saveIn?.state ?? (() => EXPORTS));
  const [unpicked, setUnpicked] = useState<{ id: number; why: string }>(); // the dialog refused after "Choose folder…"
  // Once what it's for is there.
  useEffect(() => {
    const found = focus && at.current?.querySelector<HTMLElement>(focus);
    if (!found) return;
    found.focus({ focusVisible: true } as FocusOptions);
    setFocus(undefined);
  });
  // A dawai that started again counts from 1, so what's gone from the list is forgotten.
  useEffect(() => {
    const there = new Set(all.map((e) => e.export));
    if ([...closed, ...asked.keys()].some((id) => !there.has(id))) set((was) => ({ ...was, closed: new Set([...was.closed].filter((id) => there.has(id))), asked: new Map([...was.asked].filter(([id]) => there.has(id))) }));
  }, [song.exports]);
  const [unshown, setUnshown] = useState<{ id: number; why: string }>(), showing = useRef(false);
  const show = async (id: number) => {
    if (showing.current) return; // a double click
    showing.current = true;
    setUnshown(undefined);
    const why = await act.showExport?.(id);
    showing.current = false;
    if (why) setUnshown({ id, why });
  };
  // Said once, when one ends while this is shown.
  const [said, say] = useState(""), differs = useId(), before = useRef(new Map(all.map((e) => [e.export, e.how])));
  useEffect(() => {
    const ended = all.filter((e) => !isGoing(e) && before.current.get(e.export) !== e.how);
    before.current = new Map(all.map((e) => [e.export, e.how]));
    // A failure is read out by its own box.
    for (const e of ended) if (e.how !== "failed") say(e.how === "done" ? `${named(e)} is exported.` : `${named(e)} was cancelled.`);
  }, [song.exports]);

  const inSong = song.tracks.some((t) => t.placed.some((p) => !p.waiting));
  const change = (more: Partial<Form>) => set((was) => (was.form ? { ...was, form: { ...was.form, wrong: undefined, ...more } } : was));
  const close = (id: number) => { set((was) => ({ ...was, closed: new Set(was.closed).add(id) })); setFocus(OPEN); };
  const open = (stems: boolean) => {
    set((was) => ({ ...was, form: { stems, some: false, first: "1", last: String(song.bars), depth: "24-bit", rate: 48000 } }));
    setFocus(".export-form select");
  };
  const shut = (stems: boolean) => { set((was) => ({ ...was, form: undefined })); setFocus(`.open-export button[data-stems="${stems}"]`); };
  const formOf = ({ stems, bars, name, depth, rate }: Asks["export"]): Form => ({ stems: !!stems, some: !!bars, first: String(bars?.first ?? 1), last: String(bars?.last ?? song.bars), name, depth, rate });
  // `fromForm`: the form asked. "Try again" doesn't, and leaves alone what's being filled in unless it's refused.
  const send = async (what: Asks["export"], fromForm = true) => {
    setSending(true);
    const answer = await act.startExport?.(what);
    setSending(false);
    if (!answer) return;
    if ("export" in answer) {
      set((was) => ({ ...was, ...(fromForm && { form: undefined }), asked: new Map(was.asked).set(answer.export, what) }));
      setFocus(`[data-export="${answer.export}"] button`);
    } else {
      // dawai was started again, and doesn't know the folder.
      if (answer.field === "folder") saveIn?.useExports();
      set((was) => ({ ...was, form: { ...((fromForm && was.form) || formOf(what)), wrong: { text: answer.wrong, field: answer.field } } }));
    }
  };
  // "Choose…", in the form.
  const choose = async () => {
    change({});
    const got = await saveIn!.choose();
    if (got.wrong) change({ wrong: { text: got.wrong, field: "folder" } });
    else if (got.name !== undefined) say(`Save in ${got.name}.`);
    setFocus(CHOOSE);
  };
  const toExports = () => {
    saveIn!.useExports();
    change({});
    say("Save in Exports.");
    setFocus(CHOOSE);
  };
  // "Choose folder…", on one that failed: the same again, into what's chosen.
  const elsewhere = async (id: number) => {
    setUnpicked(undefined);
    const got = await saveIn!.choose();
    if (got.wrong) return setUnpicked({ id, why: got.wrong });
    if (got.folder === undefined) return;
    close(id);
    void send({ ...asked.get(id)!, folder: got.folder }, false);
  };

  const number = (text: string) => (/^\s*\d+\s*$/.test(text) && +text >= 1 && +text <= song.bars ? +text : undefined);
  const first = form?.some ? number(form.first) : 1, last = form?.some ? number(form.last) : 1;
  const outside = `Type a bar from 1 to ${song.bars}.`;
  const lastWrong = last === undefined ? outside : first !== undefined && form?.some && last < first ? "That’s before the first bar." : undefined;
  const stems = form?.stems ? act.exportStems?.() : undefined;
  const apart = (song.apart ?? []).filter((a) => !(form?.stems && a.master));
  // dawai says where each one's clip is, and here are the bars that are being chosen.
  // What's exported is the song as written, so also an end that still waits.
  const ends = song.endComing ? song.endComing.at : song.end;
  const from = form?.some && first !== undefined ? startOf(song, first) : 0, to = form?.some && last !== undefined ? startOf(song, last + 1) : Infinity;
  const players = (song.leftOut ?? []).filter((p) => !(form?.stems && p.master) && (!p.between || (p.between.from < to && p.between.to > from))).map((p) => p.name);
  const submit = () => {
    if (!form || sending || first === undefined || lastWrong || (form.stems && !stems?.files)) return;
    const name = form.name?.trim();
    void send({ depth: form.depth, rate: form.rate, ...(name && { name }), ...(form.some && { bars: { first, last: last! } }), ...(form.stems && { stems: true as const }), ...(chosen && { folder: chosen.folder }) });
  };

  const shown = all.filter((e) => !closed.has(e.export) && e.how !== "cancelled");
  return (
    <section className="export" ref={at} aria-label="Export">
      <Heading>{!form ? "Export" : form.stems ? "Export stems" : "Export WAV"}</Heading>
      {!inSong ? <p className="none">There’s nothing in the song yet. Add clips to Song, or use “Capture”. Then export.</p>
        : !form ? <span className="open-export">
          <Button data-stems="false" onPress={() => open(false)}>Export WAV…</Button>
          <Button data-stems="true" onPress={() => open(true)}>Export stems…</Button>
        </span>
        : <div className="export-form">
          <div className="pair"><span aria-hidden>Bars</span><Menu label="Bars" options={WHAT} value={WHAT[form.some ? 1 : 0]} onChoose={(v) => change({ some: v === WHAT[1] })} /></div>
          {form.some && <>
            <div className="halves">
              <Field label="From bar" value={form.first} problem={first === undefined ? outside : undefined} onChange={(v) => change({ first: v })} onEnter={submit} />
              <Field label="To the end of bar" value={form.last} problem={lastWrong} onChange={(v) => change({ last: v })} onEnter={submit} />
            </div>
            {form.wrong?.field === "bars" && <p className="problem" role="alert">{form.wrong.text}</p>}
            <p className="dim">It’s cut at the last bar line, so it loops.</p>
          </>}
          <div className="pair"><span aria-hidden>Quality</span><span className="halves">
            <Menu label="Bits" options={DEPTHS} value={form.depth} onChoose={(depth) => change({ depth })} />
            <Menu label="Sample rate" options={RATES} value={RATES[form.rate === 48000 ? 0 : 1]} onChoose={(v) => change({ rate: v === RATES[0] ? 48000 : 44100 })} />
          </span></div>
          <Field label={form.stems ? "Folder name" : "File name"} value={form.name ?? (form.stems ? `${song.name} stems` : song.name)} problem={form.wrong?.field === "name" ? form.wrong.text : undefined} onChange={(name) => change({ name })} onEnter={submit} />
          {!saveIn ? <p>In the folder Exports, with your songs.</p>
            : <div className="pair save-in"><span aria-hidden>Save in</span><span className="into">
              <span className="folder" {...hinted(chosen ? chosen.name : "In the folder with your songs.")}>{chosen?.name ?? "Exports"}</span>
              <Button kind="quiet" data-choose label="Choose a folder to save in" disabled={picking} onPress={() => void choose()}>Choose…</Button>
              {chosen && <Button kind="quiet" onPress={toExports}>Use Exports</Button>}
            </span></div>}
          {form.wrong?.field === "folder" && <Refusal text={form.wrong.text} onClose={() => { change({}); setFocus(CHOOSE); }} />}
          {!form.some && <p className="dim">{ends === undefined ? "It ends" : `It ends at ${endWords(song, ends)},`} when the last echo has gone.</p>}
          {stems && <><p>{stemWords(stems)}</p><p className="dim">Together they make the mix as it is before Master’s level and limiter.</p></>}
          <p className="dim">The song as written. Launched clips and players are left out until you capture them. Solo is ignored.</p>
          {form.wrong && form.wrong.field !== "name" && form.wrong.field !== "bars" && form.wrong.field !== "folder" && <Refusal text={form.wrong.text} onClose={() => change({})} />}
          <Differs key={String(form.stems)} all={apart} players={players} id={differs} onBack={act.allBack} onChange={say} />
          <span className="buttons">
            <Button kind="main" aria-describedby={apart.length || players.length ? `${differs}off ${differs}moved ${differs}players` : undefined} disabled={sending || (!!form.stems && !stems?.files)} onPress={submit}>{stems?.files ? `Export ${count(stems.files, "file")}` : "Export"}</Button>
            <Button kind="quiet" onPress={() => shut(form.stems)}>Cancel</Button>
          </span>
        </div>}
      {shown.filter(isGoing).map((e) => <div key={e.export} data-export={e.export}>
        <Progress name={named(e)} done={e.how === "going" ? e.done : 0} text={e.how === "going" ? `${Math.floor(e.done * 100)} %` : "Waiting"} onCancel={() => { act.cancelExport?.(e.export); setFocus(OPEN); }} />
      </div>)}
      {shown.map((e) => e.how === "failed" && <div key={e.export} data-export={e.export}>
        <Refusal failed="Export failed." text={`${named(e)}: ${e.why}. No file was left behind.`} onClose={() => close(e.export)}
          actions={asked.has(e.export) ? [
            { name: "Try again", onPress: () => { close(e.export); void send(asked.get(e.export)!, false); } },
            ...(saveIn ? [{ name: "Choose folder…", onPress: () => void elsewhere(e.export) }] : []),
          ] : []} />
        {unpicked?.id === e.export && <Refusal text={unpicked.why} onClose={() => setUnpicked(undefined)} />}
      </div>)}
      {shown.some((e) => e.how === "done") && <List label="Exported">
        {[...shown].reverse().map((e) => e.how === "done" && <Row key={e.export} title={named(e)} when="Done" what={doneWords(e)}
          refusal={unshown?.id === e.export ? { text: unshown.why, onClose: () => setUnshown(undefined) } : undefined}>
          {act.showExport && <Button small label={`Show in Finder: ${named(e)}`} onPress={() => void show(e.export)}>Show in Finder</Button>}
          <Button small kind="quiet" label={`Close: ${named(e)}`} onPress={() => close(e.export)}>Close</Button>
        </Row>)}
      </List>}
      <p className="unseen" role="status">{said}</p>
    </section>
  );
}
