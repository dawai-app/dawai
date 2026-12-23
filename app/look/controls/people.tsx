// Who's here, in the top bar. Each name opens a panel about that person. Names that don't fit go into "2 more".
import { useLayoutEffect, useState, type ReactNode } from "react";
import { Who, type Person } from "../who.tsx";
import { useArrows } from "./arrows.ts";
import { Popover } from "./basic.tsx";

const MOST = 4, GAP = 2;

/** `about` is what a name's panel says. `add` is one button after the names. It never gives way: the names do. */
export function Names({ people, about, add }: { people: Person[]; about: (who: Person) => ReactNode; add?: ReactNode }) {
  const arrows = useArrows<HTMLDivElement>("row"), row = arrows.ref, inMore = useArrows<HTMLDivElement>("list"), [fit, setFit] = useState(MOST);
  // You first, then whoever's working.
  const all = [...people].sort((a, b) => Number(b.shape === 0) - Number(a.shape === 0) || Number(b.is === "working") - Number(a.is === "working"));
  const first = all.slice(0, MOST), rest = all.slice(Math.min(fit, MOST));

  useLayoutEffect(() => {
    const measure = () => {
      const names = [...row.current!.querySelectorAll<HTMLElement>(":scope > .name")].map((e) => e.offsetWidth + GAP), more = row.current!.querySelector<HTMLElement>(":scope > .more-names")!.offsetWidth;
      let room = row.current!.clientWidth, n = 0;
      const total = names.reduce((a, b) => a + b, 0);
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

  const panel = (who: Person, item: boolean) => <Popover item={item} kind="quiet" button={<Who who={who} />} label={who.name}><div className="about">{about(who)}</div></Popover>;
  return (
    <>
      <div className="people" role="group" aria-label="Who’s here" {...arrows}>
        {first.map((p, i) => <span key={p.name} className={"name" + (i < fit ? "" : " no-room")}>{panel(p, i < fit)}</span>)}
        <span className={"more-names" + (rest.length ? "" : " no-room")}>
          <Popover item={rest.length > 0} kind="quiet" button={fit ? `${rest.length} more` : `${all.length} here`} label="Also here">
            <div className="name-list" {...inMore}>{rest.map((p) => <span key={p.name}>{panel(p, true)}</span>)}</div>
          </Popover>
        </span>
      </div>
      {add}
    </>
  );
}
