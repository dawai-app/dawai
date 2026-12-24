// One real use: a real dawai with First song, a window (the app's own code) that asks for actions, and an agent with ramps.
// node use.ts <the built dawai>. With RAMPS=1 the agent's part too.
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { tmpdir } from "node:os";
import { join } from "node:path";
const APP = process.env.APP ?? "/work/dawai/app";
const { Dawai } = await import(`${APP}/link/dawai.ts`);
const { connectTo } = await import(`${APP}/link/socket.ts`);
const home = mkdtempSync(join(tmpdir(), "real-")), data = join(home, "data");
const child = spawn(process.argv[2]!, ["--data", data, "--agents-port", "0", "--window-port", "0", "--songs", join(home, "songs"), "--first-song", "--stepped"], { env: { ...process.env, HOME: home }, cwd: home, stdio: ["pipe", "pipe", "inherit"] });
const answers: ((line: any) => void)[] = [], lines: any[] = [];
createInterface({ input: child.stdout! }).on("line", (l) => { const x = JSON.parse(l); const to = answers.shift(); if (to) to(x); else lines.push(x); });
const heard = () => new Promise<any>((r) => (lines.length ? r(lines.shift()) : answers.push(r)));
const tell = (x: object) => { child.stdin!.write(JSON.stringify(x) + "\n"); return heard(); };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const until = async (what: string, so: () => unknown) => { for (let i = 0; i < 1000; i++) { if (so()) return; await sleep(10); } throw new Error(`waited too long: ${what}`); };
let failed = 0;
const check = (what: string, ok: boolean, more: unknown = "") => { if (!ok) failed++; console.log(ok ? "ok  " : "WRONG", what, more); };
try {
  const ready = await heard(), running = JSON.parse(readFileSync(join(data, "running.json"), "utf8"));
  console.log("ready says", Object.keys(ready), "running.json has", Object.keys(running));
  const port = running.window_port ?? ready.window_port ?? ready.window, agents = running.agents_port ?? ready.agents_port ?? ready.agents;
  const dawai = new Dawai(connectTo(async () => ({ port, secret: running.window_secret })));
  await until("the window has the song", () => dawai.known().state === "on" && dawai.known().music);
  const song = () => JSON.stringify(dawai.known().music);
  const music = () => dawai.known().music!;
  const wav = async (name: string) => { const r = await tell({ do: "render", to: join(home, name) }); if (!r.ok) throw new Error(JSON.stringify(r)); return readFileSync(join(home, name)); };
  const before = song(), sound = await wav("before.wav"), tracks = music().tracks as any[];
  console.log("tracks:", tracks.map((t) => t.name).join(", "), " first track's keys:", Object.keys(tracks[0]).join(" "));
  const clips = tracks.flatMap((t) => t.placed as any[]).map((p) => ({ id: p.clip.id, at: p.from, for: p.beats }));
  const end = Math.max(...clips.map((c) => c.at + c.for)), all = tracks.map((t) => t.id);
  const edit = async (what: string, steps: any[]) => { const o = await dawai.edit(steps); console.log(`\n${what}:`, JSON.stringify(o).slice(0, 900)); return o; };

  const copied = await edit(`bars from 0 to 16 copied to ${end}`, [{ do: "copy_bars", tracks: all, from: 0, until: 16, to: end }]);
  check("done", copied.is === "done");
  check("it says what was copied", copied.outcome?.copied?.length > 0, copied.outcome?.copied?.length);
  const longer = await wav("copied.wav");
  check("the song got longer", longer.length > sound.length, [sound.length, longer.length]);
  const made = await edit("a track copied, a clip on it, both named in one edit", [{ do: "copy_track", id: all[0], as: "?t" }, { set: "?t", field: "name", now: "Second voice" }, { do: "copy_clips", as: ["?c"], copies: [{ id: clips[0].id, to: { in: "?t", at: end + 64 } }] }]);
  check("both new things have ids", made.is === "done" && !!made.ids?.["?t"] && !!made.ids?.["?c"]);
  check("the window shows its name", music().tracks.some((t: any) => t.name === "Second voice"));
  const no = await edit("a split outside its clip, after a good step", [{ do: "add_track", as: "?x" }, { do: "split_clip", id: clips[0].id, at: end + 1000 }]);
  check("refused, and it's the second step", no.is === "refused" && no.why.step === 1, no.why && no.why.why);
  check("nothing of it stays", !music().tracks.some((t: any) => t.name === "Track 1" && !tracks.some((o) => o.name === "Track 1")));
  for (let i = 0; i < 2; i++) { const o = await dawai.back("undo"); check("undone", o.is === "done", JSON.stringify(o)); }
  await sleep(200);
  check("the song is as it was", song() === before);
  check("and sounds the same, to the last sample", (await wav("after.wav")).equals(sound));

  // What #783, #784 and #828 add.
  {
    const title = () => { const c = dawai.known().happened[0]?.change as any; return [c?.title?.replaceAll("\u00a0", " "), (c?.lines ?? []).map((l: string) => l.replaceAll("\u00a0", " "))] as [string, string[]]; };
    const tools = dawai.known().noteTools as any[];
    console.log("\nnote tools:", tools.map((t) => `${t.name}${t.main ? ` (${t.main})` : ""}`).join(", "));
    check("the window has the note tools", tools.length >= 7 && tools.find((t) => t.id === "swing")?.settings[0]?.start === 50 && tools.find((t) => t.id === "snap")?.grid === "grid");
    let edits = 0;
    const did = async (what: string, steps: any[]) => { const o = await edit(what, steps); if (o.is === "done") edits++; await sleep(50); console.log("   title:", JSON.stringify(title())); return o; };
    const two = tracks.find((t) => t.placed.length > 1)!, [one, next] = two.placed as any[];
    const moved = await did(`"${next.clip.name}" moved onto "${one.clip.name}" on ${two.name}`, [{ do: "move_clips", moves: [{ id: next.clip.id, to: { in: two.id, at: one.from } }] }]);
    check("its title says what was moved, and the lines what it cost", moved.is === "done" && title()[0].startsWith(`moved "${next.clip.name}" on ${two.name} from bar`) && title()[1].length > 1, title()[0]);
    const marks = await did("two sections", [{ do: "put_mark", kind: "section", at: 16, name: "Start" }, { do: "put_mark", as: "?h", kind: "section", at: 32, name: "Hook" }]);
    const onto = await did("Hook dragged onto Start", [{ do: "move_marks", moves: [{ id: marks.ids["?h"], at: 16 }] }]);
    check("the title is the move (#813)", onto.is === "done" && title()[0] === "moved the section Hook from bar 9 to bar 5", title()[0]);
    check("and a line says whose place it took", title()[1].includes("the section Hook took the place of the section Start at bar 5"), title()[1]);
    const clip = (tracks.find((t) => t.name === "Bass") ?? tracks[0]).placed[0].clip, was = await wav("unshaped.wav");
    const put = await did(`notes put in "${clip.name}"`, [{ do: "put_notes", in: clip.id, notes: [{ at: 0.25, pitch: 50, len: 0.5, vel: 100 }, { at: 1.25, pitch: 53, len: 0.5, vel: 90 }] }]);
    check("notes put", put.is === "done");
    const up = await did("transposed by an octave", [{ do: "shape", in: clip.id, tool: "transpose", with: { semitones: 12 } }]);
    check("shaped, and the title names the tool", up.is === "done" && /Transpose \+12 st/.test(title()[0]), title()[0]);
    check("it's heard", !(await wav("shaped.wav")).equals(was));
    const odd = await edit("swing at 60.5 %", [{ do: "shape", in: clip.id, tool: "swing", with: { percent: 60.5 } }]);
    check("refused in words", odd.is === "refused", odd.why?.wrong);
    const switched = (dawai.known().nodes as any[]).filter((n) => n.inputs.includes("sound") && n.gives === "sound" && n.settings.some((x: any) => x.unit === "switch"));
    console.log("\nnodes with a switch:", switched.map((n) => `${n.id}.${n.settings.find((x: any) => x.unit === "switch").id}`).join(", "));
    const kind = switched.find((n) => n.id === "stutter") ?? switched[0];
    if (kind) {
      const sw = kind.settings.find((x: any) => x.unit === "switch").id;
      const held = await did(`${kind.name} held on ${two.name} for a bar`, [{ do: "hold_switch", as: "?n", in: two.id, is: kind.id, name: kind.name, switch: sw, from: 8, until: 12 }]);
      check("held", held.is === "done" && !!held.ids?.["?n"], held.why?.wrong);
      if (held.is === "done") { const go = await did("let go again", [{ do: "let_go", node: held.ids["?n"], switch: sw, from: 8, until: 12 }]); check("let go", go.is === "done", go.why?.wrong); }
    }
    for (let i = 0; i < edits; i++) { const o = await dawai.back("undo"); check("undone", o.is === "done", JSON.stringify(o).slice(0, 200)); }
    await sleep(200);
    check("after all undos the song is as it was", song() === before);
    check("and sounds the same, to the last sample", (await wav("after2.wav")).equals(sound));
  }

  if (process.env.RAMPS) {
    const key = readFileSync(join(data, "agents-key"), "utf8").trim();
    let me: string | undefined;
    const call = async (name: string, args: any) => {
      const r = await fetch(`http://127.0.0.1:${agents}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: { ...args, ...(me && { me }) } } }) });
      const reply = JSON.parse((await r.text()).replaceAll(key, "KEY"));
      return reply.result.content[0].text as string;
    };
    const first = await call("look", {}); me = /^You are ([^.,]+)/.exec(first)![1];
    const filter = /([\w ]+\/[\w ]*[Ff]ilter[\w ]*)/.exec(await call("look", { at: tracks.map((t) => t.name) }));
    const nodes = tracks.flatMap((t) => (t.nodes ?? []).map((n: any) => ({ track: t.name, ...n })));
    console.log("\nnodes:", nodes.map((n) => `${n.track}/${n.name}`).join(", "), "| filter:", filter?.[1]);
    const cutoff = process.env.CUTOFF ?? `${filter![1]!.trim()}.cutoff`, other = process.env.OTHER ?? `${tracks[1].name}.level`;
    await tell({ do: "play" });
    let goes = true;
    const clock = (async () => { while (goes) { await tell({ do: "go on", samples: 4800 }); await sleep(20); } })();
    const say = (what: string, text: string) => console.log(`\n--- ${what}\n${text.split("\n").slice(0, 7).join("\n")}`);
    say("a ramp", await call("cue", { do: [{ ramp: cutoff, to: "2 kHz", over: "2 bars" }] }));
    say("look with wait: it arrived", await call("look", { wait: 50 }));
    say("two ramps", await call("cue", { do: [{ ramp: cutoff, to: "500 Hz", over: "2 bars" }, { ramp: other, to: "-20 dB", over: "2 bars" }] }));
    say("look with wait: two at once", await call("look", { wait: 50 }));
    say("a long ramp", await call("cue", { do: [{ ramp: cutoff, to: "3 kHz", over: "16 bars" }] }));
    const waits = call("look", { wait: 50 });
    await sleep(2500);
    const node = /\(?(n\d+)\)?/.exec(await call("look", { at: [cutoff.split(".")[0]] }))?.[1];
    const id = process.env.NODE_ID ?? nodes.find((n) => `${n.track}/${n.name}` === cutoff.split(".")[0])?.id ?? node;
    console.log("\nthe hand takes", id);
    let letGo!: () => void;
    const turned = dawai.turn({ set: id, field: "set.cutoff", now: 900 }, "hand 1", new Promise<undefined>((r) => { letGo = () => r(undefined); }));
    say("look with wait: a person took it on the way", await waits);
    letGo(); console.log("the hand's edit:", JSON.stringify(await turned).slice(0, 200));
    say("nobody does anything for 2 s", await call("look", { wait: 2 }));
    goes = false; await clock;
  }
} catch (e) { failed++; console.log("WRONG", e); }
console.log(failed ? `\n${failed} WRONG` : "\nAll as it should be."); child.kill(); process.exit(failed ? 1 : 0);
