// "Capture": asks dawai what it would do, or to do it, and puts its answer in the designer's words.
import { barAt, startOf } from "../views/bars.ts";
import type { Act, Keep, Newest, Said, WouldKeep } from "../views/model.ts";
import type { Dawai, Outcome } from "./dawai.ts";
import type { Kept, Keeping } from "./messages.ts";
import { reason } from "./act.ts";
import { endWarning } from "./end.ts";
import type { Id } from "./records.ts";
import type { Ref } from "./messages.ts";

const PRESS = 8; // bars, for the press itself

/** "A, B and C", or with more, "A, B, C and 2 more". */
const list = (all: readonly string[]) => (all.length > 3 ? `${all.slice(0, 3).join(", ")} and ${all.length - 3} more` : all.length > 1 ? `${all.slice(0, -1).join(", ")} and ${all.at(-1)}` : all[0] ?? "");
const count = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

/** The names of everything a sentence can be about. `players`: looked up before asking, because a Keep takes them out. */
export interface Names {
  track: (id: string) => string;
  player: (id: string) => string;
  clip: (id: string) => string;
  setting: (node: string, setting: string) => [string, string?]; // its name, and a longer one if it has one
  who: (id: string) => string; // "you" for the person
  bar: (beat: number) => number;
}

const bars = (kept: Kept, names: Names, from = kept.from, to = kept.to) => {
  const [first, last] = [names.bar(from), names.bar(to - 0.001)];
  return first === last ? `bar ${first}` : `bars ${first}–${last}`;
};

/** Their names, with the box too for those that would read the same without it. */
function each(all: readonly { node: string; setting: string }[], names: Names): string[] {
  const called = all.map((s) => names.setting(s.node, s.setting));
  return called.map(([name, longer]) => (called.filter(([other]) => other === name).length > 1 ? longer ?? name : name));
}

/** What's said after where they go, in the box before and in the notice after. `done`: it has been. */
function then(kept: Kept, names: Names, done: boolean): string[] {
  const said: string[] = [], was = (many: number) => (done ? (many > 1 ? "were" : "was") : many > 1 ? "are" : "is");
  const clips = kept.replaces.reduce((n, r) => n + r.clips, 0);
  if (clips) said.push(done ? `They replaced ${count(clips, "clip")}.` : `Replaces ${count(clips, "clip")} on ${list(kept.replaces.map((r) => names.track(r.track)))}.`);
  else if (!done) said.push("No clips are replaced.");
  // Those whose notes stay first.
  for (const stay of [true, false]) {
    const gone = (kept.players ?? []).filter((p) => !!p.notes_stay === stay).map((p) => `${names.player(p.id)} on ${names.track(p.track)}`);
    if (gone.length) said.push(`${list(gone)} ${was(gone.length)} taken out${stay ? `, and ${gone.length > 1 ? "their" : "its"} notes stay` : ""}.`);
  }
  const still = each(kept.still ?? [], names);
  if (still.length) said.push(still.length === 1 ? `${still[0]} stays where it is, with its new automation off.` : `${still.length} settings stay where they are, with their new automation off: ${list(still)}.`);
  const lost = each(kept.left_out ?? [], names), not = done ? "wasn’t captured" : "isn’t captured";
  if (lost.length) said.push(lost.length === 1 ? `The automation of ${lost[0]} ${not}.` : `The automation of ${lost.length} settings ${not}: ${list(lost)}.`);
  if (kept.stays) {
    const who = kept.stays.who === undefined ? "someone" : names.who(kept.stays.who), at = bars(kept, names, kept.stays.from, kept.stays.to);
    said.push(`${at[0]!.toUpperCase()}${at.slice(1)} stay${at.startsWith("bars") ? "" : "s"} as ${who} left them.`);
  }
  return said;
}

/** A long clip name is cut, so that neither the button nor the line runs on. */
const short = (name: string) => (name.length > 40 ? `${name.slice(0, 39).trimEnd()}…` : name);

