// Where clips land, and what a person does to them: as requests, and what's said of it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Said } from "../views/model.ts";
import { clipsOf, landing, pasting, roomAt, stretched, trimmed, type Copied } from "../views/picked.ts";
import { nextLine, snapTo } from "../views/snap.ts";
import { TimeMap } from "../time/map.ts";
import { acting } from "./act.ts";
import { Dawai } from "./dawai.ts";
import type { Ask } from "./messages.ts";
import { Pretend } from "./pretend.ts";
import { NODES, Writing } from "./songs.ts";

const settled = () => new Promise<void>((r) => setImmediate(r));

/** Bass has a filter that the song automates in bars 1 and 9, and Lead a stutter with a fill in bar 9. */
async function start(more?: (w: Writing) => void) {
  const w = new Writing(), bass = w.track("Bass", 1), lead = w.track("Lead", 2), filter = w.node(bass.track, "filter"), stutter = w.node(lead.track, "stutter");
  const curve = (node: string, setting: string, at: number[], more: object = {}) => { const c = w.add("curve", "v", { node, setting, ...more }); for (const x of at) w.add("point", "p", { in: c, at: x, value: 1, then: "line" }); return c; };
  curve(filter, "cutoff", [0, 32]); curve(stutter, "hold", [33]);
  const { clip } = w.clip(bass.track, "Rolling", { loop: 8, from: 6, at: 4, for: 16 }, [[1, 40]]), other = w.clip(lead.track, "Tune", { at: 32, for: 8 }).clip, own = curve(filter, "cutoff", [0, 2], { in: clip });
  w.clip(bass.track, "Later", { at: 32, for: 8 });
  more?.(w);
  const pretend = new Pretend(w.song, NODES), dawai = new Dawai(pretend.connect), said: Said[] = [];
  await settled();
  const act = acting(dawai, { say: (m) => said.push(m), unsay: (id) => { const i = said.findIndex((m) => m.id === id); if (i >= 0) said.splice(i, 1); }, refuse: () => {}, gesture: () => 1, letGo: () => undefined, elsewhere: () => false, before: () => false });
  const asked = () => pretend.heard.filter((m): m is Ask => m.is !== "hello").map(({ ask: _, ...a }) => a);
  return { pretend, dawai, act, said, asked, bass: bass.track, lead: lead.track, stutter, filter, clip, other, own, tracks: () => dawai.known().music!.tracks };
}

test("clips land together: none before the start, or past the first or last track", async () => {
  const { tracks, bass, lead, clip, other } = await start(), both = clipsOf(tracks()).filter((c) => c.id === clip || c.id === other); // at 4 and 32
  const to = (by: number, down: number) => landing(["above", bass, lead, "below"], both, by, down).map((l) => [l.track, l.at]);
  assert.deepEqual(to(-10, 0), [[bass, 0], [lead, 28]]);
  assert.deepEqual(to(8, -9), [["above", 12], [bass, 40]]);
  assert.deepEqual(to(0, 9), [[lead, 4], ["below", 32]]);
});

test("the Grid's lines begin afresh at each bar, and an arrow goes to the next one", () => {
  const song = { time: new TimeMap([{ at: 0, top: 7, bottom: 8 }, { at: 3.5 * 960, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]) };
  assert.deepEqual([snapTo(song, 3.2, 1), snapTo(song, 4.4, 1), snapTo(song, 5.3, "bar"), snapTo(song, 5.6, "bar"), snapTo(song, 2.2, 0)].map((x) => Math.round(x * 100) / 100), [3, 4.5, 3.5, 7.5, 2.2]);
  assert.deepEqual([nextLine(song, 3, 1, 1), nextLine(song, 3.5, 1, -1), nextLine(song, 0, 1, -1), nextLine(song, 4, "bar", -1)], [3.5, 3, 0, 3.5]);
});

test("an empty clip gets the room there is in its bar", async () => {
  const { tracks, bass } = await start(), song = { time: new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]) }, t = tracks().find((x) => x.id === bass)!;
  const [first] = t.placed, two = { ...t, placed: [{ ...first!, from: 1, beats: 1 }, { ...first!, from: 3, beats: 4 }] };
  assert.deepEqual([roomAt(song, two, 2.5), roomAt(song, two, 0), roomAt(song, two, 1.5), roomAt(song, two, 9)], [{ at: 2, long: 1, loop: 4 }, { at: 0, long: 1, loop: 4 }, undefined, { at: 8, long: 4, loop: 4 }]);
});

