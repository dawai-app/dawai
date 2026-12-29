// What agents and players do: what waits, what has happened, who’s here.
import type { On, Person } from "../../look/index.ts";

/** `oldKey`: it can't reach dawai since the person made a new key. */
export interface Here extends Person { oldKey?: boolean }

/** About to land, counted in bars from now. `long`: it takes that many, such as a ramp, and with `bar` 0 or less it's running.
 *  `when`: instead of the bar, when nobody can say which, or when the song doesn't get there. `waits`: what it waits for, after
 *  "Waits for". `loading`: that's a recording, so it can't land before it's loaded. `refused`: why it couldn't be cancelled.
 *  `needs`: the other waiting changes that are the reason, by their ids. `undone`: who undid it already ("you" or a name); it's
 *  still here because it may be heard until its undo lands. `undo`: it's such an undo, while what it undoes still waits. `cue`: it changes what's played and not the song, such as a launch, a
 *  stop or a jump. A fade is one too, and has `long`. */
export interface Change { id: string; who: Person; text: string; track?: string; bar: number; long?: number; when?: string; about?: readonly string[]; on?: On; waits?: string; loading?: boolean; refused?: string; needs?: string[]; undone?: string; undo?: boolean; cue?: boolean }

/** Whether it has a mark in a lane and in the next bars. Neither a change that's undone nor its undo has, while both wait. */
export const marked = (c: Change) => !c.undone && !c.undo;

/** Where it goes along the next bars. One that waits for a recording is at the next bar line until that has loaded. */
export const landsAt = (c: Change) => (c.loading ? 1 : c.bar);

/** `keep`: it was a "Keep what I'm hearing" that can still be changed, and this many bars were kept. `newest`: they were the newest, chosen instead of the usual ones. `date`: when it was done, in
 *  milliseconds since 1970. */
export interface Event { id: string; who: Person; text: string; when: string; edit: boolean; date?: number; undone?: string; refused?: string; ways?: Way[]; keep?: number; newest?: true;
  on?: On; lines?: string[]; show?: InSong } // `ways`: what's in the way of the undo that was refused. `lines`: what it did, when the row is opened. `show`: where that is

/** History beyond what came with the song, from a dawai that has older lines. `choices`: who the menu has, you first. `who`:
 *  the one picked, by id. `theirs`: the lines shown in place of everyone's, which are `of` that one; until the picked one's have
 *  come they're still those from before. `more`: there are older ones than are shown. `loading`: the first page of who's picked,
 *  or an older one. `full`: no more are shown than these. `came`: one more for each page and each pick. */
export interface Paged { choices: { id: string; name: string; you?: true }[]; who?: string; of?: { id: string; name: string; you?: true }; theirs?: Event[]; more: boolean; loading?: "first" | "older"; failed?: true; full?: true; came?: { n: number; count: number; older?: true } }

/** Where to see what's in the way of an undo: a line of What's happened, by its id, or something in the song. `text`: what it
 *  is and who did it, such as "Bass Cutoff, by Pico". */
export interface Way { text: string; line?: string; at?: InSong }

/** A track in Song, or a clip on it. */
export interface InSong { track: string; clip?: string }

/** `note`: a second line, on why it isn't heard or has stopped. `failed`: it's red. `gone`: it's still heard, but no longer in
 *  the song. `onClip`: it runs on a clip, so what it plays there can be kept as notes. */
export interface Player { id: string; who: Person; text: string; when: string; running: boolean; note?: string; unheard?: string; still?: { text: string; names?: string; again?: true }; failed?: true; gone?: true; onClip?: true }

/** Where agents connect, the part of that to hide, and what an agent should read first. `isNew`: the old key was damaged.
 *  `made`: when the person last made a new one, in milliseconds since 1970. */
export interface Connection { address: string; key: string; isNew?: boolean; made?: number; instructions?: string }
