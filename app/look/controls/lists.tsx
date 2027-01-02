import { hinted } from "../hinted.ts";
import { Children, cloneElement, isValidElement, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent, type ReactElement, type ReactNode } from "react";
import { trackVars } from "../tokens.ts";
import { Who, type Person } from "../who.tsx";
import { useArrows } from "./arrows.ts";
import { Button, Heading } from "./basic.tsx";

/** Up and down go between rows, right and left to a row's own buttons. Empty: says so in `empty`. */
export function List({ label, empty, children }: { label: string; empty?: string; children?: ReactNode }) {
  const arrows = useArrows<HTMLUListElement>("list");
  if (!Children.toArray(children).length) return <p className="none">{empty}</p>;
  return <ul className="list" aria-label={label} {...arrows}>{children}</ul>;
}

/** A heading inside a list, such as "Yesterday". The arrows pass it by. */
export const Day = ({ children }: { children: ReactNode }) => <li className="day">{children}</li>;

/** A list that changes by itself, under its heading. While the pointer or the keyboard is in use there, no row moves: one
 *  that's gone stays, dim, and says `gone`. New ones wait behind a small "3 new" in the heading, where nothing is pushed
 *  down. Ten seconds without a move lets them in. Each row needs a `key`. */
export function LiveList({ heading, count, action, label, empty, gone, of, olderBelow, foot, children }: {
  heading: string;
  count?: number;
  action?: ReactNode; // a small Menu or button
  label?: string; // when the heading isn't enough by itself
  empty: string;
  gone: string | ((key: string) => string); // "No longer waiting". A function: when not all rows go the same way
  of?: string; // whose rows these are, or what they're of. When it changes, none are held back
  olderBelow?: boolean; // rows that come below the last one are older ones, so they're shown at once
  foot?: ReactNode; // under the list
  children?: ReactNode;
}) {
  const now = Children.toArray(children).filter((e): e is ReactElement<Record<string, unknown>> => isValidElement(e));
  const [held, hold] = useState(false), [, again] = useState(0), kept = useRef(now), timer = useRef(0), part = useRef<HTMLDivElement>(null);
  const was = useRef(of), still = held && kept.current.length > 0 && was.current === of, here = new Map(now.map((e) => [e.key, e]));
  const had = new Set(still ? kept.current.map((k) => k.key) : []), end = still && olderBelow ? now.findLastIndex((e) => had.has(e.key)) : -1;
  const below = end < 0 ? [] : now.slice(end + 1), fresh = still ? now.filter((e) => e.type !== Day && !had.has(e.key)).length - below.filter((e) => e.type !== Day).length : 0;
  // `Children.toArray` puts its own letters in front of a row's key.
  const says = (e: ReactElement) => (typeof gone === "string" ? gone : gone(e.key!.slice(e.key!.lastIndexOf("$") + 1)));
  const shown = still ? [...kept.current.map((k) => here.get(k.key) ?? (k.type === Day ? k : cloneElement(k, k.type === PastLine ? { gone: says(k) } : { past: true, when: says(k), actions: [], details: undefined, children: undefined, refusal: undefined, hint: undefined }))), ...below] : now;
  useLayoutEffect(() => { was.current = of; kept.current = still ? [...kept.current.map((k) => here.get(k.key) ?? k), ...below] : now; });
  // "3 new" goes when it's pressed. The keyboard then goes on to the first of them.
  const to = useRef<number>(undefined);
  useEffect(() => {
    if (to.current === undefined) return;
    if (document.activeElement === document.body) [...part.current!.querySelectorAll<HTMLElement>(".list > li")].slice(to.current).find((e) => e.matches("[data-item]"))?.focus();
    to.current = undefined;
  });
  const free = () => { clearTimeout(timer.current); hold(false); };
  const use = () => { hold(true); clearTimeout(timer.current); timer.current = window.setTimeout(() => hold(false), 10_000); };
  useEffect(() => () => clearTimeout(timer.current), []);
  return (
    <div ref={part} onPointerMove={use} onPointerLeave={() => !part.current?.contains(document.activeElement) && free()}
      onFocus={use} onKeyDown={use} onBlur={(e) => !part.current?.contains(e.relatedTarget) && !part.current?.matches(":hover") && free()}>
      <Heading count={count} action={(fresh > 0 || action) && <span className="beside">
        {fresh > 0 && <Button small label={`${fresh} new in ${heading}. Show`} onPress={() => { to.current = now.findIndex((e) => !kept.current.some((k) => k.key === e.key)); kept.current = now; again((n) => n + 1); }}>{fresh} new</Button>}
        {action}
      </span>}>{heading}</Heading>
      <List label={label ?? heading} empty={empty}>{shown}</List>
      {foot}
    </div>
  );
}

