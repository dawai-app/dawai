// Connecting an agent: the button after the names, and the steps it opens.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, CopyBox, Heading, PanelUnder } from "../look/index.ts";
import type { Act, Connection, Song, Trouble } from "./model.ts";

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
  const short = agents || !room, { nobody, copied, forget } = useNobody(people);
  return (
    <span ref={at} className="connect">
      <Button label={short ? WORDS : undefined} title={short ? WORDS : undefined} onPress={() => onOpen(!open)}>{short ? "+" : WORDS}</Button>
      <span className="button words" aria-hidden>{WORDS}</span>
      {open && button && <PanelUnder under={button} label={agents ? "Connect another agent" : WORDS} onClose={() => onOpen(false)}><Steps act={act} agents={agents} trouble={trouble} nobody={nobody} onCopied={copied} onNewKey={forget} onClose={() => onOpen(false)} /></PanelUnder>}
    </span>
  );
}

/** Whether no agent has come for a minute since something was copied. It's here and not in the steps, because a person may close
 *  those while they're in the other app. Once it says so, only somebody who comes ends it, or a new key. One that was here already
 *  comes by calling: nobody can tell which of them the copy was for. With an old key it can't have been that one. */
function useNobody(people: Song["people"]) {
  const [before, setBefore] = useState<ReadonlySet<string>>(), [copies, setCopies] = useState(0), [nobody, setNobody] = useState(false);
  const came = !!before && people.some((p) => !p.oldKey && p.shape !== 0 && (!before.has(p.name) || p.is === "working"));
  useEffect(() => { if (came) { setBefore(undefined); setNobody(false); } }, [came]);
  useEffect(() => {
    if (!before) return;
    const wait = setTimeout(() => setNobody(true), PATIENCE);
    return () => clearTimeout(wait);
  }, [before, copies]);
  return {
    nobody: nobody && !came,
    copied: () => { setBefore((was) => was ?? new Set(people.filter((p) => !p.oldKey).map((p) => p.name))); setCopies((n) => n + 1); },
    forget: () => { setBefore(undefined); setNobody(false); },
  };
}

/** In the Agents panel, for as long as no agent is shown as here. */
export const ConnectAgent = ({ onConnect }: { onConnect: () => void }) => (
  <section><p className="none">No agent has used dawai lately.</p><Button onPress={onConnect}>{WORDS}</Button></section>
);

type Got = Connection | { wrong: string } | undefined;
/** What's shown in place of the steps: the question before a new key, why there's none, or what to do now that there is. */
type Making = "asks" | "made" | { wrong: string };

