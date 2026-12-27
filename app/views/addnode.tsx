// "+ Add", at the top of a track's patch: every node that can be added by hand, and where the pressed one goes. dawai
// works out how it's joined up, and does the searching.
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Blank, Day, Field, List, Menu, PanelUnder, Row } from "../look/index.ts";
import type { Act, Channel, Master, Module, Node, PlaceFor, Song } from "./model.ts";

const WHOLE = "The whole track";
const GROUPS = [["source", "Makes sound"], ["effect", "Changes sound"], ["control", "Moves settings"]] as const;

/** The box that another takes the place of, what it is, and the Notes box it's in. */
export interface Changing { id: string; name: string; is: string; kind: Module["kind"]; inside?: string }

/** Whether a box comes after Master's level, where only a limiter can take its place: nothing after it would hold back another. */
export const afterLevel = (track: Channel, box: string) => track.id === "main" && track.late !== undefined && track.nodes.findIndex((n) => n.id === box) >= track.late;
/** Whether this can take the place of that box, on this track. */
export const canReplace = (m: Module, track: Channel, box: { id: string; is: string; kind: Module["kind"] }) =>
  m.kind === box.kind && !m.holds && m.id !== box.is && (m.id === "limiter" || !afterLevel(track, box.id));

/** `chosen`: the box that's chosen. `onAdded`: what's new, and whether it moves settings. `change`: it's "Replace…" of this
 *  box, so nothing is added: the pressed one takes its place, and `onAdded` has the box. */