test("bars that are copied have the part of a clip that's in them, also once it's gone. In another song its curves stay behind", async () => {
  const { act, asked, bass, clip, filter, tracks, pretend, dawai } = await start(), copied = act.takeClips({ tracks: [bass], from: 8, to: 16 })!;
  assert.deepEqual([copied.long, copied.clips.map((c) => [c.name, c.after, c.from, c.long, c.notes.length, c.curves[0]!.points.length])], [8, [["Rolling", 0, 2, 8, 1, 2]]]); // 6 + 4 beats, round a loop of 8
  await act.removeClips([clip]);
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ remove: clip }] });
  const all = pasting(copied, tracks().map((t) => t.id), undefined, 40), paste = async (from: number) => {
    pretend.acts = { did: [], ids: { "?clip0": "c9000" } };
    const made = await act.pasteClips(all, { ...copied, song: from }), last = asked().at(-1) as Extract<Ask, { is: "edit" }>;
    return { made, step: last.steps[0] as Record<string, unknown> };
  };
  const { made, step } = await paste(dawai.songs);
  assert.deepEqual([made, step.do, step.name, step.loop, step.from, step.to], [["c9000"], "put_clip", "Rolling", 8, 2, { in: bass, at: 40, for: 8 }]);
  assert.deepEqual((step.curves as { node: string }[]).map((c) => c.node), [filter]);
  assert.equal((await paste(dawai.songs - 1)).step.curves, undefined);
});

test("bars that are duplicated bring their automation and fills. What's on no track comes only with every track", async () => {
  const { act, asked, bass, lead, stutter, pretend } = await start(), fills = [{ node: stutter, switch: "hold", with: ["slice"] }];
  const copy = async (tracks: string[]) => { pretend.acts = { did: [] }; assert.equal(await act.copyBars({ tracks, from: 0, to: 16 }, 16), true); return (asked().at(-1) as Extract<Ask, { is: "edit" }>).steps; };
  assert.deepEqual(await copy([bass]), [{ do: "copy_bars", tracks: [bass], from: 0, until: 16, to: 16, along: "tracks", fills }]);
  assert.deepEqual(await copy([bass, lead]), [{ do: "copy_bars", tracks: [bass, lead], from: 0, until: 16, to: 16, along: "song", fills }]);
});

test("bars that are pasted bring theirs while their clips are as they were, on the same tracks. If not, only the clips come, and a notice says so", async () => {
  const { act, said, asked, bass, lead, clip, dawai, pretend, tracks, stutter } = await start(), ids = tracks().map((t) => t.id);
  const paste = async (copied: Copied, to = 40, on?: string) => {
    said.length = 0;
    pretend.acts = { did: [], ids: { "?clip0": "c9000", "?clip1": "c9001" }, outcome: { copied: [{ id: clip as never, copy: "c9002" }] } };
    const made = await act.pasteClips(pasting(copied, ids, on === undefined ? undefined : { track: on, at: to }, to), copied);
    return { made, step: (asked().at(-1) as Extract<Ask, { is: "edit" }>).steps[0] as { do: string }, says: said.map((m) => m.text) };
  };
  const take = (on: string[], from: number, to: number) => act.takeClips({ tracks: on, from, to }) as Copied;
  // Its first clip begins at 4, so the bars begin at 40 and not the clip.
  const both = take([bass, lead], 0, 40), first = take([bass], 0, 8), nothing = take([bass], 8, 16), fill = take([lead], 32, 40), late = take([bass], 32, 40);
  assert.deepEqual(await paste(first), { made: ["c9002"], step: { do: "copy_bars", tracks: [bass], from: 0, until: 8, to: 40, along: "tracks", fills: [{ node: stutter, switch: "hold", with: ["slice"] }] }, says: [] });
  // On another track.
  const moved = await paste(late, 40, lead);
  assert.deepEqual([moved.made, moved.step.do, moved.says], [["c9000"], "put_clip", ["Pasted the clips. The automation in those bars wasn’t copied."]]);
  assert.deepEqual((await paste({ ...fill, song: dawai.songs - 1 })).says, ["Pasted the clips. The stutters in those bars weren’t copied."]);
  pretend.by("a2", { set: clip as never, field: "name", now: "Else" });
  await settled();
  const changed = await paste(both);
  assert.deepEqual([changed.step.do, changed.says], ["put_clip", ["Pasted the clips. The automation and stutters in those bars weren’t copied."]]);
  assert.equal(said[0]!.actions![0]!.name, "Undo");
  // The line from bar 1 to bar 9 goes across these, without a point in them.
  assert.deepEqual((await paste(nothing)).says, ["Pasted the clips. The automation in those bars wasn’t copied."]);
  // After the last point there's nothing of the song's own.
  const alone = take([bass], 36, 40);
  assert.deepEqual((await paste({ ...alone, song: dawai.songs - 1 })).says, []);
});

