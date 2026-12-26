// The made-up song with automation off, and what turning it back on does to it. The real window learns all of this from dawai.
import { backOnNotice, type Ended, type Left } from "../link/off.ts";
import type { Macro, Setting, Song, Track, WayBack } from "../views/model.ts";

/** What turning each back on ends. Where there's nothing, a hand turned it, or its ramp is done. */
const ENDS: Record<string, Ended> = {
  "space": { whose: "Moss’s", name: "Space" },
  "dirt": { whose: "Pico’s", name: "Dirt", player: true },
  "bass level": { whose: "Your", name: "Bass level" },
};

const off = (id: string, more: Partial<WayBack> = {}): WayBack => ({ id, ...more });
const settings = (all: Setting[], f: (s: Setting) => Setting) => all.map(f);

/** A ramp on its way, as the real window has it: where it is, and what has it there. */
const ramping = { levelAt: () => 0.6, levelSays: () => "−4.0 dB", levelMover: () => ({ does: "ramp" as const, on: true, to: "0 dB", ends: 1e9 }) };

/** One of every place at once. Energy was moved by a hand, Space's ramp is done, and a player still moves Dirt. */
export function turnedOff(song: Song): Song {
  const by: Record<string, Partial<Track>> = {
    bass: { levelBack: off("bass level"), levelBy: "Energy", ...ramping },
    hats: { panBack: off("hats pan"), pan: 0.3, panText: "40 left", panBy: "Energy" },
    kick: { muteBack: off("kick mute") },
    lead: { levelBack: off("lead level"), levelBy: "Energy" },
    chords: { levelBack: off("chords level", { held: "−6.0 dB" }) },
  };
  return {
    ...song,
    master: song.master && { ...song.master, levelBack: off("master level") },
    macros: [...song.macros.map((m): Macro => (m.id === "energy" ? { ...m, value: 0.7, text: "70 %", back: off("energy") }
      : m.id === "space" ? { ...m, back: off("space", { since: "Moss’s ramp" }) }
      : { ...m, live: undefined, movedBy: "Pico", back: off("dirt", { since: "Pico’s player" }) })), ...(new URLSearchParams(location.search).has("many") ? ["Shine", "Grit", "Width", "Drop", "Swell", "Tape", "Haze", "Crush", "Lift"].map((name, i): Macro => ({ ...song.macros[2]!, id: `more${i}`, name, value: 0.2 + i * 0.07, text: `${20 + i * 7} %`, ...(i === 6 && { back: off(`more${i}`) }) })) : [])],
    tracks: song.tracks.map((t) => ({
      ...t, ...by[t.id],
      ...(t.id === "bass" && { nodes: t.nodes.map((n, i) => (i === 1 ? { ...n, settings: n.settings.map((s, k) => (k ? s : { ...s, back: off("bass cutoff") })) } : n)) }),
    })),
  };
}

/** Every setting that's off, by name, as the button lists them. Those without automation aren't among them. */
export function offNames(song: Song): string[] {
  const found: string[] = [], add = (back: WayBack | undefined, name: string) => { if (back && back.held === undefined) found.push(name); };
  for (const t of song.tracks) {
    for (const n of [...t.nodes, ...t.controls]) for (const s of n.settings) add(s.back, `${t.name} ${s.name.toLowerCase()}`);
    add(t.levelBack, `${t.name} level`); add(t.panBack, `${t.name} pan`); add(t.muteBack, `${t.name} mute`);
  }
  for (const m of song.macros) add(m.back, m.name);
  add(song.master?.levelBack, "Master level");
  return found;
}

/** The song with these given back. A ramp or a player on one of them is over. */
function given(song: Song, ids: ReadonlySet<string>): Song {
  const has = (b: WayBack | undefined) => !!b && ids.has(b.id);
  const setting = (s: Setting) => (has(s.back) ? { ...s, back: undefined } : s);
  return {
    ...song,
    master: song.master && (has(song.master.levelBack) ? { ...song.master, levelBack: undefined } : song.master),
    macros: song.macros.map((m) => (has(m.back) ? { ...m, back: undefined, ramp: undefined, movedBy: undefined, ...(m.back!.held === "35 %" && { value: 0.35 }) } : m)),
    tracks: song.tracks.map((t) => ({
      ...t,
      ...(has(t.levelBack) && { levelBack: undefined, levelBy: undefined, levelAt: undefined, levelMover: undefined }),
      ...(has(t.panBack) && { panBack: undefined }),
      ...(has(t.muteBack) && { muteBack: undefined }),
      nodes: t.nodes.map((n) => ({ ...n, settings: settings(n.settings, setting) })),
      controls: t.controls.map((n) => ({ ...n, settings: settings(n.settings, setting) })),
    })),
  };
}

/** Every `WayBack` with automation behind it. */
function allOff(song: Song): string[] {
  const all = [...song.tracks.flatMap((t) => [t.levelBack, t.panBack, t.muteBack, ...[...t.nodes, ...t.controls].flatMap((n) => n.settings.map((s) => s.back))]), ...song.macros.map((m) => m.back), song.master?.levelBack];
  return all.flatMap((b) => (b && b.held === undefined ? [b.id] : []));
}

/** One setting: a notice only when it ends somebody else's, since you can see your own end. */
export function giveBack(song: Song, id: string): { song: Song; notice?: string } {
  const ends = ENDS[id];
  return { song: given(song, new Set([id])), notice: ends && ends.whose !== "Your" && allOff(song).includes(id) ? backOnNotice([ends]) : undefined };
}

/** All at once. `held`: somebody has hold of this one, so it's left out. */
export function allBack(song: Song, held?: Left & { id: string }): { song: Song; notice?: string } {
  const ids = allOff(song).filter((id) => id !== held?.id);
  return { song: given(song, new Set(ids)), notice: backOnNotice(ids.flatMap((id) => ENDS[id] ?? []), held && [held]) };
}
