// #470 as an agent uses it: a bass line whose notes touch, recorded and cut at its hits. And epic-lead-4's try: hear on a
// track that has only recordings, with a filter that opens. node realturns.mjs <dawai>
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { createInterface } from "node:readline";
const BIN = process.argv[2], R = "/work/realtu" + process.pid;
mkdirSync(R + "/songs", { recursive: true });
const d = spawn(BIN, ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--stepped", "--songs", R + "/songs"], { env: { ...process.env, HOME: R } });
d.stderr.on("data", (x) => console.log("STDERR", String(x)));
const at = await new Promise((r) => createInterface({ input: d.stdout }).once("line", (l) => r(JSON.parse(l))));
const key = readFileSync(R + "/data/agents-key", "utf8").trim();
let me;
const call = async (name, args) => {
  const r = await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: { ...args, me } } }) })).json();
  const x = r.result.content[0].text; if (r.result.isError) console.log("REFUSED", name, x); return x;
};
// 16 notes of half a beat, each as long as the way to the next. The same note comes twice in a row once.
const line = ["E1", "G1", "A1", "B1", "D2", "E2", "D2", "B1", "A1", "A1", "C2", "G1", "E2", "E1", "F1", "B1"];
const notes = line.map((n, i) => `${1 + Math.floor(i / 8)}|${1 + (i % 8) / 2} ${n} .5 v100`).join("\n");
try {
  me = /You are (\w+)/.exec(await call("look", {}))[1];
  await call("project", { do: "new", name: "Touching" }); await call("look", {});
  const kinds = {
    saw: [{ play: "Legato", glide: "0.1 ms", attack: "3 ms", release: "5 ms" }, [{ is: "saw", name: "Osc", set: { level: "-12 dB" } }, { is: "filter", name: "Dark", set: { kind: "Low", cutoff: "500 Hz" } }]],
    sine: [{ play: "Legato", glide: "0.1 ms", attack: "3 ms", release: "5 ms" }, [{ is: "tone", name: "Osc", set: { level: "-12 dB" } }]],
    glide: [{ play: "Legato", glide: "30 ms", attack: "3 ms", release: "5 ms" }, [{ is: "saw", name: "Osc", set: { level: "-12 dB" } }, { is: "filter", name: "Dark", set: { kind: "Low", cutoff: "500 Hz" } }]],
    poly: [{ play: "Poly", attack: "5 ms", release: "10 ms" }, [{ is: "saw", name: "Osc", set: { level: "-12 dB" } }, { is: "filter", name: "Dark", set: { kind: "Low", cutoff: "500 Hz" } }]],
  };
  for (const [name, [set, inside]] of Object.entries(kinds)) {
    const t = "b" + name;
    await call("edit", { steps: [{ add: "track", name: t }, { add: "node", is: "notes", name: "Box", to: t, set, inside }, { add: "clip", to: t, name: "Line", at: "1|1", loop: "2 bars", for: "2 bars", notes }] });
    await call("edit", { steps: [{ add: "sample", name: "Cut " + name, render: [t], bars: "1-2" }] });
    console.log(`-- ${name}, 16 notes\n` + await call("edit", { steps: [{ set: { [`cut ${name}.slices`]: "hits" } }] }));
    console.log(await call("look", { at: ["cut " + name] }));
  }
  // Only recordings on a track, and a filter that opens over eight bars.
  await call("edit", { steps: [{ add: "track", name: "Pad" }, { add: "node", is: "notes", name: "Box", to: "pad", inside: [{ is: "saw", name: "Osc", set: { level: "-15 dB" } }] }, { add: "clip", to: "pad", name: "Long", at: "1|1", loop: "8 bars", for: "8 bars", notes: "1|1 A2 32 v100" }] });
  await call("edit", { steps: [{ add: "sample", name: "Held", render: ["pad"], bars: "1-8" }, { add: "track", name: "Tape" }, { add: "node", is: "notes", name: "Player", to: "tape", set: { until: "The end" }, inside: [{ is: "sampler", set: { samples: [{ sample: "held" }] } }] }, { add: "node", is: "filter", name: "Opens", to: "tape", after: "player", set: { cutoff: "300 Hz" } }, { add: "clip", to: "tape", name: "Once", at: "1|1", for: "8 bars", notes: "1|1 C4 32" }, { curve: "tape/opens.cutoff", are: "1|1 300 Hz\n9|1 6 kHz" }] });
  console.log("-- a recording through a filter that opens\n" + await call("hear", { what: ["tape"], bars: "1-8" }));
} finally { d.kill("SIGTERM"); await new Promise((r) => d.on("exit", r)); if (!process.env.KEEP) rmSync(R, { recursive: true, force: true }); else console.log("KEPT", R); }
