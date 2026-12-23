// Connecting an agent: the button after the names, and the steps it opens.
import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { Button, CopyBox, Heading, PanelUnder } from "../look/index.ts";
import type { Act, Trouble } from "./model.ts";

const WORDS = "Connect an agent", LEAST = 76; // pixels: what the names keep, which is room for "You"

/** `agents`: one is here already, so the button is only a "+". It's that too when the top bar has no room for the words.
 *  It stays the same button, so what's open under it stays open. */
export function Connect({ act, agents, trouble, open, onOpen }: { act: Act; agents: boolean; trouble?: Trouble; open: boolean; onOpen: (open: boolean) => void }) {
  const at = useRef<HTMLSpanElement>(null), [room, setRoom] = useState(true), [button, setButton] = useState<HTMLButtonElement | null>(null);
  const was = useRef(false), before = (e: PointerEvent) => { was.current = open && button!.contains(e.target as Node); }; // a pointer closes the panel as it goes down, so by the press the button wouldn't know that it was open
  const press = () => { const close = open || was.current; was.current = false; onOpen(!close); };
  useLayoutEffect(() => {
    const e = at.current!, names = e.previousElementSibling as HTMLElement, words = e.querySelector<HTMLElement>(".words")!;
    setButton(e.querySelector("button"));
    // The names take what the button leaves, so together they're as wide whatever it says.
    const measure = () => setRoom(names.clientWidth + e.offsetWidth >= words.offsetWidth + LEAST);
    measure();
    const watch = new ResizeObserver(measure);
    [names, e, words].forEach((x) => watch.observe(x));
    return () => watch.disconnect();
  }, []);
  const short = agents || !room;
  return (
    <span ref={at} className="connect" onPointerDownCapture={before} onKeyDownCapture={() => { was.current = false; }}>
      <Button label={short ? WORDS : undefined} title={short ? WORDS : undefined} onPress={press}>{short ? "+" : WORDS}</Button>
      <span className="button words" aria-hidden>{WORDS}</span>
      {open && button && <PanelUnder under={button} label={agents ? "Connect another agent" : WORDS} onClose={() => onOpen(false)}><Steps act={act} agents={agents} trouble={trouble} /></PanelUnder>}
    </span>
  );
}

/** In the Agents panel, for as long as no agent has come. */
export const ConnectAgent = ({ onConnect }: { onConnect: () => void }) => (
  <section><p className="none">No agent has used dawai since you opened it.</p><Button onPress={onConnect}>{WORDS}</Button></section>
);

function Steps({ act, agents, trouble }: { act: Act; agents: boolean; trouble?: Trouble }) {
  const [got, set] = useState<Awaited<ReturnType<NonNullable<Act["connect"]>>> | "asking">("asking");
  // Asked for only now, and forgotten when this closes: the key is in it.
  useEffect(() => {
    if (trouble) return;
    let here = true, again = 0;
    // A break that's too short to be called one can still lose the answer, so then it's asked for again.
    const ask = () => void act.connect!().then((what) => { if (!here) return; set(what); if (!what) again = window.setTimeout(ask, 500); });
    ask();
    return () => { here = false; clearTimeout(again); };
  }, [trouble]);
  const at = got && got !== "asking" && "address" in got ? got : undefined, hidden = at && dotted(at);
  return (
    <div className="steps" tabIndex={-1} data-read>
      <Heading>{agents ? "Connect another agent" : WORDS}</Heading>
      {got && got !== "asking" && "wrong" in got && !trouble ? <p>{got.wrong}</p> : trouble || !got ? <p>This needs the part of dawai that plays, and it isn’t answering. The steps will be here once it’s back.</p> : at && hidden && (<>
        {at.isNew && <p>The old key was damaged, so there’s a new one. Do step 1 again in each app you connected before, then start that app again.</p>}
        <ol>
          <li>
            <p>Keep dawai open, and tell the agent’s app where it is.{!at.isNew && " Once is enough."}</p>
            <p><b>Claude Code:</b> run this in Terminal</p>
            <CopyBox label="The command for Claude Code" text={command(hidden, at.isNew)} copies={command(at.address, at.isNew)} />
            <p><b>Any other app:</b> add this as an MCP server{at.isNew && ", or replace dawai’s old address with it"}</p>
            <CopyBox label="The address for any other app" text={hidden} copies={at.address} />
            <p>Your private key is in both. Don’t share them.</p>
          </li>
          <li>
            <p>Ask the agent for something, such as “make the bass line in dawai busier”.</p>
            <p>It shows up here the first time it uses dawai. If its app was already open, start it again.</p>
          </li>
        </ol>
      </>)}
    </div>
  );
}

/** Claude Code refuses a name it has already, so with a new key the old one goes first. If there was none, it's still added. */
const command = (address: string, isNew?: boolean) => `${isNew ? "claude mcp remove --scope user dawai; " : ""}claude mcp add --scope user --transport http dawai ${address}`;
/** The address with the key as dots. If the key isn't in it, nobody knows what to hide, so all of it is. */
export const dotted = ({ address, key }: { address: string; key: string }) => (key && address.includes(key) ? address.replaceAll(key, "••••••••") : "••••••••");