export interface Action { name: string; label?: string; onPress: () => void; disabled?: boolean; cannot?: string; hint?: string; main?: boolean } // `main`: the bright one. `hint`: said when a row's is pointed at

/** Which track a row is about, after who. `colour`: the track's, or none for Master and one that's gone. `all`: the names, when
 *  `name` says how many, such as "3 tracks". */
export interface On { name: string; colour?: number; all?: string }

/** One thing someone did, will do or keeps running, or one sound to pick. Two lines: who, when and buttons, then what. */
export function Row({ id, depth, who, on, title, what, when, actions = [], past, flat, details, refusal, hint, children }: {
  id?: string; // so something else can send the keyboard here
  depth?: number; // how far in it stands in a tree: `--depth` is set, and `data-depth`
  who?: Person;
  on?: On; // the track's name gives way to the rest, and isn't shown when there's hardly any room
  title?: string; // instead of `who`
  what?: ReactNode;
  when?: string; // "in 2 bars", "undone by you", "Stopped"
  actions?: Action[];
  past?: boolean; // undone or stopped: dim, and `when` says which
  flat?: boolean; // all on one line, for a wide and low place such as the top of an editor
  details?: ReactNode; // shown when the row is opened
  refusal?: RefusalProps;
  hint?: string; // said when it's pointed at
  children?: ReactNode; // a second line of buttons
}) {
  const [open, setOpen] = useState(false), line = useRef<HTMLLIElement>(null);
  // One that opens near the bottom scrolls, so its end is in sight too.
  useEffect(() => { if (open) line.current!.scrollIntoView({ block: "nearest" }); }, [open]);
  const press = (a: Action, i: number) => <Button key={i} small kind="quiet" label={a.label} disabled={a.disabled} cannot={a.cannot} title={a.hint} onPress={a.onPress}>{a.name}</Button>;
  return (
    <li ref={line} id={id} data-depth={depth} style={depth === undefined ? undefined : { "--depth": depth } as CSSProperties} {...hinted(hint ?? (on && `${who ? `${who.name}, on ` : ""}${on.all ?? on.name}`))} className={"line" + (past ? " past" : "") + (flat ? " flat" : "") + (details ? " opens" : "") + (open ? " opened" : "")} data-item tabIndex={-1}
      onKeyDown={(e) => { if (details && e.key === "Enter" && e.target === e.currentTarget) setOpen(!open); }}
      onClick={(e) => { if (details && !(e.target as HTMLElement).closest("button")) setOpen(!open); }}>
      <div className="top">
        {who ? <Who who={who} /> : <b>{title}</b>}
        {on && <span className="on"><i /><span role="img" aria-label={`, on ${on.all ?? on.name}`} className={on.all ? "several" : on.colour === undefined ? "plain" : ""} style={{ ...(on.colour !== undefined && trackVars(on.colour)), minWidth: `${Math.min(5, on.name.length)}ch` }}>{on.name}</span></span>}
        {flat && what && <div className="what">{what}</div>}
        {when && <span className="when">{when}</span>}
        {actions.map(press)}
      </div>
      {!flat && what && <div className="what">{what}</div>}
      {children && <div className="buttons">{children}</div>}
      {details && open && <div className="details">{details}</div>}
      {refusal && <Refusal {...refusal} />}
    </li>
  );
}

