// What a person does to the points of a line of automation, as requests to dawai, and what the notices say of it. The core does
// the rest: what's in the way makes way, a jump goes along, and a line goes with its last point.
import { TICKS_PER_QUARTER } from "../time/map.ts";
import type { PointActs, LineOf } from "../views/model.ts";
import { near } from "../views/snap.ts";
import { curly, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { PutPoint, Ref, Step, WhatItDid } from "./messages.ts";
import type { Id } from "./records.ts";
import { asNumber, asValue, atPlace, noteNames, place, read, written } from "./units.ts";

const TICK = 1 / TICKS_PER_QUARTER;
const WITHIN = 0.01; // of the setting's range: how far the few points dawai keeps may be from the stroke

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice }

export function pointActs({ dawai, change, tell, notice }: With): PointActs {
  const { song } = dawai;
  const clipName = (id: string) => song.is(id as Ref, "clip")?.name ?? "Clip";
  /** What to say of a line that's new or gone. `name`: the setting's. */
  const said = (name: string, { automated, unautomated }: WhatItDid) => {
    const [made] = automated ?? [], [gone] = unautomated ?? [];
    if (made) {
      const curve = song.is(made.curve as Ref, "curve"), clip = curve?.in;
      if (!clip) return `${name} now follows a line for the whole song.`;
      return `In “${clipName(clip)}”, ${name} now follows the clip’s line${made.covers ? ", not the song’s" : ""}.`;
    }
    if (!gone) return undefined;
    return gone.follows && gone.in ? `In “${clipName(gone.in)}”, ${name} follows the song’s line again.` : `${name} is set by its knob again.`;
  };
  const does = async (line: LineOf, steps: Step[]) => {
    const name = dawai.lane(line.id)?.name ?? "Automation", o = await change(steps);
    if (o.is !== "done") return tell(o, { name, done: "changed", doing: "changing" });
    const text = o.outcome && said(name, o.outcome);
    if (text) notice("line", curly(text), o.number);
    return true;
  };
  const own = (id: string) => {
    const lane = dawai.lane(id), n = lane && song.is(lane.node, "node");
    return lane && n ? { ...lane, n } : undefined;
  };
  const points = (ids: readonly string[]) => ids.flatMap((id) => song.is(id as Ref, "point") ?? []);
  const names = () => noteNames(song.is("song", "song")?.key ?? "No key");
  /** An edit's answer doesn't name the points it made: they're found by where they are. */
  const madeAt = (line: LineOf, node: string, setting: string, ats: readonly { at: number }[]) => {
    const curve = song.naming(node as Ref, "curve").find((c) => c.node === node && c.setting === setting && c.in === line.clip);
    const there = curve ? song.naming(curve.id, "point").filter((p) => p.in === curve.id) : [];
    return ats.flatMap((p) => there.find((x) => Math.abs(x.at - p.at) < TICK / 2)?.id ?? []);
  };

  return {
    putPoints: async (line, put, jump) => {
      const at = own(line.id);
      if (!at) return;
      const { n, setting: s } = at, stored = n.set?.[s.id] ?? s.start!;
      const done = await does(line, [{
        do: "put_points", node: at.node, setting: s.id, ...(line.clip && { in: line.clip as Ref }), ...(jump && { jump: true as const }),
        points: put.map(({ at, value, then }) => ({ at, value: value === undefined ? stored : atPlace(s, value), then })),
      }]);
      if (done) return madeAt(line, at.node, s.id, put);
    },
    movePoints: async (line, to, jump) => {
      const s = own(line.id)?.setting;
      if (!s) return;
      const moves = to.flatMap(({ id, at, value }) => {
        const [was] = points([id]);
        // One that only goes sideways keeps its value to the digit.
        return was ? [{ id: was.id, at, value: Math.abs(place(s, asNumber(s, was.value) ?? 0) - value) < 1e-9 ? was.value : atPlace(s, value) }] : [];
      });
      if (moves.length) await does(line, [{ do: "move_points", moves, ...(jump && { jump: true as const }) }]);
    },
    removePoints: async (line, ids) => {
      const there = points(ids).map((p) => p.id);
      if (there.length) await does(line, [{ do: "remove_points", ids: there }]);
    },
    drawLine: async (line, { from, until, points: drawn }) => {
      const at = own(line.id);
      if (!at) return;
      const { setting: s } = at, then = s.moves === "never" ? ("hold" as const) : ("line" as const);
      await does(line, [{ do: "replace_stretch", node: at.node, setting: s.id, ...(line.clip && { in: line.clip as Ref }), from, until, within: WITHIN, points: drawn.map(({ at, value }) => ({ at, value: atPlace(s, value), then })) }]);
    },
    takePoints: (line, ids) => {
      const at = own(line.id);
      if (!at) return;
      const { n, setting: s } = at, taken = points(ids).sort((a, b) => a.at - b.at), [first] = taken;
      if (!first) return;
      return { node: n.is, setting: s.id, points: taken.map((p) => ({ after: near(p.at - first.at), value: p.value, height: place(s, asNumber(s, p.value) ?? 0), then: p.then })) };
    },
    pastePoints: async (line, copied, at) => {
      const to = own(line.id);
      if (!to) return;
      if (!copied.points.length) return void notice("nothing pasted", curly("Nothing was pasted. The points would be past the clip's end."));
      const { n, setting: s } = to, same = copied.node === n.is && copied.setting === s.id;
      const put: PutPoint[] = copied.points.map((p) => ({ at: near(at + p.after), value: same ? (p.value as PutPoint["value"]) : atPlace(s, p.height), then: s.moves === "never" ? "hold" : p.then }));
      const where = { node: to.node, setting: s.id, ...(line.clip && { in: line.clip as Ref }) };
      // Not a stretch for one by itself: that would keep what was there too, as a jump beside it.
      const done = await does(line, [put.length === 1 ? { do: "put_points", ...where, points: put }
        : { do: "replace_stretch", ...where, from: put[0]!.at, until: near(put.at(-1)!.at + TICK), points: put }]);
      if (!done) return;
      // The core has put some of its own beside them.
      return madeAt(line, to.node, s.id, put);
    },
    setThen: async (line, ids, then) => {
      const steps = points(ids).filter((p) => p.then !== then).map((p): Step => ({ set: p.id as Id, field: "then", now: then }));
      if (steps.length) await does(line, steps);
    },
    heightAt: (id, height) => {
      const s = dawai.lane(id)?.setting;
      if (!s) return { value: height, text: "" };
      const x = asNumber(s, atPlace(s, height)) ?? 0;
      return { value: place(s, x), text: written(s, x, names()) };
    },
    pointValue: (lane, id) => {
      const s = own(lane)?.setting, [p] = points([id]);
      return s && p ? asNumber(s, p.value) : undefined;
    },
    readValue: (lane, text) => {
      const s = own(lane)?.setting;
      return s ? read(s, text, names()) : { wrong: "This setting is gone" };
    },
    typeValue: async (line, id, value) => {
      const s = own(line.id)?.setting, [p] = points([id]);
      if (s && p) await does(line, [{ do: "move_points", moves: [{ id: p.id, at: p.at, value: asValue(s, value) }] }]);
    },
  };
}
