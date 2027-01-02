import { useLayoutEffect, useEffect, useId, useRef, useState, type ReactNode, type Ref, type KeyboardEvent, type MouseEvent } from "react";
import { backLine, isOff, mutingLine, offWords, type Back, type Setting } from "../dial.ts";
import { useComing } from "./dials.tsx";
import { useArrows } from "./arrows.ts";
import { hinted } from "../hinted.ts";

/** Spread it on a part of the window that can be read but not used for now. Say why nearby. */
export const off = (yes: boolean | undefined) => (yes ? { inert: true, "data-off": true } : {});

/** For a button that does nothing for now, though it's there. It keeps its place with the keyboard, and VoiceOver then
 *  reads out `why`. The bar at the bottom shows it. */
export const cannotYet = (why: string | undefined, onPress?: () => void) => (why ? { "aria-disabled": true, "data-cannot": true, ...hinted(why) } : { onClick: onPress });

/** `main`: the one bright button in its area. `quiet`: no background until pointed at. `alarm`: recording. */
export function Button({ kind = "plain", small, on, hollow, waiting, keys, disabled, cannot, label, onPress, children, title, ...rest }: {
  kind?: "plain" | "main" | "quiet" | "alarm";
  small?: boolean;
  on?: boolean; // makes it an on/off button
  hollow?: boolean; // on, it has an outline and isn't filled, as Mute does
  waiting?: boolean; // what it's for is about to happen: dashed, as Stop is until the next bar
  keys?: string; // the key that does the same
  disabled?: boolean;
  cannot?: string; // why it does nothing for now, such as "dawai can’t do this yet."
  label?: string; // when the words on it aren't enough by themselves, such as "Mute Bass"
  onPress?: () => void;
  children: ReactNode;
  popoverTarget?: string;
  title?: string;
  "data-item"?: boolean;
}) {
  return (
    <button type="button" className={`button ${kind}${small ? " small" : ""}${hollow ? " hollow" : ""}${waiting ? " waiting" : ""}`} aria-pressed={on} aria-label={label}
      disabled={disabled} {...rest} {...hinted(title, label)} {...cannotYet(cannot, onPress)}>
      {kind === "alarm" && <span className="dot" aria-hidden />}
      {children}
      {keys && <kbd>{keys}</kbd>}
    </button>
  );
}

/** Mute goes hollow and says "Muted". Solo fills. So they differ in more than their word. Both say what's heard, and while a
 *  change waits to press Mute or let it go, its edge is dashed. */
export function Mute({ track, on, back, coming, cannot, onPress }: { track: string; on: boolean; back?: Back; coming?: Setting["coming"]; cannot?: string; onPress: () => void }) {
  const next = useComing({ coming }), later = next && mutingLine(next);
  const said = `Mute ${track}` + (isOff({ back }) ? `, ${offWords(back!)}` : "") + (later ? `. ${later}.` : "");
  const { props, menu } = useBackMenu(`Mute ${track}`, undefined, back);
  return <><button type="button" className={"button small mute hollow" + (later ? " waiting" : "")} aria-pressed={on} aria-label={said} {...hinted(later ?? (isOff({ back }) ? said : undefined), said)} {...cannotYet(cannot, onPress)} {...props}>{on ? "Muted" : "Mute"}</button>{menu}</>;
}
export function Solo({ track, on, cannot, onPress }: { track: string; on: boolean; cannot?: string; onPress: () => void }) {
  return <button type="button" className="button small solo" aria-pressed={on} aria-label={`Solo ${track}`} {...cannotYet(cannot, onPress)}>Solo</button>;
}

