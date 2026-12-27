// What a person does to a clip's notes, as requests to dawai. dawai works out which note gives way.
import type { LetGo, NoteActs, On } from "../views/notes.ts";
import { curly, reason, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Cause, Ref, Silent, Step } from "./messages.ts";
import type { Id } from "./records.ts";

interface With { dawai: Dawai; ask: Dawai["ask"]; change: Dawai["edit"]; tell: ReturnType<typeof telling>; say: (m: { id: string; text: string }) => void; unsay?: (id: string) => void; notice: Notice }

/** How the notice about notes that went starts, by tool. */
const DID: Readonly<Record<string, string>> = { snap: "Snapped", swing: "Swung", humanise: "Humanised", transpose: "Transposed", octave_up: "Moved", octave_down: "Moved", reverse: "Reversed" };

/** “Snapped 16 notes. 2 landed on others and were removed.” */
export const wentText = (tool: string, given: number, went: number) =>
  `${DID[tool] ?? "Changed"} ${given} ${given === 1 ? "note" : "notes"}. ${went === 1 ? "1 landed on another and was removed." : `${went} landed on others and were removed.`}`;

/** Who changed them: by name, without the person. `you`: the person did, somewhere else. */
export interface Changers { names: readonly string[]; you: boolean }
const whoDid = ({ names, you }: Changers) =>
  names.length > 2 ? `${names[0]} and ${names.length - 1} others` : names.length ? names.join(" and ") : you ? "You" : undefined;
const changedThem = (c: Changers) => (c.names.length ? `${whoDid(c)} changed these notes too` : c.you ? "You changed these notes somewhere else" : "These notes were changed meanwhile");
export const refusedText = (c: Changers) => curly(`${changedThem(c)}, so your last change wasn't made. The next one starts from how they are now.`);
export const keptText = (c: Changers, tool: string) => curly(`${changedThem(c)}, so ${tool} couldn't be taken back. They stay as they are.`);
export const removedText = (c: Changers, tool: string) =>
  curly(`${c.names.length ? `${whoDid(c)} removed these notes` : c.you ? "You removed these notes somewhere else" : "These notes were removed meanwhile"}, so ${tool} was closed.`);

/** What's said when nobody hears a note that was tried, by why. */
const UNHEARD: Readonly<Record<Silent, (track: string) => string>> = {
  "muted": (t) => `“${t}” is muted, so you don’t hear it.`,
  "not soloed": (t) => `Another track is soloed, so you don’t hear “${t}”.`,
  "no instrument": (t) => `“${t}” has nothing that plays notes.`,
  "not loaded": (t) => `“${t}” is still loading, so you don’t hear it yet.`,
};

let panels = 0, tried = 0; // `tried`: the last number a tried note got
/** A tried note or sound needs a number of the window's own. */
export const nextNote = () => ++tried;

