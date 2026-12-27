// What a person does to a Sampler's recordings, as requests to dawai. Each recording is an entry of the Sampler's list.
import type { Act } from "../views/model.ts";
import { curly, type Notice, type telling } from "./act.ts";
import { linesWith } from "./refused.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import type { Id, Settings } from "./records.ts";
import { atPlace, noteNames, written, asValue } from "./units.ts";

interface With { dawai: Dawai; ask: Dawai["ask"]; change: Dawai["edit"]; tell: ReturnType<typeof telling>; named: (id: string) => string | undefined; notice: Notice; window: { gesture: () => number; letGo: () => Promise<"back" | undefined> | undefined } }

type Keys = readonly [low: number, high: number];

const MOST_SLICES = 64;

/** The keys of a line of a sampler's list. */
const keysOf = (set: Settings | undefined): Keys => [Number(set?.lowest ?? 0), Number(set?.highest ?? 127)];

/** "C2", "C2 and D2", or "C2, D2, E2 and 5 more". */
const listed = (all: readonly string[]) => {
  const some = all.length > 4 ? [...all.slice(0, 3), `${all.length - 3} more`] : all;
  return some.length < 2 ? some.join("") : `${some.slice(0, -1).join(", ")} and ${some.at(-1)}`;
};

/** The next key that none of these plays on, or nothing if every key is taken. */
export function freeKey(taken: readonly Keys[]) {
  const above = Math.max(-1, ...taken.map(([, high]) => high)) + 1;
  if (above <= 127) return above;
  for (let k = 127; k >= 0; k--) if (!taken.some(([low, high]) => k >= low && k <= high)) return k;
  return undefined;
}

/** C2, or the next key up that no recording has as its only one. */
export function ownKey(taken: readonly Keys[]) {
  let k = 36;
  while (taken.some(([low, high]) => low === k && high === k)) k++;
  return k;
}

