// The window as it is on a real song, with a program that stands in for dawai: ?view=Song&pretend, or &pretend= one of these.
import { useState } from "react";
import { Dawai, type Clock } from "../link/dawai.ts";
import { Live } from "../link/live.tsx";
import type { Fault, Saving, Step } from "../link/messages.ts";
import { Pretend } from "../link/pretend.ts";
import { STUCK } from "./stuck.ts";
import type { Id, Thing } from "../link/records.ts";
import { NODES, boxed, large, mastered, recordings, sampled, sending, small, unjoined } from "../link/songs.ts";
import type { View } from "../views/model.ts";

const ask = new URLSearchParams(location.search), scene = ask.get("pretend");
const { song, bass, filter } = small(), AGENTS = [ask.get("called") ?? "Moss", "Pico", "Fern", "Otter", "Juniper"];
/** The small song, with a line for the bass's cutoff: two points, and a jump. */
const drawn = (): Thing[] => [...song, { id: "v1", kind: "curve", node: filter, setting: "cutoff" }, ...[[8, 200], [32, 2000], [64, 2000], [64 + 1 / 960, 200]].map(([at, value], i): Thing => ({ id: `p${i + 1}`, kind: "point", in: "v1", at: at!, value: value!, then: i === 2 ? "hold" : "line" }))];
/** The small song, with a Stutter on the bass and two fills that are one catch: 1/16 into 1/32. */
const filled = (): Thing[] => [...song, { id: "n900", kind: "node", in: bass, is: "stutter", name: "Stutter", on: true, x: 900, y: 0 },
  ...([["hold", [[0, false], [32, true], [40, false]]], ["slice", [[0, 0.25], [36, 0.125]]]] as const).flatMap(([setting, points], i): Thing[] => [
    { id: `v${i + 90}`, kind: "curve", node: "n900", setting }, ...points.map(([at, value], j): Thing => ({ id: `p${90 + i * 10 + j}`, kind: "point", in: `v${i + 90}`, at, value, then: "hold" }))])];

/** The same, with a line of its own in every clip of the bass, which then plays in place of that one. */
const covered = (): Thing[] => {
  const all = drawn(), of = all.filter((t) => t.kind === "clip" && t.in === bass);
  return [...all, ...of.flatMap((c, i): Thing[] => [{ id: `v${i + 2}`, kind: "curve", node: filter, setting: "cutoff", in: c.id }, { id: `p${i + 5}`, kind: "point", in: `v${i + 2}`, at: 0, value: 800, then: "line" }])];
};
const cutoff = (now: number): Step => ({ set: filter, field: "set.cutoff", now });

const FAST: Clock = { now: () => performance.now() * 20, later: (run, after) => { const t = setTimeout(run, after / 20); return () => clearTimeout(t); } };

const FAULT: Fault = { is: "fault", wrong: "The song can't be changed any more, because of a fault in dawai", fix: "Any music goes on until you silence it or quit dawai. Then open dawai again" }; // as in crates/link/messages
const QUIET: Fault = { ...FAULT, fix: "It's quiet now. Quit dawai and open it again", quiet: true };
const FULL: Saving = { saving: "failing", why: "The disk is full. Make room, and dawai saves again by itself." }; // the same
const saving = (p: Pretend, now: Saving) => { p.saving = now; p.say({ is: "saving", saving: now }); };
const TAKEN = { wrong: "Agents can't connect right now: port 7373 is taken by another program. Quit that program, then quit dawai and open it again." }; // in crates/dawai, main.rs and ports.rs
/** Ten seconds never go by, so it stays lost, however long it's looked at. */
const LOST: Clock = { now: () => performance.now(), later: (run, after) => { const t = after < 10_000 ? setTimeout(run, after) : undefined; return () => clearTimeout(t); } };