/** Why it begins before the newest bars. */
function top(kept: Kept, names: Names) {
  if (!kept.newer) return;
  const where = kept.round === undefined ? "the loop" : `“${short(names.clip(kept.round))}”`;
  const out = kept.newer === 1 ? "the newest bar is" : `the newest ${kept.newer} bars are`;
  return { where: `where ${where} does`, out: `so ${out} left out.` };
}

const fewerSay = (kept: Kept, asked: number) => (kept.bars < asked ? [`Only ${count(kept.bars, "bar")} ${kept.bars === 1 ? "was" : "were"} played.`] : []);

/** The line in the box. `asked`: how many bars. */
export function wouldSay(kept: Kept, asked: number, names: Names): string {
  const at = bars(kept, names), why = top(kept, names);
  const fewer = why ? [] : fewerSay(kept, asked);
  return [`${at[0]!.toUpperCase()}${at.slice(1)}.`, ...fewer, ...then(kept, names, false), ...(why ? [`Starts ${why.where}, ${why.out}`] : [])].join(" ");
}

/** The newest bars, if some were left out. */
function newestOf(kept: Kept, names: Names): Newest | undefined {
  const why = top(kept, names);
  if (!why) return;
  return { starts: why.where, ...(kept.round !== undefined && { middle: `“${short(names.clip(kept.round))}” starts in the middle of its loop.` }) };
}

/** The line for the newest bars: where they go, and what that costs. */
function newestSay(middle: string | undefined, kept: Kept, asked: number, names: Names): string {
  const at = bars(kept, names);
  return [`${at[0]!.toUpperCase()}${at.slice(1)}.`, ...fewerSay(kept, asked), ...(middle ? [middle] : []), ...then(kept, names, false)].join(" ");
}

const STILL = " You’re still hearing Clips.";

/** The notice without its last sentence, for once no track plays a clip from the grid. */
export const noLongerClips = (said: string) => (said.endsWith(STILL) ? said.slice(0, -STILL.length) : said);

/** The notice once it's done. `playing`: a track still plays a clip from the grid. */
export function didSay(kept: Kept, asked: number, names: Names, playing: boolean): string {
  const at = bars(kept, names), why = top(kept, names), one = kept.bars === 1;
  const first = why ? `Captured ${count(kept.bars, "bar")} as ${at}. ${one ? "It starts" : "They start"} ${why.where}, ${why.out}`
    : kept.bars < asked ? `Captured the ${one ? "bar" : `${kept.bars} bars`} played so far, as ${at}.`
    : `Captured the last ${one ? "bar" : `${kept.bars} bars`} as ${at}.`;
  return [first, ...then(kept, names, true)].join(" ") + (playing ? STILL : "");
}

/** After Undo, the players that went are back, but stopped. */
export function backSay(kept: Kept, names: Names): string | undefined {
  const all = (kept.players ?? []).map((p) => `${names.player(p.id)} on ${names.track(p.track)}`);
  return all.length === 0 ? undefined : all.length === 1 ? `${all[0]} is back, but stopped.` : `${all.length} players are back, but stopped: ${list(all)}.`;
}

