// Every state of the working-with-agents screens, made with the shared controls.
import { useEffect, useRef, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { Button, CopyBox, Field, Heading, List, Menu, Notice, PastLine, Rename, Row, Who, type Person } from "../../look/index.ts";
import "./draft.css";

const nothing = () => {};
const you: Person = { name: "You", shape: 0 }, moss: Person = { name: "Moss", shape: 1 }, pico: Person = { name: "Pico", shape: 2 };
const undo = (what: string, name = "Undo") => [{ name, label: `${name}: ${what}`, onPress: nothing }];

const State = ({ name, says, children }: { name: string; says?: ReactNode; children: ReactNode }) => <div className="state"><p className="dim"><b>{name}</b>{says}</p>{children}</div>;
const Panel = ({ children }: { children: ReactNode }) => <div className="panel-of">{children}</div>;
const Pop = ({ children }: { children: ReactNode }) => <div className="popover pop-of">{children}</div>;

/** What `Who` needs: a form that can be pressed. */
const Name = ({ who }: { who: Person }) => <Button kind="quiet" label={`${who.name}, ${{ working: "working now", here: "here", quiet: "quiet" }[who.is ?? "here"]}`}><Who who={who} /></Button>;
const Bar = ({ people, more, first }: { people: Person[]; more?: number; first?: boolean }) => (
  <div className="bar-of">
    <span className="people">{people.map((p) => <Name key={p.name} who={p} />)}{more && <Button kind="quiet" label={`${more} more people and agents`}>{more} more</Button>}</span>
    {first ? <Button>Connect an agent</Button> : <Button label="Connect an agent">+</Button>}
    <Button>Stop agents</Button><Button>Keep what I’m hearing</Button>
  </div>
);

/** Opens its first row, as Enter would. */
function Opened({ children }: { children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { const row = ref.current?.querySelector<HTMLElement>("li"); if (row && !row.classList.contains("opened")) row.click(); }, []);
  return <div ref={ref}>{children}</div>;
}

const Log = ({ who = "Everyone", alone, fresh, empty, children }: { who?: string; alone?: boolean; fresh?: number; empty?: string; children?: ReactNode }) => (
  <section>
    <Heading action={<span className="buttons">{fresh && <Button small label={`Show ${fresh} new changes`}>{fresh} new</Button>}{!alone && <Menu label="Whose changes" options={["Everyone", "You", "Moss", "Pico"]} value={who} onChoose={nothing} />}</span>}>What’s happened</Heading>
    <List label="What’s happened" empty={empty}>{children}</List>
  </section>
);

/** What `Refusal` needs: a line and a button for each cause. */
const Several = () => (
  <div className="refusal several" role="alert">
    <p>Not undone. 6 things changed after it.</p>
    {["Bass Cutoff, by Pico at 12:43", "Bass Drive, by you at 12:44", "Bass level, by Pico at 12:46"].map((t) => <div key={t} className="cause"><span>{t}</span><Button small label={`Show ${t}`}>Show it</Button></div>)}
    <p className="dim">and 3 more</p>
    <div className="buttons"><Button small kind="quiet">Close</Button></div>
  </div>
);

const answer = <Row key="a" who={moss} what="made the bass answer the kick" when="bars 17–32" actions={undo("made the bass answer the kick")} />;
const offbeat = <Row key="b" who={pico} what="wrote “Offbeat” for Hats" when="Clips" actions={undo("wrote “Offbeat” for Hats")} />;
const cutoff = <Row key="c" who={you} what="changed Bass Cutoff from 900 Hz to 400 Hz" actions={undo("changed Bass Cutoff")} />;
const dust = <Row key="d" who={moss} what="built Dust from your rain recording" actions={undo("built Dust")} />;

const ADDRESS = "http://127.0.0.1:7373/mcp/••••••••", ADD = `claude mcp add --scope user --transport http dawai ${ADDRESS}`;
const SEEN = "Agents see this name, and it’s saved in your songs. In this window you’re always “You”.";
const PRIVATE = "It has your private key in it, shown as dots. Don’t share it: whoever has it can change your songs from this Mac.";
const Command = ({ again }: { again?: boolean }) => <CopyBox label="Command to connect Claude Code" text={again ? `claude mcp remove --scope user dawai; ${ADD}` : ADD} />;

function First() {
  return (
    <>
      <Heading>Connect an agent</Heading>
      <p>1. Keep dawai open. In Terminal, run this once:</p>
      <Command />
      <p className="dim">{PRIVATE}</p>
      <p>2. Start Claude Code and ask for something, such as “make a dark 4 bar groove in dawai”.</p>
      <p className="dim">The agent shows up here the first time it uses dawai. It will know you as Robin.</p>
      <span className="buttons"><Button small>Change your name</Button><Button small>Other apps and the key</Button></span>
    </>
  );
}

function Board() {
  return (
    <main className="board">
      <h1>Working with agents: every state</h1>
      <p className="dim">Epic #6. The everyday panel, its empty lines and “Reconnecting to the sound” are already drawn in app/views.</p>

      <h2>Top bar: who is here</h2>
      <div className="states two">
        <State name="No agent yet" says="A button with words, until the first agent arrives. Needs the owner’s yes."><Bar people={[{ ...you, is: "working" }]} first /></State>
        <State name="Moss is working, Pico is here" says="Filled: a call is running now. Hollow: one in the last ten minutes, or something waiting or running."><Bar people={[{ ...you, is: "working" }, { ...moss, is: "working" }, { ...pico, is: "here" }]} /></State>
        <State name="Pico is quiet" says="Neither of those. After an hour the name leaves the bar. Its lines stay in the log."><Bar people={[{ ...you, is: "working" }, { ...moss, is: "here" }, { ...pico, is: "quiet" }]} /></State>
        <State name="Every agent has left" says="The + stays."><Bar people={[{ ...you, is: "working" }]} /></State>
        <State name="More than fit" says="Working ones come first, four at most. When the bar is tight, names give way before any button."><Bar people={[{ ...you, is: "working" }, { ...moss, is: "working" }, { ...pico, is: "here" }, { name: "Fern", shape: 3, is: "here" }]} more={4} /></State>
      </div>

      <h2>Pressing a name</h2>
      <div className="states">
        <State name="You" says="The name starts as the Mac account’s."><Pop><Who who={{ ...you, is: "working" }} /><p>Agents know you as Robin</p><p className="dim">{SEEN}</p><span className="buttons"><Button small>Show your changes</Button><Button small>Change name</Button></span></Pop></State>
        <State name="Changing your name" says="Enter keeps it, Escape doesn’t. Agents see the new one from their next reply on."><Pop><Who who={{ ...you, is: "working" }} /><p>Your name, as agents see it</p><Rename label="Your name, as agents see it" name="Robin" onDone={nothing} /><p className="dim">{SEEN}</p></Pop></State>
        <State name="Your name is taken" says="Your old name stays until you pick a free one. “You” and “Everyone” are refused too."><Pop><Who who={{ ...you, is: "working" }} /><Field label="Your name, as agents see it" value="Pico" problem="An agent is or was called Pico. You’re still Robin. Pick another name." onChange={nothing} /></Pop></State>
        <State name="“4 more”" says="Pressing one shows the same as pressing its name in the bar."><Pop><Heading>Also here</Heading><List label="Also here">{[["Otter", 4, "here"], ["Juniper", 5, "here"], ["Wren", 6, "here"], ["Sorrel", 7, "quiet"]].map(([name, shape, is]) => <li key={name} data-item tabIndex={-1}><Name who={{ name, shape, is } as Person} /></li>)}</List></Pop></State>
        <State name="Working now" says="One line for each of the seven tools. The rest are in the comment on #6."><Pop><Who who={{ ...moss, is: "working" }} /><p>Measuring the sound</p><p className="dim">1 change waiting. No players running.</p><span className="buttons"><Button small>Show its changes</Button><Button small>Rename</Button></span></Pop></State>
        <State name="Here, with a private try" says="Only that there is one, never what’s in it."><Pop><Who who={{ ...moss, is: "here" }} /><p>Last used dawai 1 minute ago</p><p className="dim">Trying something out that nobody else hears</p><span className="buttons"><Button small>Show its changes</Button><Button small>Rename</Button></span></Pop></State>
        <State name="Quiet"><Pop><Who who={{ ...pico, is: "quiet" }} /><p>Last used dawai 24 minutes ago</p><p className="dim">To bring it back, tell your agent “you’re Pico in dawai”.</p><span className="buttons"><Button small>Show its changes</Button><Button small>Rename</Button></span></Pop></State>
        <State name="It leaves while this is open" says="The words change in place and it stays open. A name being typed is kept."><Pop><Who who={{ ...pico, is: "quiet" }} /><p>Nothing from Pico for an hour, so it’s left the top bar</p><p className="dim">Its changes are still in the log.</p><span className="buttons"><Button small>Show its changes</Button><Button small>Rename</Button></span></Pop></State>
        <State name="Since the key was replaced" says="The shape follows the usual rule. These words go when it calls with the new key."><Pop><Who who={{ ...pico, is: "quiet" }} /><p>Can’t reach dawai since you made a new key</p><p className="dim">Connect it again, then tell it “you’re Pico in dawai”.</p><span className="buttons"><Button small>Connect again</Button><Button small>Rename</Button></span></Pop></State>
        <State name="Renaming" says="Enter keeps it, Escape doesn’t. Old lines show the new name, and the agent can go on using the old one."><Pop><Rename label="Agent’s name" name="Bassist" onDone={nothing} /></Pop></State>
        <State name="A name that’s taken" says="Also names agents had before, and “You” and “Everyone”."><Pop><Field label="Name" value="Pico" problem="Another agent is or was called Pico. Pick another name." onChange={nothing} /></Pop></State>
      </div>

      <h2>Connecting an agent</h2>
      <div className="states">
        <State name="Before the first agent: the panel" says="Its button opens the same steps as the one in the top bar."><Panel><div className="steps"><p>No agent has used dawai yet.</p><span className="buttons"><Button>Connect an agent</Button></span></div><section><Heading>About to land</Heading><List label="About to land" empty="Nothing is waiting to land." /></section><section><Heading>Players</Heading><List label="Players" empty="No players running." /></section><Log alone empty="Changes to the song show up here, and any of them can be undone." /></Panel></State>
        <State name="The steps" says="From either button."><Pop><First /></Pop></State>
        <State name="Another one, from the +" says="Claude Code is set up once for every session, so the command is only for a first time."><Pop><Heading>Connect another agent</Heading><p>Start another Claude Code session and ask for something, such as “add some hats in dawai”.</p><p className="dim">Each session gets its own name. To bring one back, tell it “you’re Moss in dawai”.</p><span className="buttons"><Button small>Set up Claude Code</Button><Button small>Other apps and the key</Button></span></Pop></State>
        <State name="Copied, nobody after a minute" says="Stays until an agent arrives."><Pop><Heading>No agent yet</Heading><p>Agents show up once they use dawai. If Claude Code was already open, start it again. Then ask it to “look at my dawai song”.</p><Command /><span className="buttons"><Button small>Other apps and the key</Button></span></Pop></State>
        <State name="Other apps and the key"><Pop><Heading>Any agent on this Mac that takes an MCP address</Heading><CopyBox label="Address for agents" text={ADDRESS} /><p className="dim">{PRIVATE}</p><p className="dim">Connectors added in the Claude desktop app can’t reach dawai.</p><span className="buttons"><Button small>Make a new key</Button><Button small kind="quiet">Back</Button></span></Pop></State>
        <State name="Before making a new key" says="Asks first. The bright button is the safe one."><Pop><Heading>Make a new key?</Heading><p>Every agent loses touch with dawai until you connect it again. What they have waiting or running carries on.</p><p className="dim">Do this if someone else may have your key.</p><span className="buttons"><Button kind="main">Keep this key</Button><Button>Make a new key</Button></span></Pop></State>
        <State name="After making one" says="The command takes the old address away first: Claude Code refuses to add dawai twice."><Pop><Heading>You have a new key</Heading><p>The old one no longer works. To connect Claude Code again, run this, then start it again:</p><Command again /><p className="dim">Tell each agent its old name, such as “you’re Moss in dawai”. Other apps need the new address.</p><span className="buttons"><Button small>Other apps and the key</Button></span></Pop></State>
        <State name="While the sound is stopped or lost" says="The button stays, and says why it can’t help yet."><Pop><Heading>Connect an agent</Heading><p>This needs the part of dawai that plays, and it isn’t answering. The steps will be here once it’s back.</p></Pop></State>
        <State name="A new key couldn’t be made"><Pop><Heading>The key hasn’t changed</Heading><p>dawai couldn’t save a new one. The old one still works, and nothing has changed for your agents.</p><span className="buttons"><Button small>Try again</Button><Button small kind="quiet">Close</Button></span></Pop></State>
      </div>

      <h2>What’s happened</h2>
      <div className="states">
        <State name="Everyday" says="Drawn already, except the menu, which shows only when more than one person is in the list. A script’s work is one line that grows, with one Undo, placed where its latest change is."><Panel><Log><PastLine key="p" who={you}>launched row 1 at bar 18</PastLine>{answer}{offbeat}<Row who={moss} what="rewriting every part: 6 parts, 14 times" actions={undo("rewriting every part")} />{cutoff}</Log></Panel></State>
        <State name="Undone and cancelled" says="Each stays where it was. A cancelled edit can be redone, a cancelled launch can’t."><Panel><Log><Row past who={moss} what="made the bass answer the kick" when="undone by you" actions={undo("made the bass answer the kick", "Redo")} /><Row past who={moss} what="swapped Bass to “Rolling”" when="cancelled by you" actions={undo("swapped Bass to “Rolling”", "Redo")} /><PastLine who={you}>cancelled Pico’s launch of “Sparse”</PastLine>{cutoff}</Log></Panel></State>
        <State name="A line opened" says="Click or Enter. What changed is worked out by dawai, not taken from the agent’s words."><Panel><Opened><Log><Row who={moss} what="made the bass answer the kick" when="bars 17–32" actions={undo("made the bass answer the kick")} details={<><p>changed 28 notes in “Answer” on Bass: 12 removed, 16 added</p><p className="dim">Today at 12:41</p><span className="buttons"><Button small>Show in the song</Button></span></>} />{offbeat}{cutoff}</Log></Opened></Panel></State>
        <State name="New lines while you’re in the list" says="Held back while the pointer or keyboard is in it, so Undo never moves under your hand. The button lets them in."><Panel><Log fresh={3}>{answer}{offbeat}{cutoff}</Log></Panel></State>
        <State name="Not undone: changed since" says="Nothing is undone. The button goes to the later line."><Panel><Log><Row who={pico} what="changed Bass Cutoff from 400 Hz to 420 Hz" actions={undo("changed Bass Cutoff")} />{answer}<Row who={you} what="changed Bass Cutoff from 900 Hz to 400 Hz" actions={undo("changed Bass Cutoff")} refusal={{ text: "Not undone. Pico changed Bass Cutoff after this, at 12:43.", actions: [{ name: "Show it", label: "Show Pico’s change to Bass Cutoff", onPress: nothing }], onClose: nothing }} /></Log></Panel></State>
        <State name="Not undone: several things" says="Up to three, each with its own button, then “and 4 more”. Refusal needs this from the look."><Panel><Log>{answer}<Row who={moss} what="made the bass darker" actions={undo("made the bass darker")}><Several /></Row></Log></Panel></State>
        <State name="Not undone: it’s gone"><Panel><Log><Row who={you} what="deleted the track Dust" actions={undo("deleted the track Dust")} /><Row who={moss} what="built Dust from your rain recording" actions={undo("built Dust")} refusal={{ text: "Not undone. The track Dust was deleted after this, at 12:43.", actions: [{ name: "Show it", label: "Show the deletion of Dust", onPress: nothing }], onClose: nothing }} /></Log></Panel></State>
        <State name="Not undone: something was added to it" says="Undo never takes away someone else’s work. Probably the commonest."><Panel><Log><Row who={pico} what="added the clip “Breath” to Dust" when="bars 25–28" actions={undo("added the clip “Breath” to Dust")} /><Row who={you} what="added the track Dust" actions={undo("added the track Dust")} refusal={{ text: "Not undone. Pico has added “Breath” to Dust since, at 12:43.", actions: [{ name: "Show it", label: "Show Pico’s “Breath”", onPress: nothing }], onClose: nothing }} /></Log></Panel></State>
        <State name="Not undone: something’s in the way" says="The song wouldn’t be valid. “Show it” goes to what’s in the way in the song, not to a line."><Panel><Log><Row who={you} what="deleted “Chop” from Voice" when="bars 25–28" actions={undo("deleted “Chop” from Voice")} refusal={{ text: "Not undone. “Breath” is now in bars 25–28 on Voice, where this would go back.", actions: [{ name: "Show it", label: "Show “Breath” in the song", onPress: nothing }], onClose: nothing }} />{offbeat}</Log></Panel></State>
        <State name="Not undone: too old" says="A finished piece of repeated work counts as one."><Panel><Log><Row who={moss} what="added the track Dust" actions={undo("added the track Dust")} refusal={{ text: "Not undone. It’s too old: the song keeps about its last 20,000 changes.", onClose: nothing }} /></Log></Panel></State>
        <State name="One person’s changes" says="From the menu, or from “Show its changes”."><Panel><Log who="Moss">{answer}{dust}</Log></Panel></State>
        <State name="One person, nothing found"><Panel><Log who="Pico" empty="Pico hasn’t changed anything yet." /><span className="buttons"><Button small>Show everyone</Button></span></Panel></State>
        <State name="A long session" says="Older lines load while scrolling. Each day has a heading, inside the one list so arrows go straight through."><Panel><Log><li key="t" className="day">Today</li>{answer}{offbeat}<li key="y" className="day">Yesterday</li>{dust}{cutoff}</Log><p className="dim">Loading older changes…</p></Panel></State>
        <State name="Older lines didn’t load"><Panel><Log>{answer}{offbeat}</Log><div className="steps"><p>Older changes couldn’t be loaded.</p><span className="buttons"><Button small>Try again</Button></span></div></Panel></State>
      </div>

      <h2>Undo from the keyboard: a short message at the bottom of the window</h2>
      <div className="notices">
        <Notice actions={[{ name: "Redo", onPress: nothing }]}>Undone: changed Bass Cutoff from 900 Hz to 400 Hz</Notice>
        <Notice actions={[{ name: "Undo", onPress: nothing }]}>Redone: changed Bass Cutoff from 900 Hz to 400 Hz</Notice>
        <Notice actions={[{ name: "Show it", label: "Show Pico’s change to Bass Cutoff", onPress: nothing }]}>Not undone: Pico changed Bass Cutoff after you. Press ⌘Z again for your change before it.</Notice>
        <Notice>You have nothing left to undo. Agents’ changes are undone in the Agents panel.</Notice>
        <Notice>You have nothing to redo.</Notice>
        <Notice>Moss is here.</Notice>
      </div>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<Board />);
