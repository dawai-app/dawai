import { Children, useEffect, useRef, useState, type ReactNode } from "react";
import { Who, type Person } from "../who.tsx";
import { useArrows } from "./arrows.ts";
import { Button } from "./basic.tsx";

/** Up and down go between rows, right and left to a row's own buttons. Empty: says so in `empty`. */
export function List({ label, empty, children }: { label: string; empty?: string; children?: ReactNode }) {
  const arrows = useArrows<HTMLUListElement>("list");
  if (!Children.toArray(children).length) return <p className="none">{empty}</p>;
  return <ul className="list" aria-label={label} {...arrows}>{children}</ul>;
}

export interface Action { name: string; label?: string; onPress: () => void; disabled?: boolean; main?: boolean } // `main`: the bright one

/** One thing someone did, will do or keeps running, or one sound to pick. Two lines: who, when and buttons, then what. */
export function Row({ id, who, title, what, when, actions = [], past, flat, details, refusal, children }: {
  id?: string; // so something else can send the keyboard here
  who?: Person;
  title?: string; // instead of `who`
  what?: ReactNode;
  when?: string; // "in 2 bars", "undone by you", "Stopped"
  actions?: Action[];
  past?: boolean; // undone or stopped: dim, and `when` says which
  flat?: boolean; // all on one line, for a wide and low place such as the top of an editor
  details?: ReactNode; // shown when the row is opened
  refusal?: { text: string; actions?: Action[]; onClose: () => void };
  children?: ReactNode; // a second line of buttons
}) {
  const [open, setOpen] = useState(false);
  const press = (a: Action, i: number) => <Button key={i} small kind="quiet" label={a.label} disabled={a.disabled} onPress={a.onPress}>{a.name}</Button>;
  return (
    <li id={id} className={"line" + (past ? " past" : "") + (flat ? " flat" : "") + (open ? " opened" : "")} data-item tabIndex={-1}
      onKeyDown={(e) => { if (details && e.key === "Enter" && e.target === e.currentTarget) setOpen(!open); }}
      onClick={(e) => { if (details && !(e.target as HTMLElement).closest("button")) setOpen(!open); }}>
      <div className="top">
        {who ? <Who who={who} /> : <b>{title}</b>}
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
export function PastLine({ who, children }: { who: Person; children: ReactNode }) {
  return <li className="line past single" data-item tabIndex={-1}><Who who={who} /> <span>{children}</span></li>;
}

/** Why something didn't happen, right beside it. It stays until it's closed. */
export function Refusal({ text, actions = [], onClose }: { text: string; actions?: Action[]; onClose: () => void }) {
  return (
    <div className="refusal" role="alert">
      <p>{text}</p>
      <div className="buttons">
        {actions.map((a) => <Button key={a.name} small onPress={a.onPress}>{a.name}</Button>)}
        <Button small kind="quiet" onPress={onClose}>Close</Button>
      </div>
    </div>
  );
}

/** A short message at the bottom of the window, with room for one or two buttons. */
export function Notice({ children, actions = [] }: { children: ReactNode; actions?: Action[] }) {
  return (
    <div className="notice" role="status">
      <span>{children}</span>
      {actions.map((a) => <button key={a.name} type="button" onClick={a.onPress}>{a.name}</button>)}
    </div>
  );
}

/** A panel with nothing in it yet, still loading, or that failed. Says what to do next. `wide`: all on one line, for a low place. */
export function Blank({ title, children, action, failed, wide }: { title: string; children?: ReactNode; action?: Action | Action[]; failed?: boolean; wide?: boolean }) {
  return (
    <div className={"blank" + (failed ? " failed" : "") + (wide ? " wide" : "")} role={failed ? "alert" : undefined}>
      <h3>{title}</h3>
      {children && <div className="dim">{children}</div>}
      {action && <span className="buttons">{[action].flat().map((a) => <Button key={a.name} kind={a.main ? "main" : "plain"} onPress={a.onPress}>{a.name}</Button>)}</span>}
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

/** Says what to do while everything that can be picked is outlined and the rest fades. Escape stops it. */
export function PickBar({ children, onStop }: { children: ReactNode; onStop: () => void }) {
  const stop = useRef(onStop);
  stop.current = onStop;
  useEffect(() => {
    const press = (e: KeyboardEvent) => { if (e.key === "Escape") stop.current(); };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);
  return <div className="pickbar" role="status"><span>{children}</span><Button small keys="Esc" onPress={onStop}>Stop</Button></div>;
}

/** Covers a place while a file is dragged over it. */
export function DropHere({ text, refused }: { text: string; refused?: boolean }) {
  return <div className={"drophere" + (refused ? " refused" : "")} role="status">{text}</div>;
}
