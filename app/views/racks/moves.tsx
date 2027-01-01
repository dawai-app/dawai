// What a macro or a control moves, and what moves it: the list that opens from a macro's name, and stands
// in an LFO's or envelope's panel.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Amount, Button, Heading } from "../../look/index.ts";
import { amountAt, amountPlace, amountRound, amountWords, readAmount } from "../../link/units.ts";
import type { Act, MacroLink } from "../model.ts";

/** A macro, or a control. */
export interface Source { id: string; name: string; links?: readonly MacroLink[] }

/** One connection. `says`: the other end of it, and `how`: the same as a sentence. A drag shows its number as it goes, and
 *  is one edit when it's let go. With `onChange`, another place can be picked for it. */
export function Line({ link, says, how, act, onRemove, onChange }: { link: MacroLink; says: string; how: string; act: Act; onRemove: () => void; onChange?: () => void }) {
  const [held, hold] = useState<number>(), [wrong, refuse] = useState<string>(), asked = useRef(0);
  const { scale } = link, value = held ?? link.value;
  const send = (amount: number) => {
    asked.current++;
    hold(amountPlace(scale!, amount));
    refuse(undefined);
    void Promise.resolve(act.setAmount(link.id, amount)).then((no) => {
      if (--asked.current) return;
      hold(undefined);
      refuse(no || undefined);
    });
  };
  // A drag or a key that was given up leaves the hand's number behind.
  const letGo = () => { if (!asked.current) hold(undefined); };
  return (
    <div className="move" data-link={link.id} onPointerUp={letGo} onLostPointerCapture={letGo} onKeyUp={letGo}
      // Escape in the field closes the field, and not the list.
      onKeyDownCapture={(e) => { if (e.key === "Escape" && (e.target as HTMLElement).matches("input")) e.preventDefault(); }}>
      <span className="what">{says}</span>
      <span className="does">{onChange && <Button small kind="quiet" label={`Change: ${how}`} onPress={onChange}>Change…</Button>}<Button small kind="quiet" label={`Remove: ${how}`} onPress={onRemove}>Remove</Button></span>
      {scale && <Amount name={`How far ${how}`} value={value} coming={link.coming} round={amountRound(scale)} text={held === undefined ? link.text : `up to ${amountWords(scale, amountAt(scale, held))}`}
        onTurn={(v) => { refuse(undefined); hold(v); }} onDone={(v) => send(amountAt(scale, v))}
        onType={Object.assign((text: string) => {
          const is = readAmount(scale, text);
          if ("wrong" in is) return is.wrong;
          send(is.value);
        }, { opens: link.opens })} />}
      {link.note && <p className="dim">{link.note}</p>}
      {wrong && <p className="problem" role="alert">{wrong}</p>}
    </div>
  );
}

/** `takes`: what the button beside the name does, where it isn't "Remove", and `also` what stands under "+ Map to…".
 *  `movers`: all that could move it. `first`: the row the keyboard goes to, and `n` another number each time it's asked for.
 *  With `onDelete` it's a macro's list in a popover, and `onOpen`: it opened or closed, so whoever can see it go can say who
 *  removed the macro. Without it, it's part of a control's panel. `onPick`: picking something else for it to move. */
export function Moves({ source, movers, act, first, onOpen, onDelete, onPick, takes = "Remove", also }: { source: Source; movers: readonly Source[]; act: Act; first?: { link: string; n: number }; onOpen?: (open: boolean) => void; onDelete?: () => void; onPick: () => void; takes?: string; also?: ReactNode }) {
  const panel = !onDelete;
  const at = useRef<HTMLDivElement>(null), [open, set] = useState(panel), removed = useRef<{ id: string; place: number }>(undefined), went = useRef(0);
  useEffect(() => {
    if (panel) return;
    const popover = at.current!.closest(".popover")!;
    const toggle = (e: Event) => {
      if (e.target !== popover) return;
      const is = (e as ToggleEvent).newState === "open";
      set(is);
      onOpen!(is);
    };
    popover.addEventListener("toggle", toggle);
    return () => popover.removeEventListener("toggle", toggle);
  }, []);
  const rowOf = (link: string) => at.current!.querySelector<HTMLElement>(`[data-link="${CSS.escape(link)}"] [role=slider]`);
  // The keyboard goes to the first amount, not to Delete.
  useLayoutEffect(() => {
    if (!open || panel) return;
    const row = first ? rowOf(first.link) : null;
    (row ?? at.current!.querySelector<HTMLElement>("[role=slider]") ?? at.current!.querySelector<HTMLElement>("button"))?.focus();
  }, [open]);
  // A panel is only given the keyboard at a row that was asked for, once that's in the song.
  useLayoutEffect(() => {
    if (!panel || !first || went.current === first.n) return;
    const row = rowOf(first.link);
    if (!row) return;
    went.current = first.n;
    row.focus();
  });
  const moves = source.links ?? [], movedBy = movers.flatMap((other) => (other.links ?? []).flatMap((link) => (link.to === source.id ? [{ link, other }] : [])));
  const all = [...moves.map((l) => l.id), ...movedBy.map((x) => x.link.id)];
  // A row that's gone leaves the keyboard to the next one, or the one before.
  useLayoutEffect(() => {
    const was = removed.current;
    if (!was || all.includes(was.id)) return;
    removed.current = undefined;
    const rows = at.current!.querySelectorAll(".move"), row = rows[Math.min(was.place, rows.length - 1)];
    (row ?? at.current!).querySelector("button")?.focus();
  });
  const remove = (id: string) => {
    removed.current = { id, place: all.indexOf(id) };
    void Promise.resolve(act.unlink(id)).then((no) => { if (no) removed.current = undefined; });
  };
  return (
    <div ref={at} className="moves">
      {open && <>
        {onDelete && <Heading action={<Button small label={`${takes} ${source.name}`} onPress={onDelete}>{takes}</Button>}>{source.name}</Heading>}
        <h3>Mappings</h3>
        {moves.map((l) => <Line key={l.id} link={l} says={l.says} how={`${source.name} moves ${l.to === "song" ? "the tempo" : l.says}`} act={act} onRemove={() => remove(l.id)} />)}
        {!moves.length && <p className="dim">Not mapped</p>}
        <Button small onPress={() => { at.current!.closest<HTMLElement>(".popover")?.hidePopover(); onPick(); }}>+ Map to…</Button>
        {also}
        <h3>Mapped from</h3>
        {movedBy.map(({ link, other }) => <Line key={link.id} link={link} says={other.name} how={`${other.name} moves ${source.name}`} act={act} onRemove={() => remove(link.id)} />)}
        {!movedBy.length && <p className="dim">Not mapped</p>}
      </>}
    </div>
  );
}