/** One of a few. As `tabs` it switches what's shown, else it sets something. Up to about five: more needs a Menu. */
export function Choices<T extends string>({ label, options, value, keys, tabs, after, hints, onChoose }: {
  label: string;
  options: readonly T[];
  value: T;
  keys?: readonly string[];
  tabs?: boolean;
  after?: Partial<Record<T, ReactNode>>; // said after an option's name, and part of it: "Master clipped"
  hints?: Partial<Record<T, string>>; // what the bar at the bottom says of an option
  onChoose: (value: T) => void;
}) {
  const arrows = useArrows<HTMLDivElement>("row");
  return (
    <div className="choices" role={tabs ? "tablist" : "radiogroup"} aria-label={label} {...arrows}>
      {options.map((o, i) => (
        <button key={o} type="button" data-item data-chosen={o === value} {...hinted(hints?.[o], o)} role={tabs ? "tab" : "radio"}
          {...(tabs ? { "aria-selected": o === value } : { "aria-checked": o === value })} onClick={() => onChoose(o)}>
          {after?.[o] ? <span>{o} {after[o]}</span> : o}
          {keys?.[i] && <kbd aria-hidden>{keys[i]}</kbd>}
        </button>
      ))}
    </div>
  );
}

/** One of many. It's the Mac's own menu, so it works as every other one does. */
export function Menu<T extends string>({ label, options, value, small, disabled, onChoose }: {
  label: string;
  options: readonly (T | { name: T; not: string })[]; // `not`: why it can't be chosen, such as "would make a loop"
  value: T;
  small?: boolean; // in a heading. It gives way: a long choice ends in "…"
  disabled?: boolean;
  onChoose: (value: T) => void;
}) {
  return (
    <span className={"menu" + (small ? " small" : "")}>
      <select aria-label={label} value={value} disabled={disabled} onChange={(e) => onChoose(e.target.value as T)}>
        {options.map((o) => (typeof o === "string" ? <option key={o}>{o}</option> : <option key={o.name} value={o.name} disabled>{`${o.name} (${o.not})`}</option>))}
      </select>
    </span>
  );
}

/** Typed text or a number. What's wrong with it goes in `problem`. */
export function Field({ label, name, value, unit, placeholder, problem, search, hideLabel, maxLength, describedBy, onChange, onEnter }: {
  label: string;
  name?: string; // what it's called where the label isn't seen beside its heading, such as "Tempo now" for "Now"
  value: string;
  unit?: string; // "bars", "%"
  placeholder?: string;
  problem?: string;
  search?: boolean;
  hideLabel?: boolean; // only when it's plain from what's around it
  maxLength?: number; // more can't be typed
  describedBy?: string; // the id of words near it that are read after its name
  onChange: (value: string) => void;
  onEnter?: () => void;
}) {
  const id = useId();
  return (
    <div className="field">
      {!hideLabel && <label htmlFor={id}>{label}</label>}
      <span className={"box" + (unit ? " number" : "")}>
        <input id={id} type={search ? "search" : "text"} inputMode={unit ? "decimal" : undefined} value={value} placeholder={placeholder}
          aria-label={name ?? (hideLabel ? label : undefined)} aria-invalid={problem ? true : undefined} aria-describedby={[describedBy, problem && id + "p"].filter(Boolean).join(" ") || undefined} maxLength={maxLength}
          onChange={(e) => onChange(e.target.value)} onKeyDown={(e) => e.key === "Enter" && onEnter?.()} />
        {unit && <span className="dim">{unit}</span>}
      </span>
      {problem && <p id={id + "p"} className="problem">{problem}</p>}
    </div>
  );
}

/** Plain text on several lines. It fills the height it's given and scrolls inside. It keeps every key to itself, so none
 *  does anything in the window behind it: Escape leaves it, by `onEscape`, and Tab goes on as usual. */
export function TextBox({ ref, label, value, placeholder, note, problem, aloud, onChange, onFocus, onBlur, onEscape }: {
  ref?: Ref<HTMLTextAreaElement>;
  label: string; // it's only read aloud, so say it nearby too
  value: string;
  placeholder?: string;
  note?: string; // under it
  problem?: string; // the same, for what's wrong. It may change with every key, so it isn't read out by itself
  aloud?: string; // what a screen reader is told, each time these words change
  onChange: (value: string) => void;
  onFocus?: () => void;
  onBlur?: () => void;
  onEscape?: () => void;
}) {
  const id = useId();
  return (
    <div className="textbox">
      <textarea ref={ref} aria-label={label} value={value} placeholder={placeholder} aria-invalid={problem ? true : undefined} aria-describedby={problem || note ? id : undefined}
        onChange={(e) => onChange(e.target.value)} onFocus={onFocus} onBlur={onBlur}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key !== "Escape" || e.nativeEvent.isComposing) return;
          e.preventDefault();
          onEscape ? onEscape() : e.currentTarget.blur();
        }} />
      {(problem || note) && <p id={id} className={problem ? "problem" : "dim note"}>{problem || note}</p>}
      <p className="unseen" role="status">{aloud}</p>
    </div>
  );
}

