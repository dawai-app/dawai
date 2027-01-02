// Master as the last row of Song, always in sight: its level, and its devices in a line with "+ Add". As many devices show
// as fit, whole, and "+3 more" opens Master in the panel below, where all of them are. The line never scrolls: a swipe
// there moves the timeline, as everywhere in Song.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { hinted, Icon, Level, Mute } from "../../look/index.ts";
import { AddPanel } from "../addnode.tsx";
import { useConnects } from "../connecting.tsx";
import { LoudnessButton } from "../loudness.tsx";
import { typing, wayBack, type Master } from "../model.ts";
import type { Part } from "../slot.ts";
import { useMasterMenu } from "./mastermenu.ts";
import { onMaster } from "./onmaster.ts";
import { Gone } from "./panel.tsx";
import "./masterrow.css";

/** `chosen`: the device of Master's that the panel below shows. `onOpen`: its name was pressed, or with `device` one of its
 *  devices. */
export function MasterRow({ part: { song, now, act }, master: m, selected, open, chosen, onOpen }: {
  part: Pick<Part, "song" | "now" | "act">; master: Master; selected: boolean; open: boolean; chosen?: string; onOpen: (device?: string) => void }) {
  const connects = useConnects(), named = useMasterMenu(song);
  return (
    <section className={"master-row" + (selected ? " selected" : "")} aria-label="Master" data-drop-track="main">
      <div className="pair-row">
        <div className="master-head">
          {selected && <i className="master-mark" />}
          <button type="button" className="track-name" data-track-name="main" aria-expanded={open} aria-current={selected || undefined} aria-label="Master: open its panel" onClick={() => onOpen()} {...named.props}>Master</button>
          {named.menu}
          {m.muted && <Mute track="Master" on back={wayBack(act, m.muteBack)} coming={m.muteComing} onPress={() => act.mute("main")} />}
          <LoudnessButton now={now} />
          <Level along="right" select="level:main" name="Master level" value={m.level} start={m.levelStart} round={m.levelRound} at={m.levelAt} cabled={m.levelCabled} says={m.levelSays} mover={m.levelMover} coming={m.levelComing} text={m.levelText} movedBy={m.levelBy} back={wayBack(act, m.levelBack)} meter={now.meter?.("main")} muted={m.muted || m.hushed} clipped={m.clipped} onSeen={act.clearClipped} onTurn={(v) => act.level("main", v)} onType={typing(m.levelRead, (v, exact) => act.level("main", v, exact))} menu={connects.menu({ track: "main", setting: "level" })} />
        </div>
        <Line song={song} act={act} master={m} chosen={chosen} onPress={onOpen} />
      </div>
    </section>
  );
}

const GAP = 4;

/** The devices and racks, "+3 more" and "+ Add". */
function Line({ song, act, master: m, chosen, onPress }: { song: Part["song"]; act: Part["act"]; master: Master; chosen?: string; onPress: (device?: string) => void }) {
  const line = useRef<HTMLDivElement>(null), list = useRef<HTMLDivElement>(null), more = useRef<HTMLButtonElement>(null), plus = useRef<HTMLSpanElement>(null);
  const [adding, setAdding] = useState<HTMLElement>(), [added, setAdded] = useState<string>();
  const items = onMaster(song, m), going = m.lingeringBoxes ?? [];
  const [fit, setFit] = useState(Infinity);
  const measure = () => {
    const all = [...list.current!.children].filter((e) => !e.matches("[popover]")) as HTMLElement[];
    const room = line.current!.clientWidth - (plus.current ? plus.current.offsetWidth + GAP : 0);
    const wide = all.map((e) => e.offsetWidth + GAP);
    let next = all.length;
    if (wide.reduce((a, b) => a + b, -GAP) > room) {
      let used = more.current!.offsetWidth;
      for (next = 0; next < all.length && used + wide[next]! <= room; next++) used += wide[next]!;
    }
    setFit(next);
  };
  const latest = useRef(measure);
  latest.current = measure;
  useLayoutEffect(() => { latest.current(); });
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => latest.current());
    watch.observe(line.current!);
    void document.fonts.ready.then(() => { if (line.current) latest.current(); });
    return () => watch.disconnect();
  }, []);
  // The keyboard goes to what was just added, or to "+3 more" if there's no room for it.
  useEffect(() => {
    const e = added === undefined ? undefined : list.current!.querySelector<HTMLElement>(`[data-holds~="${CSS.escape(added)}"]`);
    if (!e) return;
    (e.matches(".over") ? more.current! : e).focus();
    setAdded(undefined);
  });
  const names = [...items.map((x) => [x.name, x.rack && "rack", x.state].filter(Boolean).join(", ")), ...going.map((b) => `${b.node.name}, ${b.leaving.words}`)];
  const hidden = names.slice(fit), wrong = items.slice(fit).some((x) => x.bad);
  return (
    <div className="master-line" ref={line}>
      <div className="master-devices" ref={list} role="group" aria-label="Master’s devices">
        {items.map((x, i) => (
          <button key={x.id} type="button" data-device={x.id} data-holds={x.holds.join(" ")} className={[x.bad && "bad", x.coming && "coming", i >= fit && "over"].filter(Boolean).join(" ")} aria-pressed={!!chosen && x.holds.includes(chosen)}
            aria-label={x.label} data-some-new={x.someNew} {...hinted(x.title, x.label)} onClick={() => onPress(x.id)}>
            {x.rack && <Icon name="rack" />}<b>{x.name}</b>{x.state && <span>{x.state}</span>}
          </button>
        ))}
        {going.map((b, i) => <span key={b.node.id} className={items.length + i >= fit ? "gone over" : "gone"}><Gone act={act} box={b} /></span>)}
      </div>
      {/* It's always there to be measured. */}
      <button ref={more} type="button" className={"master-more" + (wrong ? " bad" : "") + (hidden.length ? "" : " over")} data-hint={hidden.join(", ")}
        aria-label={`+${hidden.length} more on Master${wrong ? ", not all working" : ""}: ${hidden.join(", ")}`} onClick={() => onPress()}>+{hidden.length} more</button>
      {!!act.addNode && !!song.modules?.length && <span ref={plus} className="master-add"><button type="button" className="button small quiet" aria-label="+ Add to Master" onClick={() => setAdding(plus.current!.querySelector("button")!)}>+ Add</button></span>}
      {adding && <AddPanel under={adding} song={song} track={m} act={act} chosen={chosen} onClose={() => setAdding(undefined)} onAdded={(id) => { setAdding(undefined); setAdded(id); }} />}
    </div>
  );
}
