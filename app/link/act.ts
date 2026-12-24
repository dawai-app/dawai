// What a person does in the views, as requests to dawai, and what to say when one didn't happen.
import type { Act, Curved, Said } from "../views/model.ts";
import type { Dawai, Outcome } from "./dawai.ts";
import type { Asks, Ref, Step } from "./messages.ts";
import type { Id } from "./records.ts";
import { nameOf, side } from "./shown.ts";
import { asNumber, atPlace, written } from "./units.ts";

/** `say`: a notice at the bottom. The same `id` again takes its place. `refuse`: under a row, until it's closed. `gesture`:
 *  another number after each press or key is let go, so a whole drag is one thing to undo. `letGo`: when what's down now is let
 *  go, or nothing if nothing is. It says `back` if the person gave up, with Escape. `elsewhere`: the person has gone
 *  on to something else than the name they typed. `before`: what's down now went down in the song before this one. */
export interface Window { say: (m: Said) => void; refuse: (row: string, why?: string) => void; gesture: () => number; letGo: () => Promise<"back" | undefined> | undefined; elsewhere: () => boolean; before: () => boolean }

/** What dawai can't do yet, whatever it says it takes: the core has no way for it, or this window doesn't. */
const NOT_YET = ["launch", "launchRow", "backToSong", "solo", "clearSolo", "player", "stopAgents", "duplicate", "sample", "remove", "restart", "findSound", "giveBack", "keep", "addTrack", "startSound", "ramp", "tools", "putInSong", "addClip"];

/** What Play was last asked for, while that has no answer. It's kept by connection: what `acting` gives is made anew after a
 *  break, and a press held through it still counts. */
const lastPlay = new WeakMap<Dawai, { heard: boolean }>();

