// The window as it is on a real song, with a program that stands in for dawai: ?view=Song&pretend, or &pretend= one of these.
import { useState } from "react";
import { Dawai, type Clock } from "../link/dawai.ts";
import { Live } from "../link/live.tsx";
import type { Fault, MadeUp, PickedFolder, Ref, SavedRack, Saving, SoundInFolder, SongInFolder, Step, PickFor, Version } from "../link/messages.ts";
import { Pretend, type Held } from "../link/pretend.ts";
import { STUCK } from "./stuck.ts";
import type { Id, Thing } from "../link/records.ts";
import { WITH_DEVICES, busy, pictured } from "./devices.ts";
import { NODES, boxed, large, mastered, mixing, oneRack, racked, recordings, sampled, sending, small, unjoined } from "../link/songs.ts";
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

/** Three folders: one that was read, with a folder in it, one that wasn't since dawai started, and one that's gone. */
const FOLDERS: PickedFolder[] = [{ folder: 1, name: "Drum loops", how: "read", sounds: 4 }, { folder: 2, name: "Field recordings", how: "not_read" }, { folder: 3, name: "Old disk", how: "cant", why: "gone" }];
/** The number of the songs folder, as dawai gives it. */
const SONGS = 4294967296;
const IN_FOLDERS: SoundInFolder[] = [
  { sound: 11, folder: 1, name: "Rain on tin.wav", length: 4 }, { sound: 12, folder: 1, name: "Cloud only.wav", only_online: true },
  { sound: 13, folder: 1, name: "Kick dry.wav", in: { id: 1, name: "Kicks" }, length: 0.4 }, { sound: 14, folder: 1, name: "Kick with a very long name, played in the kitchen on a biscuit tin.aif", in: { id: 1, name: "Kicks" } },
  { sound: 21, folder: 2, name: "Gulls.wav", length: 71 },
];
/** Only the Mac app has the dialog. Here it "picks" one more folder, or for exports what `pretend.dialog` says. */
const picks = (p: Pretend) => async (what: PickFor) => {
  if (what === "exports") return p.pickExports();
  if (what === "song") return p.pickSong();
  if (what === "save_in") return p.pickSaveFolder();
  const folder = Math.max(0, ...p.picked.map((f) => f.folder)) + 1;
  p.picks([...p.picked, { folder, name: "Snares", how: "not_read" }]);
  return { folder };
};
/** The list of saved racks, with one of each kind. */
const SAVED_RACKS: SavedRack[] = [
  { saved: 3, name: "Growl", sort: "instrument", holds: ["Saw", "Filter", "Echo"] },
  { saved: 4, name: "Wide echo", by: "Moss", sort: "effect", holds: ["Delay", "Width", "Filter", "EQ", "Reverb"] },
  { saved: 5, name: "Wobble", sort: "control", holds: ["LFO", "Speed"] },
  { saved: 8, name: "Choir", wrong: "newer" },
  { saved: 9, name: "", wrong: "unreadable" },
];
const FAST: Clock = { now: () => performance.now() * 20, later: (run, after) => { const t = setTimeout(run, after / 20); return () => clearTimeout(t); } };

const FAULT: Fault = { is: "fault", wrong: "The song can't be changed any more, because of a fault in dawai", fix: "Any music goes on until you stop it or quit dawai. Then open dawai again" }; // as in crates/link/messages
const QUIET: Fault = { ...FAULT, fix: "It's quiet now. Quit dawai and open it again", quiet: true };
const FULL: Saving = { saving: "failing", why: "The disk is full. Make room, and dawai saves again by itself." }; // the same
const saving = (p: Pretend, now: Saving) => { p.saving = now; p.say({ is: "saving", saving: now }); };
const TAKEN = { wrong: "Agents can't connect right now: port 7373 is taken by another program. Quit that program, then quit dawai and open it again." }; // in crates/dawai, main.rs and ports.rs
/** Ten seconds never go by, so it stays lost, however long it's looked at. */
const LOST: Clock = { now: () => performance.now(), later: (run, after) => { const t = after < 10_000 ? setTimeout(run, after) : undefined; return () => clearTimeout(t); } };

/** 2,500 lines, two minutes apart, every fourth one Moss's. The newest 12 are up to now and the rest a day before, so a
 *  heading is near the top. The newest 200 come with the song. */
