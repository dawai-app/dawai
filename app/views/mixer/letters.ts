// The letter of each track that something is sent to: A, B, C… in the order of the tracks.
import type { Song } from "../model.ts";

/** A to Z, then AA, AB… */
const letter = (i: number): string => (i < 26 ? "" : letter(Math.floor(i / 26) - 1)) + String.fromCharCode(65 + (i % 26));

export const lettersOf = ({ tracks }: Pick<Song, "tracks">): ReadonlyMap<string, string> =>
  new Map(tracks.filter((t) => tracks.some((o) => o.goes?.some((g) => g.send && g.to === t.id))).map((t, i) => [t.id, letter(i)]));