test("deleting bars says what of the song's own stays there, and only what there is", async () => {
  const { act, said, bass, lead, pretend, asked } = await start(), clear = async (tracks: string[], bar: number, cut?: boolean) => {
    said.length = 0;
    pretend.acts = { did: [] };
    await act.clearBars({ tracks, from: (bar - 1) * 4, to: bar * 4 }, cut);
    return said.map((m) => m.text);
  };
  assert.deepEqual(await clear([bass, lead], 9), ["Removed the clips in bar 9 on 2 tracks. The song’s automation and stutters there stay."]);
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "clear", tracks: [bass, lead], from: 32, until: 36 }] });
  assert.deepEqual(await clear([bass], 9, true), ["Cut the clips in bar 9 on Bass. The song’s automation there stays."]);
  assert.deepEqual(await clear([lead], 9), ["Removed the clips in bar 9 on Lead. The stutters there stay."]);
  assert.deepEqual(await clear([bass], 3), []);
});

test("bars go into the whole song, or out of it: dawai is told the fills, and the notice says every track, with Undo", async () => {
  // 3/4 from bar 5, at beat 16.
  const { act, said, asked, stutter, pretend } = await start((w) => w.add("signature", "g", { at: 16, top: 3, bottom: 4 })), fills = [{ node: stutter, switch: "hold", with: ["slice"] }];
  const does = async (what: () => unknown) => {
    said.length = 0;
    pretend.acts = { did: [] };
    const answer = await what();
    return [answer, (asked().at(-1) as Extract<Ask, { is: "edit" }>).steps, said.map((m) => m.text)];
  };
  // At the change itself the empty bars are still in 4/4, which counts just before it.
  assert.deepEqual(await does(() => act.insertBars(16, 4)), [{ from: 16, to: 32 }, [{ do: "insert_bars", at: 16, long: 16, fills }], ["Added 4 bars at bar 5, on every track."]]);
  assert.deepEqual(await does(() => act.insertBars(19, 1)), [{ from: 19, to: 22 }, [{ do: "insert_bars", at: 19, long: 3, fills }], ["Added 1 bar at bar 6, on every track."]]);
  assert.deepEqual(await does(() => act.insertBars(0, 1)), [{ from: 0, to: 4 }, [{ do: "insert_bars", at: 0, long: 4, fills }], ["Added 1 bar at bar 1, on every track."]]);
  assert.deepEqual(await does(() => act.removeBars(16, 28)), [true, [{ do: "remove_bars", from: 16, until: 28, fills }], ["Removed bars 5–8 on every track."]]);
  assert.deepEqual((await does(() => act.removeBars(12, 16)))[2], ["Removed bar 4 on every track."]);
  said[0]!.actions![0]!.onPress();
  await settled();
  assert.deepEqual(asked().at(-1), { is: "undo", number: pretend.number - 1 });
});

test("a move says which automation it left out, though that's gone by then, and Undo takes back that change", async () => {
  const { act, said, asked, lead, clip, own, pretend, dawai } = await start();
  pretend.acts = { did: [{ gone: { id: own, kind: "curve", node: "n1", setting: "cutoff", in: clip } } as never, { set: clip, field: "in", now: lead } as never], outcome: { left_out: [own] } };
  await act.moveClips([{ id: clip, track: lead, at: 8 }]);
  assert.equal(dawai.song.is(own, "curve"), undefined);
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "move_clips", moves: [{ id: clip, to: { in: lead, at: 8 } }] }] });
  assert.deepEqual(said.map((m) => m.text), ["Moved to Lead. Its Filter: Cutoff automation didn’t fit and was left out."]);
  said[0]!.actions![0]!.onPress();
  await settled();
  assert.deepEqual([asked().at(-1), said.length], [{ is: "undo", number: pretend.number - 1 }, 0]);
});

test("put in the song and copy to Clips are dawai's own copy, each said with where it went and with its own Undo", async () => {
  const { act, said, asked, bass, clip, other, lead, pretend } = await start();
  const made = (id: string, inside: string, place: object) => ({ made: { id, kind: "clip", in: inside, name: "Rolling", loop: 8, from: 6, ...place } }) as never;
  pretend.acts = { did: [made("c9000", bass, { at: 84, for: 8 })], ids: { "?copy0": "c9000" } };
  await act.putInSong(clip, 84);
  assert.deepEqual(asked().at(-1), { is: "edit", group: "put in song 1 1", steps: [{ do: "copy_clips", as: ["?copy0"], copies: [{ id: clip, to: { in: bass, at: 84 } }] }] });
  assert.deepEqual(said.map((m) => m.text), ["Added “Rolling” to Song, bars 22–23."]);
  said[0]!.actions![0]!.onPress();
  await settled();
  assert.deepEqual(asked().at(-1), { is: "undo", number: pretend.number - 1 });

  // A new row, and a player that stays behind.
  said.length = 0;
  const newRow = { made: { id: "r9000", kind: "row", name: "", order: 1 } } as never;
  const player = { made: { id: "y9000", kind: "player", name: "Hat variations", on: clip, code: "", seed: 1, by: "a2" } } as never;
  pretend.acts = { did: [newRow, made("c9001", bass, { row: "r9000" }), player], ids: { "?copy0": "c9001" }, outcome: { left_out: ["y9000" as never] } };
  await act.copyToClips([clip]);
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "copy_clips", as: ["?copy0"], copies: [{ id: clip, to: { in: bass, row: "free" } }] }] });
  assert.deepEqual([said.map((m) => m.text), said[0]!.clip], [["Copied “Rolling” to scene 1 in Clips. Its player, Hat variations, wasn’t copied."], "c9001"]);

  said.length = 0;
  pretend.acts = { did: [made("c9002", bass, { row: "r9000" }), made("c9003", lead, { row: "r9000" })], ids: { "?copy0": "c9002", "?copy1": "c9003" } };
  await act.copyToClips([clip, other]);
  assert.deepEqual([said.map((m) => m.text), said[0]!.clip], [["Copied 2 clips to Clips."], "c9002"]);
});