function longHistory(p: Pretend) {
  const happened = Array.from({ length: 2500 }, (_, n) => ({ change: { edit: n + 1, who: n % 4 ? "p1" : "a2", date: Date.now() - (2499 - n) * 120_000 - (n < 2488 ? 86_400_000 : 0), bar: 1 + (n % 64), title: `changed Bass Cutoff to ${200 + (n % 700)} Hz`, undoes: [] }, tracks: [bass] }));
  p.older = { happened, gone: {}, beside: [] };
  p.happened = happened.slice(-200);
  p.number = 2500;
  p.whole();
}
/** Once the button in the top bar can be pressed and says this. */
const onceItSays = (says: "Play" | "Stop", then: () => void) => {
  const look = setInterval(() => {
    if (document.querySelector(".topbar .button.main:enabled")?.textContent !== says) return;
    clearInterval(look);
    then();
  }, 20);
};

/** A person's Play, and then the song comes to its end after bar 32. */
const ends = (p: Pretend) => {
  onceItSays("Play", () => { p.playback = { ...p.playback, playing: true, turn: 2, by: "p1" }; p.say({ is: "playback", playback: p.playback }); onceItSays("Stop", () => {
    p.playback = { ...p.playback, playing: false, turn: 3, by: undefined, stopped: "ended", place: { ...p.playback.place, at: 128 } };
    p.say({ is: "playback", playback: p.playback });
  }); });
};

/** Versions of the song, made some days ago. Open Chorus with strings has been changed. */
const ago = (days: number, hour: number, minute: number) => { const at = new Date(); at.setDate(at.getDate() - days); return at.setHours(hour, minute, 0, 0); };
const VERSIONS: Version[] = [
  { version: 4, name: "Chorus with strings", date: ago(0, 0, 5), by: "You" },
  { version: 3, date: ago(0, 0, 0), by: "You" },
  { version: 2, name: "Warmer bass", date: ago(1, 21, 16), by: "a2" },
  { version: 1, name: "First idea", date: ago(5, 18, 30), by: "You" },
];
/** `versions-many` has a long list, with ones that can't be read and a long name. */
const MANY: Version[] = [{ version: 30, name: "A very long name for a version that goes on and on past the end", date: ago(0, 0, 10), by: "You" },
  ...Array.from({ length: 27 }, (_, i): Version => ({ version: 29 - i, date: ago(i + 1, 12, 0), by: "You", ...(i === 1 ? { cant: "newer" } : i === 2 && { cant: "damaged", date: 0, by: "" }) }))];

/** What's in the other songs. "Night bus" is damaged, and "Paper boats"' sounds are more than show at once. */
const INSIDE: Record<string, Held> = {
  "Harbour lights": {
    sounds: [{ name: "Gulls", length: 48 }, { name: "Rope on metal", length: 3 }, { name: "Piano, one take", length: 72 }, { name: "Foghorn", length: 6, missing: true }],
    versions: [{ version: 4, date: ago(1, 12, 0), by: "You" }, { version: 3, name: "Slower", date: ago(7, 18, 30), by: "You" }, { version: 2, date: ago(9, 10, 0), by: "You", cant: "newer" }, { version: 1, date: ago(9, 9, 0), by: "You" }],
    changed: true,
    cannot: { 1: "damaged" },
  },
  "Rain 2": {},
  "Night bus": { why: "damaged", wrong: "This song is damaged", versions: [{ version: 1, name: "Before", date: ago(3, 12, 0), by: "You" }] },
  "Slow morning": { why: "only_online", wrong: "This song is only in iCloud", fix: "Download it in Finder first" },
  "Paper boats with a very long name that goes on past the end of the row": {
    sounds: Array.from({ length: 450 }, (_, i) => ({ name: `Take ${i + 1}`, length: 2 })),
    versions: Array.from({ length: 12 }, (_, i) => ({ version: 12 - i, date: ago(i, 12, 0), by: "You" })),
  },
};