/** Something performed, which can't be undone: one dim line. */
export function PastLine({ who, gone, children }: { who: Person; gone?: string; children: ReactNode }) { // `gone`: from `LiveList`
  return <li className="line past single" data-item tabIndex={-1}><Who who={who} /> <span>{children}</span>{gone && <span className="when">{gone}</span>}</li>;
}

/** One line with controls in it: a drum's row, or one of a sampler's recordings. The controls stand in the same places on
 *  every line, and go onto a second one when there's no room. With `onChoose`, pressing its name chooses it. */
export function ControlRow({ name, chosen, state, action, controls, onChoose, onRemove }: {
  name: ReactNode; // words, or what changes them, such as `Rename`
  chosen?: boolean;
  state?: string; // "No sample"
  action?: Action; // on the chosen line only, so the others stay calm: "Use another…"
  controls: { name: string; wide?: number; control: ReactNode }[]; // `wide`: pixels, 84 without
  onChoose?: () => void;
  onRemove?: () => void;
}) {
  const label = typeof name === "string" ? name : undefined;
  return (
    <li className={"control-row" + (chosen ? " chosen" : "")} aria-current={chosen || undefined}>
      <div className="what">{onChoose && label ? <button type="button" className="pick" onClick={onChoose}>{name}</button> : name}{state && <span className="state">{state}</span>}{chosen && action && <Button small label={action.label} onPress={action.onPress}>{action.name}</Button>}</div>
      <div className="controls">{controls.map((c) => <span key={c.name} style={{ width: c.wide ?? 84 }}>{c.control}</span>)}</div>
      {onRemove && <Button small kind="quiet" label={label && `Remove ${label}`} onPress={onRemove}>Remove</Button>}
    </li>
  );
}
/** What stands over the controls of `ControlRow`s, once for all of them. */
export const ControlHeads = ({ name, controls }: { name: string; controls: { name: string; wide?: number }[] }) => (
  <li className="control-row heads" aria-hidden><div className="what">{name}</div><div className="controls">{controls.map((c) => <span key={c.name} style={{ width: c.wide ?? 84 }}>{c.name}</span>)}</div></li>
);
/** Holds `ControlRow`s. Tab goes through their controls. `add` goes under them. */
export const ControlRows = ({ label, add, children }: { label: string; add?: ReactNode; children: ReactNode }) => <div className="control-rows"><ul aria-label={label}>{children}</ul>{add}</div>;

export interface RefusalProps {
  failed?: string; // what failed, in red before the rest, such as "Export failed."
  text: string;
  causes?: { text: string; onShow: () => void }[]; // when there are several. Three are shown, then "and 3 more"
  actions?: Action[];
  onClose: () => void;
}

/** Why something didn't happen, right beside it. It stays until it's closed. */
export function Refusal({ failed, text, causes = [], actions = [], onClose }: RefusalProps) {
  return (
    <div className="refusal" role="alert">
      <p>{failed && <b className="failed">{failed} </b>}{text}</p>
      {causes.length > 0 && <ul>
        {causes.slice(0, 3).map((c, i) => <li key={i}><span>{c.text}</span><Button small label={`Show it: ${c.text}`} onPress={c.onShow}>Show it</Button></li>)}
        {causes.length > 3 && <li className="dim">and {causes.length - 3} more</li>}
      </ul>}
      <div className="buttons">
        {actions.map((a) => <Button key={a.name} small label={a.label} onPress={a.onPress}>{a.name}</Button>)}
        <Button small kind="quiet" onPress={onClose}>Close</Button>
      </div>
    </div>
  );
}

export interface NoticeProps { children: ReactNode; actions?: Action[]; onPress?: () => void; urgent?: boolean; id?: string } // `urgent`: read aloud at once. `onPress`: anywhere but on its buttons. Whoever gives it lets Escape do the same

/** The rest of a press that has done its work: what's under it isn't clicked too, and the keyboard stays where it is. */
const only = (press: ReactPointerEvent) => {
  press.preventDefault();
  const stop = (e: Event) => { e.preventDefault(); e.stopPropagation(); }, over = () => setTimeout(() => { removeEventListener("click", stop, true); removeEventListener("pointerup", over, true); removeEventListener("pointercancel", over, true); }); // the click comes right after it's let go
  addEventListener("click", stop, true);
  addEventListener("pointerup", over, true);
  addEventListener("pointercancel", over, true);
};