/** "Put in the song" at beat 84, and what its "Change" has to go by. The copy is for one loop, bars 22 and 23. */
async function put() {
  const s = await start(), { act, said, bass, clip, pretend } = s;
  const copy = (id: string, at: number, long: number) => ({ made: { id, kind: "clip", in: bass, name: "Rolling", loop: 8, from: 6, at, for: long } }) as never;
  pretend.acts = { did: [copy("c9000", 84, 8)], ids: { "?copy0": "c9000" } };
  await act.putInSong(clip, 84);
  return { ...s, copy, put: said[0]!.put! };
}

test("Change asks for the copy again in the same group, and the notice says the new bars", async () => {
  const { act, said, asked, bass, clip, pretend, copy, put: first } = await put();
  const group = (asked().at(-1) as { group: string }).group;
  pretend.acts = { did: [copy("c9001", 96, 16)], ids: { "?copy0": "c9001" } };
  assert.deepEqual(await act.changePut(first, 25, 4), { ids: ["c9001"] });
  assert.deepEqual(asked().at(-1), { is: "edit", group, again: true, steps: [{ do: "copy_clips", as: ["?copy0"], copies: [{ id: clip, to: { in: bass, at: 96, for: 16 } }] }] });
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.actions![0]!.name, said.at(-1)!.put!.copies[0]!.id, said.at(-1)!.change], ["Added “Rolling” to Song, bars 25–28.", "Undo", "c9001", pretend.number]);

  // Nothing changed in the form, so nothing is asked. What can't be a bar stays in the form.
  const before = asked().length, now = said.at(-1)!.put!;
  assert.deepEqual(await act.changePut(now, 25, 4), { ids: ["c9001"] });
  assert.deepEqual([await act.changePut(now, 0, 4), await act.changePut(now, 25, NaN)].map((x) => x && "field" in x && x.field), ["from", "bars"]);
  assert.equal(asked().length, before);

  pretend.refusal = { wrong: "That’s past the longest a song can be" };
  assert.deepEqual(await act.changePut(now, 9000, 4), { refused: "That’s past the longest a song can be." });
});

test("Change keeps a copy that ends inside a bar as long as it is, until Bars is changed", async () => {
  const { act, said, asked, clip, pretend, copy } = await put();
  const lands = (id: string, at: number, long: number) => { pretend.acts = { did: [copy(id, at, long)], ids: { "?copy0": id } } as never; };
  const sent = () => (asked().at(-1) as { steps: { copies: { id: string; to: { at: number; for: number } }[] }[] }).steps[0]!.copies[0]!.to;
  lands("c9001", 84, 6); // a bar and a half
  await act.putInSong(clip, 84);
  lands("c9002", 96, 6);
  await act.changePut(said.at(-1)!.put!, 25, 2);
  assert.deepEqual([sent().at, sent().for], [96, 6]);
  lands("c9003", 96, 12);
  await act.changePut(said.at(-1)!.put!, 25, 3);
  assert.equal(sent().for, 12);
  lands("c9004", 100, 12);
  await act.changePut(said.at(-1)!.put!, 26, 3);
  assert.deepEqual([sent().at, sent().for], [100, 12]);
});

test("Change refused: the notice says who, and whether it was the clip or something else, and can show the clip", async () => {
  const { act, said, other, pretend, put: first } = await put(), id = first.copies[0]!.id as never;
  pretend.say({ is: "people", people: [...pretend.people, { id: "a2", name: "Moss", shape: 1 } as never] });
  const no = async (cause: object) => {
    pretend.refusal = { wrong: "Moss changed it since", why: "changed_since", causes: [cause as never] };
    assert.equal(await act.changePut(first, 25, 4), undefined);
    const m = said.at(-1)!;
    return [m.text, m.show, m.put, m.actions];
  };
  pretend.by("a2", { set: id, field: "name", now: "Rolling" });
  const rest = "so it can’t be changed from here. Drag the clip or its ends instead.";
  assert.deepEqual(await no({ who: "a2", number: pretend.number }), [`Moss changed “Rolling” since, ${rest}`, id, undefined, undefined]);
  assert.equal((await no({ who: "p1", number: pretend.number }))[0], `You changed “Rolling” since, ${rest}`);
  pretend.by("a2", { set: other as never, field: "name", now: "Theirs" });
  assert.equal((await no({ who: "a2", number: pretend.number }))[0], "Moss changed this part of the song since, so “Rolling” can’t be changed from here. Drag the clip or its ends instead.");
  assert.equal((await no({ number: pretend.number }))[0], `“Rolling” was changed since, ${rest}`);
});

