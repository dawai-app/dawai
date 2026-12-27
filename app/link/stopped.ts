// What's said once "Stop agents" has been answered, and why it didn't happen. plan/look.md has the words.
import { barAt } from "../views/bars.ts";
import { inWords } from "../views/loop.ts";
import type { Known } from "./dawai.ts";
import type { Stopped, Waiting } from "./messages.ts";
import { later } from "./now.ts";
import { signs } from "./units.ts";

const some = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
const listed = (all: string[]) => (all.length > 1 ? `${all.slice(0, -1).join(", ")} and ${all.at(-1)}` : all.join(""));

/** When an edit that stays will be heard. */
export function moment(w: Waiting, music: Known["music"]): string {
  if (w.not_while_looping) return `${w.asked}, not while looping`;
  return w.lands && !w.held && music ? `at bar ${barAt(music, w.lands.at)}` : later(w);
}

/** `known`: what dawai had said when it answered, which is what there is after the stop. */
export function stoppedSays(stopped: Stopped, { waiting, people, playback, loop, music }: Pick<Known, "waiting" | "people" | "playback" | "loop" | "music">): string {
  const { players, ramps, cancelled, song } = stopped, said: string[] = [];
  // One that isn't in the list is never heard, so there's nothing to name.
  const stays = waiting.filter((w) => stopped.stays.includes(w.number));
  const ended = [...(players ? [some(players, "player")] : []), ...(ramps ? [some(ramps, "fade")] : [])];
  const did = [...(ended.length ? [`stopped ${ended.join(" and ")}`] : []), ...(cancelled ? [`cancelled ${some(cancelled, "change")}`] : [])].join(ended.length > 1 ? ", and " : " and ");
  if (did) said.push(`${did[0]!.toUpperCase()}${did.slice(1)}.`);
  if (song) said.push(`Stopped the song${did ? " too" : ""}. It was playing with the sound off.`);
  if (!did && !song && !stays.length) return "Agents had nothing running.";
  // Only an agent's loop is named: a person knows their own.
  const now = loop?.now, loopedBy = now && (now.switched_by ?? now.by);
  const bars = now?.on && music && people.some((p) => p.id === loopedBy && !p.person) ? inWords(music, now) : undefined;
  const plays = playback.playing && !song;
  if (bars && plays) said.push(`Clips keep playing, and ${bars} ${bars.startsWith("bars") ? "keep" : "keeps"} looping.`);
  else if (bars) said.push(`${bars[0]!.toUpperCase()}${bars.slice(1)} still ${bars.startsWith("bars") ? "loop" : "loops"}.`);
  else if (plays) said.push("Clips keep playing.");
  if (stays.length) {
    const one = stays.length === 1;
    said.push(`${some(stays.length, "change")} ${one ? "stays" : "stay"}, because something of yours needs ${one ? "it" : "them"}: ${listed(stays.map((w) => `“${signs(w.title)}” ${moment(w, music)}`))}.`);
  }
  return said.join(" ");
}
