// The window without a song in it: one is opening, or couldn't be.
import { Blank, CopyBox, Popover, Progress, type Action } from "../look/index.ts";
import "./views.css";

/** Most songs open at once, so this shows only after half a second. `done`: 0 to 1, when it's known. */
export function Opening({ name, done, text }: { name: string; done?: number; text?: string }) {
  return <main className="no-song"><Blank title={`Opening ${name}`}><Progress name="Loading samples" done={done} text={text} /></Blank></main>;
}

/** dawai hasn't sent a song yet. That takes less than a blink, so at first there's nothing to see. `slow`: dawai is there, and `away`: it
 *  isn't, so something is wrong. `quit`: how, in this window. */
export const Reaching = ({ now, quit }: { now: "opening" | "slow" | "away"; quit?: string }) => (
  <main className="no-song">
    {now === "opening" && <Blank key={now} aloud title="Opening your song…" />}
    {now === "slow" && <Blank key={now} aloud title="dawai is taking longer than usual">This window keeps trying.</Blank>}
    {now === "away" && <Blank key={now} aloud title="Can’t reach dawai">This window keeps trying. If it stays like this, quit dawai and open it again. {quit}</Blank>}
  </main>
);

/** dawai ended before it had a song. `first`: it was only the song that was open last, so it can begin with First song. `exactly`:
 *  what's wrong, for whoever repairs it. */
export const CouldNotStart = ({ why, exactly, first, again }: { why: string; exactly?: string; first?: () => void; again?: () => void }) => (
  <main className="no-song">
    <Blank failed title={first ? "The last song couldn’t be opened" : "dawai couldn’t start"}
      action={[...(first ? [{ name: why.includes("“First song”") ? "Open a new First song" : "Open First song", main: true, onPress: first }] : []), ...(again ? [{ name: "Try again", main: !first, onPress: again }] : [])]}
      more={exactly && <Popover button="Show what’s wrong" label="What’s wrong"><CopyBox label="What’s wrong, exactly" text={exactly} /></Popover>}>{why}</Blank>
  </main>
);

/** It stopped by itself before this window had its song. */
export const Stopped = ({ again }: { again?: () => void }) => (
  <main className="no-song"><Blank failed title="dawai has stopped" action={again && { name: "Start dawai again", main: true, onPress: again }}>Something went wrong.</Blank></main>
);

/** `why`: what's wrong, in words, and that the song itself hasn't been touched. */
export function CouldNotOpen({ name, why, actions }: { name: string; why: string; actions: Action[] }) {
  return <main className="no-song"><Blank failed title={`${name} can’t be opened`} action={actions}>{why}</Blank></main>;
}