test("Change once the copy is gone says who removed it, and asks dawai nothing, which would put it in again", async () => {
  const { act, said, asked, pretend, put: first } = await put();
  pretend.say({ is: "people", people: [...pretend.people, { id: "a2", name: "Moss", shape: 1 } as never] });
  pretend.by("a2", { remove: first.copies[0]!.id as never });
  const before = asked().length;
  assert.equal(await act.changePut(first, 25, 4), undefined);
  assert.equal(asked().length, before);
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.show], ["Moss removed “Rolling”, so there’s nothing to change.", undefined]);
});

test("a row goes in after the song's last clip, as long as its longest loop. The next row follows it, and Change moves all of one as one change", async () => {
  let verse = "", chorus = "", drums = "", keys = "", fill = "";
  const { act, said, asked, bass, lead, pretend } = await start((w) => {
    const track = (name: string) => w.song.find((r) => r.kind === "track" && r.name === name)!.id;
    verse = w.add("row", "r", { name: "Verse", order: 1 }); chorus = w.add("row", "r", { name: "Row 2", order: 2 });
    drums = w.clip(track("Bass"), "Beat", { row: verse, loop: 4 }).clip;
    keys = w.clip(track("Lead"), "Chords", { row: verse, loop: 16 }).clip;
    fill = w.clip(track("Lead"), "Fill", { row: chorus, loop: 6 }).clip;
  });
  const made = (id: string, inside: string, at: number, long: number) => ({ made: { id, kind: "clip", in: inside, name: "Copy", loop: 4, from: 0, at, for: long } }) as never;
  const sent = () => asked().at(-1) as { group: string; again?: boolean; steps: { copies: { id: string; to: object }[] }[] };
  const to = () => sent().steps.map((s) => s.copies.map((c) => [c.id, c.to]));
  // The song's last clip ends at beat 40, so bar 11 is the first after it.
  pretend.acts = { did: [made("c9000", bass, 40, 16), made("c9001", lead, 40, 16)], ids: { "?copy0": "c9000", "?copy1": "c9001" } };
  await act.putRowInSong(verse, "Verse");
  assert.deepEqual(to(), [[[drums, { in: bass, at: 40, for: 16 }], [keys, { in: lead, at: 40, for: 16 }]]]);
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.actions![0]!.name], ["Added “Verse” to Song, bars 11–14.", "Undo"]);
  const put = said.at(-1)!.put!, group = sent().group;

  // A loop of a bar and a half gets two whole bars.
  pretend.acts = { did: [made("c9002", lead, 56, 8)], ids: { "?copy0": "c9002" } };
  await act.putRowInSong(chorus, "Row 2");
  assert.deepEqual(to(), [[[fill, { in: lead, at: 56, for: 8 }]]]);
  assert.equal(said.at(-1)!.text, "Added “Row 2” to Song, bars 15–16.");

  pretend.acts = { did: [made("c9003", bass, 96, 8), made("c9004", lead, 96, 8)], ids: { "?copy0": "c9003", "?copy1": "c9004" } };
  assert.deepEqual(await act.changePut(put, 25, 2), { ids: ["c9003", "c9004"] });
  assert.deepEqual([sent().group, sent().again, to()], [group, true, [[[drums, { in: bass, at: 96, for: 8 }], [keys, { in: lead, at: 96, for: 8 }]]]]);
  assert.equal(said.at(-1)!.text, "Added “Verse” to Song, bars 25–26.");

  // One of the copies is changed, and then it's gone.
  const now = said.at(-1)!.put!, before = () => asked().length;
  pretend.by("p1", { set: "c9004" as never, field: "name", now: "Copy" });
  pretend.refusal = { wrong: "You changed it since", why: "changed_since", causes: [{ who: "p1", number: pretend.number } as never] };
  assert.equal(await act.changePut(now, 30, 2), undefined);
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.show], ["You changed “Verse” since, so it can’t be changed from here. Drag the clips or their ends instead.", "c9004"]);
  pretend.by("p1", { remove: "c9004" as never });
  const count = before();
  assert.equal(await act.changePut(now, 30, 2), undefined);
  assert.deepEqual([before(), said.at(-1)!.text, said.at(-1)!.show], [count, "You removed part of “Verse”, so it can’t be changed from here.", undefined]);
});