export function AddPanel({ under, song, track, act, chosen, onClose, onAdded, change }: { under: HTMLElement; song: Song; track: Channel; act: Act; chosen?: string; change?: Changing; onClose: () => void; onAdded: (id: string, control: boolean) => void }) {
  // Master has no clips, so nothing there would ever play a source or a Notes box.
  const master = track.id === "main";
  const notes = master ? [] : track.nodes.filter((n) => n.holds);
  /** The Notes box that a box is or is in. A control that moves something is where what it moves is. */
  const boxOf = (n?: Node & { moves?: { node: number } }) => (n?.holds ? n.id : (n?.inside ?? (n?.moves && track.nodes[n.moves.node]?.inside)));
  // What was so when it was opened. If it's gone by the time of a press, nothing is added: it never goes somewhere else.
  const [was] = useState(() => {
    const node = track.nodes.find((n) => n.id === chosen) ?? track.controls.find((n) => n.id === chosen);
    const box = notes.find((n) => n.id === (change ? change.inside : node ? boxOf(node) : notes[0]?.id));
    return { node, box };
  });
  const [into, setInto] = useState(was.box);
  // A Notes box that's gone still stands in the menu, as it was.
  const boxes = into && !notes.some((n) => n.id === into.id) ? [...notes, into] : notes;
  // Two can be called the same.
  const names = boxes.map((n, i) => { const before = boxes.slice(0, i).filter((o) => o.name === n.name).length; return before ? `${n.name} (${before + 1})` : n.name; });
  const at = into ? names[boxes.findIndex((n) => n.id === into.id)]! : WHOLE;
  // An effect goes after the chosen node, if that's in the place that's chosen and sound goes through it.
  // On Master it never goes after the limiter by itself, or it could be louder than the limiter lets through.
  const late = was.node && afterLevel(track, was.node.id);
  const after = was.node && !late && !was.node.loose && track.nodes.some((n) => n.id === was.node!.id) && was.node.inside === into?.id ? was.node : undefined;
  const end = `At the end of ${into?.name ?? track.name}${master && (track as Master).limited ? ", before the limiter" : ""}`;
  const where = { source: into ? "Beside what’s there, so it gets louder" : "In a new Notes box", effect: after ? `After ${after.name}` : end, control: undefined };

  const [text, setText] = useState(""), [found, setFound] = useState<{ for: string; ids: string[]; wrong?: string }>();
  const asked = act.find && text.trim() ? text : undefined, typed = useRef(asked);
  typed.current = asked;
  useEffect(() => {
    if (asked === undefined) return setFound(undefined);
    void (async () => {
      const got = await act.find!(asked, "node");
      if (got && typed.current === asked) setFound({ for: asked, ...("found" in got ? { ids: got.found.map((f) => f.id) } : { ids: [], wrong: got.wrong }) });
    })();
  }, [asked]);
  const searching = asked !== undefined && found !== undefined;
  const fits = (m: Module) => !(master && (m.kind === "source" || m.holds)) && (!change || canReplace(m, track, change));
  const all = (song.modules ?? []).filter((m) => fits(m) && (!searching || found.ids.includes(m.id)));

  /** The limiter goes last on Master, after its level, wherever the others go. */
  const last = (m: Module) => master && !change && m.id === "limiter";
  // A Notes box runs once too, so it's asked about first.
  const cannot = (m: Module) => (m.holds && into ? "One Notes box can’t go in another."
    : m.once && into ? `${m.name} works on the whole track${change ? ", so not in a Notes box." : `. Choose “${WHOLE}” above.`}`
    : m.kind === "control" && m.notes && !into ? "Follows notes, so it goes in a Notes box." : undefined);
  const [refused, setRefused] = useState<{ row: string; text: string }>(), busy = useRef(false);
  const add = async (m: Module) => {
    if (busy.current) return;
    setRefused(undefined);
    if (change) {
      if (![...track.nodes, ...track.controls].some((n) => n.id === change.id)) return setRefused({ row: m.id, text: `${change.name} has been removed. Nothing was changed.` });
      busy.current = true;
      const made = await act.swapNode!(change.id, m.id);
      busy.current = false;
      if (made?.wrong) setRefused({ row: m.id, text: `${made.wrong} Nothing was changed.` });
      else if (made) onAdded(change.id, false);
      return;
    }
    const follows = m.kind === "effect" && !last(m) ? after : undefined;
    const gone = into && !notes.some((n) => n.id === into.id) ? into : follows && !track.nodes.some((n) => n.id === follows.id) ? follows : undefined;
    if (gone) return setRefused({ row: m.id, text: `${gone.name} has been removed. Nothing was added.` });
    const place: PlaceFor = follows ? { after: follows.id } : { in: into?.id ?? track.id };
    busy.current = true;
    const made = await act.addNode!(m.id, m.name, place, into?.name ?? track.name);
    busy.current = false;
    if (made?.wrong) setRefused({ row: m.id, text: `${made.wrong} Nothing was added.` });
    else if (made?.id) onAdded(made.id, m.kind === "control");
  };

  const top = useRef<HTMLDivElement>(null), field = () => top.current!.querySelector<HTMLInputElement>("input")!;
  const keys = (e: KeyboardEvent) => {
    const on = e.target as HTMLElement, rows = () => top.current!.querySelector<HTMLElement>("[data-item]");
    if (e.defaultPrevented) return;
    // Or a search field would only empty itself the first time.
    if (e.key === "Escape") { e.preventDefault(); onClose(); }
    // Down from the field to the first row, and up from there back.
    if (e.key === "ArrowDown" && on.matches("input")) { e.preventDefault(); rows()?.focus(); }
    if (e.key === "ArrowUp" && act.find && on.closest("[data-item]") && on.closest("[data-item]") === rows()) { e.preventDefault(); field().focus(); }
    // On a row itself. On its button, the button does it.
    if (e.key === "Enter" && on.matches("[data-item]")) { e.preventDefault(); if (!e.repeat) on.querySelector("button")!.click(); }
  };
  const row = (m: Module) => {
    const not = cannot(m), words = last(m) ? "Goes last, after Master’s level" : m.words;
    return <Row key={m.id} flat past={!!not} title="" what={<><span className="name">{m.name}</span><span className="dim" title={not ?? words}>{not ?? words}</span></>}
      refusal={refused?.row === m.id ? { text: refused.text, onClose: () => setRefused(undefined) } : undefined}
      actions={[{ name: change ? "Replace" : "Add", label: change ? `Replace with ${m.name}` : `Add ${m.name}`, cannot: not, onPress: () => void add(m) }]} />;
  };
  return (
    <PanelUnder under={under} label={change ? `Replace ${change.name} with` : "Add to the sound"} onClose={onClose}>
      <div className="modules" onKeyDown={keys} ref={top}>
        <div className="modules-top">
          {act.find && <Field search hideLabel label="Find a device" placeholder="Find a device" value={text} problem={searching ? found.wrong : undefined} onChange={setText} />}
          {!change && boxes.length > 0 && <p className="goes-in">Goes in <Menu small label="Goes in" options={[...names, WHOLE]} value={at} onChoose={(name) => { setRefused(undefined); setInto(boxes[names.indexOf(name)]); }} /></p>}
        </div>
        {searching && !all.length && !found.wrong ? <Blank title={`Nothing here fits “${found.for.trim()}”.`} /> : (
          <List label="Devices">
            {GROUPS.flatMap(([kind, heading]) => {
              const here = all.filter((m) => m.kind === kind);
              return here.length ? [<Day key={kind}>{heading}{!change && where[kind] && <span className="where" role="status">{where[kind]}</span>}</Day>, ...here.map(row)] : [];
            })}
          </List>
        )}
      </div>
    </PanelUnder>
  );
}