export function recordingActs({ dawai, ask, change, tell, named, notice, window }: With): Pick<Act, "addRecording" | "useRecording" | "setRecording" | "removeRecording" | "cutSample" | "addCut" | "moveCut" | "removeCut" | "putOnKeys"> {
  const { song } = dawai;
  const lines = (node: string) => song.naming(node as Ref, "entry").filter((e) => e.list === "samples");
  const recording = (set: Settings | undefined) => {
    const v = set?.sample;
    if (!v || typeof v !== "object" || !("id" in v)) return "Nothing";
    const slice = song.is(v.id as Ref, "entry"), name = song.is((slice ? slice.in : v.id) as Ref, "sample")?.name ?? "Nothing";
    return slice ? `Slice of ${name}` : name;
  };
  const sampleName = (sample: string) => song.is(sample as Ref, "sample")?.name ?? "Recording";
  const keyNames = () => noteNames(song.is("song", "song")?.key ?? "No key");
  const keyName = (k: number) => written({ unit: "pitch", moves: "evenly" }, k, keyNames());
  const slicesOf = (sample: string) => song.naming(sample as Ref, "entry").filter((e) => e.list === "slices").map((e) => ({ id: e.id as Id, at: Number(e.set?.at ?? 0) })).sort((a, b) => a.at - b.at);
  /** What a change took away from what plays the recordings, in sentences: by what it says it did. */
  const taken = (number: number) => {
    const did = linesWith(dawai.known().happened, number).flatMap((h) => (h.change.edit === number ? h.change.did ?? [] : []));
    const gone = new Map<Id, Keys[]>(), emptied = new Set<Id>();
    for (const f of did) {
      if ("gone" in f && f.gone.kind === "entry" && f.gone.list === "samples") gone.set(f.gone.in as Id, [...(gone.get(f.gone.in as Id) ?? []), keysOf(f.gone.set)]);
      else if ("set" in f && f.field.startsWith("set.") && f.now === undefined && f.was && typeof f.was === "object") emptied.add(f.set);
    }
    // A key that another line still has isn't silent.
    const silent = [...gone].flatMap(([node, keys]) => {
      const left = lines(node).map((e) => keysOf(e.set));
      return keys.filter(([low, high]) => !left.some(([l, h]) => l <= high && h >= low)).sort((a, b) => a[0] - b[0]);
    });
    const names = [...new Set(silent.map(([low, high]) => (low === 0 && high === 127 ? "Every key" : low === high ? keyName(low) : `${keyName(low)} to ${keyName(high)}`)))];
    return [
      ...(names.length ? [`${listed(names)} ${names.length > 1 ? "play" : "plays"} nothing now.`] : []),
      ...[...emptied].flatMap((id) => (song.is(id as Ref, "node") ? [`${named(id) ?? "A device"} has no sample now.`] : [])),
    ].join(" ");
  };
  return {
    cutSample: async (sample, into) => {
      const name = sampleName(sample), o = await ask("cut", { sample: sample as Id, into });
      if (o.is !== "done") return void tell(o, { name, done: "cut", doing: "cutting" });
      if (o.number === undefined) return;
      const n = slicesOf(sample).length, more = (o.notes ?? []).map((note) => `${note}.`);
      notice("cut", curly([`Cut ${name} into ${n} ${n === 1 ? "slice" : "slices"}.`, taken(o.number), ...more].filter(Boolean).join(" ")), o.number, { name });
    },
    addCut: (sample) => {
      const s = song.is(sample as Ref, "sample");
      if (!s) return;
      const name = s.name, cuts = slicesOf(sample);
      if (cuts.length >= MOST_SLICES) return void notice("cut", curly(`${name} has ${MOST_SLICES} slices, which is as many as there can be.`));
      // In the middle of the longest stretch, the one before the first cut included. The first time the start is cut too,
      // so that there are two slices.
      const places = [...new Set([0, ...cuts.map((c) => c.at), s.frames])];
      const [from, to] = places.slice(1).map((to, i) => [places[i]!, to] as const).reduce((most, x) => (x[1] - x[0] > most[1] - most[0] ? x : most));
      // Before the first cut nothing is a slice, so there the start gets it.
      const starts = cuts.some((c) => c.at === from), at = !cuts.length ? [0, Math.floor(to / 2)] : [starts ? Math.floor((from + to) / 2) : from];
      const steps = [...new Set(at)].filter((x) => !cuts.some((c) => c.at === x)).map((x, i): Step => ({ make: { id: `?cut${i}`, kind: "entry", in: sample as Ref, list: "slices", set: { at: x } } }));
      if (steps.length) void change(steps).then((o) => tell(o, { name, done: "cut", doing: "cutting" }));
    },
    moveCut: (sample, cut, place) => {
      const s = song.is(sample as Ref, "sample"), cuts = slicesOf(sample), i = cuts.findIndex((c) => c.id === cut);
      if (!s || i < 0) return;
      // Past a neighbour, the two would change places.
      const low = i > 0 ? cuts[i - 1]!.at + 1 : 0, high = i < cuts.length - 1 ? cuts[i + 1]!.at - 1 : s.frames - 1;
      const at = Math.min(high, Math.max(low, Math.round(place * s.frames)));
      if (at === cuts[i]!.at) return;
      // A whole drag is one thing to undo.
      void change([{ set: cut as Id, field: "set.at", now: at }], `turn ${window.gesture()} ${cut} at`, window.letGo()).then((o) => tell(o, { name: `a cut of ${s.name}`, done: "moved", doing: "moving" }));
    },
    removeCut: async (cut) => {
      const o = await change([{ remove: cut as Ref }]);
      if (o.is !== "done") return tell(o, { name: "A cut", done: "removed", doing: "removing" });
      if (o.number !== undefined) notice("removed cut", curly(["Removed a cut.", taken(o.number)].filter(Boolean).join(" ")), o.number, { name: "A cut" });
    },
    putOnKeys: async (node, sample) => {
      const name = sampleName(sample), slices = slicesOf(sample);
      if (!slices.length) return;
      // As an agent's `{"slices": …, "from": "C2"}`: they're the whole list.
      const steps: Step[] = [
        ...lines(node).map((e): Step => ({ remove: e.id as Ref })),
        ...slices.map((slice, i): Step => ({ make: { id: `?line${i}`, kind: "entry", in: node as Ref, list: "samples", order: i + 1, set: { sample: { id: slice.id }, lowest: 36 + i, highest: 36 + i, follow: false } } })),
      ];
      const o = await change(steps);
      if (o.is !== "done") return tell(o, { name, done: "put on keys", doing: "putting on keys" });
      const range = slices.length === 1 ? `1 slice of ${name} plays on ${keyName(36)}.` : `${slices.length} slices of ${name} play from ${keyName(36)} to ${keyName(36 + slices.length - 1)}.`;
      notice("put on keys", curly(range), o.number, { name });
    },
    addRecording: async (node, sample) => {
      const there = lines(node), name = song.is(sample as Ref, "sample")?.name ?? "Recording";
      const taken = there.map((e): Keys => [Number(e.set?.lowest ?? 0), Number(e.set?.highest ?? 127)]);
      const free = there.length ? freeKey(taken) : undefined;
      // The first in the list that fits a note plays it. So with no key free, the new one goes before the others, on one key.
      const before = there.length > 0 && free === undefined, key = before ? ownKey(taken) : free;
      const orders = there.map((e) => e.order ?? 0), order = before ? Math.min(...orders) - 1 : Math.max(0, ...orders) + 1;
      // On one key of its own it plays as it was recorded.
      const set: Settings = { sample: { id: sample as Id }, ...(key !== undefined && { lowest: key, highest: key, follow: false }) };
      const step: Step = { make: { id: "?line", kind: "entry", in: node as Ref, list: "samples", order, set } };
      const o = await change([step]);
      if (o.is !== "done") return void tell(o, { name, done: "added", doing: "adding" });
      if (before) {
        const other = there.toSorted((a, b) => a.order! - b.order!).find((e) => key! >= Number(e.set?.lowest ?? 0) && key! <= Number(e.set?.highest ?? 127));
        notice("added recording", curly(`${name} plays on ${written({ unit: "pitch", moves: "evenly" }, key!, noteNames(song.is("song", "song")?.key ?? "No key"))}${other ? ` now, in place of ${recording(other.set)}` : ""}.`), o.number, { name });
      }
      return o.ids?.["?line"];
    },
    useRecording: (line, sample) => {
      const name = song.is(sample as Ref, "sample")?.name ?? "Recording";
      void change([{ set: line as Ref, field: "set.sample", now: { id: sample as Id } }]).then((o) => tell(o, { name, done: "chosen", doing: "choosing" }));
    },
    setRecording: (line, setting, at, exact) => {
      const e = song.is(line as Ref, "entry"), node = e && song.is(e.in as Ref, "node");
      const s = node && dawai.known().nodes.find((x) => x.id === node.is)?.list?.each.find((x) => x.id === setting);
      if (!s) return;
      const step: Step = { set: line as Id, field: `set.${s.id}`, now: exact === undefined ? atPlace(s, at) : asValue(s, exact) };
      // A whole drag is one thing to undo.
      void change([step], `turn ${window.gesture()} ${line} ${s.id}`, window.letGo()).then((o) => tell(o, { name: `${named(node.id)} ${s.name}`, done: "changed", doing: "changing" }));
    },
    removeRecording: async (node, line) => {
      const name = recording(song.is(line as Ref, "entry")?.set), from = named(node) ?? "Sampler";
      const o = await change([{ remove: line as Ref }]);
      if (o.is !== "done") return tell(o, { name, done: "removed", doing: "removing" });
      notice("removed recording", curly(`Removed ${name} from the ${from}.`), o.number, { name });
    },
  };
}