/** What's different in each, once the window is connected. */
const SCENES: Record<string, (p: Pretend) => void> = {
  history: longHistory,
  savedracks: (p) => p.racksSaved(SAVED_RACKS),
  folders: (p) => { p.inFolders = IN_FOLDERS; p.picks(FOLDERS); },
  // The songs folder, and an album with the open song in it.
  songs: (p) => {
    const song = (name: string, folder: number, inside?: SongInFolder["in"]): SongInFolder => ({ song: p.songNumber(name), name, folder, ...(inside && { in: inside }) });
    const takes = { id: 31, name: "Early takes" };
    p.albums.set(p.called, "Night album");
    p.others = ["Harbour lights", "Night bus", "Paper boats", "Rain 2", "Harbour lights, slow"];
    p.songsInFolders = [
      song("Rain 2", SONGS), song("Slow morning", SONGS),
      song("Harbour lights", 1), song("Night bus", 1), song("Paper boats with a very long name that goes on past the end of the row", 1), song(p.called, 1), song("Harbour lights, slow", 1, takes),
    ];
    p.inFolders = IN_FOLDERS.filter((s) => s.folder === 2).map((s) => ({ ...s, folder: 3 }));
    p.picks([{ folder: SONGS, name: "dawai", own: true, how: "read", sounds: 0, songs: 2 }, { folder: 1, name: "Night album", how: "read", sounds: 0, songs: 5 }, { folder: 3, name: "Field recordings", how: "read", sounds: 1 }]);
  },
  // "songs", with what's inside some of them: see INSIDE.
  inside: (p) => {
    p.insides = new Map(Object.entries(INSIDE));
    p.insides.set(p.called, { of: { 2: [{ name: "Rain on tin", length: 4 }, { name: "Voice, take 1", length: 29 }], 3: [] } });
    SCENES.songs!(p);
  },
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
  coming: (p) => { // for bar 20 Moss added a track with two clips, a clip in the grid on Drums and an Echo on Chords, and removed Bass. Chords is launched then
    const all = [...p.song.values()] as { id: Id; kind: string; name?: string; from?: Id; to?: Id }[], one = (kind: string, name: string) => all.find((x) => x.kind === kind && x.name === name)!.id;
    const drums = one("track", "Drums"), chords = one("track", "Chords"), pad = one("node", "Pad"), row = one("row", "Row 2"), wire = all.find((x) => x.kind === "cable" && x.from === pad)!;
    const line = { cue: false, asked: "bar", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [], who: "a2" };
    const clip = (id: MadeUp, on: Ref, name: string, at: object): Step => ({ make: { id, kind: "clip", in: on, name, loop: 16, from: 0, ...at } } as Step);
    const makes = (...steps: Step[]) => { const had = new Set(p.song.keys()); p.by("a2", ...steps); return [...p.song.values()].filter((x) => !had.has(x.id)); };
    const rain = makes({ make: { id: "?t", kind: "track", name: "Rain", colour: 7, order: 2.5 } }, clip("?a", "?t", "Drizzle", { row }), clip("?b", "?t", "Drizzle", { at: 80, for: 32 })).filter((x) => x.kind === "track"), first = p.number;
    const fill = makes(clip("?c", drums, "Fill", { row })), second = p.number;
    const echo = makes({ make: { id: "?n", kind: "node", in: chords, is: "delay", name: "Echo", on: true, x: 300, y: 0 } }, { remove: wire.id }, { make: { id: "?v", kind: "cable", from: pad, to: "?n" } }, { make: { id: "?w", kind: "cable", from: "?n", to: wire.to! } });
    const four = [...p.song.values()].find((x) => x.kind === "clip" && x.in === chords && "row" in x)!.id, ids = (made: { id: string }[]) => made.map((x) => x.id as Id);
    p.say({ is: "waiting", waiting: (p.waiting = [{ ...line, number: first, title: "added Rain", tracks: ids(rain), makes: ids(rain) }, { ...line, number: second, title: "added Fill to Drums", tracks: [drums], makes: ids(fill) }, { ...line, number: p.number, title: "added Echo to Chords", tracks: [chords], makes: ids(echo) },
      { ...line, number: 9000, title: "launch Four chords", tracks: [chords], cue: true, does: [{ launch: four }] }]) });
    p.later("a2", line.lands, bass);
  },
  undone: (p) => { // Moss undid your change to the bass's cutoff, and both wait for bar 15
    const both = { tracks: [bass], cue: false, asked: "4 bars", lands: { at: 56, running: p.playback.place.running + 15.5 }, held: false, needs: [], loading: [] }, said = "changed Bass Cutoff from 1000 Hz to 400 Hz";
    p.say({ is: "waiting", waiting: (p.waiting = [{ ...both, number: p.number + 1, who: "p1", title: said, undone_by: { number: p.number + 2, who: "a2" } }, { ...both, number: p.number + 2, who: "a2", title: `undid: ${said}` }]) });
  },
  later: (p) => { p.playback = { ...p.playback, playing: true }; p.whole(); setTimeout(() => { p.playback.unheard = true; p.say({ is: "playback", playback: p.playback }); p.by("a2", cutoff(900)); }, 100); }, // an agent's change while it plays
  // Only what comes after the window has shown how it was is news in it.
  "agent-started": (p) => onceItSays("Play", () => { p.playback = { ...p.playback, playing: true, turn: 2, by: "a2" }; p.say({ is: "playback", playback: p.playback }); }),
  "agent-stopped": (p) => { SCENES["agent-started"]!(p); onceItSays("Stop", () => { p.playback = { ...p.playback, playing: false, turn: 3, by: undefined, stopped_by: "a2" }; p.say({ is: "playback", playback: p.playback }); }); },
  "song-ended": ends,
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

export function Pretending({ as }: { as?: Parameters<typeof Live>[0]["as"] } = {}) {
  const [dawai] = useState(() => {
    const p = new Pretend(scene === "large" ? large().song : scene === "master" ? mastered().song : scene === "boxes" ? boxed().song : scene === "racks" || scene === "savedracks" ? racked().song : scene === "onerack" ? oneRack().song : scene === "unjoined" ? unjoined().song : scene === "recordings" ? recordings().song : scene === "drawn" ? drawn() : scene === "samples" ? sampled().song : scene === "filled" ? filled() : scene === "covered" ? covered() : scene === "sends" ? sending().song : scene === "mixing" ? mixing().song : scene === "lowmixing" ? mastered(mixing()).song : scene === "pictures" ? pictured().song : scene === "busytrack" ? busy().song : song, scene === "pictures" || scene === "busytrack" ? WITH_DEVICES : NODES);
    p.playback.place = { at: 40.5, running: 40.5 };
    if (scene === "master") p.louder = { set: mastered().limiter, field: "set.push" };
    p.people = [p.people[0]!, ...AGENTS.slice(0, Number(ask.get("agents") ?? 1)).map((name, i) => ({ id: `a${i + 2}`, name, person: false, is: "here" as const }))];
    if (scene === "other") p.version = 2;
    // A dawai with versions says so when the window comes, and sends them after the song.
    if (scene?.startsWith("versions") || scene === "inside") {
      p.takes = [...p.takes, "versions", "open_versions"];
      p.saving = { saving: "yes" }; // a version is only made of a song that can be saved
      if (scene === "inside") p.takes.push("inside_songs");
      if (scene === "versions" || scene === "inside") Object.assign(p, { versions: VERSIONS.map((v) => (v.by === "a2" ? { ...v, by: AGENTS[0]! } : v)), versionOn: { version: 4, changed: true } });
      if (scene === "versions-many") Object.assign(p, { versions: MANY, versionOn: { version: 30, changed: false } });
    }
    p.delay = 30;
    if (scene === "never" || STUCK[scene ?? ""]) p.down = true;
    if (scene === "slow") p.whole = () => {};
    const d = new Dawai(p.connect, { away: FAST, lost: LOST }[scene ?? ""]);
    const off = d.watch(() => { if (d.known().state === "on") { off(); setTimeout(() => SCENES[scene ?? ""]?.(p)); } });
    Object.assign(window, { pretend: p, dawai: d }); // for the tests
    return d;
  });
  const [pick] = useState(() => (ask.has("mac") ? (what: PickFor) => picks((window as unknown as { pretend: Pretend }).pretend)(what) : undefined));
  const [stuck, setStuck] = useState(STUCK[scene ?? ""]);
  const view = (ask.get("view") as View) ?? "Song";
  return <Live as={as} pick={pick} dawai={dawai} stuck={stuck} onFirst={() => setStuck(undefined)} onAgain={ask.has("quit") || STUCK[scene ?? ""] ? () => setStuck(undefined) : undefined} quit={ask.has("quit") ? "To quit dawai, press Cmd Q." : undefined} first={{ view, selected: ask.get("selected") ?? (scene === "pictures" ? pictured().bass : scene === "busytrack" ? busy().bass : scene === "boxes" ? boxed().bass : scene === "racks" || scene === "savedracks" ? racked().bass : scene === "onerack" ? oneRack().kick : scene === "unjoined" ? unjoined().bass : scene === "recordings" ? recordings().vox : scene === "samples" ? sampled().drums.track : scene === "coming" ? song.find((x) => x.kind === "track" && x.name === "Chords")!.id : bass), open: view === "Song" && ask.get("open") === "bass" ? (scene === "busytrack" ? busy().bass : bass) : undefined, tab: ask.get("tab")?.toLowerCase() }} />;
}
