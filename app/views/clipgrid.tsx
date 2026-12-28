// The Clips grid and the buttons of its rows: what can be done there by hand with a clip or a row. It can be dragged to another
// slot, and as in Song nothing is asked until it's let go.
import { cancelItem } from "./leaving.tsx";
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Button, ClipTile, keyName, Rename, useArrows, useMenu, useSelectable, useSeveral, type MenuItem } from "../look/index.ts";
import { clipMenu } from "./clipmenu.ts";
import { follow } from "./drag.ts";
import { closes, drawn, notYet, onRows, pitches, unheard, whyLeaving, type Act, type Now, type Song } from "./model.ts";
import { board } from "./picked.ts";
import { useEndings } from "./taking.tsx";

export const gridRows = (song: Song) => Math.max(1, song.rows?.length ?? 0, ...drawn(song).map((t) => t.clips.length), ...drawn(song).flatMap((t) => t.lingering?.map((l) => (l.slot ?? -1) + 1) ?? []));

/** The keyboard goes to that row's button, once it's drawn. */
const toRow = (id: string) => requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(`.clips [data-row="${CSS.escape(id)}"] button`)?.focus()));

/** The name a person gave a row. One that dawai named, "Scene 3" or an older "Row 3", reads as "Scene 3". */
const given = (name: string | undefined) => (name === undefined || /^(Row|Scene) \d+$/.test(name) ? undefined : name);

/** The number of the open slot's row, from 0. It goes with its row when rows move, or one above goes. */
export function useOpenSlot(rows: Song["rows"]) {
  const [slot, setSlot] = useState(0), [seen, see] = useState<{ slot: number; row?: string }>({ slot });
  const row = rows?.[slot]?.id, moved = seen.slot === slot && seen.row !== undefined && seen.row !== row ? (rows?.findIndex((r) => r.id === seen.row) ?? -1) : -1;
  if (moved >= 0) setSlot(moved);
  else if (seen.slot !== slot || seen.row !== row) see({ slot, row });
  return [slot, setSlot] as const;
}

export function RowHeads({ song, act }: { song: Song; act: Act }) {
  const [naming, setNaming] = useState<string>(), adding = useRef(false);
  const add = async () => {
    if (adding.current) return;
    adding.current = true;
    const id = await act.addRow();
    adding.current = false;
    if (id) setNaming(id);
  };
  return (
    <div className="rows">
      {Array.from({ length: gridRows(song) }, (_, r) => {
        const row = song.rows?.[r];
        return <RowHead key={row?.id ?? r} r={r} row={row} rows={song.rows ?? []} empty={!song.tracks.some((t) => t.clips[r])} act={act} naming={!!row && naming === row.id} onNaming={(on) => setNaming(on ? row?.id : undefined)} />;
      })}
      <div className="add-row"><Button small label="Add a scene" onPress={() => void add()}>+ Scene</Button></div>
    </div>
  );
}