/** Text to copy into another app. `onCopied`: it's on the clipboard now. */
export function CopyBox({ label, text, copies = text, onCopied }: { label: string; text: string; copies?: string; onCopied?: () => void }) { // `copies`: when it isn't what's shown, such as a key shown as dots
  const [copied, setCopied] = useState(false);
  return (
    <div className="copybox">
      <code tabIndex={0} aria-label={label}>{text}</code>
      <Button small onPress={() => void navigator.clipboard.writeText(copies).then(() => { setCopied(true); onCopied?.(); })}>{copied ? "Copied" : "Copy"}</Button>
    </div>
  );
}

/** The heading of a section in a panel, with a count and room for one small control. */
export function Heading({ children, count, action }: { children: ReactNode; count?: number; action?: ReactNode }) {
  return (
    <div className="heading">
      <h2>{children}{!!count && <span className="count">{count}</span>}</h2>
      {action}
    </div>
  );
}

/** A panel that opens from a button. Escape closes it and gives focus back to the button. A click elsewhere closes it too. */
export function Popover({ button, label, kind, small, item, hint, says, children }: {
  button: ReactNode;
  label: string;
  kind?: "plain" | "quiet";
  small?: boolean;
  item?: boolean; // one of a group with useArrows
  hint?: string; // what it does, when the button has only a sign on it, such as "+"
  says?: string; // the same for a button with words that stay its name
  children: ReactNode;
}) {
  const id = useId();
  return (
    <>
      <Button kind={kind} small={small} label={hint} title={hint ?? says} popoverTarget={id} data-item={item || undefined}>{button}</Button>
      <div id={id} className="popover" popover="auto" role="dialog" aria-label={label}
        onToggle={(e) => e.newState === "open" && e.target === e.currentTarget && e.currentTarget.querySelector<HTMLElement>("input, select, button, [tabindex]")?.focus()}>
        {children}
      </div>
    </>
  );
}

/** The same panel under something that's already there, for when another thing opens it. Show it while it's wanted. The keyboard
 *  goes to the control with `data-first`, or else the first one, at once: moved later, it would be taken from who's already on
 *  another. */
export function PanelUnder({ under, label, onClose, children }: { under: HTMLElement; label: string; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const panel = ref.current!;
    (panel.showPopover as (o: { source: HTMLElement }) => void)({ source: under }); // so it's placed by it
    (panel.querySelector<HTMLElement>("[data-first]") ?? panel.querySelector<HTMLElement>("input, select, button, [tabindex]"))?.focus();
    return () => {
      if (document.activeElement === document.body) under.focus();
    };
  }, [under]);
  return <div ref={ref} className="popover" popover="auto" role="dialog" aria-label={label} onToggle={(e) => e.newState === "closed" && e.target === e.currentTarget && onClose()}>{children}</div>;
}

export interface MenuItem { name: string; keys?: string; ticked?: boolean; disabled?: boolean; cannot?: string; heading?: string; onPress: () => void }

