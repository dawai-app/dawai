// The name that goes with your songs, in the panel "You" opens in the top bar.
import { useId, useRef, useState, type KeyboardEvent } from "react";
import { Field, off as switchedOff } from "../look/index.ts";

/** It's saved on Return and on leaving the field. Without `save`, dawai can't change it, and it's only shown. `save` gives back
 *  the words to show under the field if it wasn't changed. */
export function YourName({ name, off, save }: { name: string; off: boolean; save?: (name: string) => Promise<string | void> | void }) {
  const [typed, setTyped] = useState<string>(), [problem, setProblem] = useState<string>(), sending = useRef<string>(undefined), under = useId();
  if (!save) return <span className="your-name">{name}</span>;
  const type = (to?: string) => { setTyped(to); setProblem(undefined); };
  const send = (leaving?: boolean) => {
    if (typed === undefined) return;
    const to = typed.trim();
    if (!to) {
      if (leaving) setTyped(undefined); // the old name comes back
      return setProblem("Type a name.");
    }
    if (to === name) return type(undefined);
    if (sending.current === to) return; // Return, and then leaving before the answer
    sending.current = to;
    setProblem(undefined);
    void Promise.resolve(save(to)).then((wrong) => {
      sending.current = undefined;
      // What was typed since stays.
      if (wrong) setProblem(wrong);
      else setTyped((now) => (now === typed ? undefined : now));
    });
  };
  const back = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || (typed === undefined && !problem)) return;
    e.preventDefault(); // the panel stays
    e.stopPropagation();
    type(undefined);
  };
  return (
    <div className="your-name" {...switchedOff(off)} onKeyDown={back} onBlur={() => send(true)}>
      <Field label="Your name" value={typed ?? name} maxLength={80} describedBy={under} problem={problem} onChange={type} onEnter={() => send()} />
      <p id={under} className="dim">Others see it in songs you send. A song gets a new name when you open it.</p>
    </div>
  );
}