/** What's different in each, once the window is connected. */
const SCENES: Record<string, (p: Pretend) => void> = {
  going: (p) => { p.later("a2", { at: 76, running: p.playback.place.running + 35.5 }, bass); }, // Moss removed Bass, for bar 20
  goingclip: (p) => { // Moss removed the bass's first clip in the grid and its first on the timeline, for bar 20
    const all = [...p.song.values()], mine = all.filter((t) => t.kind === "clip" && t.in === bass) as { id: Id; row?: Id; at?: number }[];
    for (const c of [mine.find((c) => c.row), mine.find((c) => c.at !== undefined)]) if (c) p.later("a2", { at: 76, running: p.playback.place.running + 35.5 }, c.id);
  },
  goingbox: (p) => { // Moss removed the bass's filter, for bar 20: what fed it now goes where it went
    const cables = [...p.song.values()].filter((c) => c.kind === "cable") as { id: Id; from: Id; to: Id }[], out = cables.find((c) => c.from === filter)!, into = cables.find((c) => c.to === filter)!;
    p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number + 1, who: "a2", title: "removed Filter", tracks: [bass], cue: false, asked: "bar", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [] }]) });
    p.by("a2", { remove: filter }, ...cables.filter((c) => c.from === filter || c.to === filter).map((c) => ({ remove: c.id })), { make: { id: "?c", kind: "cable", from: into.from, to: out.to } });
  },
  undone: (p) => { // Moss undid your change to the bass's cutoff, and both wait for bar 15
    const both = { tracks: [bass], cue: false, asked: "4 bars", lands: { at: 56, running: p.playback.place.running + 15.5 }, held: false, needs: [], loading: [] }, said = "changed Bass Cutoff from 1000 Hz to 400 Hz";
    p.say({ is: "waiting", waiting: (p.waiting = [{ ...both, number: p.number + 1, who: "p1", title: said, undone_by: { number: p.number + 2, who: "a2" } }, { ...both, number: p.number + 2, who: "a2", title: `undid: ${said}` }]) });
  },
  later: (p) => { p.playback = { ...p.playback, playing: true }; p.whole(); setTimeout(() => { p.playback.unheard = true; p.say({ is: "playback", playback: p.playback }); p.by("a2", cutoff(900)); }, 100); }, // an agent's change while it plays
  silent: (p) => { p.playback = { ...p.playback, playing: true, turn: 2, silent: true, by: "a2" }; p.say({ is: "playback", playback: p.playback }); }, // an agent pressed Play
  quiet: (p) => { p.playback = { ...p.playback, playing: false, turn: 3, would_be_heard: true, stopped_by: "a2" }; p.say({ is: "playback", playback: p.playback }); }, // an agent stopped what you heard
  refuses: (p) => { const say = p.answer; p.answer = (many) => { p.refusal = { wrong: "Moss is changing it right now", fix: "Try again in a moment" }; say.call(p, many); }; }, // whatever is asked for
  broken: (p) => { p.holding = p.forgets = true; document.addEventListener("pointerup", () => { p.cut(true); setTimeout(() => { p.holding = false; p.down = false; }, 1500); }, { once: true }); }, // let go of a knob
  taken: (p) => { const say = p.answer; p.answer = (many) => { p.refusal = TAKEN; say.call(p, many); }; },
  lost: (p) => p.cut(true),
  loops: (p) => { p.playback = { ...p.playback, playing: true, turn: 2, place: { at: 9, running: 41, back: { at: 8, running: 48 } } }; p.bars = [1, 2, 3, 4, 5, 6, 7, 8].map((i) => ({ bar: i % 2 ? 4 : 3, long: 4, running: 40 + i * 4, ...(i % 2 === 0 && { goes: true as const }) })); p.looping({ now: { from: 8, to: 16, on: true, by: "a2", switched_by: "a2" } }); p.say({ is: "bars", bars: p.bars }, { is: "playback", playback: p.playback }); }, // an agent loops bars 3 and 4
  saves: (p) => saving(p, { saving: "yes" }),
  failing: (p) => saving(p, FULL),
  damaged: (p) => p.say({ is: "troubles", troubles: (p.troubles = [{ what: "nearly_full" }, { what: "end_lost", after: new Date(2026, 11, 22, 14, 32).getTime() }]) }), // the end of its history, and the disk is nearly full
  busy: (p) => p.say({ is: "busy", busy: (p.busy = { how: "nearly", tracks: [bass, "main"] }) }), // the Mac can hardly keep up
  failed: (p) => p.fails(filter), // the bass's Filter failed while the song played
  away: (p) => p.cut(true), // for more than 10 seconds, which go by 20 times as fast
  fault: (p) => { p.quiet = QUIET; p.say(FAULT); },
  stopped: (p) => { p.say({ is: "stopping" }); p.cut(true); },
};

export function Pretending() {
  const [dawai] = useState(() => {
    const p = new Pretend(scene === "large" ? large().song : scene === "master" ? mastered().song : scene === "boxes" ? boxed().song : scene === "unjoined" ? unjoined().song : scene === "recordings" ? recordings().song : scene === "drawn" ? drawn() : scene === "samples" ? sampled().song : scene === "filled" ? filled() : scene === "covered" ? covered() : scene === "sends" ? sending().song : song, NODES);
    p.playback.place = { at: 40.5, running: 40.5 };
    if (scene === "master") p.louder = { set: mastered().limiter, field: "set.push" };
    p.people = [p.people[0]!, ...AGENTS.slice(0, Number(ask.get("agents") ?? 1)).map((name, i) => ({ id: `a${i + 2}`, name, person: false, is: "here" as const }))];
    if (scene === "other") p.version = 2;
    p.delay = 30;
    if (scene === "never" || STUCK[scene ?? ""]) p.down = true;
    if (scene === "slow") p.whole = () => {};
    const d = new Dawai(p.connect, { away: FAST, lost: LOST }[scene ?? ""]);
    const off = d.watch(() => { if (d.known().state === "on") { off(); setTimeout(() => SCENES[scene ?? ""]?.(p)); } });
    Object.assign(window, { pretend: p, dawai: d }); // for the tests
    return d;
  });
  const [stuck, setStuck] = useState(STUCK[scene ?? ""]);
  const view = (ask.get("view") as View) ?? "Song";
  return <Live dawai={dawai} stuck={stuck} onFirst={() => setStuck(undefined)} again="To try again, start dawai again in Terminal." quit={ask.has("quit") ? "To quit dawai, press Control C in the Terminal window you started it from." : undefined} first={{ view, selected: ask.get("selected") ?? (scene === "boxes" ? boxed().bass : scene === "unjoined" ? unjoined().bass : scene === "recordings" ? recordings().vox : scene === "samples" ? sampled().drums.track : bass), open: view === "Song" && ask.get("open") === "bass" ? bass : undefined, tab: ask.get("tab")?.toLowerCase() }} />;
}