/** A short message, with room for one or two buttons. */
export function Notice({ children, actions = [], onPress, urgent, id }: NoticeProps) {
  return (
    <div className="notice" data-notice={id} role={urgent ? "alert" : "status"} data-key={onPress && "Escape"} onPointerDown={onPress && ((e) => { if (!(e.target as Element).closest("button")) { only(e); onPress(); } })}>
      <span className="says">{children}</span>
      {actions.length > 0 && <span className="does">{actions.map((a) => <button key={a.name} type="button" aria-label={a.label} onClick={a.onPress}>{a.name}</button>)}</span>}
    </div>
  );
}

export interface Message { id: string; failed?: string; text: string; actions?: Action[]; stays?: boolean; urgent?: boolean; folds?: boolean } // `failed`: what failed, in red before the rest. `urgent`: it's read aloud at once, and not at the next pause. `stays`: something failed or is wrong, so it waits to be closed, or taken away. `folds`: whether it may go into "2 more" under a newer one. Never one about something failed or lost. Unsaid, one that goes by itself may, and one that stays may not

/** Something dawai is doing that takes a while, above the notices: it goes by itself, and nothing closes it. It's read aloud
 *  once, as `aloud`, when it comes, and not at every step. */
export interface Busy { name: string; done: number; aloud: string }

/** The notices, one above the other, as wide as what holds them: the window puts them under the panel at the right. Give it all there are, oldest first, and take one away when `onGone` names it, or when
 *  it's over. The newest takes the place of the others. It goes after 10 seconds, but not while it's pointed at or has the
 *  keyboard, and never takes the keyboard's place. Pressed, it goes at once, so it's never in the way of what's under it.
 *  So does it with Escape, when nothing else uses that: a field, a menu, a panel, a drag or a mode.
 *  Those that stay do, with the newest under them. Only the newest is sure to be whole: the others that may are one line,
 *  "2 more", which opens them. */
export function Notices({ messages, onGone, busy: work }: { messages: Message[]; onGone: (id: string) => void; busy?: Busy }) {
  const [busy, setBusy] = useState(false), gone = useRef(onGone), place = useRef<HTMLDivElement>(null), before = useRef<HTMLElement | null>(null); // what had the keyboard before
  gone.current = onGone;
  const passing = messages.filter((m) => !m.stays), newest = passing.at(-1), shown = [...messages.filter((m) => m.stays).slice(-3), ...(newest ? [newest] : [])];
  const newestOfAll = messages.findLast((m) => shown.includes(m)), [openedAt, open] = useState<string>(); // the newest when "2 more" was pressed
  const folded = openedAt !== undefined && openedAt === newestOfAll?.id ? [] : shown.filter((m) => m !== newestOfAll && (m.folds ?? !m.stays));
  const show = () => {
    const first = folded[0]!.id;
    open(newestOfAll?.id);
    requestAnimationFrame(() => place.current?.querySelector<HTMLElement>(`[data-notice="${CSS.escape(first)}"] button`)?.focus()); // the line is gone
  };
  const inside = () => !!place.current && (place.current.matches(":hover") || place.current.contains(document.activeElement));
  useEffect(() => passing.slice(0, -1).forEach((m) => gone.current(m.id)), [newest?.id]);
  useLayoutEffect(() => { if (place.current) place.current.scrollTop = place.current.scrollHeight; }, [messages.at(-1)?.id]); // where there's no room for all, the newest is in sight
  useEffect(() => {
    if (!newest || busy) return;
    const t = setTimeout(() => gone.current(newest.id), 10_000);
    return () => clearTimeout(t);
  }, [newest?.id, busy]);
  useEffect(() => {
    if (!newest) return;
    const press = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || (e.target as Element).matches?.("input, textarea, select, [contenteditable=true]") || document.querySelector(":popover-open, dialog:modal, .about-bar.ask")) return;
      e.preventDefault();
      gone.current(newest.id);
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, [newest?.id]);
  useEffect(() => { // the keyboard was on a button that's gone
    if (before.current && document.activeElement === document.body) {
      before.current.focus();
      before.current = null;
    }
    setBusy(inside());
  }, [shown.map((m) => m.id).join()]);
  useEffect(() => { if (shown.length < 2) open(undefined); }, [shown.length]);
  return (
    <div ref={place} className="notices" aria-live="polite" onPointerEnter={() => setBusy(true)} onPointerLeave={() => setBusy(inside())}
      onFocus={(e) => { if (!place.current?.contains(e.relatedTarget)) before.current = e.relatedTarget as HTMLElement | null; setBusy(true); }}
      onBlur={(e) => { const was = e.target; setTimeout(() => { setBusy(inside()); if (was.isConnected && !place.current?.contains(document.activeElement)) before.current = null; }); }}>
      {/* The words that are read stay as they are, and what counts up beside them says nothing. */}
      {work && <><span className="aloud">{work.aloud}</span><div className="notice" aria-live="off"><Progress name={work.name} done={work.done} /></div></>}
      {folded.length > 0 && <button type="button" className="folded" aria-label={`${folded.length} more: show`} onClick={show}>{folded.length} more</button>}
      {shown.filter((m) => !folded.includes(m)).map((m) => <Notice key={m.id} id={m.id} urgent={m.urgent} onPress={m.stays ? undefined : () => onGone(m.id)} actions={[...(m.actions ?? []), ...(m.stays ? [{ name: "Close", onPress: () => onGone(m.id) }] : [])]}>{m.failed && <b className="failed">{m.failed} </b>}{m.text}</Notice>)}
    </div>
  );
}