test("an empty clip in a slot: a row that's there, a new one, or the first free one. A slot with a clip in it is left alone", async () => {
  const { act, asked, bass, pretend, said, dawai } = await start(), put = (row: string) => ({ is: "edit", steps: [{ do: "put_clip", as: "?clip", name: "Clip", loop: 4, from: 0, notes: [], to: { in: bass, row } }] });
  const add = async (id: string, row: string, slot?: number) => {
    const there = dawai.song.is(row as never, "row"), made = [{ made: { id, kind: "clip", in: bass, row, name: "Clip", loop: 4, from: 0 } }];
    pretend.acts = { did: [...(there ? [] : [{ made: { id: row, kind: "row", name: "", order: Number(row.slice(1)) } }]), ...made] as never, ids: { "?clip": id as never } };
    return act.addClip(bass, slot);
  };
  // The song has no rows yet.
  assert.deepEqual(await add("c9000", "r9000", 0), { id: "c9000", slot: 0 });
  assert.deepEqual(asked().at(-1), put("new"));
  const before = asked().length;
  assert.equal(await add("c9001", "r9000", 0), undefined);
  assert.equal(asked().length, before);
  await add("c9002", "r9000");
  assert.deepEqual(asked().at(-1), put("free"));
  pretend.by("a2", { make: { id: "?row", kind: "row", name: "", order: 9001 } });
  await settled();
  const second = dawai.song.all("row").find((r) => r.order === 9001)!.id;
  assert.deepEqual(await add("c9003", second, 1), { id: "c9003", slot: 1 });
  assert.deepEqual(asked().at(-1), put(second));
  assert.deepEqual(said, []);
});

test("a trimmed edge: the notes stay where they are in the song, whichever way round the loop it goes", async () => {
  const { tracks, clip } = await start(), was = clipsOf(tracks()).find((c) => c.id === clip)!; // beats 4 to 20, 6 into a loop of 8
  const edges = (c: ReturnType<typeof trimmed>) => [c.is.from, c.is.beats, c.is.into];
  const later = trimmed(was, "start", 9);
  assert.deepEqual(edges(later), [9, 11, 3]);
  assert.deepEqual(edges(trimmed(later, "start", 4)), edges(trimmed(was, "start", 4)));
  assert.deepEqual(edges(trimmed(later, "start", 4)), [4, 16, 6]);
  assert.deepEqual(edges(trimmed(was, "start", -5)), [0, 20, 2]); // out past the loop's beginning, and not before the song's
  assert.deepEqual([edges(trimmed(was, "end", 0)), edges(trimmed(was, "start", 99))], [[4, 0.125, 6], [19.875, 0.125, 5.875]]);
});

test("two that touch both get longer: the second starts where the first now ends, and is trimmed first", async () => {
  const { tracks, clip } = await start(), [first] = clipsOf(tracks()).filter((c) => c.id === clip); // beats 4 to 20
  const then = (id: string, from: number, beats: number, track = first!.track) => ({ id, track, is: { ...first!.is, from, beats } });
  const out = (all: (typeof first)[], step: number) => stretched(all as never, (c) => c.is.from + c.is.beats + step).map((l) => [l.id, l.at, l.at + l.is.beats]);
  assert.deepEqual(out([first, then("second", 20, 4)], 4), [["second", 24, 28], [clip, 4, 24]]);
  // Both ends snap to the same line, and one shorter than the step is still there.
  assert.deepEqual(stretched([first, then("second", 20, 1)] as never, () => 24).map((l) => [l.id, l.at, l.at + l.is.beats]), [["second", 23.875, 24], [clip, 4, 23.875]]);
  // Apart, or on another track, or going back, nothing else moves.
  assert.deepEqual(out([first, then("second", 32, 4), then("other", 20, 4, "elsewhere")], 4), [["second", 32, 40], ["other", 20, 28], [clip, 4, 24]]);
  assert.deepEqual(out([first, then("second", 20, 4)], -1), [["second", 20, 23], [clip, 4, 19]]);
});