function RowHead({ r, row, rows, empty, act, naming, onNaming }: { r: number; row?: { id: string; name: string }; rows: readonly { id: string }[]; empty: boolean; act: Act; naming: boolean; onNaming: (on: boolean) => void }) {
  const name = given(row?.name), cannot = notYet(act, "launchRow"), launch = () => act.launchRow(r);
  const called = name ?? `Scene ${r + 1}`, { ask, menu: asks } = useEndings();
  const { props, menu } = useMenu(called, [
    { name: "Launch", keys: "↩", cannot, onPress: launch },
    { name: "Add to Song", cannot: empty ? "This scene is empty." : undefined, onPress: () => row && act.putRowInSong(row.id, called) },
    ...(row ? [
      { name: "Rename", keys: "⌘R", onPress: () => onNaming(true) },
      { name: "Duplicate", keys: "⌘D", onPress: () => void Promise.resolve(act.duplicateRow(row.id, called)).then((made) => made && toRow(made)) },
      { name: "Move up", keys: "⌥↑", disabled: r === 0, onPress: () => void Promise.resolve(act.moveRow(row.id, called, true)).then(() => toRow(row.id)) },
      { name: "Move down", keys: "⌥↓", disabled: r >= rows.length - 1, onPress: () => void Promise.resolve(act.moveRow(row.id, called, false)).then(() => toRow(row.id)) },
      { name: "Bounce to sample…", cannot: notYet(act, "sampleRound") ?? (empty ? "This scene has no clips." : undefined), onPress: () => ask(document.querySelector(`.clips [data-row="${CSS.escape(row.id)}"]`), (tail) => act.sampleRound(row.id, called, tail)) },
      // The keyboard goes to the row that takes its place, or the one above.
      { name: "Remove", keys: "⌫", onPress: () => void Promise.resolve(act.removeRow(row.id, called)).then(() => { const next = rows[r + 1] ?? rows[r - 1]; if (next) toRow(next.id); }) },
    ] : []),
  ]);
  return (
    <div className="row-launch" data-row={row?.id}>
      {/* The menu's keys are the button's alone: Enter in the name field doesn't launch. */}
      <div {...props}><Button label={name ? `${name}: launch scene ${r + 1}` : `Launch scene ${r + 1}`} cannot={cannot} onPress={launch}><span>{name ?? r + 1}</span></Button></div>
      {menu}
      {asks}
      {naming && row && (
        <div className="renaming">
          <Rename label="Scene name" name={name ?? ""} onDone={(to) => closes(to && to !== row.name ? act.renameRow(row.id, to) : undefined, () => onNaming(false))} />
        </div>
      )}
    </div>
  );
}

type At = readonly [track: number, row: number];
const slotName = ([t, r]: At) => `${t}:${r}`;
/** The keyboard goes to what's in that slot, once it's drawn. */
const toSlot = (at: At) => requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector<HTMLElement>(`.clips [data-slot="${slotName(at)}"] [data-item]`)?.focus()));

/** What a clip is among what can be selected. */
const keyOf = (id: string) => `clip:${id}`;

/** A clip that's being dragged: the slot it's from, and the one it would go to. */
interface Lift { id: string; name: string; from: At; to: At }
/** What's dragged: the one that was pressed, or all that are selected. `clips` is empty where they can't go. */
interface Drag { clips: readonly Lift[]; copy: boolean }

/** Where they go if they all go so far across and down. */
const carried = (all: readonly Omit<Lift, "to">[], across: number, down: number): Lift[] => all.map((c) => ({ ...c, to: [c.from[0] + across, c.from[1] + down] }));

