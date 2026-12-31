// The timeline: where a beat is, zooming, scrolling, following and the empty bars. No browser needed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { TimeMap, type SignatureChange } from "../time/map.ts";
import { barAt, startOf } from "../views/bars.ts";
import { ClipLine, Stretch, Timeline } from "../views/timeline.ts";

const map = (...signatures: [beat: number, top: number, bottom: number][]) =>
  new TimeMap(signatures.map(([beat, top, bottom]): SignatureChange => ({ at: beat * 960, top, bottom })), [{ at: 0, bpm: 120, glides: false }]);
const song = (bars = 20, time = map([0, 4, 4])) => ({ bars, time });
/** 4/4, then 7/8 for bars 9 to 16, then 4/4: beats 32 and 60. */
const sevens = song(20, map([0, 4, 4], [32, 7, 8], [60, 4, 4]));
const view = (line: Stretch) => line.view.map((b) => Math.round(b * 1000) / 1000);
const bars = (line: Stretch) => line.bars().map((b) => b.bar);

let seed = 5;
const dice = (low: number, high: number) => low + ((seed = (seed * 48271) % 2147483647) / 2147483647) * (high - low), whole = (low: number, high: number) => Math.floor(dice(low, high + 1));

test("beat to pixel and back, for random songs, zooms and places", () => {
  for (let n = 0; n < 500; n++) {
    let at = 0;
    const changes = Array.from({ length: whole(1, 6) }, (_, i) => [(at += i && whole(1, 60)), whole(1, 32), 2 ** whole(0, 5)] as [number, number, number]);
    const made = song(whole(0, 80), map(...changes)), line = new Timeline(made, dice(0, 40));
    line.wide = whole(200, 3000);
    for (let i = 0; i < 12; i++) {
      const round = dice(...(line.view as [number, number])), was = line.x(round);
      if (i % 2) line.scroll(dice(-50, 50));
      else {
        const [from, to] = line.view;
        line.zoom(dice(0.3, 1.6), round);
        // What's under the pointer stays there, unless the song's start or end is in the way.
        if (line.view[0] > 0.001 && line.view[1] < line.end - 0.001 && to - from > 1.001) assert.ok(Math.abs(line.x(round) - was) < 0.01, `${round} moved from ${was} to ${line.x(round)}`);
      }
      const [from, to] = line.view;
      assert.ok(from >= 0 && to <= line.end + 1e-6 && to - from >= 0.999, `${from} to ${to} of ${line.end}`);
      assert.ok(Math.abs(line.x(from)) < 1e-6 && Math.abs(line.x(to) - line.wide) < 1e-6);
      const beat = dice(from, to);
      assert.ok(Math.abs(line.beatAt(line.x(beat)) - beat) < 1e-6);
      // Each bar's lines are where its beats are.
      const shown = line.bars();
      assert.equal(shown[0]!.bar, barAt(made, from));
      for (const b of shown) assert.equal(b.at, startOf(made, b.bar));
    }
  }
});

test("while nothing moves, it gives the very same lists, so pictures are kept", () => {
  const line = new Timeline(sevens, 3), was = [line.view, line.bars()];
  let told = 0;
  line.watch(() => told++);
  for (let i = 0; i < 50; i++) line.step(3 + i / 100, true);
  assert.ok(was[0] === line.view && was[1] === line.bars());
  assert.equal(told, 0);
});

test("8 empty bars after the end, and 8 more each time the playhead reaches the last of them", () => {
  const line = new Timeline(song(20));
  const at = (bar: number) => { line.step((bar - 1) * 4, true); return [line.last, line.end, ...view(line)]; };
  assert.deepEqual(at(1), [28, 112, 0, 112]);
  assert.deepEqual(at(27.9), [28, 112, 0, 112]);
  assert.deepEqual(at(28), [36, 144, 0, 144]);
  assert.deepEqual(at(35.9), [36, 144, 0, 144]);
  assert.deepEqual(at(36), [44, 176, 0, 176]);
  assert.deepEqual(at(200)[0], 204);
  assert.deepEqual(at(20), [28, 112, 0, 112], "they go when it comes back");
  assert.equal(new Timeline(song(0)).last, 8, "a song with no clips");
  // Zoomed in, the view goes on past the end with it, and there's always a bar ahead.
  line.show(100, 108);
  for (let beat = 100; beat < 400; beat += 0.1) {
    line.step(beat, true);
    assert.ok(line.shows(beat) && line.end > beat + 3.8, `${beat} in ${view(line)}, which ends at ${line.end}`);
  }
});