export function noteActs({ dawai, ask, change, tell, say, unsay, notice }: With): NoteActs {
  const { song } = dawai;
  const tryNote: NoteActs["tryNote"] = (track, pitch, velocity) => {
    const note = nextNote();
    void ask("try_note", { track: track as Id, pitch, velocity, note }).then((o) => {
      if (o.is === "refused") say({ id: "tried", text: `You didn’t hear it. ${reason(o.why)}` });
      else if (o.is === "done" && o.silent) say({ id: "tried", text: UNHEARD[o.silent](song.is(track as Ref, "track")?.name ?? "Track") });
      else if (o.is === "done") unsay?.("tried");
    });
    return () => void ask("let_go_note", { note });
  };
  const trySlice: NonNullable<NoteActs["trySlice"]> = (slice) => {
    const note = nextNote();
    void ask("try_sound", { sample: slice as Id, velocity: 100, note }).then((o) => {
      if (o.is === "refused") say({ id: "tried", text: `You didn’t hear it. ${reason(o.why)}` });
      else if (o.is === "done" && o.silent) say({ id: "tried", text: o.silent === "not loaded" ? "The sample is still loading, so you don’t hear it yet." : UNHEARD[o.silent]("Master") });
      else if (o.is === "done") unsay?.("tried");
    });
    return () => void ask("let_go_note", { note });
  };
  /** Asks for it, and says so if it didn't happen. */
  const does = async (clip: string, steps: Step[]) => {
    const name = song.is(clip as Ref, "clip")?.name ?? "Clip", o = await change(steps);
    if (o.is === "done") return o;
    tell(o, { name, done: "changed", doing: "changing" });
    return undefined;
  };
  const changers = (causes: readonly Cause[] = []): Changers => {
    const { people, you } = dawai.known(), ids = [...new Set(causes.flatMap((c) => c.who ?? []))];
    return { names: ids.filter((id) => id !== you).map((id) => people.find((p) => p.id === id)?.name ?? "Someone"), you: ids.includes(you) };
  };
  const notesOf = (clip: string) => song.naming(clip as Ref, "note").filter((n) => n.in === clip);
  const starts = (on: On | undefined) => (n: { id: string; at: number }) => !on || ("notes" in on ? on.notes.includes(n.id) : n.at >= on.from && n.at < on.until);
  const step = (clip: string, tool: string, set: Readonly<Record<string, string | number | boolean>>, on?: On): Step =>
    ({ do: "shape", in: clip as Ref, tool, ...(Object.keys(set).length && { with: set }), ...(on && ("notes" in on ? { notes: on.notes as Ref[] } : on)) });
  const there = (id: string) => !!song.is(id as Ref, "note");

  const shaping: NoteActs["shaping"] = (clip, tool, on) => {
    const name = song.is(clip as Ref, "clip")?.name ?? "Clip";
    // Which notes is settled now. The counts are for the notice's words and nothing else: dawai's answer doesn't say yet how
    // many went.
    let all = notesOf(clip).map((n) => n.id as string);
    const given = notesOf(clip).filter(starts(on)).map((n) => n.id as string);
    let went: string[] = [], before = 0; // what the group there is now has taken, and what earlier ones did
    let group: string | undefined, last: Promise<unknown> = Promise.resolve(), over = 0; // `over`: how many groups were given up
    const numbers = new Map<string, number>(); // each group's newest change
    let quiet = false, closed = false;
    const send = async (set: Parameters<typeof step>[2]): Promise<LetGo> => {
      const again = !!group, mine = (group ??= `${tool.id} ${Date.now().toString(36)}-${++panels}`);
      all = all.filter((id) => there(id) || went.includes(id)); // someone else removed the rest
      const o = await change([step(clip, tool.id, set, on)], mine, undefined, undefined, again);
      if (o.is === "done") {
        if (o.number !== undefined) numbers.set(mine, o.number);
        went = all.filter((id) => !there(id));
        return { is: "done" };
      }
      if (o.is === "refused") {
        const why = changers(o.why.causes), others = o.why.why === "changed_since" || o.why.why === "gone_since";
        if (given.length && !given.some(there)) { // none given, as in empty bars: nothing has gone
          quiet = true;
          say({ id: "no notes", text: removedText(why, tool.name) });
          return { is: "no notes" };
        }
        if (others) {
          over++;
          group = undefined;
          before += went.length;
          all = notesOf(clip).map((n) => n.id as string);
          went = [];
          const text = refusedText(why);
          if (closed) say({ id: "not made", text }); // nothing is left to show it in
          return { is: "changed", text, ...(why.names.length ? { by: why.names[0]! } : why.you ? { by: "You" } : {}) };
        }
      }
      if (!again) group = undefined;
      tell(o, { name, done: "changed", doing: "changing" });
      return { is: "not taken" };
    };
    return {
      letGo: (set) => {
        const asked = over;
        // One at a time: if one is refused, what was let go after it was meant for the same notes, and isn't asked.
        const next = last.then(() => (asked === over && !quiet ? send(set) : ({ is: "not taken" } as const)));
        last = next;
        return next;
      },
      back: () => {
        void last.then(async () => {
          for (const number of [...numbers.values()].reverse()) {
            const o = await ask("undo", { number });
            if (o.is === "refused" && (o.why.why === "changed_since" || o.why.why === "gone_since")) return say({ id: "not back", text: keptText(changers(o.why.causes), tool.name) });
            if (o.is !== "done") return tell(o, { name: tool.name, done: "undone", doing: "undoing" });
          }
        });
        quiet = true;
      },
      close: () => {
        closed = true;
        const escaped = quiet;
        void last.then(() => {
          const gone = before + went.length;
          if (!escaped && !quiet && gone) notice("notes went", wentText(tool.id, given.length, gone), [...numbers.values()].at(-1), { name: tool.name });
        });
      },
    };
  };

  return {
    ...(dawai.known().takes.has("try_note") && { tryNote }),
    ...(dawai.known().takes.has("try_sound") && { trySlice }),
    shaping,
    putNotes: async (clip, notes, pasted) => {
      if (pasted !== undefined && !notes.length) return void say({ id: "nothing pasted", text: curly("Nothing was pasted. The notes would be past the clip's end.") });
      const put = notes.map(({ at, pitch, long, loud }) => ({ at, pitch, len: long, vel: Math.max(1, Math.round(loud * 127)) }));
      const done = await does(clip, [{ do: "put_notes", in: clip as Ref, notes: put }]);
      if (!done) return undefined;
      if (pasted !== undefined && pasted > put.length) notice("pasted", curly(`Pasted ${put.length} of ${pasted} notes. The rest would be past the clip's end.`), done.number);
      // The answer doesn't name them: they're found by where they are.
      const there = song.naming(clip as Ref, "note");
      return put.flatMap((p) => there.find((n) => n.pitch === p.pitch && Math.abs(n.at - p.at) < 1e-4)?.id ?? []);
    },
    changeNotes: async (clip, to) => {
      const found = to.flatMap((n) => { const was = song.is(n.id as Ref, "note"); return was ? [{ n, was }] : []; });
      const moves = found.filter(({ n, was }) => n.pitch !== was.pitch || Math.abs(n.at - was.at) > 1e-4).map(({ n }) => ({ id: n.id as Ref, at: n.at, pitch: n.pitch }));
      const lengths = found.filter(({ n, was }) => Math.abs(n.long - was.len) > 1e-4).map(({ n }): Step => ({ set: n.id as Id, field: "len", now: n.long }));
      const steps: Step[] = [...(moves.length ? [{ do: "move_notes" as const, moves }] : []), ...lengths];
      if (steps.length) await does(clip, steps);
    },
    loudNotes: async (clip, to) => {
      const steps = to.flatMap(({ id, loud }): Step[] => {
        const was = song.is(id as Ref, "note"), vel = Math.max(1, Math.round(loud * 127));
        return was && was.vel !== vel ? [{ set: id as Id, field: "vel", now: vel }] : [];
      });
      if (steps.length) await does(clip, steps);
    },
    removeNotes: async (clip, ids) => {
      const steps = ids.filter((id) => song.is(id as Ref, "note")).map((id): Step => ({ remove: id as Id }));
      if (steps.length) await does(clip, steps);
    },
    shape: async (clip, tool, set, on) => {
      const name = song.is(clip as Ref, "clip")?.name ?? "Clip";
      const all = notesOf(clip), given = all.filter(starts(on)).length;
      const o = await change([step(clip, tool.id, set, on)]);
      if (o.is !== "done") return void tell(o, { name, done: "changed", doing: "changing" });
      // Counted for the notice's words and nothing else: dawai's answer doesn't say yet how many went.
      // One that wasn't given goes too, if a given one lands on it.
      const went = all.filter((n) => !there(n.id)).length;
      if (went) notice("notes went", wentText(tool.id, given, went), o.number);
    },
  };
}
