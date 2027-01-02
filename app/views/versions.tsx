// The song's versions, in the panel under its name: newest first, each to open or rename, and "New version".
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { ActionsAt, Button, Field, Heading, hinted, useArrows } from "../look/index.ts";
import { whenMade } from "./days.ts";
import { versionName, type Act, type Song, type Version } from "./model.ts";

/** Until something that takes long says so, in milliseconds. */
const SOON = 500;

/** Opening a version, here or in Files. `opening`: the one that's being put in, and `long` once that's worth saying. `no`:
 *  why one didn't open. `start` does nothing for one that can't be, and `idle` is whether a press would do something. */
export function useOpening(song: Song, act: Act) {
  const on = song.versions?.on;
  const [opening, open] = useState<number>(), [long, slow] = useState(false), [no, refuse] = useState<{ version: number; wrong: string }>();
  const here = useRef(true);
  useEffect(() => { here.current = true; return () => { here.current = false; }; }, []);
  useEffect(() => {
    if (opening === undefined) return;
    const t = setTimeout(() => slow(true), SOON);
    return () => { clearTimeout(t); slow(false); };
  }, [opening]);
  // The one that's open, unchanged, has nothing to put in.
  const idle = (v: Version) => !!act.openVersion && opening === undefined && !v.cant && !(on?.version === v.version && !on.changed);
  const start = async (v: Version) => {
    if (!idle(v)) return;
    refuse(undefined);
    open(v.version);
    const wrong = await act.openVersion!(v.version);
    if (!here.current) return void (wrong && act.notOpened?.(versionName(v), { wrong })); // it was closed meanwhile
    open(undefined);
    if (wrong) refuse({ version: v.version, wrong });
  };
  return { opening, long, no, refuse, idle, start };
}

export function Versions({ song, act, onRename }: { song: Song; act: Act; onRename: (v: Version) => void }) {
  const { versions, on } = song.versions ?? { versions: undefined, on: undefined }, arrows = useArrows<HTMLDivElement>("list");
  const { opening, long, no, idle, start } = useOpening(song, act), [menu, show] = useState<{ version: number; x: number; y: number }>();
  const chosen = menu && versions?.find((v) => v.version === menu.version);
  return (
    <div className="versions">
      <Heading action={<Button small onPress={() => act.newVersion!()}>New version</Button>}>Versions</Heading>
      {versions && !versions.length && <p className="dim">No versions yet</p>}
      {!!versions?.length && <div className="versions-list" {...arrows}>
        {versions.map((v) => {
          const name = versionName(v), is = on?.version === v.version;
          const more = (e: MouseEvent<Element> | KeyboardEvent<Element>) => {
            e.preventDefault();
            if (v.cant) return;
            const r = (e.currentTarget.querySelector(".more") ?? e.currentTarget).getBoundingClientRect();
            show({ version: v.version, x: r.left, y: r.bottom });
          };
          return (
            <div key={v.version} className={"version" + (is ? " on" : "")} data-item data-version={v.version} tabIndex={-1} {...hinted(v.by && v.by !== "You" ? `by ${v.by}` : undefined)}
              onDoubleClick={() => void start(v)} onContextMenu={more}
              onKeyDown={(e) => {
                if (e.key !== "Enter" || e.target !== e.currentTarget) return;
                if (e.metaKey || e.ctrlKey) return more(e);
                e.preventDefault();
                void start(v);
              }}>
              <span className="name" {...((!v.by || v.by === "You") && hinted(name, name))}>{name}</span>
              <span className="does">
                {v.cant ? <span className="dim">{v.cant === "newer" ? "Newer dawai" : "Damaged"}</span>
                  : opening === v.version && long ? <span className="dim" role="status">Opening…</span>
                  : is ? <span>{on!.changed ? "Open now, changed" : "Open now"}</span>
                  : act.openVersion && <Button small label={`Open ${name}`} disabled={opening !== undefined} onPress={() => void start(v)}>Open</Button>}
              </span>
              <span className="when dim">{v.date ? whenMade(v.date) : ""}</span>
              <span className="more">{!v.cant && <Button small kind="quiet" label={`${name} menu`} onPress={() => { const r = document.querySelector(`.songs-panel [data-version="${v.version}"] .more`)!.getBoundingClientRect(); show({ version: v.version, x: r.left, y: r.bottom }); }}>⋯</Button>}</span>
            </div>
          );
        })}
      </div>}
      {no && <p className="problem" role="alert">{no.wrong}</p>}
      {chosen && <ActionsAt at={menu} label={`${versionName(chosen)} menu`} onClose={() => show(undefined)} items={[
        { name: "Open", disabled: !idle(chosen), onPress: () => void start(chosen) },
        { name: "Rename…", onPress: () => onRename(chosen) },
      ]} />}
    </div>
  );
}

/** A version's new name. */
export function RenameVersion({ version, act, onDone }: { version: Version; act: Act; onDone: () => void }) {
  const was = versionName(version), at = useRef<HTMLDivElement>(null);
  const [name, type] = useState(was), [no, refuse] = useState<string>(), [going, go] = useState(false);
  useLayoutEffect(() => { at.current!.querySelector("input")!.select(); }, []);
  const rename = async () => {
    if (going) return;
    // A frame later, or this Enter goes on to press the row that gets the keyboard, and opens it.
    if (name.trim() === was) return void requestAnimationFrame(onDone);
    refuse(undefined);
    go(true);
    const wrong = await act.nameVersion!(version.version, name);
    go(false);
    if (wrong) refuse(wrong); else requestAnimationFrame(onDone);
  };
  return (
    <div ref={at} className="rename-version" onKeyDown={(e) => {
      if (e.key !== "Escape") return;
      e.preventDefault(); // the panel stays: only the field goes
      e.stopPropagation();
      onDone();
    }}>
      <Field label="Name of this version" value={name} maxLength={80} problem={no} onChange={(to) => { if (!going) { refuse(undefined); type(to); } }} onEnter={() => void rename()} />
      <div className="buttons"><Button kind="main" onPress={() => void rename()}>Rename</Button><Button disabled={going} onPress={onDone}>Back</Button></div>
    </div>
  );
}
