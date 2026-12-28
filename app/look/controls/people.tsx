// Who's here, in the top bar. Each name opens a panel about that person. Names that don't fit go into "2 more".
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Who, type Person } from "../who.tsx";
import { useArrows } from "./arrows.ts";
import { Popover } from "./basic.tsx";

const MOST = 4, GAP = 2;

/** `about` is what a name's panel says. `says` is what the bar at the bottom says of a name. `add` is one button after the names. It never gives way: the names do. */
export function Names({ people, about, says, add }: { people: Person[]; about: (who: Person) => ReactNode; says?: (who: Person) => string | undefined; add?: ReactNode }) {
  const arrows = useArrows<HTMLDivElement>("row"), row = arrows.ref, inMore = useArrows<HTMLDivElement>("list"), [fit, setFit] = useState(MOST);
  // While a panel is open the order it had then holds, because moving a name would close its panel. Newcomers go last.
  const held = useRef<{ names: string[]; fit: number }>(undefined), [, look] = useState(0), was = (p: Person) => { const i = held.current?.names.indexOf(p.name) ?? 0; return i < 0 ? Infinity : i; };
  // You first, then the others in the order they came, or names would jump about with every call. With more than there's room
  // for, whoever's working is among the first, in the place of someone who isn't. Those shown before stay if they can.
  const shown = useRef<ReadonlySet<string>>(new Set()), you = (a: Person, b: Person) => Number(b.shape === 0) - Number(a.shape === 0), came = [...people].sort(you);
  const works = (p: Person) => Number(p.is === "working"), there = (p: Person) => Number(shown.current.has(p.name));
  const top = new Set([...came].sort((a, b) => you(a, b) || works(b) - works(a) || there(b) - there(a)).slice(0, MOST));
  const all = held.current ? came.sort((a, b) => (was(a) !== was(b) ? was(a) - was(b) : 0)) : [...came.filter((p) => top.has(p)), ...came.filter((p) => !top.has(p))];
  const first = all.slice(0, MOST), hidden = all.length - Math.min(fit, all.length), rest = all.slice(Math.min(fit, held.current?.fit ?? fit));
  useLayoutEffect(() => { shown.current = new Set(first.map((p) => p.name)); });
  const toggled = () => {
    const open = !!row.current!.querySelector(":popover-open");
    if (open === !!held.current) return;
    held.current = open ? { names: all.map((p) => p.name), fit } : undefined;
    // The name it opened from may have given way since.
    if (!open && document.activeElement === document.body) row.current!.querySelector<HTMLElement>(":scope > :not(.no-room) > button[tabindex='0'], :scope > .more-names > button")?.focus();
    look((n) => n + 1);
  };
  // Someone who leaves takes their panel with them, and then nothing says it closed.
  useLayoutEffect(() => { if (held.current) toggled(); });

  useLayoutEffect(() => {
    const measure = () => {
      const names = [...row.current!.querySelectorAll<HTMLElement>(":scope > .name")].map((e) => e.offsetWidth + GAP), more = row.current!.querySelector<HTMLElement>(":scope > .more-names")!.offsetWidth;
      const total = names.reduce((a, b) => a + b, 0);
      // As wide as all the names, whatever's shown, or what fits would depend on itself. In less room it gives way.
      row.current!.style.width = `${total + (all.length > names.length ? more : -GAP)}px`;
      let room = row.current!.clientWidth, n = 0;
      if (all.length <= names.length && total - GAP <= room) n = names.length;
      else for (room -= more; n < names.length && names[n]! <= room; n++) room -= names[n]!;
      setFit(n);
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(row.current!);
    row.current!.querySelectorAll(":scope > *").forEach((e) => watch.observe(e));
    return () => watch.disconnect();
  }, [all.length, first.map((p) => p.name).join("\n")]);

  const panel = (who: Person, item: boolean) => <Popover item={item} kind="quiet" button={<Who who={who} presence />} label={who.name} says={says?.(who)}><div className="about">{about(who)}</div></Popover>;
  return (
    <>
      <div className="people" role="group" aria-label="Who’s here" {...arrows} onToggle={toggled}>
        {first.map((p, i) => <span key={p.name} className={"name" + (i < fit ? "" : " no-room")}>{panel(p, i < fit)}</span>)}
        <span className={"more-names" + (hidden ? "" : " no-room")}>
          <Popover item={hidden > 0} kind="quiet" label="Also here" button={
            // As wide whatever it says, or what fits would depend on what it says, and that on what fits.
            <span className="widest"><span>{fit ? `${hidden} more` : <>{all.length}<b className="here"> here</b></>}</span><i aria-hidden>{all.length} more</i><i aria-hidden>{all.length} here</i></span>}>
            <div className="name-list" {...inMore}>{rest.map((p) => <span key={p.name}>{panel(p, true)}</span>)}</div>
          </Popover>
        </span>
      </div>
      {add}
    </>
  );
}
