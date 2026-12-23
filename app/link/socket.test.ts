// The connection as a browser makes it: where dawai is, and what's heard once it's over.
import assert from "node:assert/strict";
import { test } from "node:test";
import { connectTo, read, type Where } from "./socket.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

class Socket {
  static all: Socket[] = [];
  onopen?: () => void;
  onmessage?: (e: { data: string }) => void;
  onclose?: () => void;
  sent: string[] = [];
  closes = 0;
  readonly url: string;
  constructor(url: string) { this.url = url; Socket.all.push(this); }
  send(text: string) { this.sent.push(text); }
  close() { this.closes++; } // and says nothing: whoever is there may hang
}

function start(where: () => Promise<Where>) {
  Socket.all = [];
  const said: string[] = [], line = connectTo(where, Socket as unknown as typeof WebSocket).all({ opened: (s) => said.push(`opened ${s}`), heard: (t) => said.push(t), closed: () => said.push("closed") });
  return { said, line };
}

test("it asks where dawai is for each connection, and says the secret only once it's there", async () => {
  let port = 5000;
  const where = async () => ({ port: ++port, secret: `s${port}` });
  for (const now of [5001, 5002]) {
    const { said, line } = start(where);
    await settled();
    const s = Socket.all[0]!;
    assert.deepEqual([s.url, said], [`ws://127.0.0.1:${now}/`, []]);
    s.onopen!(); s.onmessage!({ data: "a" }); line.send("b");
    assert.deepEqual([said, s.sent], [[`opened s${now}`, "a"], ["b"]]);
  }
});

test("it ends once, whoever ends it, and nothing is heard after that", async () => {
  const mine = start(async () => ({ port: 5001, secret: "s" }));
  await settled();
  const s = Socket.all[0]!;
  s.onopen!();
  mine.line.close();
  assert.deepEqual(mine.said, ["opened s"], "not while it's still being called");
  await settled();
  s.onmessage!({ data: "late" }); s.onclose!(); mine.line.send("late");
  assert.deepEqual([mine.said, s.closes, s.sent], [["opened s", "closed"], 1, []]);

  const theirs = start(async () => ({ port: 5001, secret: "s" }));
  await settled();
  Socket.all[0]!.onclose!();
  assert.deepEqual(theirs.said, ["closed"]);

  let answer!: (w: Where) => void;
  const early = start(() => new Promise((r) => { answer = r; }));
  early.line.close();
  answer({ port: 5001, secret: "s" });
  await settled();
  assert.deepEqual([early.said, Socket.all.length], [["closed"], 0], "closed before it knew where");
});

test("while nobody knows where dawai is, it's as if the connection broke", async () => {
  for (const answer of [new Response("", { status: 503 }), new Response("{}"), new Response("not JSON"), new Response(`{"port":"1","secret":"s"}`), new Response(`{"port":1,"secret":""}`)]) {
    const { said } = start(async () => read(answer));
    await settled();
    await settled();
    assert.deepEqual([said, Socket.all.length], [["closed"], 0]);
  }
  assert.deepEqual(await read(new Response(`{"port":5001,"secret":"s"}`)), { port: 5001, secret: "s" });
});
