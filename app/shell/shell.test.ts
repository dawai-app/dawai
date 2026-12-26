// How the Mac app starts our program and stops it, with a stand-in for that, and how a new app takes the old one's place.
import assert from "node:assert/strict";
import { existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { licence } from "./about.ts";
import { ID, idOf, notOurs, places, readStart, type Places } from "./ours.ts";
import { LOG, Program } from "./program.ts";
import { appId, swap } from "./swap.ts";

const all = realpathSync(mkdtempSync(join(tmpdir(), "dawai-shell-")));
after(() => rmSync(all, { recursive: true }));
const folder = () => mkdtempSync(join(all, "x"));

// It does what crates/dawai/src/main.rs does: one at a time, says where it is, and saves when it's asked to stop. `how.json` says what goes wrong.
const STAND_IN = `
import { createHash } from "node:crypto";
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
const words = process.argv.slice(2), data = words[words.indexOf("--data") + 1], first = words.includes("--first-song");
const how = JSON.parse(readFileSync(data + "/how.json", "utf8")), end = (code, why) => { console.error("dawai didn't start: " + why); process.exit(code); };
appendFileSync(data + "/started", words.join(" ") + "\\n");
if (how.damaged && !first) { console.error("What's wrong exactly: line 14"); end(3, "“Rain song” is damaged."); }
if (existsSync(data + "/taken")) end(2, "another dawai is already using the folder.");
const server = createServer().on("upgrade", (ask, socket) => {
  socket.write("HTTP/1.1 101 Switching Protocols\\r\\nUpgrade: websocket\\r\\nConnection: Upgrade\\r\\nSec-WebSocket-Accept: " + createHash("sha1").update(ask.headers["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest("base64") + "\\r\\n\\r\\n");
  const say = (what) => { const said = Buffer.from(JSON.stringify(what)); socket.write(Buffer.concat([Buffer.from([0x81, said.length]), said])); };
  socket.once("data", () => {
    say({ is: "hello" });
    say({ is: "whole", saving: how.unsaved ? { saving: "failing", why: "The disk is full." } : { saving: "yes" } });
    if (how.unsaved === "for a moment") setTimeout(say, 50, { is: "saving", saving: { saving: "yes" } });
  }).on("error", () => {});
}).listen(0, "127.0.0.1", () => {
  writeFileSync(data + "/taken", "");
  writeFileSync(data + "/running.json", JSON.stringify({ ready: true, window_port: server.address().port, window_secret: "made anew", pid: process.pid }));
  console.log('{"ready":true}');
});
process.on("SIGUSR2", () => process.exit(1));
process.on("SIGTERM", () => { if (how.hangs) return; if (how.breaks) process.exit(101); if (how.unsaved) { console.error("dawai stopped, and not everything is saved: the disk is full"); process.exit(4); } writeFileSync(data + "/saved", ""); process.exit(0); });
`;
const standIn = join(all, "stand-in.mjs");
writeFileSync(standIn, STAND_IN);

function given(how: { damaged?: boolean; unsaved?: true | "for a moment"; breaks?: true; hangs?: true } = {}) {
  const data = folder(), at: Places = { data, songs: "/songs", app: "", agents: 0, muted: true };
  writeFileSync(join(data, "how.json"), JSON.stringify(how));
  const program = () => new Program(process.execPath, at, [standIn]), started = () => readFileSync(join(data, "started"), "utf8").trim().split("\n");
  return { data, program, started };
}
async function until(what: () => boolean) {
  while (!what()) await new Promise((r) => setTimeout(r, 5)); // the runner's own limit ends it
}

test("it starts our program, says where that is, and stops it once it has saved", async () => {
  const { data, program, started } = given(), p = program();
  assert.deepEqual(p.where(), { status: 503, body: {} });
  assert.equal(await p.start(), true);
  assert.equal(await p.start(), false, "it runs already");
  await until(() => p.where().status === 200);
  assert.equal((p.where().body as { secret: string }).secret, "made anew");
  assert.deepEqual(started(), [`--data ${data} --window-port 0 --window-page dawai://window --agents-port 0 --songs /songs --muted`]);
  assert.equal(await p.stop(), undefined);
  assert.ok(existsSync(join(data, "saved")));
  assert.ok(!readFileSync(join(data, LOG), "utf8").includes("made anew"), "the secret isn't written down");
});

test("the last song can't be opened: it says why, and starts with First song when asked", async () => {
  const { program, started } = given({ damaged: true }), p = program();
  await p.start();
  await until(() => "wrong" in p.where().body);
  assert.deepEqual(p.where(), { status: 503, body: { wrong: "“Rain song” is damaged.", first_song: true, exactly: "line 14" } });
  assert.equal(await p.start(true), true);
  await until(() => p.where().status === 200);
  assert.match(started()[1]!, /--first-song/);
  await p.stop();
});

test("what couldn't be saved is told", async () => {
  const p = given({ unsaved: true }).program();
  await p.start();
  await until(() => p.where().status === 200);
  assert.equal(await p.stop(), "the disk is full");
});

test("our program breaks while it stops: that's told too, also without a word from it", async () => {
  const p = given({ breaks: true }).program();
  await p.start();
  await until(() => p.where().status === 200);
  assert.equal(await p.stop(), "dawai stopped before it had saved everything.");
});

test("what it said is gone: quitting still works, and so does starting it again", async () => {
  const { data, program } = given(), p = program();
  await p.start();
  await until(() => p.where().status === 200);
  rmSync(join(data, LOG));
  process.kill((JSON.parse(readFileSync(join(data, "running.json"), "utf8")) as { pid: number }).pid, "SIGUSR2");
  await until(() => "wrong" in p.where().body);
  rmSync(join(data, "taken"));
  assert.equal(await p.start(), true);
  await until(() => existsSync(join(data, "taken")));
  rmSync(join(data, LOG));
  assert.equal(await p.stop(), undefined);
  assert.ok(existsSync(join(data, "saved")));
});

test("before it's stopped the app knows whether saving fails, and when it works again", async () => {
  for (const [unsaved, tells] of [[undefined, [undefined]], [true, ["The disk is full."]], ["for a moment", ["The disk is full.", undefined]]] as const) {
    const p = given({ unsaved }).program(), told: (string | undefined)[] = [];
    await p.start();
    await until(() => p.where().status === 200);
    const { there, close } = p.watchSaving((why) => told.push(why));
    await there;
    await until(() => told.length === tells.length);
    assert.deepEqual(told, tells);
    close();
    await p.stop();
  }
});

test("our program ends by itself: that's told, and it can be started again", async () => {
  const { data, program } = given(), p = program();
  await p.start();
  await until(() => p.where().status === 200);
  process.kill((JSON.parse(readFileSync(join(data, "running.json"), "utf8")) as { pid: number }).pid, "SIGUSR2");
  await until(() => "ended" in p.where().body);
  rmSync(join(data, "taken"));
  assert.equal(await p.start(), true);
  await until(() => p.where().status === 200);
  await p.stop();
});

test("opened again after a crash of its own: it finds the dawai that still runs, and starts no other", async () => {
  const { data, program, started } = given(), old = program(), anew = program();
  await old.start();
  await until(() => old.where().status === 200);
  assert.equal(await anew.start(), false);
  assert.deepEqual(anew.where(), old.where());
  assert.equal(started().length, 1);
  assert.equal(await anew.stop(), undefined, "and quitting stops that one");
  assert.ok(existsSync(join(data, "saved")));
  await until(() => "ended" in old.where().body);
});

test("one that it found and that doesn't stop: that's told, and it's never forced", async () => {
  const { data, program } = given({ hangs: true }), old = program();
  await old.start();
  await until(() => old.where().status === 200);
  assert.equal(await program().stop(200), "It hasn’t stopped after 0.2 seconds, and may still be saving. Open dawai again to see whether everything is there.");
  const { pid } = JSON.parse(readFileSync(join(data, "running.json"), "utf8")) as { pid: number };
  process.kill(pid, 0); // it's still there
  process.kill(pid, "SIGUSR2");
  await until(() => "ended" in old.where().body);
});

test("after a crash of our program its old line leads nowhere, so it's started", async () => {
  const { data, program } = given(), p = program();
  // Its number may be another program's by now: here it's this test's own. Quitting mustn't stop that.
  writeFileSync(join(data, "running.json"), JSON.stringify({ window_port: 1, window_secret: "old", pid: process.pid }));
  await program().stop();
  assert.equal(await p.start(), true);
  await until(() => (p.where().body as { secret?: string }).secret === "made anew");
  await p.stop();
});

test("a try has everything in its own folder, and is muted. Without a word on whose it is, the app doesn't start", () => {
  const { data, songs, app, muted } = places({ tries: "/a try" }, "/home");
  assert.ok([data, songs, app].every((at) => at.startsWith("/a try/")) && muted);
  assert.notEqual(idOf({ tries: "/a try" }), idOf({ tries: null }));
  assert.deepEqual(["/x/.dawai", "/x/.dawai/y", "/x/dawai-safe-copies/y", "/x/my.dawai/y", "/x/dawai"].map(notOurs), [true, true, true, false, false]);
  for (const text of ["{}", '{"tries":"here"}', '{"tries":""}']) assert.throws(() => readStart(text), text);
});

test("Node can read the two commands, which no check runs and tsc reads more kindly", () => {
  for (const command of ["build", "put"]) stripTypeScriptTypes(readFileSync(new URL(`${command}.ts`, import.meta.url), "utf8"));
});

test("a licence's text is shown as it's written, and Electron's page as a page", () => {
  assert.ok(licence("/licences/others.txt", "A <a@b.c> & B").endsWith("<pre>A &lt;a@b.c> &amp; B</pre>"));
  assert.ok(licence("/licences/chromium.html", "<p>C").endsWith("</style><p>C"));
});

function anApp(at: string, id: string, version: string) {
  mkdirSync(join(at, "Contents/Frameworks/1"), { recursive: true });
  writeFileSync(join(at, "Contents/Info.plist"), `<plist><dict>\n\t<key>CFBundleIdentifier</key>\n\t<string>${id}</string></dict></plist>`);
  writeFileSync(join(at, "Contents/version"), version);
  symlinkSync("1", join(at, "Contents/Frameworks/Current"));
  return at;
}
const version = (app: string) => readFileSync(join(app, "Contents/version"), "utf8");
const usual = { id: ID, running: (): string[] => [], whole: () => {} };

test("a new app takes the old one's place whole, and leaves nothing beside it", () => {
  const place = join(folder(), "Applications"), to = join(place, "dawai.app");
  for (const v of ["1", "2"]) {
    swap({ ...usual, from: anApp(join(folder(), "dawai.app"), ID, v), to });
    assert.deepEqual([version(to), readdirSync(place)], [v, ["dawai.app"]]);
  }
  assert.ok(lstatSync(join(to, "Contents/Frameworks/Current")).isSymbolicLink());
});

test("it changes nothing if another app is there, if dawai runs, or if the copy isn't whole", () => {
  const from = anApp(join(folder(), "dawai.app"), ID, "2");
  const refused = (id: string, why: RegExp, set: Partial<typeof usual> | ((to: string) => Partial<typeof usual>) = {}) => {
    const place = folder(), to = anApp(join(place, "dawai.app"), id, "1");
    assert.throws(() => swap({ ...usual, from, to, ...(typeof set === "function" ? set(to) : set) }), why);
    assert.deepEqual([version(to), readdirSync(place)], ["1", ["dawai.app"]]);
  };
  refused("com.another.dawai", /isn't this app/);
  refused(ID, /dawai is running/, (to) => ({ running: () => ["/sbin/launchd", `${to}/Contents/MacOS/dawai-program`] }));
  refused(ID, /not whole/, { whole: () => { throw new Error("not whole"); } });
  refused(`${ID}.try`, /isn't this app/);
  const link = join(folder(), "dawai.app");
  symlinkSync(from, link);
  assert.throws(() => swap({ ...usual, from, to: link }), /isn't this app/);
  assert.throws(() => swap({ ...usual, from, to: join(folder(), "dawai.app"), id: `${ID}.try` }), /isn't this app/);
  assert.equal(appId(folder()), undefined);
});
