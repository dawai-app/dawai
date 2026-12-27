// What a person does in the views, as requests to dawai, and what to say when one didn't happen.
import { exportActs } from "./exports.ts";
import { measureActs } from "./measuring.ts";
import { barAt, startOf } from "../views/bars.ts";
import { channels, type Act, type Said, type SentOn, type Song, type Way } from "../views/model.ts";
import { fillActs } from "./fills.ts";
import { backOnNotice } from "./off.ts";
import { madeByOther, removedBy } from "./who.ts";
import { stoppedSays } from "./stopped.ts";
import { pointActs } from "./points.ts";
import { clipActs } from "./clips.ts";
import type { Dawai, Outcome } from "./dawai.ts";
import type { Asks, Ref, Refused, Step } from "./messages.ts";
import type { Id } from "./records.ts";
import { byName, peopleOf, Shapes } from "./now.ts";
import { lineOf, linesWith, sayable, waysTo } from "./refused.ts";
import { byOrder, nameOf, reader } from "./shown.ts";
import { boxActs } from "./boxes.ts";
import { drumActs } from "./drums.ts";
import { recordingActs } from "./recordings.ts";
import { macroActs } from "./macros.ts";
import { keepActs } from "./keep.ts";
import { noteActs } from "./notes.ts";
import { listening, quiet } from "./listen.ts";
import { trackActs } from "./tracks.ts";
import { atPlace, signs, asValue, written } from "./units.ts";
import { rampActs } from "./ramps.ts";
import { recordActs } from "./record.ts";
import { sampleActs } from "./samples.ts";

/** `say`: a notice at the bottom. The same `id` again takes its place, and `unsay` takes it away. `refuse`: under a row, until it's closed. `gesture`:
 *  another number after each press or key is let go, so a whole drag is one thing to undo. `letGo`: when what's down now is let
 *  go, or nothing if nothing is. It says `back` if the person gave up, with Escape. `elsewhere`: the person has gone
 *  on to something else than the name they typed. `panelOpen`: the panel for tempo, signature and key is still there to say what went
 *  wrong. `startAgain`: starts dawai, once it has stopped. `before`: what's down now went down in the song before this one. */
export interface Window {
  /** The code of the ready-made players. */
  ready?: { vary: string; repeat: string }; say: (m: Said) => void; refuse: (row: string, why?: string, more?: { needs?: string[]; ways?: Way[] }) => void; gesture: () => number; letGo: () => Promise<"back" | undefined> | undefined; elsewhere: () => boolean; before: () => boolean; panelOpen?: () => boolean; unsay?: (id: string) => void; quit?: string; startAgain?: () => void; copies?: (copy?: Copying) => void }

/** A copy of the song that this window has asked for. */
export interface Copying { name: string; hadChanges: boolean }

/** What Play was last asked for, while that has no answer. It's kept by connection: what `acting` gives is made anew after a
 *  break, and a press held through it still counts. */
const lastPlay = new WeakMap<Dawai, { heard: boolean }>();
/** How many clips were off a bar line before the change that the notice about them is for. */
const fewest = new WeakMap<Dawai, number>();