test("a click that adds or takes bars at the end leaves the view as it was", () => {
  const line = new Timeline(song(20));
  const click = (bar: number) => { line.stay((bar - 1) * 4); line.step((bar - 1) * 4, false); return [line.end, ...view(line), line.zoomed]; };
  assert.deepEqual(click(5), [112, 0, 112, false], "nothing to keep");
  assert.deepEqual(click(28), [144, 0, 112, true]);
  assert.deepEqual(click(5), [112, 0, 112, false], "back to all of it");
  line.step(27 * 4, true); // playing adds them, and they're all drawn
  assert.deepEqual(view(line), [0, 144]);
  assert.deepEqual(click(5), [112, 0, 144, true], "the bars aren't drawn wider");
  line.whole();
  assert.deepEqual(view(line), [0, 112]);
});

test("following turns a page at a time, from the bar the playhead is in", () => {
  const line = new Timeline(sevens, 0), pages: number[][] = [];
  line.show(0, 16);
  for (let beat = 0; beat < 70; beat += 0.01) {
    line.step(beat, true);
    if (String(pages.at(-1)) !== String(view(line))) pages.push(view(line));
  }
  assert.deepEqual(pages, [[0, 16], [16, 32], [32, 48], [46, 62], [60, 76]]);
  line.show(8, 10); // half a bar wide
  line.step(11.5, true);
  assert.deepEqual(view(line), [10, 12]);
});

test("looking elsewhere stops following, until F or Play", () => {
  const line = new Timeline(song(40), 2);
  line.show(0, 16);
  line.step(2, true);
  line.scroll(40);
  line.step(3, true);
  assert.deepEqual(view(line), [40, 56]);
  line.follow();
  assert.deepEqual(view(line), [0, 16]);
  line.scroll(40);
  line.step(3, false);
  assert.deepEqual(view(line), [40, 56], "paused, it stays");
  line.step(3, true);
  assert.deepEqual(view(line), [0, 16]);
  line.zoom(0.5, 0); // the playhead is still in sight
  line.step(9, true);
  assert.deepEqual(view(line), [8, 16]);
  line.zoom(0.25, 16);
  assert.deepEqual(view(line), [14, 16]);
  line.step(10, true);
  assert.deepEqual(view(line), [14, 16], "zoomed in on something else");
});

test("the whole song, and back to it", () => {
  const line = new Timeline(song(20), 5);
  assert.equal(line.zoomed, false);
  line.zoom(0.5);
  assert.equal(line.zoomed, true);
  line.zoom(100);
  assert.deepEqual([line.zoomed, ...view(line)], [false, 0, 112]);
  line.scroll(30);
  assert.deepEqual([line.zoomed, line.following, ...view(line)], [false, true, 0, 112], "there's nowhere to go");
  for (let i = 0; i < 60; i++) line.zoom(0.7);
  assert.ok(Math.abs(line.view[1] - line.view[0] - 1) < 1e-6, "a beat at the least");
  line.whole();
  assert.deepEqual([line.zoomed, ...view(line)], [false, 0, 112]);
});

test("an agent changes the song: the lines move, and the view stays", () => {
  const line = new Timeline(song(40), 0);
  line.show(20, 52);
  assert.deepEqual(bars(line), [6, 7, 8, 9, 10, 11, 12, 13]); // asked for before the change, so they're kept
  line.song = { bars: 40, time: sevens.time };
  assert.deepEqual([view(line), bars(line)], [[20, 52], [6, 7, 8, 9, 10, 11, 12, 13, 14]]);
  line.song = { bars: 2, time: sevens.time }; // now shorter than what's being looked at
  assert.deepEqual(view(line), [20, 52]);
  line.scroll(-1);
  assert.deepEqual(view(line), [19, 51], "and it scrolls back from there");
  line.whole();
  line.song = song(40);
  assert.deepEqual(view(line), [0, 192], "all of it is still all of it");
});

test("it says which bar the playhead is in while that's out of view, and tells only when that changes", () => {
  const line = new Timeline(song(20), 18); // in bar 5
  let told = 0;
  line.step(18, true);
  assert.equal(line.away, 0, "there's never one with the whole song there");
  line.show(16, 32);
  assert.equal(line.away, 0);
  line.scroll(8);
  assert.equal(line.away, -5);
  line.show(0, 16);
  assert.equal(line.away, 5);
  line.step(18, true);
  line.watch(() => told++);
  for (const at of [18.1, 18.5, 19.9]) line.step(at, true);
  assert.equal(told, 0);
  line.step(20, true);
  assert.deepEqual([told, line.away], [1, 6]);
  line.follow();
  assert.equal(line.away, 0);
});

