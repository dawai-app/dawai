// The Clips grid and the buttons of its rows: what can be done there by hand with a clip or a row. It can be dragged to another
// slot, and as in Song nothing is asked until it's let go.
import { cancelItem } from "./leaving.tsx";
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Button, ClipTile, keyName, Rename, useArrows, useMenu, type MenuItem } from "../look/index.ts";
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
      <div className="add-row"><Button small label="Add a scene" title="Add a scene" onPress={() => void add()}>+ Scene</Button></div>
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
      <div {...props}><Button label={name ? `${name}: launch scene ${r + 1}` : `Launch scene ${r + 1}`} title={name} cannot={cannot} onPress={launch}><span>{name ?? r + 1}</span></Button></div>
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

interface Drag { id: string; from: string; to?: string; copy: boolean }

export function ClipGrid({ song, now, act, selected, openSlot, onSelect, onSlot, onShow }: { song: Song; now: Now; act: Act; selected?: string; openSlot: number; onSelect: (track: string) => void; onSlot: (slot: number) => void; onShow?: () => void }) {
  const rows = gridRows(song), tracks = drawn(song), arrows = useArrows<HTMLDivElement>({ columns: tracks.length });
  const [renaming, setRenaming] = useState<string>(), [drag, setDrag] = useState<Drag>(), [, copied] = useState(0), { ask, menu: asks } = useEndings();
  const latest = useRef({ song, act }), stop = useRef<() => void>(undefined), dragged = useRef(false);
  latest.current = { song, act };
  useEffect(() => () => stop.current?.(), []);

  const press = (e: React.PointerEvent, id: string, name: string, from: string) => {
    if (e.button !== 0 || !(e.target as Element).closest("[data-item]")) return;
    let at: Drag = { id, from, copy: e.altKey };
    stop.current = follow(e.nativeEvent, {
      move: (m) => {
        dragged.current = true;
        at = { id, from, to: document.elementFromPoint(m.clientX, m.clientY)?.closest<HTMLElement>(".clips [data-slot]")?.dataset.slot, copy: m.altKey };
        setDrag(at);
      },
      over: (how) => {
        const { song, act } = latest.current, [t, r] = (at.to ?? "").split(":").map(Number), track = drawn(song)[t!];
        if (how !== "done" || !at.to || at.to === from || !track || track.leaving) return setDrag(undefined);
        if (!song.tracks.some((o) => o.clips.some((c) => c?.id === id))) act.lostClip(id, name, at.copy ? "copied" : "moved");
        // The draft stays until the answer, so the clip doesn't jump back for a moment.
        void Promise.resolve(act.slotClip(id, track.id, r!, at.copy)).then(() => setDrag(undefined));
      },
    });
  };

  return (
    <div className="grid" role="group" aria-label="Clips" {...arrows}>
      {Array.from({ length: rows }, (_, r) => tracks.map((t, i) => {
        // One that's only still heard is looked at, and can be cancelled.
        const goes = t.lingering?.find((l) => l.slot === r), why = whyLeaving(t) ?? (goes && whyLeaving({ name: goes.clip.name, leaving: goes.leaving }));
        const c = goes?.clip ?? t.clips[r], id = c?.id, at = slotName([i, r]), waits = t.waiting?.slot === r, show = () => { onSelect(t.id); onSlot(r); onShow?.(); };
        const paste = board.copied && (() => void Promise.resolve(act.pasteSlot(board.copied!, t.id, r)).then(() => toSlot([i, r])));
        const copy = () => {
          const taken = id !== undefined && act.takeClips([id]);
          if (taken) board.copied = taken;
          copied((n) => n + 1);
          return !!taken;
        };
        const remove = (cut?: boolean) => void Promise.resolve(act.removeSlot(id!, cut)).then(() => toSlot([i, r]));
        const menu = goes ? [cancelItem(act, goes.leaving)] : c && !why ? clipMenu({
          view: "Clips", act, id: c.id, open: show, launch: () => { onSelect(t.id); onSlot(r); act.launch(t.id, r); }, rename: () => setRenaming(id), copy, paste, remove: () => remove(),
          sample: { empty: !c.notes.length, ask: () => ask(document.querySelector(`.clips [data-slot="${at}"]`), (tail) => act.sampleRound(c.id!, c.name, tail)) },
          cut: () => { if (copy()) remove(true); },
          duplicate: () => void Promise.resolve(act.duplicateSlot(id!)).then((made) => made && toSlot([i, made.slot])),
        }) : undefined;
        /** ⌥ and an arrow: to the next empty slot that way, so that no step takes a clip's place. */
        const move = (e: KeyboardEvent) => {
          const way = /^⌥([←→↑↓])$/.exec(keyName(e))?.[1];
          if (!way || why || id === undefined || !(e.target as Element).matches("[data-item]")) return;
          e.preventDefault();
          e.stopPropagation();
          if (e.repeat) return;
          const [across, down] = way === "←" ? [-1, 0] : way === "→" ? [1, 0] : way === "↑" ? [0, -1] : [0, 1];
          for (let to = i + across, row = r + down; to >= 0 && to < tracks.length && row >= 0 && row < rows; to += across, row += down) {
            if (tracks[to]!.clips[row] || tracks[to]!.leaving) continue;
            void Promise.resolve(act.slotClip(id, tracks[to]!.id, row)).then(() => toSlot([to, row]));
            return;
          }
        };
        return (
          <Cell key={t.id + r} track={t.id} at={at} empty={c ? undefined : { label: `Empty slot on ${t.name}`, items: paste && !why ? [{ name: "Paste", keys: "⌘V", onPress: paste }] : undefined }}
            drag={drag} replaces={drag?.to === at && drag.from !== at ? c?.name : undefined}
            onPointerDown={id === undefined || why ? undefined : (e) => press(e, id, c!.name, at)} onKeyDown={move}
            // Every press starts anew: after a drag no click comes, as it ends on another slot than it began on.
            onPointerDownCapture={() => { dragged.current = false; }}
            onClickCapture={(e) => { if (dragged.current && e.detail) { e.preventDefault(); e.stopPropagation(); } dragged.current = false; }}>
            <ClipTile why={why} coming={id !== undefined && t.coming?.clips.has(id)} name={c?.name} track={t.colour} trackName={t.name} notes={c && !t.lack?.all ? onRows(t, c.notes) : undefined} length={c?.beats} pitches={c && pitches(t, c.notes)} loading={!!c && !!t.lack && !t.lack.wrong} problem={c && t.lack?.wrong ? t.lack.says : undefined} about={c && t.lack?.why} note={c?.note} hint={notYet(act, "launch") && "dawai can’t launch clips yet. This opens it below."}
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
function Cell({ track, at, empty, drag, replaces, children, ...on }: { track: string; at: string; empty?: { label: string; items?: MenuItem[] }; drag?: Drag; replaces?: string; children: ReactNode } & Pick<React.HTMLAttributes<HTMLDivElement>, "onPointerDown" | "onPointerDownCapture" | "onKeyDown" | "onClickCapture">) {
  const { props, menu } = useMenu(empty?.label ?? "", empty?.items);
  const lifted = drag && !drag.copy && drag.from === at && drag.to !== at;
  return (
    <div className={"cell" + (lifted ? " lifted" : "") + (drag?.to === at && drag.from !== at ? " drop" : "")} data-slot={at} data-drop-track={track} {...props} {...on}>
      {children}
      {replaces !== undefined && <span className="replaces">Replaces {replaces}</span>}
      {menu}
    </div>
  );
}