function Items({ items, close }: { items: MenuItem[]; close: () => void }) {
  const arrows = useArrows<HTMLDivElement>("list");
  const groups: MenuItem[][] = [];
  items.forEach((m) => (m.heading || !groups.length ? groups.push([m]) : groups.at(-1)!.push(m)));
  return (
    <div role="none" data-marks={items.some((m) => m.ticked !== undefined) || undefined} {...arrows}>
      {groups.map((group) => (
        <div key={group[0]!.name} role="group" aria-label={group[0]!.heading}>
          {group[0]!.heading && <span className="group" aria-hidden>{group[0]!.heading}</span>}
          {group.map((m) => (
            <button key={m.name} type="button" data-item role={m.ticked === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={m.ticked} disabled={m.disabled}
              {...cannotYet(m.cannot, () => { close(); m.onPress(); })}>
              <span className="tick" aria-hidden>{m.ticked ? "✓" : ""}</span><span>{m.name}</span>{m.keys && <kbd aria-hidden>{m.keys}</kbd>}
            </button>
          ))}
        </div>
      ))}
    </div>
  );
}
const focusFirst = (menu: HTMLElement) => menu.querySelector<HTMLElement>("button:not(:disabled)")?.focus();

/** A menu of things to do, from a button. `heading` starts a new group. */
export function Actions({ button, says, label, items, small, menu }: { button: ReactNode; says?: string; label: string; items: MenuItem[]; small?: boolean; menu?: boolean }) { // `menu`: the arrow every menu has
  const id = useId(), ref = useRef<HTMLDivElement>(null);
  return (
    <>
      <Button small={small} label={says} popoverTarget={id}>{button}{menu && <i className="down" aria-hidden />}</Button>
      <div ref={ref} id={id} className="popover actions" popover="auto" role="menu" aria-label={label} onToggle={(e) => e.newState === "open" && focusFirst(e.currentTarget)}>
        <Items items={items} close={() => ref.current?.hidePopover()} />
      </div>
    </>
  );
}

/** The same menu at a point, for a right-click or Cmd+Enter. Show it while there’s a point, and drop it on `onClose`. That
 *  is called from `beforetoggle`, which comes as the menu closes. `toggle` comes later, and until then the menu would still
 *  count as open: opened again at the same point, nothing would show. */
export function ActionsAt({ at, label, items, onClose }: { at: { x: number; y: number }; label: string; items: MenuItem[]; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const menu = ref.current!, before = document.activeElement as HTMLElement | null;
    menu.showPopover();
    menu.style.left = Math.min(at.x, innerWidth - menu.offsetWidth - 8) + "px";
    menu.style.top = Math.min(at.y, innerHeight - menu.offsetHeight - 8) + "px";
    focusFirst(menu);
    return () => {
      if (document.activeElement === document.body) before?.focus(); // unless what was chosen took it, as Rename does
    };
  }, [at.x, at.y]);
  return (
    <div ref={ref} className="popover actions at-pointer" popover="auto" role="menu" aria-label={label} onBeforeToggle={(e) => e.newState === "closed" && onClose()}>
      <Items items={items} close={() => ref.current?.hidePopover()} />
    </div>
  );
}

