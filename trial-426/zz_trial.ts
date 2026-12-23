import assert from "node:assert/strict";
import { NODES, Writing } from "./songs.ts";
import { Held } from "./held.ts";
import { Shown } from "./shown.ts";
import { lineOf, onLine } from "../views/model.ts";
let seed = 1; const rnd = () => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return (seed >>> 8) / 0x7fffff; }, int = (n: number) => Math.min(n - 1, Math.floor(rnd() * n)), pick = <T>(a: T[]) => a[int(a.length)]!;
const info = new Map(NODES.map((n) => [n.id, n])), SET: any = { filter: ["kind", "cutoff"], compressor: ["threshold"], sampler: ["tune"], lfo: ["depth"] };
const count: any = { songs: 0, looks: 0, apart: 0, several: 0, nested: 0, controls: 0, macros: 0, listens: 0, unnamed: 0 };
function make() {
  const w = new Writing(), macros = [0, 1].map((i) => w.node("song", "macro", { name: `M${i}`, x: i }));
  const tracks = Array.from({ length: 1 + int(3) }, (_, i) => w.track(`T${i}`, i));
  const fill = (box: any, deep: number, sink: any, into?: string): any[] => {
    const all: any[] = [];
    for (let i = 0, n = int(5) + (deep ? 1 : 0); i < n; i++) {
      const is = pick(deep < 2 ? ["filter", "sampler", "compressor", "lfo", "notes", "notes"] : ["filter", "sampler", "lfo"]);
      const id = w.node(box, is, { name: pick([is, is, `N${i}`, info.get(is)!.name]), on: rnd() > 0.2 }); all.push({ id, is, all: [] as any[] });
      if (is === "notes") all.at(-1).all = fill(id, deep + 1, id, "out");
    }
    const order = [...all].sort(() => rnd() - 0.5), sound = order.filter((x) => x.is !== "lfo");
    sound.forEach((x, i) => { for (const y of sound.slice(i + 1)) if (y.is !== "sampler" && y.is !== "notes" && rnd() < 0.45) w.cable(x.id, y.id); if (rnd() < 0.6) w.cable(x.id, sink, into); });
    return all;
  };
  const flat = (a: any[]): any[] => a.flatMap((x) => [x, ...flat(x.all)]);
  for (const t of tracks) {
    const all = flat(fill(t.track, 0, t.mute)), targets = all.filter((x) => SET[x.is] && x.is !== "lfo");
    for (const x of all) if (x.is === "lfo") for (let i = int(3); i-- && targets.length;) { const y = pick(targets); w.cable(x.id, y.id, pick(SET[y.is]), { amount: 1 }); }
    const took = new Set<string>(); for (const m of macros) for (let i = int(3); i-- && targets.length;) { const y = pick(targets), to: any = pick(SET[y.is]); if (took.has(y.id + to)) continue; took.add(y.id + to); w.cable(m, y.id, to, { amount: 1 }); }
    const c = all.filter((x) => x.is === "compressor"); if (c.length && rnd() < 0.6) w.cable(pick(tracks.filter((o) => o !== t).concat(t)).track, pick(c).id, "trigger", { tap: "raw" });
  }
  return w.song as any[];
}
function check(music: any, song: any[]) {
  const by = new Map(song.map((x) => [x.id, x])), cables = song.filter((x) => x.kind === "cable"), up = (n: any): any[] => { const p = by.get(n.in); return p?.kind === "node" ? [n, ...up(p)] : [n]; }, track = (n: any) => up(n).at(-1).in;
  const proper = (n: any) => (!n.name || n.name === n.is ? info.get(n.is)!.name : n.name);
  for (const t of music.tracks) {
    const mine = song.filter((x) => x.kind === "node" && !x.own && x.is !== "macro" && track(x) === t.id), sound = mine.filter((n) => n.is !== "lfo"), at = new Map<string, number>(t.nodes.map((n: any, i: number) => [n.id, i]));
    assert.deepEqual([...at.keys()].sort(), sound.map((n) => n.id).sort(), "every box once");
    for (const w of cables) { const a = by.get(w.from), b = by.get(w.to); if (a?.in === b?.in && at.has(w.from) && at.has(w.to)) assert.ok(at.get(w.from)! < at.get(w.to)!, "order"); }
    const tops = sound.filter((n) => n.in === t.id && n.is === "notes").sort((a, b) => at.get(a.id)! - at.get(b.id)!);
    for (const n of sound) {
      const v = t.nodes[at.get(n.id)!], top = up(n).at(-1), i = at.get(n.id)!;
      for (const h of up(n).slice(1)) { // all in it stands right behind it
        const inIt = sound.filter((x) => up(x).slice(1).includes(h)).map((x) => at.get(x.id)!); assert.deepEqual([Math.min(...inIt), Math.max(...inIt)], [at.get(h.id)! + 1, at.get(h.id)! + inIt.length], "together");
      }
      assert.equal(v.inside, top === n ? undefined : top.id); assert.equal(!!v.holds, n.is === "notes"); assert.equal(v.state, n.on ? undefined : "Off");
      let name = proper(n);
      if (tops.length > 1 && tops.includes(n) && ["notes", "notes box"].includes(name.toLowerCase())) { const first = t.nodes[i + 1]; if (first?.inside === n.id) { name = proper(by.get(first.id)); count.unnamed++; } }
      assert.equal(v.name, name);
      let apart = false;
      if (i) { const p = by.get(t.nodes[i - 1].id); apart = p.id !== n.in && !up(p).some((x) => cables.some((w) => w.from === x.id && w.to === n.id)); }
      assert.equal(!!v.apart, apart, "apart"); count.apart += +apart; count.nested += +(up(n).length > 2);
    }
    const controls = mine.filter((n) => n.is === "lfo").flatMap((n) => { const all = cables.filter((w) => w.from === n.id && at.has(w.to)).map((w) => ({ node: at.get(w.to)!, setting: info.get(by.get(w.to).is)!.settings.findIndex((s) => s.id === w.into) })).filter((x) => x.setting >= 0).sort((a, b) => a.node * 100 + a.setting - b.node * 100 - b.setting); return all.length ? [[n.id, all[0]]] : []; });
    assert.deepEqual(t.controls.map((k: any) => [k.id, k.moves]).sort(), controls.sort()); count.controls += controls.length;
    const trig = cables.filter((w) => w.into === "trigger" && at.has(w.to));
    if (trig.length) { count.listens++; assert.ok(trig.some((w) => w.from === t.trigger && at.get(w.to) === t.listens), "listens"); } else assert.equal(t.trigger, undefined);
    const line = onLine(t), several = tops.length > 1; count.several += +several;
    assert.deepEqual(line.map((x) => x.node.id), t.nodes.filter((n: any) => !several || by.get(n.id).in === t.id).map((n: any) => n.id));
    for (let i = 0; i < t.nodes.length; i++) assert.equal(t.nodes[lineOf(t, i)].id, several ? up(by.get(t.nodes[i].id)).at(-1).id : t.nodes[i].id);
  }
  for (const m of music.macros) {
    const want = cables.filter((w) => w.from === m.id).map((w) => { const n = by.get(w.to), id = track(n); return `${id} ${music.tracks.find((t: any) => t.id === id).nodes.findIndex((x: any) => x.id === n.id)}`; });
    assert.deepEqual(m.moves.map((v: any) => `${v.track} ${v.node}`).sort(), want.sort(), "macro"); count.macros += want.length;
  }
}
const N = Number(process.argv[2] ?? 3000), first = Number(process.argv[3] ?? 1);
for (let s = first; s < first + N; s++) {
  seed = s * 7919; const start = make(), held = new Held(); held.whole(start); const views = new Shown(held, NODES); const song = () => start.map((x) => held.get(x.id)).filter(Boolean) as any[];
  try {
    count.songs++; check(views.music(), song());
    for (let e = 0; e < 8; e++) {
      const all = song(), nodes = all.filter((x) => x.kind === "node" && !x.own && x.is !== "macro"), cables = all.filter((x) => x.kind === "cable"), did: any[] = [];
      const gone = (x: any): void => { if (did.some((d) => d.gone?.id === x.id)) return; for (const y of all) if (y.in === x.id || y.from === x.id || y.to === x.id) gone(y); did.push({ gone: x }); };
      const kind = int(6);
      if (kind === 0 && nodes.length) gone(pick(nodes));
      else if (kind === 1 && cables.length) gone(pick(cables));
      else if (kind === 2 && nodes.length) { const n = pick(nodes); did.push({ set: n.id, field: "name", was: n.name, now: pick([n.is, "Growl", "Kick"]) }); }
      else if (kind === 3 && nodes.length) { const n = pick(nodes); did.push({ set: n.id, field: "on", was: n.on, now: !n.on }); }
      else if (kind === 4) { const m = all.find((x) => x.is === "macro"); did.push({ set: m.id, field: "name", was: m.name, now: `E${e}` }); }
      else { const back = start.filter((x) => !held.get(x.id) && [x.in, x.from, x.to].every((r) => !r || r === "song" || r === "main" || held.get(r))); if (back.length) did.push({ made: pick(back) }); }
      if (!did.length) continue;
      held.change({ did }); const now = views.music(), again = new Held(); again.whole(song());
      count.looks++; check(now, song());
      const fresh = new Shown(again, NODES).music(), order = (m: any) => JSON.stringify(m.tracks.map((t: any) => [t.nodes, t.controls].map((l) => l.map((n: any) => n.id)))); if (order(now) !== order(fresh)) { count.ties = (count.ties ?? 0) + 1; continue; } assert.deepEqual(now.tracks, fresh.tracks, "stale"); const flatm = (x: any) => x.macros.map((m: any) => ({ ...m, moves: m.moves.map((v: any) => v.track + v.node).sort() })); assert.deepEqual(flatm(now), flatm(new Shown(again, NODES).music()), "stale macros");
    }
  } catch (x: any) { console.log("song", s, String(x.message).slice(0, 700)); process.exitCode = 1; break; }
}
console.log(count);