test("a split says which players stay with the first part, and one outside every clip asks for nothing", async () => {
  const { act, said, asked, clip, lead, pretend, dawai } = await start();
  assert.equal(await act.splitClips([clip], 4), undefined); // its start isn't inside it
  assert.deepEqual([asked().length, said.map((m) => m.text)], [0, ["“Rolling” can only be split somewhere inside it. Put the place or the playhead there."]]);
  const split = async (players: string[]) => {
    said.length = 0;
    const made = players.map((name, i) => ({ made: { id: `y${pretend.number}${i}`, kind: "player", name, on: clip, code: "", seed: 1, by: "a2" } }));
    pretend.acts = { did: made as never, ids: { "?part0": "c9000" }, outcome: { left_out: made.map((m) => m.made.id as never) } };
    return [await act.splitClips([clip], 8), said.map((m) => m.text)];
  };
  assert.deepEqual(await split([]), [["c9000"], []]);
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ do: "split_clip", as: "?part0", id: clip, at: 8 }] });
  assert.deepEqual((await split(["Hat variations"]))[1], ["Split “Rolling”. Its player, Hat variations, stays with the first part."]);
  assert.deepEqual((await split(["Hats", "Fills"]))[1], ["Split “Rolling”. Its 2 players stay with the first part."]);
  assert.equal(said[0]!.actions![0]!.name, "Undo");
  said.length = 0;
  pretend.acts = { did: [{ made: { id: "y99", kind: "player", name: "Hats", on: clip, code: "", seed: 1, by: "a2" } } as never], ids: { "?part0": "c9001", "?part1": "c9002" }, outcome: { left_out: ["y99" as never] } };
  pretend.by("a2", { make: { id: "?clip", kind: "clip", in: lead as never, name: "Under", loop: 8, from: 0, at: 4, for: 16 } });
  await settled();
  await act.splitClips([clip, dawai.song.all("clip").find((c) => c.name === "Under")!.id], 8);
  assert.deepEqual(said.map((m) => m.text), ["Split 2 clips. Their player, Hats, stays with the first parts."]);
});

test("a typed loop is one plain edit, and a refusal gives its words to the field", async () => {
  const { act, said, asked, clip, pretend } = await start();
  assert.equal(await act.loopClip(clip, 16), undefined);
  assert.deepEqual(asked().at(-1), { is: "edit", steps: [{ set: clip, field: "loop", now: 16 }] });
  pretend.refusal = { wrong: "That's too short", why: "not_allowed" };
  assert.match((await act.loopClip(clip, 0.1))!, /That’s too short/);
  assert.deepEqual(said, []);
});

test("a longer loop makes a clip that plays it once longer too, up to the next clip", async () => {
  const { act, asked, lead, dawai, pretend } = await start();
  const put = async (name: string, at: number, long: number, from = 0) => {
    pretend.by("a2", { make: { id: "?clip", kind: "clip", in: lead as never, name, loop: 4, from, at, for: long } });
    await settled();
    return dawai.song.all("clip").find((c) => c.name === name)!.id as string;
  };
  const lone = await put("Lone", 100, 4), near = await put("Near", 200, 4), full = await put("Full", 208, 4), twice = await put("Twice", 300, 8);
  const short = await put("Short", 400, 2), partway = await put("Partway", 500, 4, 1);
  const sent = async (id: string, beats: number) => { pretend.acts = { did: [] }; await act.loopClip(id, beats); return (asked().at(-1) as { steps: unknown[] }).steps.slice(1); };
  assert.deepEqual(await sent(lone, 16), [{ do: "trim_clip", id: lone, at: 100, until: 116 }]);
  assert.deepEqual(await sent(near, 16), [{ do: "trim_clip", id: near, at: 200, until: 208 }]); // the next clip is two bars on
  // These send the loop alone.
  const tight = await put("Tight", 600, 4);
  await put("Right after", 604, 4);
  for (const [id, beats] of [[tight, 16], [twice, 16], [short, 16], [partway, 16], [full, 2]] as const) assert.deepEqual(await sent(id, beats), [], id);
});

test("Double is one edit that makes a clip longer as a typed loop does, and it only says something if notes were removed", async () => {
  const { act, asked, said, lead, dawai, pretend } = await start();
  const put = async (name: string, at: number, long: number) => {
    pretend.by("a2", { make: { id: "?clip", kind: "clip", in: lead as never, name, loop: 4, from: 0, at, for: long } });
    await settled();
    return dawai.song.all("clip").find((c) => c.name === name)!.id as string;
  };
  const lone = await put("Lone", 100, 4), twice = await put("Twice", 300, 8);
  const double = async (id: string, notes?: number) => { pretend.acts = { did: [], ...(notes !== undefined && { outcome: { past_end: [{ id: id as never, notes, points: 2 }] } }) }; await act.doubleLoop(id); return asked().at(-1); };
  assert.deepEqual(await double(lone), { is: "edit", steps: [{ do: "double_loop", id: lone }, { do: "trim_clip", id: lone, at: 100, until: 108 }] });
  assert.deepEqual(await double(twice, 0), { is: "edit", steps: [{ do: "double_loop", id: twice }] });
  assert.equal(said.length, 0);
  await double(twice, 3);
  await double(twice, 1);
  assert.deepEqual(said.map((m) => m.text), ["Doubled the loop. 3 notes past its old end were removed.", "Doubled the loop. 1 note past its old end was removed."]);
  assert.equal(said[0]!.actions![0]!.name, "Undo");
  // Pressed twice at once, the second goes by the loop that the first left.
  pretend.holding = true;
  const both = [act.doubleLoop(lone), act.doubleLoop(lone)];
  await settled();
  pretend.acts = { did: [{ set: lone as never, field: "loop", was: 4, now: 8 }, { set: lone as never, field: "for", was: 4, now: 8 }] };
  pretend.answer();
  await both[0];
  await settled();
  pretend.acts = { did: [] };
  pretend.answer();
  await both[1];
  assert.deepEqual(asked().slice(-2).map((m) => (m as { steps: unknown[] }).steps[1]), [108, 116].map((until) => ({ do: "trim_clip", id: lone, at: 100, until })));
});

