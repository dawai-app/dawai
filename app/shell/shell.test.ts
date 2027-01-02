// How the Mac app starts our program and stops it, with a stand-in for that, and how a new app takes the old one's place.
import assert from "node:assert/strict";
import { chmodSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { licence } from "./about.ts";
import { claims, ID, idOf, notOurs, SONG, otherApplications, places, readStart, type Places } from "./ours.ts";
import { LOG, Program, opensIn } from "./program.ts";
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
  socket.once("data", (frame) => {
    const long = (frame[1] & 127) === 126, mask = long ? 4 : 2, said = JSON.parse(frame.subarray(mask + 4).map((byte, n) => byte ^ frame[mask + n % 4]).toString());
    if (said.picked) {
      appendFileSync(data + "/brought", JSON.stringify(said) + "\\n");
      if (how.picks !== "hangs") say(how.picks === "refused" ? { is: "no", version: 1, why: "home", wrong: "That's all of it", fix: "Choose a part", path: "x" } : { is: "picked", ...(said.picked.for === "song" ? { song: 7 } : { folder: 7 }), name: "Drüms", path: "x" });
      return;
    }
    say({ is: "hello" });
    say({ is: "whole", saving: how.unsaved ? { saving: "failing", why: "The disk is full." } : { saving: "yes" } });
    if (how.unsaved === "for a moment") setTimeout(say, 50, { is: "saving", saving: { saving: "yes" } });
  }).on("error", () => {});
}).listen(0, "127.0.0.1", () => {
  writeFileSync(data + "/taken", "");
  writeFileSync(data + "/running.json", JSON.stringify({ ready: true, window_port: server.address().port, window_secret: "made anew", ...(!how.old && { app_secret: "only the app's" }), pid: process.pid }));
  console.log('{"ready":true}');
});
process.on("SIGUSR2", () => process.exit(1));
process.on("SIGTERM", () => { if (how.hangs) return; if (how.breaks) process.exit(101); if (how.unsaved) { console.error("dawai stopped, and not everything is saved: the disk is full"); process.exit(4); } writeFileSync(data + "/saved", ""); process.exit(0); });
`;
const standIn = join(all, "stand-in.mjs");
writeFileSync(standIn, STAND_IN);

function given(how: { damaged?: boolean; unsaved?: true | "for a moment"; breaks?: true; hangs?: true; picks?: "refused" | "hangs"; old?: true } = {}) {
  const data = folder(), at: Places = { data, songs: "/songs", app: "", agents: 0, muted: true };
  writeFileSync(join(data, "how.json"), JSON.stringify(how));
  mkdirSync(join(data, "window")); // the app makes it before anything else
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

test("only the owner's app lets our program be heard, and always says so", async () => {
  const { data, started } = given(), at = { ...places({ tries: null }, "/home"), data, songs: "/songs", agents: 0 }, p = new Program(process.execPath, at, [standIn]);
  assert.equal(at.muted, false);
  await p.start();
  await until(() => p.where().status === 200);
  assert.ok(started()[0]!.endsWith("--songs /songs --aloud"), started()[0]);
  await p.stop();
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

/** Stands in for the Mac's own dialog: the person chooses this, or nothing. */
function dialog(chooses?: string) {
  const opened: [string, boolean][] = [];
  return { opened, opens: async (what: string, first: boolean) => { opened.push([what, first]); return chooses; } };
}
async function running(how: Parameters<typeof given>[0]) {
  const { data, program } = given(how), p = program();
  await p.start();
  await until(() => p.where().status === 200);
  const brought = () => (existsSync(join(data, "brought")) ? readFileSync(join(data, "brought"), "utf8").trim().split("\n").map((l) => JSON.parse(l) as object) : []);
  return { data, p, brought };
}

test("Open… starts beside the open song, or else where new ones are kept, if that's there", () => {
  const songs = folder(), other = folder();
  assert.equal(opensIn(join(other, "One.dawai"), songs), other);
  assert.equal(opensIn(undefined, songs), songs);
  assert.equal(opensIn(join(songs, "gone", "Two.dawai"), songs), songs);
  assert.equal(opensIn(undefined, join(songs, "none")), undefined);
});

test("a folder that's chosen goes straight to dawai, with the app's own secret, and the page only gets its number and its name", async () => {
  const { data, p, brought } = await running({}), { opened, opens } = dialog("/Users/ann/Drüms");
  assert.deepEqual(await p.pick('{"for":"browse"}', opens), { status: 200, body: { folder: 7, name: "Drüms" } });
  assert.deepEqual(await p.pick('{"for":"exports"}', opens), { status: 200, body: { folder: 7, name: "Drüms" } });
  assert.deepEqual(await p.pick('{"for":"save_in"}', opens), { status: 200, body: { folder: 7, name: "Drüms" } });
  assert.deepEqual(await p.pick('{"for":"song"}', opens), { status: 200, body: { song: 7, name: "Drüms" } });
  assert.deepEqual(brought(), ["browse", "exports", "save_in", "song"].map((what) => ({ is: "hello", version: 1, secret: "only the app's", picked: { for: what, path: "/Users/ann/Drüms" } })));
  assert.deepEqual(opened, [["browse", true], ["exports", false], ["save_in", false], ["song", false]], "it opens in Music only the first time");
  assert.deepEqual(Object.keys(p.where().body), ["port", "secret"]);
  assert.ok(!JSON.stringify(p.where()).includes("only the app's"));
  const written = readdirSync(data, { recursive: true, withFileTypes: true }).filter((f) => f.isFile() && !["running.json", "brought"].includes(f.name)).map((f) => readFileSync(join(f.parentPath, f.name), "utf8")).join();
  assert.ok(!/only the app's|Drüms/.test(written), "neither is written down");
  await p.stop();
});

test("a dialog that's cancelled changes nothing, and a second one doesn't open beside the first", async () => {
  const { data, p, brought } = await running({}), before = readdirSync(data, { recursive: true }).sort(), cancelled = dialog();
  for (let n = 0; n < 2; n++) assert.deepEqual(await p.pick('{"for":"browse"}', cancelled.opens), { status: 204 });
  assert.deepEqual(cancelled.opened, [["browse", true], ["browse", true]]);
  assert.deepEqual([brought(), readdirSync(data, { recursive: true }).sort()], [[], before]);
  let choose!: (path?: string) => void;
  const first = p.pick('{"for":"browse"}', () => new Promise((done) => { choose = done; })), second = dialog("/x");
  assert.deepEqual(await p.pick('{"for":"exports"}', second.opens), { status: 409 });
  choose();
  assert.deepEqual([await first, second.opened, brought()], [{ status: 204 }, [], []]);
  await p.stop();
});

test("a page can only say what for: one that says where, or anything else, opens no dialog", async () => {
  const { p, brought } = await running({}), { opened, opens } = dialog("/x");
  for (const asked of ["", "null", "[]", "{}", '"browse"', '{"for":"all"}', '{"for":["browse"]}', '{"for":"browse","path":"/x"}', '{"path":"/x"}']) assert.deepEqual(await p.pick(asked, opens), { status: 400 }, asked);
  assert.deepEqual([opened, brought()], [[], []]);
  await p.stop();
});

test("dawai refuses a folder, or its disk hangs: the page hears why, and nothing else", async () => {
  const refused = await running({ picks: "refused" }), hangs = await running({ picks: "hangs" }), { opened, opens } = dialog("/x");
  for (let n = 0; n < 2; n++) assert.deepEqual(await refused.p.pick('{"for":"browse"}', opens), { status: 422, body: { wrong: "That's all of it", fix: "Choose a part" } });
  assert.deepEqual(opened, [["browse", true], ["browse", true]]);
  const { status, body } = await hangs.p.pick('{"for":"browse"}', opens, 200);
  assert.equal(status, 503);
  assert.match((body as { wrong: string }).wrong, /isn't answering/);
  await Promise.all([refused.p.stop(), hangs.p.stop()]);
});

test("no dawai to bring a folder to: it says so before anyone chooses one, and also if it's gone since", async () => {
  const none = given().program(), old = await running({ old: true }), { opened, opens } = dialog("/x");
  for (const p of [none, old.p]) assert.equal((await p.pick('{"for":"browse"}', opens)).status, 503);
  assert.deepEqual(opened, []);
  const { p } = await running({});
  assert.equal((await p.pick('{"for":"browse"}', async () => { await p.stop(); return "/x"; })).status, 503);
  await old.p.stop();
});

test("only the owner's app says that songs are its own, each one thing in Finder", () => {
  assert.deepEqual(claims({ tries: "/x" }), {});
  const its = claims({ tries: null }) as { UTExportedTypeDeclarations: [{ UTTypeIdentifier: string; UTTypeConformsTo: string[] }]; CFBundleDocumentTypes: [{ LSItemContentTypes: string[] }] };
  const [type] = its.UTExportedTypeDeclarations;
  assert.equal(type.UTTypeIdentifier, SONG);
  assert.ok(type.UTTypeConformsTo.includes("com.apple.package"), "one thing, with Show Package Contents");
  assert.deepEqual(its.CFBundleDocumentTypes[0].LSItemContentTypes, [SONG]);
});

test("a song from Finder goes to dawai as a chosen one does, and before there's a dawai it waits", async () => {
  const { data, program } = given(), p = program();
  assert.equal(await p.brings("/songs/Rain.dawai"), undefined);
  await p.start();
  await until(() => p.where().status === 200);
  assert.deepEqual(await p.brings("/songs/Rain.dawai"), { status: 200, body: { song: 7, name: "Drüms" } });
  assert.deepEqual(JSON.parse(readFileSync(join(data, "brought"), "utf8")).picked, { for: "song", path: "/songs/Rain.dawai" });
  await p.stop();
});

test("a try has everything in its own folder, and is muted. Without a word on whose it is, the app doesn't start", () => {
  const { data, songs, app, muted } = places({ tries: "/a try" }, "/home");
  assert.ok([data, songs, app, otherApplications({ tries: "/a try" }, "/home")].every((at) => at.startsWith("/a try/")) && muted);
  assert.deepEqual([places({ tries: null }, "/home").app, otherApplications({ tries: null }, "/home")], ["/Applications/dawai.app", "/home/Applications"]);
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
const usual = { id: ID, other: folder(), running: (): string[] => [], whole: () => {} };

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

/** A place with version 1 in it, and version 2 to put there. */
function places1and2() {
  const place = folder(), to = anApp(join(place, "dawai.app"), ID, "1"), from = anApp(join(folder(), "dawai.app"), ID, "2");
  return { place, to, from, set: { ...usual, from, to } };
}
const asBefore = (place: string, to: string) => assert.deepEqual([version(to), readdirSync(place)], ["1", ["dawai.app"]]);

test("dawai runs from any folder: it stops. A program that only has dawai in its path doesn't count", () => {
  const elsewhere = anApp(join(folder(), "dawai 2.app"), ID, "1"), others = anApp(join(folder(), "dawai.app"), "com.another.dawai", "1");
  for (const program of [`${elsewhere}/Contents/MacOS/dawai`, `${elsewhere}/Contents/MacOS/dawai-program`, "/gone since/dawai.app/Contents/MacOS/dawai-program"]) {
    const { place, to, set } = places1and2();
    assert.throws(() => swap({ ...set, running: () => [program] }), /dawai is running, from .*Quit it first/);
    asBefore(place, to);
  }
  const { to, set } = places1and2();
  swap({ ...set, running: () => ["/code/dawai/node_modules/.bin/editor", "/code/dawai/target/release/dawai", `${others}/Contents/MacOS/dawai`, `${elsewhere}/Contents/Frameworks/Helper`] });
  assert.equal(version(to), "2");
});

test("one of ours in the other folder, or beside the place under another name: it says where, and stops", () => {
  for (const [where, name] of [["other", "dawai.app"], ["other", "old dawai.app"], ["place", "dawai copy.app"]] as const) {
    const { place, to, set } = places1and2(), other = folder(), second = anApp(join(where === "other" ? other : place, name), ID, "0");
    assert.throws(() => swap({ ...set, other }), (e: Error) => e.message.startsWith(`There's a dawai at ${second},`));
    assert.equal(version(to), "1");
  }
  // Another maker's app there is no business of ours.
  const { to, set } = places1and2(), other = folder();
  anApp(join(other, "dawai.app"), "com.another.dawai", "0");
  swap({ ...set, other });
  assert.equal(version(to), "2");
});

