// Connecting an agent: the button after the names, and the steps it opens.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, CopyBox, Heading, PanelUnder } from "../look/index.ts";
import type { Act, Song, Trouble } from "./model.ts";

const WORDS = "Connect an agent", LEAST = 76; // pixels: what the names keep, which is room for "You"
const PATIENCE = 60_000; // from the last Copy until it says that nobody has come

/** `agents`: one is here already, so the button is only a "+". It's that too when the top bar has no room for the words.
 *  It stays the same button, so what's open under it stays open. */
export function Connect({ act, people, agents, trouble, open, onOpen }: { act: Act; people: Song["people"]; agents: boolean; trouble?: Trouble; open: boolean; onOpen: (open: boolean) => void }) {
  const at = useRef<HTMLSpanElement>(null), [room, setRoom] = useState(true), [button, setButton] = useState<HTMLButtonElement | null>(null);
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
  const short = agents || !room, { nobody, copied } = useNobody(people);
  return (
    <span ref={at} className="connect">
      <Button label={short ? WORDS : undefined} title={short ? WORDS : undefined} onPress={() => onOpen(!open)}>{short ? "+" : WORDS}</Button>
      <span className="button words" aria-hidden>{WORDS}</span>
      {open && button && <PanelUnder under={button} label={agents ? "Connect another agent" : WORDS} onClose={() => onOpen(false)}><Steps act={act} agents={agents} trouble={trouble} nobody={nobody} onCopied={copied} /></PanelUnder>}
    </span>
  );
}

/** Whether nobody new has come for a minute since something was copied. It's here and not in the steps, because a person may
 *  close those while they're in the other app. Once it says so, only somebody who comes ends it. */
function useNobody(people: Song["people"]) {
  const [before, setBefore] = useState<ReadonlySet<string>>(), [copies, setCopies] = useState(0), [nobody, setNobody] = useState(false);
  const came = !!before && people.some((p) => !before.has(p.name));
  useEffect(() => { if (came) { setBefore(undefined); setNobody(false); } }, [came]);
  useEffect(() => {
    if (!before) return;
    const wait = setTimeout(() => setNobody(true), PATIENCE);
    return () => clearTimeout(wait);
  }, [before, copies]);
  return { nobody: nobody && !came, copied: () => { setBefore((was) => was ?? new Set(people.map((p) => p.name))); setCopies((n) => n + 1); } };
}

/** In the Agents panel, for as long as no agent is shown as here. */
export const ConnectAgent = ({ onConnect }: { onConnect: () => void }) => (
  <section><p className="none">No agent has used dawai lately.</p><Button onPress={onConnect}>{WORDS}</Button></section>
);

function Steps({ act, agents, trouble, nobody, onCopied }: { act: Act; agents: boolean; trouble?: Trouble; nobody: boolean; onCopied: () => void }) {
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
            <CopyBox label="The command for Claude Code" text={command(hidden, at.isNew)} copies={command(at.address, at.isNew)} onCopied={onCopied} />
            <p><b>Any other app:</b> add this as an MCP server{at.isNew && ", or replace dawai’s old address with it"}</p>
            <CopyBox label="The address for any other app" text={hidden} copies={at.address} onCopied={onCopied} />
            <p>Your private key is in both, and Terminal shows it too. Don’t share them, or a picture of them.</p>
          </li>
          {at.instructions && <li>
            <p>Give the agent dawai’s instructions. It works without them, but better with them.</p>
            <p><b>Claude Code:</b> run this in Terminal. Do it again after dawai is updated</p>
            <CopyBox label="The command that gives Claude Code the instructions" text={saves(at.address)} onCopied={onCopied} />
            <p><b>Any other app:</b> paste them into your first message, or into its own instructions</p>
            <CopyBox label="The instructions for any other app" text="dawai’s instructions" copies={at.instructions} onCopied={onCopied} />
          </li>}
          <li>
            <p>Ask the agent for something, such as “make the bass line in dawai busier”.</p>
            <p>It shows up here the first time it uses dawai. If its app was already open, start it again.</p>
          </li>
        </ol>
        <p role="status">{nobody && "Nobody yet. Start the agent’s app again, then ask it for something in dawai. An app that connects from the internet can’t reach dawai: it only listens on this Mac."}</p>
      </>)}
    </div>
  );
}

/** Claude Code refuses a name it has already, so with a new key the old one goes first. If there was none, it's still added. */
const command = (address: string, isNew?: boolean) => `${isNew ? "claude mcp remove --scope user dawai; " : ""}claude mcp add --scope user --transport http dawai ${address}`;
/** Puts the instructions where Claude Code looks for them. The key isn't in it: they're for anyone on this Mac. */
const saves = (address: string) => `mkdir -p ~/.claude/skills/dawai && curl -sf ${new URL("/SKILL.md", address).href} -o ~/.claude/skills/dawai/SKILL.md`;
/** The address with the key as dots. If the key isn't in it, nobody knows what to hide, so all of it is. */
export const dotted = ({ address, key }: { address: string; key: string }) => (key && address.includes(key) ? address.replaceAll(key, "••••••••") : "••••••••");