test("a paste with fewer tracks says what was left out, a lost trim says who, and a refused copy of bars says it didn't happen", async () => {
  const { act, said, pretend, bass, lead, clip, other } = await start(), copied = act.takeClips([clip, other])!;
  const all = pasting(copied, [bass], undefined, 40);
  pretend.acts = { did: [], ids: { "?clip0": "c9000" } };
  await act.pasteClips(all, copied, { of: 2, below: "Bass" });
  assert.deepEqual(said.map((m) => m.text), ["Pasted 1 of 2 clips. There’s no track below “Bass” for the rest."]);
  assert.equal(said[0]!.actions![0]!.name, "Undo");
  said.length = 0;
  pretend.refusal = { wrong: "There's no room", why: "not_allowed" };
  assert.equal(await act.copyBars({ tracks: [bass, lead], from: 0, to: 16 }, 16), false);
  said.length = 0;
  pretend.by("a2", { remove: clip as never });
  await settled();
  act.lostClip(clip, "Rolling", "trimmed");
  assert.deepEqual(said.map((m) => m.text), ["Moss removed “Rolling”, so it wasn’t trimmed."]);
});

test("a 7/8 clip from the timeline is still 7/8 in the grid. One in the song's first signature gets none of its own", async () => {
  const { act, asked, pretend, bass, clip } = await start(), pasted = async (copied: Parameters<typeof act.pasteSlot>[0]) => {
    pretend.acts = { did: [], ids: { "?clip": "c9000" } };
    await act.pasteSlot(copied, bass, 0);
    const { top, bottom } = (asked().at(-1) as Extract<Ask, { is: "edit" }>).steps[0] as { top?: number; bottom?: number };
    return [top, bottom];
  };
  const before = act.takeClips([clip])!; // at 4
  pretend.by("a2", { make: { id: "?s", kind: "signature", at: 4, top: 7, bottom: 8 } });
  await settled();
  assert.deepEqual(await pasted(act.takeClips([clip])!), [7, 8]);
  assert.deepEqual(await pasted(act.takeClips({ tracks: [bass], from: 8, to: 16 })!), [7, 8], "part of it, copied as bars");
  assert.deepEqual(await pasted(before), [undefined, undefined]);
});

test("a row is duplicated, moved and deleted as one edit each, and a delete says how many clips went with it", async () => {
  let verse = "", empty = "", beat = "", keys = "";
  const { act, said, asked, bass, lead, pretend } = await start((w) => {
    const track = (name: string) => w.song.find((r) => r.kind === "track" && r.name === name)!.id;
    verse = w.add("row", "r", { name: "Verse", order: 1 }); empty = w.add("row", "r", { name: "Row 2", order: 2 });
    beat = w.clip(track("Bass"), "Beat", { row: verse, loop: 4 }).clip;
    keys = w.clip(track("Lead"), "Chords", { row: verse, loop: 16 }).clip;
  });
  const sent = () => (asked().at(-1) as Extract<Ask, { is: "edit" }>).steps, row = { make: { id: "?row", kind: "row", name: "Scene 3", order: 3 } };
  pretend.acts = { did: [] };
  await act.duplicateRow(verse, "Verse");
  assert.deepEqual(sent(), [row, { do: "reorder", id: "?row", place: { after: verse } }, { do: "copy_clips", as: ["?copy0", "?copy1"], copies: [{ id: beat, to: { in: bass, row: "?row" } }, { id: keys, to: { in: lead, row: "?row" } }] }]);
  pretend.acts = { did: [] };
  await act.duplicateRow(empty, "Row 2");
  assert.deepEqual(sent(), [row, { do: "reorder", id: "?row", place: { after: empty } }]);
  pretend.acts = { did: [] };
  await act.moveRow(empty, "Row 2", true);
  assert.deepEqual(sent(), [{ do: "reorder", id: empty, place: "first" }]);
  pretend.acts = { did: [] };
  await act.moveRow(verse, "Verse", false);
  assert.deepEqual(sent(), [{ do: "reorder", id: verse, place: { after: empty } }]);
  said.length = 0;
  pretend.acts = { did: [] };
  await act.removeRow(verse, "Verse");
  assert.deepEqual(sent(), [{ remove: verse }]);
  assert.deepEqual([said.at(-1)!.text, said.at(-1)!.actions![0]!.name], ["Removed “Verse” and its 2 clips.", "Undo"]);
});