/** What was done to what: “Bass” wasn’t *changed*, while you were *changing* “Bass”. */
interface What { name: string; done: string; doing: string }
const changed = (name: string): What => ({ name, done: "changed", doing: "changing" });
/** dawai writes can't, and the window can’t. */
export const curly = (text: string) => text.replace(/(?<=\p{L})'(?=\p{L})/gu, "’");
export const sentence = (text?: string) => (text ? ` ${curly(text)}${/[.!?…]$/.test(text) ? "" : "."}` : "");
export const reason = (why: { wrong: string; fix?: string }) => (sentence(why.wrong) + sentence(why.fix)).trim();

/** The notices for requests that didn't happen. A break in the connection can end several at once, and that's one notice. */
export function telling(say: Window["say"]) {
  let broken: { what: What; is: "unknown" | "not made" }[] = [];
  const flush = () => {
    // A drag is many requests, and one thing to say. If nobody knows what became of one of them, that's what counts.
    const each = new Map<string, (typeof broken)[number]>();
    for (const b of broken) { const id = `${b.what.done} ${b.what.name}`; if (each.get(id)?.is !== "unknown") each.set(id, b); }
    broken = [...each.values()];
    for (const is of ["not made", "unknown"] as const) {
      const all = broken.filter((b) => b.is === is), [first] = all;
      if (!first) continue;
      const one = all.length === 1, { name, done, doing } = first.what;
      say({ id: `broken ${is}`, stays: true, text: is === "not made"
        ? one ? `“${name}” wasn’t ${done}. The connection to dawai broke.` : `${all.length} of your changes weren’t made. The connection to dawai broke.`
        : one ? `The connection broke while you were ${doing} “${name}”. Check whether it ${done === "removed" ? "is gone" : "happened"}.` : `The connection broke while you were making ${all.length} changes. Check whether they’re there.` });
    }
    broken = [];
  };
  return (outcome: Outcome, what: What) => {
    if (outcome.is === "refused") {
      const { along } = outcome, nor = along ? `, nor the ${along === 1 ? "change" : `${along} changes`} you made to it` : "";
      say({ id: `refused ${what.done} ${what.name}`, stays: true, text: `“${what.name}” wasn’t ${what.done}${nor}. ${reason(outcome.why)}` });
    } else if (outcome.is === "unknown" || outcome.is === "not made") {
      if (!broken.length) queueMicrotask(flush);
      broken.push({ what, is: outcome.is });
    }
  };
}

export function acting(dawai: Dawai, { say, refuse, gesture, letGo, elsewhere, before }: Window): Act {
  // Two songs use the same ids. So what's asked in one song never reaches the next, nor does what a key held since then asks there.
  const { songs } = dawai.known(), here = () => dawai.songs === songs && !before(), gone = () => Promise.resolve<Outcome>({ is: "gone" });
  const ask: Dawai["ask"] = (is, more) => (here() ? dawai.ask(is, more) : gone()), change: Dawai["edit"] = (...all) => (here() ? dawai.edit(...all) : gone());
  const { song } = dawai, tell = telling(say), { takes } = dawai.known();
  const edit = (what: What, steps: Step[], group?: string) => change(steps, group, group ? letGo() : undefined).then((o) => (tell(o, what), o));
  const own = (track: string, is: string) => song.naming(track as Ref, "node").find((n) => n.in === track && n.own && n.is === is);
  /** What a box is called on screen. */
  const named = (id: string) => { const n = song.is(id as Ref, "node"), t = dawai.known().music?.tracks.flatMap((x) => [...x.nodes, ...x.controls]).find((x) => x.id === id); return t?.name ?? (n && nameOf(n, dawai.known().nodes.find((x) => x.id === n.is))); };
  let turning: string | undefined; // the last drag
  /** Turns a knob, by the setting's own name or its place among the node's. */
  const turn = (id: string, which: string | number, at: number, called?: string): Promise<Outcome> | undefined => {
    const node = song.is(id as Ref, "node"), all = dawai.known().nodes.find((n) => n.id === node?.is)?.settings, s = typeof which === "number" ? all?.[which] : all?.find((x) => x.id === which);
    if (!node || !s || s.unit === "sample" || s.unit === "text") return;
    const what = changed(called ?? `${named(id)} ${s.name}`), step = { set: node.id as Id, field: `set.${s.id}`, now: atPlace(s, at) }, group = `turn ${gesture()} ${node.id} ${s.id}`, until = letGo(), { now } = step;
    if (typeof now !== "number" || !until || !takes.has("turn") || !here()) return edit(what, [step], group);
    // Every move gives the same end, which is told once.
    const made = dawai.turn({ ...step, now }, group, until);
    if (group !== turning) void made.then((o) => tell(o, what));
    turning = group;
    return made;
  };
  const back: NonNullable<Act["back"]> = (which) => void (here() ? dawai.back(which) : gone()).then((o) => tell(o, { name: "Your last change", done: which === "undo" ? "undone" : "redone", doing: which === "undo" ? "undoing" : "redoing" }));
  /** A line decides it where the line plays, so what was just set isn't heard there, and that's said once the hand is off. */
  const overruled = (track: string, setting: Curved, made: Promise<Outcome> | undefined, is: () => string) => {
    const t = dawai.known().music?.tracks.find((x) => x.id === track);
    if (!made || !t?.curved?.includes(setting)) return;
    const until = letGo(), name = t.name;
    void made.then(async (o) => {
      if (o.is === "done" && (await until) !== "back") say({ id: `overruled ${track} ${setting}`, text: `${name} ${is()}. Where it’s automated, you hear the automation.`, ...(takes.has("undo") && { actions: [{ name: "Undo", onPress: () => back("undo") }] }) });
    });
  };
  /** A level or a pan of a track, or Master's level. */
  const strip = (track: string, setting: "level" | "pan", value: number) => {
    const n = own(track, "level");
    if (!n) return;
    const made = turn(n.id, setting, value, `${song.is(track as Ref, "track")?.name} ${setting}`);
    overruled(track, setting, made, () => {
      const s = dawai.known().nodes.find((x) => x.id === "level")?.settings.find((x) => x.id === setting), x = s ? (asNumber(s, atPlace(s, value)) ?? 0) : 0;
      return `${setting} is set to ${setting === "pan" ? side(value) : s ? written(s, x) : ""}`;
    });
  };
  /** The field stays open until dawai has said yes. */
  const rename = async (id: string, name: string) => {
    const was = named(id) ?? name, o = await change([{ set: id as Ref, field: "name", now: name }]);
    if (o.is !== "refused") { tell(o, { name: was, done: "renamed", doing: "renaming" }); return; }
    if (!elsewhere()) return reason(o.why);
    tell(o, { name: was, done: "renamed", doing: "renaming" });
  };
  /** Refused, it says so under the row. Otherwise the row changes or goes by itself. */
  const row = async (id: string, request: Promise<Outcome>, what: What) => {
    refuse(id);
    const o = await request;
    if (o.is === "refused") refuse(id, reason(o.why)); else tell(o, what);
  };
  const loops = (what: Asks["loop"]) => void ask("loop", what).then((o) => { if (o.is === "refused") say({ id: "no loop", stays: true, text: `${"from" in what ? "Those bars don’t loop" : "The loop is as it was"}. ${reason(o.why)}` }); });
  const nothing = () => {};
  const cannot = new Set(NOT_YET);
  for (const [one, does] of [["loop", ["loop"]], ["undo", ["undo", "back"]], ["cancel", ["cancel"]], ["jump", ["seek"]], ["play", ["play"]], ["pause", ["play"]]] as const) if (!takes.has(one)) for (const d of does) cannot.add(d);
  return {
    cannot,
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
    loop: (from, to) => loops({ from, to }),
    switchLoop: (on) => loops({ set: on ? "on" : "off" }),
    removeLoop: () => loops({ set: "remove" }),
    seek: (beat) => void ask("jump", { at: Math.max(0, Math.round(beat * 1000) / 1000) }),
    level: (track, value) => strip(track, "level", value),
    pan: (track, value) => strip(track, "pan", value),
    mute: (track) => {
      const n = own(track, "mute");
      if (!n) return;
      const muted = n.set?.mute !== true;
      overruled(track, "mute", edit(changed(`${song.is(track as Ref, "track")?.name} mute`), [{ set: n.id, field: "set.mute", now: muted }]), () => (muted ? "is muted" : "isn’t muted"));
    },
    macro: (id, value) => turn(id, "value", value, song.is(id as Ref, "node")?.name),
    setting: (track, node, setting, value, control) => {
      const t = dawai.known().music?.tracks.find((x) => x.id === track), n = t?.[control ? "controls" : "nodes"][node];
      if (n) turn(n.id, setting, value);
    },
    renameMacro: rename,
    renameBox: (_, box, name) => rename(box, name),
    box: (_, box, does) => {
      const n = song.is(box as Ref, "node");
      if (does === "switch" && n) void edit({ name: named(box)!, done: n.on ? "switched off" : "switched on", doing: "switching" }, [{ set: n.id, field: "on", now: !n.on }]);
    },
    cancel: (id) => void row(`cancel ${id}`, ask("cancel", { number: Number(id) }), { name: "The change", done: "cancelled", doing: "cancelling" }),
    undo: (id) => {
      const h = dawai.known().happened.find((x) => String(x.change.edit) === id);
      if (h) void row(`undo ${id}`, ask("undo", { number: h.undone?.by ?? h.redone ?? h.change.edit }), { name: h.together ?? h.change.called ?? h.change.title, done: h.undone ? "redone" : "undone", doing: h.undone ? "redoing" : "undoing" });
    },
    back,
    closeRefusal: (id) => { refuse(`cancel ${id}`); refuse(`undo ${id}`); }, // the same number can be in both lists
    // Their buttons are off and say so. Only their keys get here.
    solo: () => say({ id: "no solo", text: "dawai can’t solo tracks yet." }),
    stopAgents: () => say({ id: "no stopping", text: `dawai can’t stop agents yet.${dawai.known().playback.playing && !dawai.known().playback.silent ? " To stop the sound, press Pause." : ""}` }),
    launch: nothing, launchRow: nothing, backToSong: nothing, clearSolo: nothing, seen: nothing, player: nothing, findSound: nothing, giveBack: nothing, keep: nothing, addTrack: nothing, startSound: nothing,
    ...(takes.has("address") && { connect: () => ask("address", {}).then((o) => (o.is === "done" ? o.address : o.is === "refused" ? { wrong: curly(reason(o.why)) } : undefined)) }),
  };
}