/** What was pressed, as a menu writes it: "⌘R", "⌥↩", "⌫". */
export function keyName(e: { key: string; code: string; metaKey: boolean; ctrlKey: boolean; altKey: boolean; shiftKey: boolean }) {
  const key = { Enter: "↩", Backspace: "⌫", Delete: "⌫", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→" }[e.key] ?? (e.altKey ? e.code.replace(/^(Key|Digit)/, "") : e.key.toUpperCase());
  return (e.altKey ? "⌥" : "") + (e.shiftKey ? "⇧" : "") + (e.metaKey || e.ctrlKey ? "⌘" : "") + key;
}

/** Right-click or Cmd+Enter opens these. Spread `props` on the thing, and put `menu` beside it. While the thing has the
 *  keyboard, the keys its menu shows work without opening it. */
export function useMenu(label: string, given: MenuItem[] | undefined | ((open: boolean) => MenuItem[] | undefined)) {
  const [at, open] = useState<{ x: number; y: number }>(), items = typeof given === "function" ? given(!!at) : given;
  const props = items && {
    onContextMenu: (e: MouseEvent) => {
      e.preventDefault();
      open({ x: e.clientX, y: e.clientY });
    },
    onKeyDownCapture: (e: KeyboardEvent<HTMLElement>) => {
      const does = items.find((m) => m.keys === keyName(e) && !m.disabled && !m.cannot), opens = keyName(e) === "⌘↩";
      if (!does && !opens) return;
      e.preventDefault();
      e.stopPropagation();
      if (does) return void (e.repeat || does.onPress());
      const r = e.currentTarget.getBoundingClientRect();
      open({ x: r.left + r.width / 2, y: r.top + r.height / 2 });
    },
  };
  return { props, open: !!at, menu: at && items && <ActionsAt at={at} label={label} items={items} onClose={() => open(undefined)} /> };
}

/** A control's menu with the way back in it for as long as there is one. When that goes while the menu is open, its line
 *  stays, grey, and the menu doesn't close under the hand. */
export function useBackMenu(label: string, items: MenuItem[] | undefined, back: Back | undefined) {
  const was = useRef<string>(undefined);
  const made = useMenu(label, (open) => {
    const line = back ? { name: backLine(back), onPress: back.onBack } : open && was.current ? { name: was.current, disabled: true, onPress: () => {} } : undefined;
    return line ? [...(items ?? []), line] : items;
  });
  was.current = back ? backLine(back) : made.open ? was.current : undefined;
  return made;
}

/** The button that's the way back. When it goes and the keyboard was on it, the keyboard goes to `home`, found from it. */
export function BackButton({ name, words, back, home }: { name: string; words: string; back: Back; home: string }) {
  const at = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const span = at.current!, control = span.closest(home);
    return () => { if (span.contains(document.activeElement)) control?.querySelector<HTMLElement>("[role=slider]")?.focus(); };
  }, []);
  return <span ref={at} className="turn-back"><Button small kind="quiet" label={name} onPress={back.onBack}>{words}</Button></span>;
}

/** A name being changed where it stands. Enter or a click elsewhere keeps it, Escape doesn't. When `onDone` answers with
 *  what's wrong, that's said under it and it stays open: a click elsewhere then leaves the old name. */
export function Rename({ label, name, onDone }: { label: string; name: string; onDone: (name: string | undefined) => string | void | Promise<string | void> }) {
  const [text, setText] = useState(name), [problem, setProblem] = useState<string>(), left = useRef(false), box = useRef<HTMLSpanElement>(null), [from] = useState(() => document.activeElement);
  // Set while a key has said to close the field: it puts the keyboard back once the field is gone, however late that is.
  const back = useRef<() => void>(undefined);
  // A frame after that, not at once: the Enter that closed it would press the name it lands on.
  useLayoutEffect(() => () => { const go = back.current; if (go) requestAnimationFrame(go); }, []);
  const leave = (to?: string, byKey?: boolean) => {
    if (left.current) return;
    left.current = true;
    if (byKey) {
      // To where it was, or to the name that stands here again, or to what the field was in.
      const around = box.current?.parentElement, within = around?.parentElement?.closest("[tabindex]");
      back.current = () => {
        if (document.activeElement !== document.body) return;
        const to = from?.isConnected && from !== document.body ? from : (around?.isConnected && around.querySelector("button, [role=slider]")) || within;
        if (to instanceof HTMLElement) to.focus();
      };
    }
    const said = onDone(to?.trim() || undefined);
    if (said instanceof Promise) void said.then((wrong) => settle(wrong, byKey)); else settle(said, byKey);
  };
  const settle = (wrong: string | void, byKey?: boolean) => {
    left.current = !wrong;
    setProblem(wrong || undefined);
    if (!wrong) return;
    back.current = undefined; // it stays open
    if (!byKey) requestAnimationFrame(() => box.current?.querySelector("input")?.focus()); // to put it right, or to leave with one more click
  };
  return (
    <span className="renaming" ref={box}>
      <input className="rename" autoFocus aria-label={label} aria-invalid={problem ? true : undefined} value={text} onFocus={(e) => e.target.select()} onChange={(e) => setText(e.target.value)} onBlur={() => leave(problem ? undefined : text)}
        onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") leave(text, true); if (e.key === "Escape") leave(undefined, true); }} />
      {problem && <span className="problem" role="alert">{problem}</span>}
    </span>
  );
}