export function ClipGrid({ song, now, act, selected, openSlot, onSelect, onSlot, onShow }: { song: Song; now: Now; act: Act; selected?: string; openSlot: number; onSelect: (track: string) => void; onSlot: (slot: number) => void; onShow?: () => void }) {
  const rows = gridRows(song), tracks = drawn(song), arrows = useArrows<HTMLDivElement>({ columns: tracks.length });
  const [renaming, setRenaming] = useState<string>(), [drag, setDrag] = useState<Drag>(), [, copied] = useState(0), { ask, menu: asks } = useEndings();
  const latest = useRef({ song, act }), stop = useRef<() => void>(undefined), dragged = useRef(false);
  latest.current = { song, act };
  useEffect(() => () => stop.current?.(), []);

  const { store, keys } = useSeveral(), chosen = keys.flatMap((k) => (k.startsWith("clip:") ? [k.slice(5)] : []));
  const select = (ids: Iterable<string>) => store?.choose([...ids].map(keyOf));
  /** Each of these that's in the grid, with its name and slot. */
  const lifts = (ids: readonly string[]) => ids.flatMap((id): Omit<Lift, "to">[] => {
    const all = drawn(latest.current.song), t = all.findIndex((x) => x.clips.some((c) => c?.id === id));
    if (t < 0) return [];
    const r = all[t]!.clips.findIndex((c) => c?.id === id);
    return [{ id, name: all[t]!.clips[r]!.name, from: [t, r] }];
  });
  const takes = (ids: readonly string[]) => {
    const taken = act.takeClips(ids);
    if (taken) board.copied = taken;
    copied((n) => n + 1);
    return !!taken;
  };
  /** All that are selected go, and the keyboard stays on that slot. */
  const removeAll = (at: At, cut?: boolean) => {
    const ids = chosen;
    store?.clear();
    void Promise.resolve(act.removeSlots(ids, cut)).then(() => toSlot(at));
  };

  const press = (e: React.PointerEvent, id: string, name: string, from: At) => {
    if (e.button !== 0 || !(e.target as Element).closest("[data-item]")) return;
    // Asked of the store: a press on one that isn't selected has just let all go.
    const held = !!store?.has(keyOf(id)), all = held ? lifts(store!.keys.map((k) => k.slice(5))) : [{ id, name, from }], { shiftKey } = e;
    let at: Drag = { clips: [], copy: e.altKey };
    stop.current = follow(e.nativeEvent, {
      move: (m) => {
        dragged.current = true;
        const over = document.elementFromPoint(m.clientX, m.clientY)?.closest<HTMLElement>(".clips [data-slot]")?.dataset.slot?.split(":").map(Number);
        let clips: Lift[] = [];
        if (over) {
          // They keep their places to each other, so all stop where the first would leave the grid.
          const shown = drawn(latest.current.song), size = [shown.length, gridRows(latest.current.song)] as const;
          const by = (part: 0 | 1) => Math.max(-Math.min(...all.map((c) => c.from[part])), Math.min(size[part] - 1 - Math.max(...all.map((c) => c.from[part])), over[part]! - from[part]));
          clips = carried(all, by(0), by(1));
          if (clips.some((c) => shown[c.to[0]]?.leaving) || clips.every((c) => slotName(c.to) === slotName(c.from))) clips = [];
        }
        at = { clips, copy: m.altKey };
        setDrag(at);
      },
      over: (how) => {
        const { song, act } = latest.current, shown = drawn(song);
        // A click on one of the selected is about that one, as in Song.
        if (how === "click" && held && !shiftKey) store!.clear();
        if (how !== "done" || !at.clips.length) return setDrag(undefined);
        const there = at.clips.filter((c) => song.tracks.some((o) => o.clips.some((x) => x?.id === c.id)));
        if (!there.some((c) => c.id === id)) act.lostClip(id, name, at.copy ? "copied" : "moved");
        const to = there.map((c) => ({ id: c.id, track: shown[c.to[0]]!.id, slot: c.to[1] })), [one] = at.clips;
        // The draft stays until the answer, so no clip jumps back for a moment.
        const made = all.length > 1 ? Promise.resolve(act.slotClips(to, at.copy)).then((copies) => { if (copies) select(copies); })
          : Promise.resolve(act.slotClip(id, shown[one!.to[0]]!.id, one!.to[1], at.copy));
        void made.then(() => setDrag(undefined));
      },
    });
  };

  return (
    <div className={"grid" + (drag ? " carrying" : "")} role="group" aria-label="Clips" {...arrows}>
      {Array.from({ length: rows }, (_, r) => tracks.map((t, i) => {
        // One that's only still heard is looked at, and can be cancelled.
        const goes = t.lingering?.find((l) => l.slot === r), why = whyLeaving(t) ?? (goes && whyLeaving({ name: goes.clip.name, leaving: goes.leaving }));
        const c = goes?.clip ?? t.clips[r], id = c?.id, here: At = [i, r], at = slotName(here), waits = t.waiting?.slot === r, show = () => { onSelect(t.id); onSlot(r); onShow?.(); };
        const can = !!store && !why && id !== undefined, isChosen = can && chosen.includes(id), many = isChosen && chosen.length > 1 ? chosen.length : 0;
        const paste = board.copied && (() => void Promise.resolve(act.pasteSlot(board.copied!, t.id, r)).then((made) => { if (made) select(made); toSlot(here); }));
        const copy = () => id !== undefined && takes(many ? chosen : [id]);
        const remove = (cut?: boolean) => (many ? removeAll(here, cut) : void Promise.resolve(act.removeSlot(id!, cut)).then(() => toSlot(here)));
        const menu = goes ? [cancelItem(act, goes.leaving)] : c && !why ? clipMenu({
          view: "Clips", act, id: c.id, open: show, launch: () => { onSelect(t.id); onSlot(r); act.launch(t.id, r); }, rename: () => setRenaming(id), copy, paste, remove: () => remove(),
          sample: { empty: !c.notes.length, ask: () => ask(document.querySelector(`.clips [data-slot="${at}"]`), (tail) => act.sampleRound(c.id!, c.name, tail)) },
          cut: () => { if (copy()) remove(true); },
          duplicate: () => void Promise.resolve(act.duplicateSlot(id!)).then((made) => made && toSlot([i, made.slot])),
          many, select: can ? { name: isChosen ? "Deselect" : "Select", onPress: () => store.toggle(keyOf(id)) } : undefined,
        }) : undefined;
        /** ⌥ and an arrow: to the next empty slot that way, so that no step takes a clip's place. ⇧ and an arrow selects. */
        const move = (e: KeyboardEvent) => {
          const name = keyName(e), [, how, way] = /^([⌥⇧])([←→↑↓])$/.exec(name) ?? [];
          if (!(e.target as Element).matches("[data-item]")) return;
          const mine = () => { e.preventDefault(); e.stopPropagation(); };
          // An empty slot has no menu of a clip's, so what's done to the selected is asked for here.
          if (!c && chosen.length && (name === "⌘C" || name === "⌘X" || name === "⌫")) {
            mine();
            if (e.repeat) return;
            if (name === "⌘C") takes(chosen);
            else if (name === "⌫") removeAll(here);
            else if (takes(chosen)) removeAll(here, true);
            return;
          }
          if (!way) return;
          const [across, down] = way === "←" ? [-1, 0] : way === "→" ? [1, 0] : way === "↑" ? [0, -1] : [0, 1];
          const inside = ([t, r]: At) => t >= 0 && t < tracks.length && r >= 0 && r < rows;
          if (how === "⇧") {
            mine();
            const next: At = [i + across, r + down];
            if (e.repeat || !inside(next)) return;
            const there = tracks[next[0]]!.leaving ? undefined : tracks[next[0]]!.clips[next[1]]?.id;
            const more = [...(can ? [id] : []), ...(there === undefined ? [] : [there])];
            if (more.length) select([...chosen, ...more]);
            // At once, not once it's drawn: it's there already, and the next arrow goes on from it.
            return void document.querySelector<HTMLElement>(`.clips [data-slot="${slotName(next)}"] [data-item]`)?.focus();
          }
          if (why || id === undefined) return;
          mine();
          if (e.repeat) return;
          const all = lifts(many ? chosen : [id]), going = new Set(all.map((x) => x.id));
          for (let k = 1; ; k++) {
            const to = carried(all, across * k, down * k);
            if (!to.every((x) => inside(x.to))) return;
            if (!to.every((x) => { const track = tracks[x.to[0]]!, there = track.clips[x.to[1]]; return !track.leaving && (!there || going.has(there.id!)); })) continue;
            const next = to.find((x) => x.id === id)!.to;
            void Promise.resolve(many ? act.slotClips(to.map((x) => ({ id: x.id, track: tracks[x.to[0]]!.id, slot: x.to[1] }))) : act.slotClip(id, tracks[next[0]]!.id, next[1])).then(() => toSlot(next));
            return;
          }
        };
        // What the drag does to this slot: it takes a clip, or the one here leaves it.
        const coming = drag?.clips.find((x) => slotName(x.to) === at && slotName(x.from) !== at);
        const lifted = !!drag && !drag.copy && !coming && drag.clips.some((x) => slotName(x.from) === at && slotName(x.to) !== at);
        // A clip that's moving away makes room by itself.
        const replaces = coming && (drag!.copy || !drag!.clips.some((x) => x.id === id)) ? c?.name : undefined;
        return (
          <Cell key={t.id + r} track={t.id} at={at} empty={c ? undefined : { label: `Empty slot on ${t.name}`, items: paste && !why ? [{ name: "Paste", keys: "⌘V", onPress: paste }] : undefined }}
            lifted={lifted} drop={!!coming} replaces={replaces} select={can ? keyOf(id) : undefined}
            onPointerDown={id === undefined || why ? undefined : (e) => press(e, id, c!.name, here)} onKeyDown={move}
            // Every press starts anew: after a drag no click comes, as it ends on another slot than it began on.
            onPointerDownCapture={() => { dragged.current = false; }}
            // Nor does a click with Shift launch: it selects.
            onClickCapture={(e) => { if (e.detail && (dragged.current || (e.shiftKey && can))) { e.preventDefault(); e.stopPropagation(); } dragged.current = false; }}>
            <ClipTile select={can ? keyOf(id) : undefined} selected={isChosen} why={why} coming={id !== undefined && t.coming?.clips.has(id)} name={c?.name} track={t.colour} trackName={t.name} notes={c && !t.lack?.all ? onRows(t, c.notes) : undefined} length={c?.beats} pitches={c && pitches(t, c.notes)} loading={!!c && !!t.lack && !t.lack.wrong} problem={c && t.lack?.wrong ? t.lack.says : undefined} about={c && t.lack?.why} note={c?.note} hint={notYet(act, "launch") && "dawai can’t launch clips yet. This opens it below."}
              playing={t.launched === r} unheard={unheard(t)} at={() => (c ? now.clipAt(t, c) : 0)} open={!goes && selected === t.id && openSlot === r}
              waiting={goes ? { who: goes.leaving.who, text: goes.leaving.words.replace("Goes at bar ", "Goes at "), said: goes.leaving.words } : waits ? t.waiting : t.waiting?.slot === "stop" && t.launched === r ? t.waiting : undefined}
              onPress={() => { onSelect(t.id); onSlot(r); if (c && !why) act.launch(t.id, r); }} onOpen={c && !goes ? show : undefined} onAdd={why ? undefined : () => void act.addClip(t.id, r)}
              menu={menu} />
            {c && id !== undefined && renaming === id && (
              <div className="renaming">
                <Rename label="Clip name" name={c.name} onDone={(name) => closes(name && name !== c.name ? act.renameClip(id, name) : undefined, () => setRenaming(undefined))} />
              </div>
            )}
          </Cell>
        );
      }))}
      {asks}
    </div>
  );
}

/** One slot. An empty one has a menu of its own. */
function Cell({ track, at, empty, lifted, drop, replaces, select, children, ...on }: { track: string; at: string; empty?: { label: string; items?: MenuItem[] }; lifted: boolean; drop: boolean; replaces?: string; select?: string; children: ReactNode } & Pick<React.HTMLAttributes<HTMLDivElement>, "onPointerDown" | "onPointerDownCapture" | "onKeyDown" | "onClickCapture">) {
  const { props, menu } = useMenu(empty?.label ?? "", empty?.items);
  useSelectable(select);
  return (
    <div className={"cell" + (lifted ? " lifted" : "") + (drop ? " drop" : "")} data-slot={at} data-drop-track={track} {...props} {...on}
      // By keyboard it comes wholly into sight: the browser leaves one that's partly under what stays put (#1749).
      onFocus={(e) => { if (e.target.matches(":focus-visible")) e.target.scrollIntoView({ block: "nearest", inline: "nearest" }); }}>
      {children}
      {replaces !== undefined && <span className="replaces">Replaces {replaces}</span>}
      {menu}
    </div>
  );
}