const four = { long: 16, bar: 4, beat: 1 };
const clipLine = (is = four) => { const line = new ClipLine(is); line.wide = 1600; return line; };

test("a clip opens whole, and zooms down to a beat and back", () => {
  const line = clipLine();
  assert.deepEqual([view(line), line.zoomed, line.beat, bars(line)], [[0, 16], false, 100, [1, 2, 3, 4]]);
  line.zoom(0.5, 12);
  assert.deepEqual([view(line), line.zoomed, line.x(12)], [[6, 14], true, 1200]);
  line.scroll(50);
  assert.deepEqual(view(line), [8, 16]);
  for (let i = 0; i < 20; i++) line.zoom(0.5);
  assert.equal(line.view[1] - line.view[0], 1);
  line.zoom(100);
  assert.deepEqual([view(line), line.zoomed], [[0, 16], false]);
  const short = clipLine({ long: 0.5, bar: 4, beat: 1 });
  short.zoom(0.5);
  assert.deepEqual([view(short), short.zoomed], [[0, 0.5], false], "less than a beat is always whole");
});

test("a clip gets longer or shorter: whole stays whole, and otherwise what's shown stays", () => {
  const line = clipLine();
  line.clip = { ...four, long: 32 };
  assert.deepEqual([view(line), line.zoomed], [[0, 32], false]);
  line.show(4, 12);
  line.clip = four;
  assert.deepEqual(view(line), [4, 12]);
  line.clip = { ...four, long: 8 };
  assert.deepEqual([view(line), line.zoomed], [[4, 12], true]);
  line.clip = { ...four, long: 64 };
  line.show(40, 48);
  line.clip = four;
  assert.deepEqual(view(line), [8, 16], "nothing of it was left in sight, so its end");
  line.show(0, 8);
  line.clip = { ...four, long: 6 };
  assert.deepEqual([view(line), line.zoomed], [[0, 6], false], "all of it was in sight");
  line.clip = { long: 7, bar: 3.5, beat: 0.5 };
  assert.deepEqual([view(line), line.bars().map((b) => b.at)], [[0, 7], [0, 3.5]]);
  let told = 0;
  line.watch(() => told++);
  line.clip = { long: 7, bar: 3.5, beat: 0.5 };
  assert.equal(told, 0, "nothing changed");
});

test("a clip follows the playhead only when it's asked to, until it's asked again or something else is looked at", () => {
  for (const long of [4, 32]) {
    const line = clipLine({ ...four, long }), page = long / 4;
    line.zoom(0.25, 0);
    line.step(0, false);
    line.step(long / 2, true); // Play, which would start Song's
    assert.deepEqual(view(line), [0, page], "it doesn't by itself");
    line.follow();
    assert.ok(line.shows(long / 2));
    for (let i = 0; i < 64; i++) { const at = (i * long) / 32 % long; line.step(at, true); assert.ok(line.shows(at), `${at} of ${long}`); }
    line.follow();
    const was = view(line);
    line.step((line.view[0] + long / 2) % long, true);
    assert.deepEqual(view(line), was, "off again");
    line.follow();
    line.scroll(line.view[0] ? -long : long);
    assert.equal(line.following, false, "scrolled away");
  }
});

test("following a clip in 7/8, a page starts with a bar", () => {
  const line = clipLine({ long: 14, bar: 3.5, beat: 0.5 });
  line.show(0, 3.5);
  line.follow();
  line.step(8, true);
  assert.deepEqual(view(line), [7, 10.5]);
});

test("bars that go round are always in it, also past the end and in the empty bars", () => {
  const made = { ...song(20), loop: undefined }, line = new Timeline(made), band = (from: number, to: number) => ({ from: (from - 1) * 4, to: to * 4 });
  assert.equal(line.last, 28);
  line.song = { ...made, loop: { now: { ...band(25, 28), on: false } } };
  assert.equal(line.last, 28, "there's room already");
  line.song = { ...made, loop: { now: { ...band(17, 20), on: true }, waiting: { ...band(30, 37), id: "1" } } };
  assert.deepEqual([line.last, line.end], [44, 176]);
  line.song = made;
  assert.equal(line.last, 28);
});
