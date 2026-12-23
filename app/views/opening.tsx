// The window without a song in it: one is opening, or couldn't be.
import { Blank, Progress, type Action } from "../look/index.ts";
import "./views.css";

/** Most songs open at once, so this shows only after half a second. `done`: 0 to 1, when it's known. */
export function Opening({ name, done, text }: { name: string; done?: number; text?: string }) {
  return <main className="no-song"><Blank title={`Opening ${name}`}><Progress name="Loading samples" done={done} text={text} /></Blank></main>;
}

/** `why`: what's wrong, in words, and that the song itself hasn't been touched. */
export function CouldNotOpen({ name, why, actions }: { name: string; why: string; actions: Action[] }) {
  return <main className="no-song"><Blank failed title={`${name} can’t be opened`} action={actions}>{why}</Blank></main>;
}