/** A panel with nothing in it yet, still loading, or that failed. Says what to do next. `more`: a Popover beside its buttons. `wide`: all
 *  on one line, for a low place. */
export function Blank({ title, children, action, more, failed, aloud = failed, wide }: { title: string; children?: ReactNode; action?: Action | Action[]; more?: ReactNode; failed?: boolean; aloud?: boolean; wide?: boolean }) {
  return (
    <div className={"blank" + (failed ? " failed" : "") + (wide ? " wide" : "")} role={aloud ? "alert" : undefined}>
      <h3>{title}</h3>
      {children && <div className="dim">{children}</div>}
      {(action || more) && <span className="buttons">{[action ?? []].flat().map((a) => <Button key={a.name} kind={a.main ? "main" : "plain"} label={a.label} cannot={a.cannot} onPress={a.onPress}>{a.name}</Button>)}{more}</span>}
    </div>
  );
}

/** Work that takes a while. Leave `done` out when nobody knows how long. */
export function Progress({ name, done, text, onCancel }: { name: string; done?: number; text?: string; onCancel?: () => void }) {
  return (
    <div className="progress">
      <div className="top"><span>{name}</span><span className="when">{text}</span>{onCancel && <Button small kind="quiet" label={`Cancel: ${name}`} onPress={onCancel}>Cancel</Button>}</div>
      <div className={"well" + (done === undefined ? " unknown" : "")} role="progressbar" aria-label={name} aria-valuemin={0} aria-valuemax={100}
        aria-valuenow={done === undefined ? undefined : Math.round(done * 100)}><i style={{ width: `${(done ?? 0.3) * 100}%` }} /></div>
    </div>
  );
}

/** One setting in a node's full panel: the control, a line of help, and what moves it. */
export function SettingRow({ name, help, control, movedBy }: { name: string; help: string; control: ReactNode; movedBy?: ReactNode }) {
  return (
    <div className="setting">
      <div className="control">{control}</div>
      <div><b>{name}</b><p className="dim">{help}</p>{movedBy}</div>
    </div>
  );
}

/** Covers a place while a file is dragged over it. */
export function DropHere({ text, refused }: { text: string; refused?: boolean }) {
  return <div className={"drophere" + (refused ? " refused" : "")} role="status">{text}</div>;
}