/** What was done to what: “Bass” wasn’t *changed*, while you were *changing* “Bass”. */
interface What { name: string; done: string; doing: string; bare?: boolean }
const changed = (name: string): What => ({ name, done: "changed", doing: "changing" });
/** In quote marks, unless it's no name, such as “your last change”. `within` a sentence, that starts small. */
const called = ({ name, bare }: What, within?: boolean) => (!bare ? `“${name}”` : within ? name[0]!.toLowerCase() + name.slice(1) : name);
/** How many clips on the timeline don't start on a bar line. */
const offBar = (song?: Pick<Song, "time" | "tracks">) => song?.tracks.reduce((n, t) => n + t.placed.filter((p) => !p.waiting && Math.abs(startOf(song, barAt(song, p.from)) - p.from) > 0.001).length, 0) ?? 0;
/** Whether no more clips are off a bar line than before the change whose notice says they are, whoever put them back. */
export const linedUp = (dawai: Dawai) => offBar(dawai.known().music) <= (fewest.get(dawai) ?? 0);
const and = (all: string[]) => all.join(" and ");
/** dawai's sentences as the window shows them: can’t for its can't, and a note such as "Ab1" as "A♭1". */
export const curly = (text: string) => signs(text.replace(/(?<=\p{L})'(?=\p{L})/gu, "’"));
export const sentence = (text?: string) => (text ? ` ${curly(text)}${/[.!?…]$/.test(text) ? "" : "."}` : "");
export const reason = (why: { wrong: string; fix?: string }) => (sentence(why.wrong) + sentence(why.fix)).trim();

/** The notices for requests that didn't happen. A break in the connection can end several at once, and that's one notice. */
export function telling(say: Window["say"], dawai?: Dawai) {
  let broken: { what: What; is: "unknown" | "not made" }[] = [];
  const flush = () => {
    // A drag is many requests, and one thing to say. If nobody knows what became of one of them, that's what counts.
    const each = new Map<string, (typeof broken)[number]>();
    for (const b of broken) { const id = `${b.what.done} ${b.what.name}`; if (each.get(id)?.is !== "unknown") each.set(id, b); }
    broken = [...each.values()];
    for (const is of ["not made", "unknown"] as const) {
      const all = broken.filter((b) => b.is === is), [first] = all;
      if (!first) continue;
      const one = all.length === 1, { done, doing } = first.what, name = called(first.what);
      say({ id: `broken ${is}`, stays: true, text: is === "not made"
        ? one ? `${name} wasn’t ${done}. The connection to dawai broke.` : `${all.length} of your changes weren’t made. The connection to dawai broke.`
        : one ? `The connection broke while you were ${doing} ${called(first.what, true)}. Check whether it ${done === "removed" ? "is gone" : "happened"}.` : `The connection broke while you were making ${all.length} changes. Check whether they’re there.` });
    }
    broken = [];
  };
  return (outcome: Outcome, what: What) => {
    if (outcome.is === "refused") {
      const { along } = outcome, nor = along ? `, nor the ${along === 1 ? "change" : `${along} changes`} you made to it` : "";
      // A notice has room for one button: the first thing in the way of an undo.
      const back = what.done === "undone" || what.done === "redone", way = back && dawai ? waysTo(outcome.why, dawai)[0] : undefined;
      say({ id: `refused ${what.done} ${what.name}`, stays: true, text: `${called(what)} wasn’t ${what.done}${nor}. ${reason(back ? sayable(outcome.why) : outcome.why)}`, ...(way && { way }) });
    } else if (outcome.is === "unknown" || outcome.is === "not made") {
      if (!broken.length) queueMicrotask(flush);
      broken.push({ what, is: outcome.is });
    }
  };
}

/** The ready-made players, as "Add player" names them. */
export const READY = { vary: "Vary the notes", repeat: "Repeat some notes" } as const;

export type Notice = ReturnType<typeof noticing>;
/** What Cmd Z or Shift Cmd Z did, or why not. It goes by itself also when it was refused, so that a few in a row don't pile up.
 *  Going back over the undo of somebody else's change is bringing that back. */
const wentBack = (dawai: Dawai, say: Window["say"], which: "undo" | "redo", o: Outcome & { is: "done" | "refused" | "nothing" }) => {
  const id = `back ${++backs}`;
  if (o.is === "nothing") return say({ id, text: `There’s nothing of yours to ${which}.` });
  const { happened, people, you } = dawai.known(), number = o.is === "done" ? o.number : o.tried, lines = number === undefined ? [] : linesWith(happened, number), [line] = lines;
  const theirs = line && line.change.who !== you, did = !theirs ? (which === "undo" ? "Undone" : "Redone") : which === "undo" ? "Brought back" : "Undone";
  const who = theirs ? `${people.find((p) => p.id === line.change.who)?.name ?? "Someone"} ` : "";
  const what = line && (lines.length > 1 ? `${lines.length} changes` : `${who}${lineOf(line)}`);
  // `change`: it goes once that undo or redo is taken back, by anyone.
  if (o.is === "done") return say({ id, text: `${did}${sentence(what).replace(/^ /, ": ") || "."}`, change: o.number });
  const [way] = waysTo(o.why, dawai);
  say({ id, text: `Not ${did.toLowerCase()}${sentence(what).replace(/^ /, ": ") || "."} ${reason(sayable(o.why))}`, ...(way && { way }) });
};
let backs = 0; // each has an id of its own, so each has its full time

/** A notice about a change, with the way back from it. `number`: that change, and the notice goes once it's undone. `name`:
 *  what's said not to be undone, if the way back doesn't work. */
export const noticing = (dawai: Dawai, ask: Dawai["ask"], tell: ReturnType<typeof telling>, { say, unsay }: Pick<Window, "say" | "unsay">) =>
  (id: string, text: string, number?: number, { back = "Undo", name, clip, put, stays, lane }: { back?: string; name?: string; clip?: string; put?: Said["put"]; stays?: boolean; lane?: Said["lane"] } = {}) => {
    const way = number !== undefined && dawai.known().takes.has("undo") ? { change: number, actions: [{ name: back, onPress: () => {
      unsay?.(id);
      void ask("undo", { number }).then((o) => tell(o, { ...(name === undefined ? { name: "That change", bare: true } : { name }), done: "undone", doing: "undoing" }));
    } }] } : { actions: [] };
    say({ id, text, ...(clip !== undefined && { clip }), ...(put && { put }), ...(stays && { stays }), ...(lane && { lane }), ...way });
  };

export function acting(dawai: Dawai, { say, refuse, gesture, letGo, elsewhere, before, panelOpen, unsay, quit: how, startAgain, ready, copies = () => {} }: Window): Act {
  // Two songs use the same ids. So what's asked in one song never reaches the next, nor does what a key held since then asks there.
  const { songs } = dawai.known(), here = () => dawai.songs === songs && !before(), gone = () => Promise.resolve<Outcome>({ is: "gone" });
  const ask: Dawai["ask"] = (is, more) => (here() ? dawai.ask(is, more) : gone()), change: Dawai["edit"] = (...all) => (here() ? dawai.edit(...all) : gone());
  const { song } = dawai, tell = telling(say, dawai), { takes } = dawai.known(), notice = noticing(dawai, ask, tell, { say, unsay });
  const edit = (what: What, steps: Step[], group?: string) => change(steps, group, group ? letGo() : undefined).then((o) => (tell(o, what), o));
  const own = (track: string, is: string) => song.naming(track as Ref, "node").find((n) => n.in === track && n.own && n.is === is);
  /** A node in the song, or the one with the level of a track that's removed but still heard. */
  const nodeOf = (id: string) => song.is(id as Ref, "node") ?? dawai.known().going.find((g) => g.strip?.id === id)?.strip;
  /** A removal that was waited for has happened, so what's refused about that track needn't be said: it's off the screen. */
  const left = (track: string, o: Outcome) => o.is === "refused" && !song.is(track as Ref, "track") && !dawai.known().waiting.some((w) => w.tracks.includes(track as Id));
  /** Every track's sound as it's shown, and Master's. */
  const sounds = () => { const { music } = dawai.known(); return music ? channels(music) : []; };
  /** What a box is called on screen. */
  const named = (id: string) => { const n = song.is(id as Ref, "node"), t = sounds().flatMap((x) => [...x.nodes, ...x.controls]).find((x) => x.id === id); return t?.name ?? (n ? nameOf(n, dawai.known().nodes.find((x) => x.id === n.is)) : song.is(id as Ref, "track")?.name); };
  let turning: string | undefined; // the last drag
  /** A send being made, or the one last made by a hand. `level`: where that hand has its knob now. */
  let sent: { from: string; to: string; group: string; level: number; busy: boolean } | undefined;
  const sendScale = () => dawai.known().nodes.find((n) => n.id === "feed")?.settings.find((s) => s.id === "level");
  /** Turns a knob, by the setting's own name or its place among the node's. */
  const turn = (id: string, which: string | number, at: number, called?: string, exact?: number): Promise<Outcome> | undefined => {
    const node = nodeOf(id), isGone = !!node && !song.is(node.id, "node"), all = dawai.known().nodes.find((n) => n.id === node?.is)?.settings, s = typeof which === "number" ? all?.[which] : all?.find((x) => x.id === which);
    if (!node || !s || s.unit === "sample" || s.unit === "text") return;
    const what = changed(called ?? `${named(id)} ${s.name}`), step = { set: node.id as Id, field: `set.${s.id}`, now: exact === undefined ? atPlace(s, at) : asValue(s, exact) }, group = `turn ${gesture()} ${node.id} ${s.id}`, until = letGo() ?? (isGone ? Promise.resolve(undefined) : undefined), { now } = step; // what's gone takes a hand and no edit, also from a double-click
    if (typeof now !== "number" || !until || !takes.has("turn") || !here()) return edit(what, [step], group);
    // Every move gives the same end, which is told once.
    const made = dawai.turn({ ...step, now }, group, until);
    const going = isGone && dawai.known().going.find((g) => g.strip?.id === id)?.track.id;
    if (group !== turning) void made.then((o) => { if (!going || !left(going, o)) tell(o, what); });
    turning = group;
    return made;
  };
  /** Why dawai didn't send or move a track, and who else had just done what's in the way. */
  const refusedSend = (refusal: Refused): SentOn => {
    const { happened, people, you } = dawai.known(), why = refusal.why === "in_the_way" ? "there" : refusal.why === "loop" ? "loop" : "other";
    const by = madeByOther(happened, why === "loop" ? (refusal.causes ?? []).flatMap((c) => c.id ?? []) : refusal.id ? [refusal.id] : [], you);
    return { refused: why, text: reason(refusal), ...(by && { who: people.find((p) => p.id === by)?.name ?? "Someone" }) };
  };
  const back: NonNullable<Act["back"]> = (which) => void (here() ? dawai.back(which) : gone()).then((o) => {
    if (o.is === "done" || o.is === "refused" || o.is === "nothing") wentBack(dawai, say, which, o);
    else tell(o, { name: "Your last change", bare: true, done: which === "undo" ? "undone" : "redone", doing: which === "undo" ? "undoing" : "redoing" });
  });
  /** A level or a pan of a track, or Master's level. */
  const strip = (track: string, setting: "level" | "pan", value: number, exact?: number) => {
    const going = dawai.known().going.find((g) => g.track.id === track), n = own(track, "level") ?? going?.strip;
    if (n) turn(n.id, setting, value, `${song.is(track as Ref, "track")?.name ?? going?.track.name} ${setting}`, exact);
  };
  /** The field stays open until dawai has said yes. */
  const rename = async (id: string, name: string, group?: string) => {
    const thing = song.get(id as Ref), was = named(id) ?? (thing && "name" in thing ? thing.name : name), o = await change([{ set: id as Ref, field: "name", now: name }], group);
    if (o.is !== "refused") { tell(o, { name: was, done: "renamed", doing: "renaming" }); return; }
    if (!elsewhere()) return reason(o.why);
    tell(o, { name: was, done: "renamed", doing: "renaming" });
  };
  /** A section's new name, or a new section. The field stays open until dawai has said yes. */
  const naming = async (what: What, step: Step) => {
    const o = await change([step]);
    if (o.is === "refused" && !elsewhere()) return reason(o.why);
    tell(o, what);
  };
  const section = (id: string) => song.is(id as Ref, "section");
  /** A change from the panel for tempo, signature and key, or from a mark in the ruler. What's wrong is for the panel to say,
   *  or a notice once it's gone. */
  const mark = async (what: What, steps: Step[]) => {
    const o = await change(steps);
    if (o.is === "refused" && panelOpen?.() !== false) return reason(o.why);
    tell(o, what);
    return undefined;
  };
  /** The same for one that can move bar lines. It says how many more clips start off one now, after `first` if there's more
   *  to say. */
  const bars = async (what: What, steps: Step[], first?: (music: NonNullable<ReturnType<Dawai["known"]>["music"]>) => string) => {
    const before = offBar(dawai.known().music), o = await change(steps);
    if (o.is === "refused" && panelOpen?.() !== false) return reason(o.why);
    tell(o, what);
    const { music } = dawai.known(), more = offBar(music) - before;
    if (o.is !== "done" || !music) return undefined;
    if (more > 0) {
      fewest.set(dawai, before);
      const count = `${more === 1 ? "1 clip no longer starts" : `${more} clips no longer start`} on a bar line.`;
      notice("off bar", first ? `${first(music)} ${count}` : count, o.number, what);
    } else if (first) notice("mark there", first(music), o.number, what);
    return undefined;
  };
  const signature = (id: string) => song.is(id as Ref, "signature");
  const marksWhat = (ids: string[], done: string, doing: string): What => ({ name: ids.some(signature) ? "Signature change" : "Tempo change", done, doing });
  const removeMarks = (ids: string[]) => (ids.some(signature) ? bars : mark)(marksWhat(ids, "removed", "removing"), ids.map((id) => ({ remove: id as Ref })));
  /** Moves a mark of the ruler. What it lands on takes its place, and the start is never replaced. */
  const moveMarks = async (ids: string[], at: number) => {
    const { music } = dawai.known(), signs = ids.some(signature);
    if (!music) return;
    if (at < 0.001) return void say({ id: "no mark at start", text: `The ${signs ? "signature" : "tempo"} at the start can’t be replaced. Change it in the panel instead.` });
    // What's there now, looked up before asking, by kind: the signature first.
    const moved: string[] = [], replaced: string[] = [];
    const replaces = <T extends { id: string; at: number }>(all: T[], words: (x: T) => string) => {
      const one = all.find((x) => ids.includes(x.id)), there = all.find((x) => !ids.includes(x.id) && Math.abs(x.at - at) < 0.001);
      if (one && there) { moved.push(words(one)); replaced.push(words(there)); }
    };
    replaces(music.signatures, (s) => `${s.top}/${s.bottom}`);
    replaces(music.tempos, (t) => `${t.bpm} bpm`);
    const what = marksWhat(ids, "moved", "moving"), steps: Step[] = [{ do: "move_marks", moves: ids.map((id) => ({ id: id as Ref, at })) }];
    const took = replaced.length ? (now: NonNullable<typeof music>) => `${and(moved)} took the place of ${and(replaced)} at bar ${barAt(now, at)}.` : undefined;
    if (signs) return void (await bars(what, steps, took));
    const o = await change(steps);
    tell(o, what);
    const now = dawai.known().music;
    if (o.is === "done" && took && now) notice("mark there", took(now), o.number, what);
  };
  /** Refused, the row says why, and which waiting changes need it. If it came too late the row has gone, so that's a notice. */
  const cancel = async (id: string) => {
    const key = `cancel ${id}`, was = dawai.known().waiting.find((w) => String(w.number) === id), name = was ? signs(was.title) : "The change";
    refuse(key);
    const o = await ask("cancel", { number: Number(id) });
    if (o.is !== "refused") return tell(o, { name, done: "cancelled", doing: "cancelling" });
    const { waiting, people, you, happened } = dawai.known();
    if (was && !waiting.some((w) => w.number === was.number)) {
      // It landed if its moment has passed, and nobody undid it first. A beat's slack: where the song is here is worked out.
      const undone = happened.some((h) => h.change.edit === was.number && h.undone);
      const at = !undone && was.lands && dawai.running() >= was.lands.running - 1 ? was.lands.at : undefined, music = dawai.known().music;
      const landed = at === undefined || !music ? "It’s no longer waiting." : `It landed at bar ${barAt(music, at)}.`;
      return notice("too late", `Too late to cancel “${name}”. ${landed}`, at !== undefined && !was.cue ? was.number : undefined, { name, stays: true });
    }
    const causes = new Set(o.why.causes?.map((c) => c.number)), needing = waiting.filter((w) => causes.has(w.number) && String(w.number) !== id);
    if (!needing.length) return refuse(key, reason(o.why));
    const who = peopleOf({ people, you }, new Shapes()); // only for the names
    // Not `causes_in_all`: that counts each thing in the way, and one change can put many there, such as 16 notes.
    refuse(key, `Not cancelled. ${needing.length === 1 ? `${byName(needing[0]!, who.get(needing[0]!.who))}, needs it.` : `${needing.length} later changes need it.`}`, { needs: needing.map((w) => String(w.number)) });
  };
  /** Refused, the line says so, with what's in the way of it. */
  const undo = async (key: string, h: ReturnType<Dawai["known"]>["happened"][number]) => {
    refuse(key);
    const o = await ask("undo", { number: h.undone?.by ?? h.redone ?? h.change.edit }), [done, doing] = h.undone ? ["redone", "redoing"] : ["undone", "undoing"];
    if (o.is !== "refused") return tell(o, { name: signs(h.together ?? h.change.called ?? h.change.title), done: done!, doing: doing! });
    refuse(key, `Not ${done}. ${reason(sayable(o.why))}`, { ways: waysTo(o.why, dawai) });
  };
  const loops = (what: Asks["loop"]) => void ask("loop", what).then((o) => { if (o.is === "refused") say({ id: "no loop", stays: true, text: `${"from" in what ? "Those bars don’t loop" : "The loop is as it was"}. ${reason(o.why)}` }); });
  const nothing = () => {};
  const whose = (id: string) => { const { people, you } = dawai.known(); return id === you ? "Your" : `${people.find((p) => p.id === id)?.name ?? "Someone"}’s`; };
  const holds = (id: string) => dawai.known().people.find((p) => p.id === id)?.name ?? "Someone";
  /** "Re-enable automation". What it ended is in the line dawai keeps of it, which comes before the answer. */
  const allOn = () => {
    const newest = dawai.known().turnedOn[0]?.id ?? 0;
    void ask("give_back", { all: true }).then((o) => {
      const { turnedOn, you } = dawai.known(), line = o.is === "done" ? turnedOn.find((t) => t.id > newest && t.who === you) : undefined;
      const text = line && backOnNotice(line.ended.map((e) => ({ ...e, whose: whose(e.by) })), line.left.map((l) => ({ ...l, who: holds(l.by) })), line.more);
      if (text) say({ id: "back on", text });
      else tell(o, { name: "Automation", done: "re-enabled", doing: "re-enabling" });
    });
  };
  /** "Turn back on" or "Back to 35 %", for one setting. What it ends is read from what dawai has said just before the press:
   *  a ramp on its way, or the setting's own player, which stops. Your own goes unsaid, since you can see it end. */
  const giveBack = (what: { set: Id; field: string }) => {
    const { taken, you } = dawai.known(), t = taken.find((t) => t.set === what.set && t.field === what.field), name = dawai.named(what.set, what.field.slice("set.".length));
    const ramp = t?.does === "ramp" && t.ends > dawai.running(), player = t?.does === "player" && t.player !== undefined && dawai.ownPlayer(t.player, what.set, what.field);
    const ended = t && (ramp || player) && t.by !== you ? [{ whose: whose(t.by), name, player }] : [], left = t?.does === "hand" && t.on && t.by !== you ? [{ who: holds(t.by), name }] : [];
    void ask("give_back", what).then((o) => {
      // dawai refuses a setting that somebody else has hold of, and then who that is, is what there is to say.
      const text = o.is === "done" ? backOnNotice(ended) : o.is === "refused" && left.length ? backOnNotice([], left) : undefined;
      if (text) say({ id: "back on", text });
      else tell(o, t?.back === "song" ? { name, done: "put back", doing: "putting back" } : { name: "Automation", done: "re-enabled", doing: "re-enabling" });
    });
  };
  /** When it works, the answer is the other song: what was asked in this one is gone with it. */
  const another = (is: "open_song" | "new_song" | "copy_song", name: string) => ask(is, { name }).then((o) => (o.is === "refused" ? { wrong: curly(reason(o.why)), ...(o.why.field === "name" && { field: true }) }
    : o.is !== "gone" ? { wrong: "The connection to dawai broke, so that may not have happened." }
    : dawai.songs === songs ? { wrong: "dawai stopped and started again, so that may not have happened." } : undefined));
  const cannot = new Set<string>();
  if (!startAgain) cannot.add("startSound"); // nobody here can
  for (const [one, does] of [["loop", ["loop"]], ["undo", ["undo", "back"]], ["cancel", ["cancel"]], ["stop_agents", ["stopAgents"]], ["jump", ["seek"]], ["play", ["play"]], ["pause", ["play"]], ["silence", ["silence"]], ["launch", ["launch", "launchRow"]], ["stop", ["launch", "launchRow"]], ["back", ["backToSong"]], ["solo", ["solo", "clearSolo"]], ["unsolo", ["solo", "clearSolo"]], ["give_back", ["giveBack", "allBack"]], ["keep", ["keep"]], ["keep_notes", ["keepNotes"]], ["make_sample", ["sample", "sampleRound"]], ["cut", ["cutSample"]], ["turn_tempo", ["turnTempo"]], ["give_tempo_back", ["giveTempoBack"]], ["ramp", ["ramp"]], ["stop_ramp", ["stopRamp"]], ["restart", ["restart"]], ["record", ["record"]], ["start", ["player", "startPlayer", "addPlayer"]]] as const) if (!takes.has(one)) for (const d of does) cannot.add(d);
  const { stopRamp, ...ramps } = rampActs({ dawai, ask, tell });
  return {
    setAbout: (text, group) => change([{ set: "song", field: "about", ...(text && { now: text }) }], group).then((o) => (tell(o, { name: "The text about this song", done: "changed", doing: "changing", bare: true }), o)),
    cannot,
    ...ramps,
    ...clipActs({ dawai, change, ask, tell, named, rename, window: { say, unsay, gesture } }),
    ...noteActs({ dawai, ask, change, tell, say, unsay, notice }),
    ...(takes.has("try_sound") && { audition: listening(dawai, ask) }),
    ...pointActs({ dawai, change, tell, notice }),
    ...fillActs({ dawai, change, tell, notice }),
    ...trackActs({ dawai, change, tell, rename, notice, window: { gesture } }),
    ...sampleActs({ dawai, ask, tell, named, notice, say, unsay }),
    ...keepActs({ dawai, ask, tell, say, unsay }),
    ...recordActs({ dawai, ask, tell, notice }),
    ...(takes.has("export") && exportActs({ dawai, ask, reason: (why) => curly(reason(why)), say: (text) => say({ id: "no cancel", stays: true, text }) })),
    ...(takes.has("measure") && measureActs({ dawai, ask, notice: (text, number, stays) => notice("push", text, number, { name: "Push", stays }), tell: (o) => tell(o, { name: "Push", done: "set", doing: "setting" }), reason: (why) => curly(reason(why)), say: (text) => say({ id: "not measured", stays: true, text }) })),
    play: () => {
      if (!here()) return;
      // A press goes by what was last asked, so a second one before the answer takes the first back.
      // While it plays with the sound off, Play turns the sound on.
      const { playing, silent } = dawai.known().playback, { heard } = lastPlay.get(dawai) ?? { heard: playing && !silent }, mine = { heard: !heard };
      lastPlay.set(dawai, mine);
      void ask(heard ? "pause" : "play", {}).then((o) => {
        if (lastPlay.get(dawai) === mine) lastPlay.delete(dawai); // answered, refused or lost: dawai's answer counts again
        if (o.is === "refused") say({ id: "play", stays: true, text: `It didn’t ${heard ? "pause" : "play"}. ${reason(o.why)}` });
      });
    },
    stayQuiet: () => void ask("pause", {}).then((o) => { if (o.is === "refused") say({ id: "stay quiet", stays: true, text: `Agents can still start the music with sound. ${reason(o.why)}` }); }),
    // An emergency stop: it isn't about the song that was open when a key went down, so it's asked even then.
    silence: () => {
      unsay?.("ringing");
      unsay?.("not silenced");
      const mine = { heard: false }; // a Play pressed after this is a Play, also before this is answered
      lastPlay.set(dawai, mine);
      quiet(dawai);
      void dawai.ask("silence", {}).then((o) => {
        if (lastPlay.get(dawai) === mine) lastPlay.delete(dawai);
        if (dawai.known().state === "stopped") return; // it was quit, so nothing plays any more
        const quit = `Quit dawai to stop it.${how ? ` ${how}` : ""}`, fault = dawai.known().state === "fault";
        const text = o.is === "refused" ? (fault ? `The music goes on.${sentence(o.why.wrong)} ${quit}` : `It’s still ringing. ${reason(o.why)}`)
          : o.is === "not made" || o.is === "unknown" ? `The sound may go on, because the connection to dawai broke. ${quit}` : undefined;
        if (text) say({ id: "not silenced", stays: true, text });
      });
    },
    loop: (from, to) => loops({ from, to }),
    switchLoop: (on) => loops({ set: on ? "on" : "off" }),
    removeLoop: () => loops({ set: "remove" }),
    // What's then on each track comes back from dawai, so nothing is shown before it does.
    launch: (track, slot) => {
      // One that's only still heard can be stopped.
      const t = dawai.known().music?.tracks.find((x) => x.id === track) ?? (slot === "stop" ? dawai.known().going.find((g) => g.track.id === track)?.track : undefined);
      if (!t) return;
      if (slot === "stop") return void ask("stop", { track: t.id as Id }).then((o) => { if (!left(t.id, o)) tell(o, { name: t.name, done: "stopped", doing: "stopping" }); });
      const clip = t.clips[slot];
      if (clip?.id) void ask("launch", { clip: clip.id as Id }).then((o) => tell(o, { name: clip.name, done: "launched", doing: "launching" }));
    },
    launchRow: (row) => {
      if (row === "stop") return void ask("stop", { all: true }).then((o) => tell(o, { name: "Stop all", done: "done", doing: "doing" }));
      const r = dawai.song.all("row").sort(byOrder)[row]; // as the grid has them
      if (r) void ask("launch", { row: r.id as Id }).then((o) => tell(o, { name: r.name, done: "launched", doing: "launching" }));
    },
    backToSong: (track) => {
      if (track === undefined) return void ask("back", { all: true }).then((o) => tell(o, { name: "Back to Song", done: "done", doing: "doing" }));
      // One that's only still heard can be given back too.
      const t = dawai.known().music?.tracks.find((x) => x.id === track) ?? dawai.known().going.find((g) => g.track.id === track)?.track;
      if (t) void ask("back", { track: t.id as Id }).then((o) => { if (!left(t.id, o)) tell(o, { name: t.name, done: "given back to the song", doing: "giving back to the song" }); });
    },
    seek: (beat) => void ask("jump", { at: Math.max(0, Math.round(beat * 1000) / 1000) }),
    // "Hear it" on a notice. It's playing, not an edit. In this order, so that with a "back" that waits for a bar line, the jump
    // to one lands both, and the clips aren't heard over the first bar.
    hearIt: async (beat) => {
      const WHAT = { name: "Hear it", done: "done", doing: "doing" };
      if (dawai.known().plays.length) {
        const o = await ask("back", { all: true });
        if (o.is !== "done") return void tell(o, { ...WHAT, name: "Back to Song" });
      }
      const o = await ask("jump", { at: Math.max(0, Math.round(beat * 1000) / 1000) });
      if (o.is !== "done") return void tell(o, WHAT);
      const { playing, silent } = dawai.known().playback;
      if (!playing || silent) tell(await ask("play", {}), WHAT); // with the sound off, this turns it on
      return true;
    },
    level: (track, value, exact) => strip(track, "level", value, exact),
    pan: (track, value, exact) => strip(track, "pan", value, exact),
    mute: (track) => {
      const n = own(track, "mute");
      if (!n) return;
      const muted = n.set?.mute !== true;
      if (muted && track === "main") return; // Master is never muted from here, only let be heard again
      void edit(changed(`${song.is(track as Ref, "track")?.name} mute`), [{ set: n.id, field: "set.mute", now: muted }]);
    },
    macro: (id, value, exact) => turn(id, "value", value, song.is(id as Ref, "node")?.name, exact),
    setting: (track, node, setting, value, control, exact) => {
      const t = sounds().find((x) => x.id === track), n = t?.[control ? "controls" : "nodes"][node];
      if (n) turn(n.id, setting, value, undefined, exact);
    },
    renameMacro: rename,
    renameSample: rename,
    removeSample: async (id) => {
      const name = song.is(id as Ref, "sample")?.name ?? "Recording", o = await change([{ remove: id as Ref }]);
      if (o.is === "refused") return { wrong: o.why.why === "in_use" ? sentence(o.why.wrong.replace(/"([^"]*)"/g, "“$1”")).trim() : reason(sayable(o.why)) };
      tell(o, { name, done: "removed", doing: "removing" });
      if (o.is !== "done") return undefined;
      notice("removed recording", `Removed “${name}”.`, o.number, { name });
      return { gone: true };
    },
    renameBox: (_, box, name) => rename(box, name),
    listen: async (box, from, tap) => {
      if (!song.is(box as Ref, "node")) return;
      const there = song.naming(box as Ref, "cable").filter((w) => w.to === box && w.into === "trigger");
      // Only a track's sound can be taken at another place, and it stays where it was taken.
      const of = from !== undefined && song.is(from as Ref, "track") ? (tap ?? there.find((w) => song.is(w.from, "track"))?.tap ?? "raw") : undefined;
      if (from === undefined && !there.length) return;
      // The cable that's there stays, so it goes as a value does: undo gives back what was heard while an agent's change waits. It's
      // sent also if the song has it like that already, because that can be what waits. If not, dawai does nothing.
      const only = there.length === 1 ? there[0]!.id as Ref : undefined;
      const steps: Step[] = from === undefined || !only
        ? [...there.map((w): Step => ({ remove: w.id as Ref })), ...(from === undefined ? [] : [{ make: { id: "?cable", kind: "cable", from: from as Ref, to: box as Ref, into: "trigger", ...(of && { tap: of }) } } satisfies Step])]
        : [{ set: only, field: "from", now: from as Id }, { set: only, field: "tap", ...(of && { now: of }) }];
      const o = await change(steps);
      // Why not stands beside the box.
      if (o.is === "refused") return reason(o.why);
      tell(o, { name: named(box) ?? "Device", done: "changed", doing: "changing" });
    },
    addSection: (at, name) => naming({ name, done: "added", doing: "adding" }, { make: { id: "?section", kind: "section", at, name } }),
    renameSection: (id, name) => naming({ name: section(id)?.name ?? name, done: "renamed", doing: "renaming" }, { set: id as Ref, field: "name", now: name }),
    moveSection: (id, at) => {
      const s = section(id), { music } = dawai.known();
      if (!s || !music) return;
      const what = { name: s.name, done: "moved", doing: "moving" };
      // Onto where another one starts, it takes that one's place.
      const there = music.sections.find((x) => x.id !== id && Math.abs(x.at - at) < 0.001);
      if (!there) return void edit(what, [{ set: s.id, field: "at", now: at }]);
      const text = `“${s.name}” took the place of “${there.name}” at bar ${barAt(music, at)}.`;
      void change([{ do: "move_marks", moves: [{ id: s.id, at }] }]).then((o) => {
        tell(o, what);
        if (o.is !== "done") return;
        notice("section there", text, o.number, { name: s.name });
      });
    },
    removeSection: (id) => { const s = section(id); if (s) void edit({ name: s.name, done: "removed", doing: "removing" }, [{ remove: s.id }]); },
    setTempo: (id, to) => mark(changed("Tempo"), ["bpm" in to ? { set: id as Ref, field: "bpm", now: to.bpm } : { set: id as Ref, field: "then", now: to.glides ? "line" : "hold" }]),
    addTempo: (at, bpm, glides) => mark(changed("Tempo"), [{ make: { id: "?tempo", kind: "tempo", at, bpm, then: glides ? "line" : "hold" } }]),
    setSignature: (id, to) => bars(changed("Signature"), ["top" in to ? { set: id as Ref, field: "top", now: to.top } : { set: id as Ref, field: "bottom", now: to.bottom }]),
    addSignature: (at, top, bottom) => bars(changed("Signature"), [{ make: { id: "?signature", kind: "signature", at, top, bottom } }]),
    removeMark: (id) => removeMarks([id]),
    moveMarks, removeMarks,
    setKey: (key) => mark(changed("Key"), [{ set: "song", field: "key", ...(key && { now: key }) }]),
    setAim: (aim) => mark(changed("Aim"), [{ set: "song", field: "aim", now: aim }]),
    ...boxActs({ dawai, ask, change, tell, named, notice, say }),
    ...drumActs({ dawai, change, tell, notice }),
    drumRefused: (why) => say({ id: "drum", text: curly(why) }),
    ...recordingActs({ dawai, ask, change, tell, named, notice, window: { gesture, letGo } }),
    addNode: async (is, name, place, where) => {
      const o = await change([{ do: "add_node", as: "?node", is, ...("in" in place ? { in: place.in as Ref } : { after: place.after as Ref }) }]);
      if (o.is === "refused") return { wrong: curly(reason(o.why)) };
      if (o.is !== "done") return void tell(o, { name, done: "added", doing: "adding" });
      notice("added box", curly(`Added ${name} to ${where}.`), o.number, { name });
      return { id: o.ids?.["?node"] };
    },
    ...macroActs({ dawai, change, tell, notice, window: { gesture } }),
    // A ramp under way is stopped where it is. What still waits is cancelled.
    cancel: (id) => (id.startsWith("ramp ") ? stopRamp(id) : void cancel(id)),
    undo: (id) => {
      const h = dawai.known().happened.find((x) => String(x.change.edit) === id);
      if (h) void undo(`undo ${id}`, h);
    },
    back,
    // Stop for one that runs or is on its way, and Start for one that's stopped. Neither is an edit.
    player: (id) => {
      // One that's taken out of the song has its name only in what dawai says of it.
      const is = dawai.known().players.find((p) => p.player === id), stop = !!is && is.state !== "stopped", name = dawai.song.is(id as Ref, "player")?.name ?? is?.name;
      if (name === undefined) return;
      void ask(stop ? "stop" : "start", { player: id as Id }).then((o) => tell(o, stop ? { name, done: "stopped", doing: "stopping" } : { name, done: "started", doing: "starting" }));
    },
    startPlayer: (id) => {
      const name = dawai.song.is(id as Ref, "player")?.name;
      if (name !== undefined) void ask("start", { player: id as Id }).then((o) => tell(o, { name, done: "started", doing: "starting" }));
    },
    // Adding is an edit, with Undo. Starting it isn't one, and is asked for straight after.
    addPlayer: (clip, which) => {
      const c = song.is(clip as Ref, "clip"), code = ready?.[which];
      if (!c || code === undefined) return;
      // A name of its own, so an agent can say which one it means.
      const taken = new Set(song.all("player").map((p) => p.name)), base = READY[which];
      let name: string = base;
      for (let n = 2; taken.has(name); n++) name = `${base} ${n}`;
      const { players, people, you } = dawai.known(), on = `“${name}” is on “${c.name}”`;
      const before = song.naming(c.id, "player").find((p) => players.some((is) => is.player === p.id && is.state !== "stopped"))?.name;
      const player = { id: "?player" as const, kind: "player" as const, name, on: c.id as Ref, code, seed: Math.floor(Math.random() * 1e9), by: people.find((p) => p.id === you)?.name ?? "You" };
      void edit({ name, done: "added", doing: "adding" }, [{ make: player }]).then((o) => {
        const id = o.is === "done" ? o.ids?.["?player"] : undefined;
        if (o.is !== "done" || !id) return;
        notice("added player", `${on}.${before ? ` It takes over from ${before}.` : ""}`, o.number, { name });
        // Why it didn't start comes later, as how it is. While paused it says nothing until Play.
        const stop = dawai.watch(() => {
          const is = dawai.known().players.find((p) => p.player === id);
          if (!song.is(id, "player") || is?.state === "running") return stop();
          if (is?.state !== "stopped" || !is.why) return;
          stop();
          if (is.why.startsWith("Didn’t start: ")) notice("added player", `${on}, but it didn’t start: ${is.why.slice("Didn’t start: ".length)}`, o.number, { name });
        });
        void ask("start", { player: id }).then((s) => tell(s, { name, done: "started", doing: "starting" }));
      });
    },
    // An edit, unlike Stop, so its notice has Undo.
    removePlayer: (id) => {
      const name = dawai.song.is(id as Ref, "player")?.name;
      if (name !== undefined) void edit({ name, done: "removed", doing: "removing" }, [{ remove: id as Ref }]).then((o) => { if (o.is === "done") notice("removed player", `Removed “${name}”.`, o.number); });
    },
    // One edit, which Undo takes back. The player stays stopped then.
    keepNotes: (id) => {
      const player = song.is(id as Ref, "player"), clip = player && song.is(player.on as Ref, "clip");
      if (!player || !clip) return;
      const { name } = player, text = `Converted to notes in “${clip.name}”. ${name} has stopped.`;
      void ask("keep_notes", { player: id as Id }).then((o) => {
        if (o.is === "refused") return say({ id: "kept notes", text: reason(o.why) });
        tell(o, { name, done: "converted to notes", doing: "converting to notes" });
        if (o.is === "done") notice("kept notes", text, o.number, { name: "Convert to notes" });
      });
    },
    closeRefusal: (id) => { refuse(`cancel ${id}`); refuse(`undo ${id}`); }, // the same number can be in both lists
    // A press on a soloed track takes it off, whoever put it on. It shows once dawai says so.
    solo: (track) => {
      if (cannot.has("solo")) return say({ id: "no solo", text: "dawai can’t solo tracks yet." });
      const name = song.is(track as Ref, "track")?.name ?? dawai.known().going.find((g) => g.track.id === track)?.track.name, on = dawai.known().solo?.tracks.some((s) => s.track === track);
      if (name === undefined) return;
      void ask(on ? "unsolo" : "solo", { track: track as Id }).then((o) => { if (!left(track, o)) tell(o, { name, done: on ? "unsoloed" : "soloed", doing: on ? "unsoloing" : "soloing" }); });
    },
    giveBack: (id) => { const [set, setting] = id.split(" "); giveBack({ set: set as Id, field: `set.${setting}` }); },
    allBack: allOn,
    // A hand on the tempo goes past edits and their order: it's performing, and nothing is made by it.
    turnTempo: (bpm) => (here() ? ask("turn_tempo", { now: bpm }) : undefined),
    letGoTempo: () => { if (here()) void ask("let_go_tempo", {}); },
    giveTempoBack: () => { if (here()) void ask("give_tempo_back", {}).then((o) => tell(o, { name: "The tempo", done: "given back", doing: "giving back" })); },
    // Nothing is said when it can't be sent: the window says that the connection broke, and the slider goes back to what dawai has.
    volume: (to) => dawai.ask("volume", { to }),
    clearSolo: () => void ask("unsolo", { all: true }).then((o) => tell(o, { name: "Solo", done: "cleared", doing: "clearing" })),
    // An emergency stop, like `silence`. A dawai that can't has its button off, so only the key gets here then.
    stopAgents: () => {
      const { playing, silent } = dawai.known().playback, tellStopped = (text: string, stays?: boolean) => say({ id: "stopped agents", text, ...(stays && { stays }) });
      if (cannot.has("stopAgents")) return tellStopped(`dawai can’t stop agents yet.${playing && !silent ? " To stop the sound, press Pause." : ""}`);
      void dawai.ask("stop_agents", {}).then((o) => {
        // What still waits is going to be heard, so that notice waits to be closed.
        if (o.is === "done" && o.stopped) tellStopped(stoppedSays(o.stopped, dawai.known()), o.stopped.stays.length > 0);
        else if (o.is === "refused") tellStopped(`Agents weren’t stopped. ${reason(o.why)}`, true);
        else if (o.is === "not made" || o.is === "unknown") tellStopped("Agents may still be going, because the connection to dawai broke.", true);
      });
    },
    sendLevel: (feed, value, called, exact) => void turn(feed, "level", value, called, exact),
    unsent: () => { const s = sendScale(); return s ? { value: 0, text: written(s, -Infinity), read: reader(s) } : { value: 0, text: "off" }; },
    // The send is made once. A hand that moves on meanwhile only says where, and that's set when it's there: all one group, so
    // one undo. Making it anew at each move would cut its sound each time.
    sendNew: (track, to, at, called, exact) => {
      const s = sendScale();
      if (!s) return;
      const level = exact ?? atPlace(s, at) as number, group = `send ${gesture()} ${track} ${to}`, what = changed(called);
      const feed = () => sounds().find((t) => t.id === track)?.goes?.find((g) => g.to === to && g.send)?.send?.node as Ref | undefined;
      if (sent?.busy && sent.from === track && sent.to === to) return void (sent.level = level);
      const set = (is: Ref, now: number, group: string) => void change([{ set: is, field: "set.level", now }], group, letGo()).then((o) => tell(o, what));
      const made = sent?.group === group ? feed() : undefined;
      if (made) return set(made, level, group);
      const mine = { from: track, to, group, level, busy: true as boolean };
      sent = mine;
      void change([{ do: "send", from: track as Ref, to: to as Ref, level }], group, letGo()).then((o) => {
        mine.busy = false;
        tell(o, what);
        const is = o.is === "done" ? feed() : undefined;
        if (is && mine.level !== level) set(is, mine.level, group);
      });
    },
    sendTap: (cables, tap, called) => void edit(changed(called), cables.map((id): Step => ({ set: id as Ref, field: "tap", now: tap }))),
    // A `feed` with no cable left goes with its last one, and its curves too. So one undo brings back all of it.
    stopSending: (cable, called) => void edit({ name: called, done: "removed", doing: "removing" }, [{ remove: cable as Ref }]),
    sendOn: async (track, to, level, effect) => {
      const send = { do: "send" as const, from: track as Ref, ...(level !== undefined && { level }) };
      const made: Step[] = to !== "new" ? [] : !effect ? [{ do: "add_track", as: "?track" }] : [
        { do: "add_track", as: "?track", name: dawai.known().sounds.find((s) => s.id === effect)?.name ?? (effect === "room" ? "Room" : "Echo") },
        { do: "add_node", as: "?effect", is: effect, in: "?track" },
        // All of it through the effect: what's left dry would only be the track a second time.
        { set: "?effect", field: "set.mix", now: 100 },
      ];
      const o = await change([...made, { ...send, to: to === "new" ? "?track" : (to as Ref) }]);
      if (o.is === "done") return { to: to === "new" ? o.ids!["?track"]! : to };
      if (o.is !== "refused") return void tell(o, { name: song.is(track as Ref, "track")?.name ?? "Track", done: "sent on", doing: "sending on" });
      return refusedSend(o.why);
    },
    moveOn: async (track, to) => {
      const goes = dawai.known().music?.tracks.find((t) => t.id === track)?.goes ?? [];
      // The plain cables to Master, which now go elsewhere. A cable that's gone can't be set, so if someone else has just
      // taken the track off Master, the whole edit is refused. Removing it and making another wouldn't be.
      const master = goes.filter((g) => g.to === "main" && !g.send), there = goes.find((g) => g.to === to), name = song.is(track as Ref, "track")?.name ?? "Track";
      if (!master.length) return;
      const target = (to === "new" ? "?track" : to) as Ref;
      const steps: Step[] = to === "new" ? [{ do: "add_track", as: "?track" }]
        // It goes there already, by the plain cable: then only the way to Master ends.
        : there && !there.send ? master.map((g): Step => ({ remove: g.id as Ref }))
        : [
          ...(there ? [{ remove: there.id as Ref }] : []),
          // Only to be refused if someone has just sent it there, which would have it heard twice: made and taken away again.
          { do: "send", from: track as Ref, to: target, as: "?check" }, { remove: "?check" },
        ];
      if (!there || there.send) steps.push(...master.map((g): Step => ({ set: g.id as Ref, field: "to", now: target })));
      const o = await change(steps);
      if (o.is === "done") {
        const id = to === "new" ? o.ids!["?track"]! : to;
        notice("moved on", curly(`${name} now goes to ${song.is(id as Ref, "track")?.name ?? "Track"}, not straight to Master.`), o.number);
        return { to: id };
      }
      if (o.is !== "refused") return void tell(o, { name, done: "moved", doing: "moving" });
      const lost = master.find((g) => !song.is(g.id as Ref, "cable"));
      if (!lost) return refusedSend(o.why);
      const { happened, people, you } = dawai.known(), by = removedBy(happened, lost.id), who = by && by.who !== you ? (people.find((p) => p.id === by.who)?.name ?? "Someone") : undefined;
      return { refused: "other", text: `${who ? `${who} just took ${name} off Master` : `${name} no longer goes straight to Master`}, so it wasn’t moved.` };
    },
    whoRemoved: (track, name) => {
      const { happened, people, you } = dawai.known(), by = removedBy(happened, track);
      if (!by || by.who === you) return undefined;
      const undo = takes.has("undo") ? () => void ask("undo", { number: by.number }).then((o) => tell(o, { name, done: "undone", doing: "undoing" })) : undefined;
      return { who: people.find((p) => p.id === by.who)?.name ?? "Someone", ...(undo && { undo }) };
    },
    clearClipped: () => dawai.clearClipped(), findSound: nothing, startSound: startAgain ?? nothing,
    ...(takes.has("songs") && {
      songs: () => ask("songs", {}).then((o) => (o.is === "done" ? o.songs : o.is === "refused" ? { wrong: curly(reason(o.why)) } : undefined)),
      openSong: (name) => another("open_song", name), newSong: (name) => another("new_song", name),
      ...(takes.has("copy_song") && { copySong: (name: string) => {
        // The other song is told of as a copy, and whether there was anything to undo is only known before it opens.
        copies({ name, hadChanges: dawai.known().happened.length > 0 });
        return another("copy_song", name).then((no) => { if (no) copies(undefined); return no; });
      } }),
      notOpened: (name, { wrong }) => say({ id: "not opened", stays: true, text: `“${name}” wasn’t opened. ${wrong}` }),
    }),
    ...(takes.has("find") && {
      find: (text, kind) => ask("find", { for: text, ...(kind && { kind }) }).then((o) => (o.is === "done" ? { found: o.found ?? [], more: o.more ?? 0 } : o.is === "refused" ? { wrong: curly(reason(o.why)) } : undefined)),
    }),
    ...(takes.has("new_key") && { newKey: () => ask("new_key", {}).then((o) => (o.is === "done" ? o.address : o.is === "refused" ? { wrong: curly(reason(o.why)) } : undefined)) }),
    ...(takes.has("address") && { connect: () => ask("address", {}).then((o) => (o.is === "done" ? o.address : o.is === "refused" ? { wrong: curly(reason(o.why)) } : undefined)) }),
  };
}