function Steps({ act, agents, trouble, nobody, onCopied, onNewKey, onClose }: { act: Act; agents: boolean; trouble?: Trouble; nobody: boolean; onCopied: () => void; onNewKey: () => void; onClose: () => void }) {
  const [got, set] = useState<Got | "asking">("asking"), [making, make] = useState<Making>(), [busy, setBusy] = useState(false), [lost, setLost] = useState(0);
  // Asked for only now, and forgotten when this closes: the key is in it.
  useEffect(() => {
    if (trouble) return;
    let here = true, again = 0;
    // A break that's too short to be called one can still lose the answer, so then it's asked for again.
    const ask = () => void act.connect!().then((what) => { if (!here) return; set(what); if (!what) again = window.setTimeout(ask, 500); });
    ask();
    return () => { here = false; clearTimeout(again); };
  }, [trouble, lost]);
  const box = useRef<HTMLDivElement>(null), shown = useRef(making);
  // The button that was pressed is gone, so the keyboard goes to what's there now, from its top.
  useEffect(() => {
    if (shown.current === making) return;
    shown.current = making;
    box.current!.scrollTop = 0;
    box.current!.focus();
  }, [making]);
  const newKey = () => {
    setBusy(true);
    void act.newKey!().then((what) => {
      setBusy(false);
      if (what && "wrong" in what) return make(what);
      if (what) { onNewKey(); set(what); return make("made"); }
      // Nobody can say whether it was made. The steps can: they have the key there is now, and the day it was made.
      make(undefined);
      setLost((n) => n + 1);
    });
  };
  const at = got && got !== "asking" && "address" in got ? got : undefined;
  const body = () => {
    if (got && got !== "asking" && "wrong" in got && !trouble) return <p>{got.wrong}</p>;
    if (trouble || !got) return <p>This needs the part of dawai that plays, and it isn’t answering. The steps will be here once it’s back.</p>;
    if (!at) return null;
    const waits = busy ? "The new key is being made." : undefined;
    if (making === "asks") return (<>
      <p>Every agent loses touch with dawai until you connect it again. What they have waiting or running carries on. “Stop agents” ends that.</p>
      <p className="dim">Do this if someone else may have your key.</p>
      <div className="buttons"><Button kind="main" cannot={waits} onPress={() => make(undefined)}>Keep this key</Button><Button cannot={waits} onPress={newKey}>{MAKE}</Button></div>
    </>);
    if (making && making !== "made") return (<>
      <p>{making.wrong}</p>
      <div className="buttons"><Button cannot={waits} onPress={newKey}>Try again</Button><Button kind="quiet" onPress={onClose}>Close</Button></div>
    </>);
    const none = <p role="status">{nobody && "Nobody yet. Start the agent’s app again, then ask it for something in dawai. An app that connects from the internet can’t reach dawai: it only listens on this Mac."}</p>;
    if (making === "made") return (<>
      {none}
      <div className="ways">
        <p>Agents you connected before can’t use dawai until their app has the new address. An app may only say “Failed to connect”.</p>
        <p>In each app, do this, then start the app again:</p>
        <Ways at={at} other="replace dawai’s old address with this" onCopied={onCopied} />
        <p>Tell each agent its old name, such as “you’re Moss in dawai”.</p>
      </div>
    </>);
    const again = replaced(at);
    return (<>
      {none}
      {at.isNew && <p>The old key was damaged, so there’s a new one. Do step 1 again in each app you connected before, then start that app again.</p>}
      {at.made !== undefined && <p>You made a new key {dayOf(at.made)}. An app you connected before that needs step 1 again.</p>}
      <ol>
        <li>
          <p>Keep dawai open, and tell the agent’s app where it is.{!again && " Once is enough."}</p>
          <Ways at={at} other={again ? "add this as an MCP server, or replace dawai’s old address with it" : "add this as an MCP server"} onCopied={onCopied} />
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
      <p>Agents see what you’ve selected.</p>
      {act.newKey && <div className="buttons"><Button small onPress={() => make("asks")}>{MAKE}</Button></div>}
    </>);
  };
  const heading = !at || trouble || !making ? (agents ? "Connect another agent" : WORDS) : making === "asks" ? "Make a new key?" : making === "made" ? "You have a new key" : "The key hasn’t changed";
  return <div ref={box} className="steps" tabIndex={-1} data-read><Heading>{heading}</Heading>{body()}</div>;
}

const MAKE = "Make a new key";
/** The key isn't the first there was, so an app may still have an old address. */
const replaced = ({ isNew, made }: Connection) => !!isNew || made !== undefined;

/** Both ways to tell an app where dawai is, with the key as dots. */
function Ways({ at, other, onCopied }: { at: Connection; other: string; onCopied: () => void }) {
  const hidden = dotted(at);
  return (<>
    <p><b>Claude Code:</b> run this in Terminal</p>
    <CopyBox label="The command for Claude Code" text={command(hidden, replaced(at))} copies={command(at.address, replaced(at))} onCopied={onCopied} />
    <p><b>Any other app:</b> {other}</p>
    <CopyBox label="The address for any other app" text={hidden} copies={at.address} onCopied={onCopied} />
    <p>Your private key is in both, and Terminal shows it too. Don’t share them, or a picture of them.</p>
  </>);
}

/** "today" or "on 23 December", with the year if it's another one. */
function dayOf(at: number, now = new Date()) {
  const day = new Date(at);
  if (day.toDateString() === now.toDateString()) return "today";
  return `on ${day.getDate()} ${day.toLocaleDateString("en-GB", { month: "long" })}${day.getFullYear() === now.getFullYear() ? "" : ` ${day.getFullYear()}`}`;
}

/** Claude Code refuses a name it has already, so with a new key the old one goes first. If there was none, it's still added. */
const command = (address: string, isNew?: boolean) => `${isNew ? "claude mcp remove --scope user dawai; " : ""}claude mcp add --scope user --transport http dawai ${address}`;
/** Puts the instructions where Claude Code looks for them. The key isn't in it: they're for anyone on this Mac. */
const saves = (address: string) => `mkdir -p ~/.claude/skills/dawai && curl -sf ${new URL("/SKILL.md", address).href} -o ~/.claude/skills/dawai/SKILL.md`;
/** The address with the key as dots. If the key isn't in it, nobody knows what to hide, so all of it is. */
export const dotted = ({ address, key }: { address: string; key: string }) => (key && address.includes(key) ? address.replaceAll(key, "••••••••") : "••••••••");
