// Mock-up: what a change of tempo or signature from the ruler says when it leaves clips off the bar lines. The panel itself is
// built: views/times.tsx.
import { useState } from "react";
import { Notice } from "../../look/index.ts";
import { barAt, clips, barsUntil, setTimes, times, type Times as All } from "./song.ts";

const offBar = () => { const bars = barsUntil(2000); return clips.filter((c) => Math.abs(barAt(bars, c.at).at - c.at) > 0.001).length; };

let tell: (said?: { text: string; was: All }) => void = () => {};
/** One change of tempo or signature, from the panel or the ruler. It says so when it leaves clips off the bar lines. */
export function changeTimes(next: Partial<All>) {
  const was = times(), before = offBar();
  setTimes(next);
  const more = offBar() - before;
  tell(more > 0 ? { text: `${more === 1 ? "1 clip no longer starts" : `${more} clips no longer start`} on a bar line.`, was } : undefined);
}

export function TimesSaid() {
  const [said, say] = useState<{ text: string; was: All }>();
  tell = say;
  return said && <div className="times-said"><Notice actions={[{ name: "Undo", onPress: () => { setTimes(said.was); say(undefined); } }]}>{said.text}</Notice></div>;
}