test("a file that's wrong after the swap, or a signature that is: the old one goes back", () => {
  const wrongs: [(to: string) => void, RegExp][] = [
    [(to) => writeFileSync(join(to, "Contents/version"), "?"), /Contents\/version isn't as it is in/],
    [(to) => chmodSync(join(to, "Contents/version"), 0o700), /Contents\/version isn't/],
    [(to) => unlinkSync(join(to, "Contents/Frameworks/Current")), /Contents\/Frameworks isn't/],
    [(to) => writeFileSync(join(to, "Contents/more"), ""), /Contents isn't/],
    [() => { throw new Error("not signed"); }, /not signed/],
  ];
  for (const [wrong, why] of wrongs) {
    const { place, to, set } = places1and2();
    assert.throws(() => swap({ ...set, whole: (app) => { if (app === to) wrong(to); } }), why);
    asBefore(place, to);
    // With nothing there before, nothing is left there.
    rmSync(to, { recursive: true });
    assert.throws(() => swap({ ...set, whole: (app) => { if (app === to) wrong(to); } }), why);
    assert.deepEqual(readdirSync(place), []);
  }
});

test("a folder that can't be written to: it says that macOS said no, and the old one stays", () => {
  const { place, to, set } = places1and2();
  chmodSync(place, 0o555);
  try {
    assert.throws(() => swap(set), /macOS didn't allow it[\s\S]*never asks[\s\S]*as it was/);
    asBefore(place, to);
  } finally {
    chmodSync(place, 0o755);
  }
});

test("the old one can't be put back: it says where it lies, and the next run tidies up", () => {
  const { place, to, set } = places1and2();
  try {
    assert.throws(() => swap({ ...set, whole: (app) => { if (app === to) { chmodSync(place, 0o555); throw new Error("not signed"); } } }), /not signed\nThe old dawai couldn't be put back\. It lies at .*\.dawai-old-\d+\.app/);
  } finally {
    chmodSync(place, 0o755);
  }
  swap(set);
  assert.deepEqual([version(to), readdirSync(place)], ["2", ["dawai.app"]]);
});

test("a run that stopped partway: the next one puts the old one back first, and takes away what was left", () => {
  // Between the two renames: the old one is aside, the new one not yet in its place.
  const { place, to, set } = places1and2(), old = join(place, ".dawai-old-5.app");
  renameSync(to, old);
  anApp(join(place, ".dawai-new-5.app"), ID, "half");
  // It goes back also if its own signature isn't right any more.
  assert.throws(() => swap({ ...set, whole: () => { throw new Error("not whole"); } }), /not whole/);
  asBefore(place, to);
  // After the swap: both are there.
  anApp(old, ID, "0");
  swap(set);
  assert.deepEqual([version(to), readdirSync(place)], ["2", ["dawai.app"]]);
});