export function keepActs({ dawai, ask, change, tell, say, unsay }: {
  dawai: Dawai; ask: Dawai["ask"]; change: Dawai["edit"]; tell: (o: Outcome, what: { name: string; done: string; doing: string }) => void;
  say: (m: Said) => void; unsay?: (id: string) => void;
}): Pick<Act, "keep" | "wouldKeep"> {
  const WHAT = { name: "Capture", done: "done", doing: "doing" };
  const namesNow = (): Names => {
    const { song } = dawai, players = new Map<string, string>();
    for (const t of dawai.known().music?.tracks ?? []) for (const { clip } of t.placed) if (clip.id !== undefined) for (const p of song.naming(clip.id as Ref, "player")) players.set(p.id, p.name);
    return {
      track: (id) => song.is(id as Id, "track")?.name ?? "a track",
      player: (id) => players.get(id) ?? "A player",
      clip: (id) => song.is(id as Id, "clip")?.name ?? "the clip",
      setting: (node, setting) => dawai.called(node as Id, setting),
      who: (id) => (id === dawai.known().you ? "you" : dawai.known().people.find((p) => p.id === id)?.name ?? "someone"),
      bar: (beat) => barAt(dawai.known().music!, beat),
    };
  };
  /** What's typed, as dawai takes it, or why it can't be. */
  const toAsk = (what: Keep): Keeping | { refused: string; field: "bars" | "from" } => {
    if (!Number.isInteger(what.bars) || what.bars < 1) return { refused: "Use whole bars, 1 or more.", field: "bars" };
    if (what.from !== undefined && (!Number.isInteger(what.from) || what.from < 1)) return { refused: "Use a bar number, 1 or more.", field: "from" };
    const { music } = dawai.known();
    return { bars: what.bars, ...(what.newest && { newest: true }), ...(what.from !== undefined && music && { at: startOf(music, what.from) }), ...(what.of !== undefined ? { of: Number(what.of) } : what.moment !== undefined && { moment: what.moment }) };
  };
  /** Does it, and says so. */
  const keep = async (asks: Keeping) => {
    const names = namesNow(), o = await ask("keep", asks);
    if (o.is !== "done") return o;
    const { keep: kept, number } = o;
    if (!kept || number === undefined) return o;
    const playing = dawai.known().plays.some((p) => "clip" in p);
    const undo = () => {
      unsay?.("kept");
      void ask("undo", { number }).then((u) => {
        tell(u, { name: "Capture", done: "undone", doing: "undoing" });
        const back = u.is === "done" && backSay(kept, names);
        if (back) say({ id: "kept", text: back, actions: [start(kept, names)] });
      });
    };
    say({ id: "kept", text: didSay(kept, asks.bars, names, playing), kept: String(number), bars: { from: kept.from, to: kept.to }, change: number, actions: [{ name: "Undo", onPress: undo }] });
    endWarning({ dawai, change, say, unsay }).from(kept.from, number);
    return o;
  };
  /** It works as Start on each of their rows does. */
  const start = (kept: Kept, names: Names) => {
    const all = kept.players ?? [], one = all.length === 1 ? all[0] : undefined;
    return {
      name: one ? "Start" : "Start them",
      ...(one && { label: `Start ${names.player(one.id)} on ${names.track(one.track)}` }),
      onPress: () => all.forEach((p) => void ask("start", { player: p.id as Id }).then((o) => tell(o, { name: names.player(p.id), done: "started", doing: "starting" }))),
    };
  };
  const wouldKeep = async (what: Keep): Promise<WouldKeep> => {
    // Opened on the newest: what they're called comes with the usual ones, so those are asked about first.
    const found = what.newest === true ? (await wouldKeep({ ...what, newest: undefined })).newest : undefined;
    const newest = what.newest === true ? found : what.newest;
    const asks = toAsk(what);
    if ("refused" in asks) return {};
    const names = namesNow(), o = await ask("would_keep", asks);
    const its = found && { newest: found };
    if (o.is === "done") return o.keep ? { jumped: !!o.keep.jumped, ...(what.newest ? { says: newestSay(newest?.middle, o.keep, asks.bars, names), ...its } : { says: wouldSay(o.keep, asks.bars, names), newest: newestOf(o.keep, names) }) } : {};
    if (o.is !== "refused") return {};
    return { ...its, ...(o.why.needs_place ? { says: "", jumped: true, moment: o.why.moment } : { says: reason(o.why) }) };
  };
  return {
    wouldKeep,
    keep: async (what) => {
      const asks = what ? toAsk(what) : { bars: PRESS };
      if ("refused" in asks) return asks;
      const o = await keep(asks);
      if (o.is !== "refused") return void tell(o, WHAT);
      const { why } = o;
      if (why.needs_place) return { place: asks.bars, moment: why.moment };
      // From the box it's said there. From a press, in a notice.
      if (what) return { refused: reason(why), ...(why.field === "bars" ? { field: "bars" as const } : why.field === "at" && { field: "from" as const }) };
      say({ id: "kept", text: reason(why) });
    },
  };
}
