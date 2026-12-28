import assert from "node:assert/strict";
import { mock, test } from "node:test";
import type { Dawai, Outcome } from "./dawai.ts";
import { listening, quiet } from "./listen.ts";

/** Stands in for the connection: what's asked, and what it says of the song playing. */
const stand = (answer: Outcome = { is: "done" }) => {
  const sent: [string, Record<string, unknown>][] = [], watching = new Set<() => void>();
  let known = { state: "on", playback: { playing: false, turn: 3, silent: false } };
  const dawai = { known: () => known, watch: (f: () => void) => { watching.add(f); return () => watching.delete(f); } } as unknown as Dawai;
  const ask = (async (is: string, more: Record<string, unknown>) => { sent.push([is, more]); return answer; }) as unknown as Dawai["ask"];
  const is = (playback: Partial<typeof known.playback>, state = "on") => { known = { state, playback: { ...known.playback, ...playback } }; watching.forEach((f) => f()); };
  return { dawai, sent, is, watching, listen: listening(dawai, ask) };
};
const asked = (s: ReturnType<typeof stand>) => s.sent.map(([is]) => is);

test("one is heard at a time, with the same number to let it go by, and it's over after 30 seconds", () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  const s = stand(), over: string[] = [];
  s.listen({ sound: "saw" }, () => over.push("saw"));
  const stop = s.listen({ sample: "s1" }, () => over.push("sample"));
  assert.deepEqual(asked(s), ["try_sound", "let_go_note", "try_sound"]);
  const [first, second, third] = s.sent.map(([, m]) => m);
  assert.equal(first!.velocity, 100);
  assert.equal(second!.note, first!.note);
  assert.notEqual(third!.note, first!.note);
  assert.deepEqual(over, ["saw"]);
  mock.timers.tick(29_999);
  assert.deepEqual(over, ["saw"]);
  mock.timers.tick(1);
  assert.deepEqual(over, ["saw", "sample"]);
  assert.equal(s.sent.at(-1)![1].note, third!.note);
  stop(); // over already
  assert.equal(s.sent.length, 4);
  assert.equal(s.watching.size, 0);
  mock.timers.reset();
});

test("a pause, silence, an agent's Play and a lost connection end it, and the person's own Play doesn't", () => {
  const ends = (what: (s: ReturnType<typeof stand>) => void) => {
    const s = stand();
    let over = false;
    const stop = s.listen({ sound: "saw" }, () => (over = true));
    what(s);
    stop();
    return over;
  };
  assert.equal(ends((s) => s.is({ playing: true, turn: 4 })), false, "Play");
  assert.equal(ends((s) => { s.is({ playing: true, turn: 4 }); s.is({ playing: false, turn: 5 }); }), true, "pause");
  assert.equal(ends((s) => s.is({ turn: 4 })), true, "stopped by someone while it stood still");
  assert.equal(ends((s) => quiet(s.dawai)), true, "Silence it");
  assert.equal(ends((s) => s.is({ playing: true, turn: 4, silent: true })), true, "an agent's Play");
  assert.equal(ends((s) => s.is({}, "lost")), true);
  assert.equal(ends(() => {}), false);
});

test("what nobody hears is said in a few words, and a refusal with dawai's reason", async () => {
  const says = async (answer: Outcome) => {
    let got: unknown;
    stand(answer).listen({ sound: "saw" }, (...a) => (got = a));
    await Promise.resolve();
    return got;
  };
  assert.deepEqual(await says({ is: "done", silent: "muted" }), ["Master is muted", undefined]);
  assert.deepEqual(await says({ is: "done", silent: "not loaded" }), ["Still loading", undefined]);
  assert.deepEqual(await says({ is: "refused", why: { wrong: "there's nothing that could play it", why: "cannot" } as never, along: 0 }), [undefined, "You didn’t hear it: there’s nothing that could play it."]);
  assert.equal(await says({ is: "done" }), undefined, "it's playing");
});

test("the waveform of the last one pressed comes with when it began, also once it's let go, and no other one's", () => {
  const s = stand(), got: [string, number, number[]][] = [];
  const wave = (at: number) => s.dawai.waveform!({ is: "waveform", note: s.sent.filter(([is]) => is === "try_sound")[at]![1].note as number, seconds: 0.5, parts: [1] });
  const stop = s.listen({ sound: "saw" }, () => {}, undefined, (w) => got.push(["saw", w.seconds, w.parts]));
  stop();
  wave(0);
  assert.deepEqual(got, [["saw", 0.5, [1]]]);
  s.listen({ sound: "tone" }, () => {}, undefined, (w) => got.push(["tone", w.seconds, w.parts]))!();
  wave(0); // late, for the one before
  assert.equal(got.length, 1);
  wave(1);
  assert.equal(got[1]![0], "tone");
});
