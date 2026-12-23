// The rest of what the views need, besides the music itself: who's here, what's waiting and what has happened.
import { barAt } from "../views/bars.ts";
import type { Change, Event, Song } from "../views/model.ts";
import type { Person } from "../look/index.ts";
import type { Known } from "./dawai.ts";
import type { Waiting } from "./messages.ts";
import type { Music } from "./shown.ts";
import { TimeMap } from "../time/map.ts";

/** Before there's a song, or without one. */
export const NO_MUSIC: Music = { name: "", bars: 0, time: new TimeMap([{ at: 0, top: 4, bottom: 4 }], [{ at: 0, bpm: 120, glides: false }]), tempo: 120, metre: "4/4", key: "No key", sections: [], tracks: [], macros: [] };

/** You are the circle, and each agent has the next shape, in the order dawai gives them. It doesn't say yet whether one is
 *  working, so none is shown as working. */
export function peopleOf({ people, you }: Pick<Known, "people" | "you">): ReadonlyMap<string, Person> {
  let shape = 0;
  return new Map(people.map((p) => [p.id, p.id === you ? { name: "You", shape: 0 } : { name: p.name, shape: ++shape, is: "here" }]));
}
const SOMEONE: Person = { name: "Someone", shape: 1, is: "here" };

/** Why there's no telling when something lands, or that it's about to. */
const later = (w: Waiting) => (w.loading.length ? "once its sound has loaded" : w.needs.length ? "after what it needs" : w.held ? "any moment" : "when it can");

/** What's waiting, counted in bars from the one the song is in: `beat` in it, and `running` in all. */
export function comingOf(waiting: readonly Waiting[], who: ReadonlyMap<string, Person>, music: Pick<Music, "time">, beat: number, running: number): Change[] {
  const here = barAt(music, beat);
  return waiting.map((w) => {
    const change = { id: String(w.number), who: who.get(w.who) ?? SOMEONE, text: w.title, ...(w.tracks.length === 1 && { track: w.tracks[0] }) };
    if (!w.lands || w.held) return { ...change, bar: 0, when: later(w) };
    return { ...change, bar: Math.max(0, barAt(music, beat + Math.max(0, w.lands.running - running)) - here) };
  });
}

/** In the middle of a sentence. */
const by = (p: Person) => (p.shape === 0 ? "you" : p.name);

export function happenedOf(all: Known["happened"], who: ReadonlyMap<string, Person>, refused: ReadonlyMap<string, string>): Event[] {
  return all.map(({ change: c, undone, together }) => ({
    id: String(c.edit), who: who.get(c.who) ?? SOMEONE, text: together ?? c.called ?? c.title, when: `bar ${c.bar}`, edit: true,
    ...(undone && { undone: by(who.get(undone.who) ?? SOMEONE) }), ...(refused.has(`undo ${c.edit}`) && { refused: refused.get(`undo ${c.edit}`) }),
  }));
}

/** All of it. */
export function songOf(known: Known, coming: Change[], refused: ReadonlyMap<string, string>, who: ReadonlyMap<string, Person>): Song {
  return {
    ...(known.music ?? NO_MUSIC), people: [...who.values()], players: [], happened: happenedOf(known.happened, who, refused),
    coming: coming.map((c) => (refused.has(`cancel ${c.id}`) ? { ...c, refused: refused.get(`cancel ${c.id}`) } : c)),
  };
}
