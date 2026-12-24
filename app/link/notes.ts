// What a person does to a clip's notes, as requests to dawai. dawai works out which note gives way.
import type { NoteActs } from "../views/notes.ts";
import type { Notice, telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import type { Id } from "./records.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice }

/** How the notice about notes that went starts, by tool. */
const DID: Readonly<Record<string, string>> = { snap: "Snapped", swing: "Swung", humanise: "Humanised", transpose: "Transposed", octave_up: "Moved", octave_down: "Moved", reverse: "Reversed" };

/** “Snapped 16 notes. 2 landed on others and were removed.” */
export const wentText = (tool: string, given: number, went: number) =>
  `${DID[tool] ?? "Changed"} ${given} ${given === 1 ? "note" : "notes"}. ${went === 1 ? "1 landed on another and was removed." : `${went} landed on others and were removed.`}`;

export function noteActs({ dawai, change, tell, notice }: With): NoteActs {
  const { song } = dawai;
  /** Asks for it, and says so if it didn't happen. */
  const does = async (clip: string, steps: Step[]) => {
    const name = song.is(clip as Ref, "clip")?.name ?? "Clip", o = await change(steps);
    if (o.is === "done") return true;
    tell(o, { name, done: "changed", doing: "changing" });
    return false;
  };
  return {
    putNotes: async (clip, notes) => {
      const put = notes.map(({ at, pitch, long, loud }) => ({ at, pitch, len: long, vel: Math.max(1, Math.round(loud * 127)) }));
      if (!(await does(clip, [{ do: "put_notes", in: clip as Ref, notes: put }]))) return undefined;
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
    removeNotes: async (clip, ids) => {
      const steps = ids.filter((id) => song.is(id as Ref, "note")).map((id): Step => ({ remove: id as Id }));
      if (steps.length) await does(clip, steps);
    },
    shape: async (clip, tool, set, on) => {
      const name = song.is(clip as Ref, "clip")?.name ?? "Clip";
      const all = song.naming(clip as Ref, "note").filter((n) => n.in === clip);
      const given = all.filter((n) => !on || ("notes" in on ? on.notes.includes(n.id) : n.at >= on.from && n.at < on.until)).length;
      const which = on && ("notes" in on ? { notes: on.notes as Ref[] } : on);
      const o = await change([{ do: "shape", in: clip as Ref, tool: tool.id, ...(Object.keys(set).length && { with: set }), ...which }]);
      if (o.is !== "done") return void tell(o, { name, done: "changed", doing: "changing" });
      // Counted for the notice's words and nothing else: dawai's answer doesn't say yet how many went.
      // One that wasn't given goes too, if a given one lands on it.
      const went = all.filter((n) => !song.is(n.id, "note")).length;
      if (went) notice("notes went", wentText(tool.id, given, went), o.number);
    },
  };
}
