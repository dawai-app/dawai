// The song's name in the top bar, and the panel it opens: this one's versions (`versions.tsx`), the songs there are, a copy of this one, a new one, and this one's new name, export and About. Another song opens in place of this
// one, and then the whole window begins afresh. So when it works there's nothing left here to say so.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, Field, Heading, off as rests, PanelUnder, useArrows } from "../look/index.ts";
import { notYet, type Act, type NotOpened, type Now, type Saved, type Song, type SongName, type Version } from "./model.ts";
import { RenameVersion, Versions } from "./versions.tsx";

/** The person has chosen another song here, so the keyboard goes to the name of the one that comes. */
let chosen = false;
/** Until something that takes long says so, in milliseconds. */
const SOON = 500;

/** `onExport` and `onAbout` show those at the right. No `onExport`: this song can't be exported. */
export function Songs({ song, now, act, off, saved, onExport, onAbout }: { song: Song; now: Now; act: Act; off: boolean; saved: Saved; onExport?: () => void; onAbout: () => void }) {
  const at = useRef<HTMLSpanElement>(null), [under, open] = useState<HTMLElement>();
  const button = () => at.current!.querySelector("button")!;
  // With little room the button gives way, and then the panel is where it would be.
  const where = () => (getComputedStyle(button()).visibility === "hidden" ? at.current! : button());
  /** "Rename…" in the Mac's menu was pressed, and the panel hasn't opened its form yet. */
  const [wanted, want] = useState(false);
  const renamed = useRef(false);
  useEffect(() => {
    if (under || !renamed.current) return;
    renamed.current = false;
    button().focus({ focusVisible: true } as FocusOptions);
  }, [under]);
  useEffect(() => {
    if (!chosen) return;
    chosen = false;
    if (document.activeElement === document.body) button().focus({ focusVisible: true } as FocusOptions);
  }, []);
  const press = () => { want(false); open((was) => (was || off ? undefined : where())); };
  const latest = useRef(press);
  latest.current = press;
  useEffect(() => {
    // Also from a field. A browser would open a file.
    const key = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== "o" || !(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
      e.preventDefault();
      if (!e.repeat) latest.current();
    };
    addEventListener("keydown", key, true);
    return () => removeEventListener("keydown", key, true);
  }, []);
  const renames = !off && !!act.renameSong;
  useEffect(() => {
    if (!renames) return;
    // File, "Rename…" in the Mac's menu. Taking the event says that it's been heard.
    const asked = (e: Event) => {
      e.preventDefault();
      document.querySelector<HTMLDialogElement>("dialog.shortcuts")?.close();
      want(true);
      open((was) => was ?? where());
    };
    addEventListener("dawai-rename", asked);
    return () => removeEventListener("dawai-rename", asked);
  }, [renames]);
  useEffect(() => { if (off) open(undefined); }, [off]);
  return (
    <span ref={at} className="song-name" {...rests(off)}>
      <Button kind="quiet" label={`${song.name}. Open another, or start a new one.`} title="(⌘O)" onPress={press}><span className="name">{song.name}</span></Button>
      {under && !off && <PanelUnder under={under} label="Songs" onClose={() => open(undefined)}><Panel song={song} now={now} act={act} saved={saved} wanted={wanted} onWanted={() => want(false)} onRenamed={() => { renamed.current = true; open(undefined); }} onExport={onExport && (() => { open(undefined); onExport(); })} onAbout={() => { open(undefined); onAbout(); }} /></PanelUnder>}
    </span>
  );
}

/** Whether something has gone on for so long that it's worth saying. */
function useLong(on: boolean) {
  const [long, set] = useState(false);
  useEffect(() => {
    if (!on) return;
    const t = setTimeout(() => set(true), SOON);
    return () => { clearTimeout(t); set(false); };
  }, [on]);
  return on && long;
}

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
/** "New song", or "New song 2" if there's one already. */
export function freeName(names: readonly string[], base = "New song") {
  for (let n = 1; ; n++) { const name = n > 1 ? `${base} ${n}` : base; if (!names.some((o) => same(o, name))) return name; }
}

type Going = { name: string; is: "open" | "new" | "copy" | "rename" };
/** A name has 80 characters at most, so a long one is cut before " copy 2". */
const copyOf = (name: string) => `${[...name].slice(0, 72).join("").trimEnd()} copy`;

type PanelProps = { song: Song; now: Now; act: Act; saved: Saved; wanted: boolean; onWanted: () => void; onRenamed: () => void; onExport?: () => void; onAbout: () => void };
function Panel({ song, now, act, saved, wanted, onWanted, onRenamed, onExport, onAbout }: PanelProps) {
  const panel = useRef<HTMLDivElement>(null);
  const [all, list] = useState<readonly SongName[] | { wrong: string }>(), [asked, ask] = useState(0);
  const [name, type] = useState<string>(), [of, copying] = useState<string>(), [renaming, rename] = useState(false), [no, refuse] = useState<Going & NotOpened>(), [going, go] = useState<Going>();
  /** The version whose name is being changed, and the one to go back to after. */
  const [version, renameVersion] = useState<Version>(), renamedVersion = useRef<number>(undefined);
  useLayoutEffect(() => {
    if (version || renamedVersion.current === undefined) return;
    panel.current?.querySelector<HTMLElement>(`[data-version="${renamedVersion.current}"]`)?.focus();
    renamedVersion.current = undefined;
  }, [version]);
  const songs = all && !("wrong" in all) ? all : [], looks = useLong(!all), opens = useLong(!!going), arrows = useArrows<HTMLDivElement>("list");
  const first = () => panel.current?.querySelector<HTMLElement>(".rows [data-item]") ?? panel.current?.querySelector(".rows button");
  const here = useRef(true);
  useEffect(() => { here.current = true; return () => { here.current = false; }; }, []);
  // Each time it's opened, and after a refusal: a song may have been made since.
  useEffect(() => {
    let still = true;
    void Promise.resolve(act.songs?.()).then((got) => { if (still) list(got ?? { wrong: "dawai didn’t answer. Close this and open it again." }); });
    return () => { still = false; };
  }, [asked]);
  // Once the songs are here the keyboard goes to the first that can be opened, unless it's been used meanwhile.
  const [used, use] = useState(false);
  useLayoutEffect(() => { if (all && !used && name === undefined) first()?.focus(); }, [all]);
  const start = async (what: Going) => {
    if (going) return;
    refuse(undefined);
    go(what);
    chosen = true;
    const wrong = await (what.is === "new" ? act.newSong : what.is === "copy" ? act.copySong : act.openSong)?.(what.name);
    if (!wrong) return; // the other song is on its way, and all of this goes
    chosen = false;
    if (!here.current) return act.notOpened?.(what.name, wrong); // it was closed meanwhile
    go(undefined);
    refuse({ ...what, ...wrong });
    ask((n) => n + 1);
  };
  const field = (of?: string) => { if (going) return; refuse(undefined); rename(false); copying(of); type(freeName(songs.map((s) => s.name), of === undefined ? undefined : copyOf(of))); };
  const renameForm = () => { if (going) return; refuse(undefined); copying(undefined); rename(true); type(song.name); };
  useEffect(() => {
    if (!wanted) return;
    onWanted();
    use(true);
    renameVersion(undefined);
    renameForm();
  }, [wanted]);
  const back = () => {
    if (going) return;
    refuse(undefined);
    type(undefined);
    rename(false);
    if (renaming) return void requestAnimationFrame(() => panel.current?.querySelector<HTMLElement>(".rename-song")?.focus());
    if (of === undefined) use(false);
    requestAnimationFrame(() => (of === undefined ? first() : panel.current?.querySelector<HTMLElement>(".copy-it button"))?.focus());
  };
  const giveName = async () => {
    if (going || unsaved) return;
    const to = name!;
    // Nothing to do, and nothing for History. A frame later, or this Enter goes on to press the name in the top bar, which opens the panel again.
    if (to.trim() === song.name) return void requestAnimationFrame(onRenamed);
    refuse(undefined);
    go({ name: to, is: "rename" });
    const wrong = await act.renameSong!(to);
    if (!here.current) return wrong && act.notRenamed?.(wrong); // it was closed meanwhile
    if (!wrong) return onRenamed();
    go(undefined);
    refuse({ name: to, is: "rename", ...wrong, field: true });
  };
  const make = () => void (renaming ? giveName() : start({ name: name!, is: of === undefined ? "new" : "copy" }));
  // dawai would refuse it: the song is saved before another one opens.
  const unsaved = typeof saved === "object" ? `This song can’t be saved now, so it stays open. ${saved.failing}` : undefined;
  useLayoutEffect(() => { if (name !== undefined) panel.current!.querySelector("input")!.select(); }, [name === undefined, renaming]);
  const { others, open } = { others: songs.filter((s) => !s.open).sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true })), open: songs.find((s) => s.open) };
  const wait = going ? { "aria-disabled": true } : {}, wrong = no && <p className="problem" role="alert">{no.wrong}</p>;
  return (
    <div ref={panel} className={"songs-panel" + (going ? " going" : "") + (act.newVersion ? " versioned" : "")} onKeyDown={(e) => {
      use(true);
      if (e.key !== "Escape" || name === undefined) return;
      e.preventDefault(); // the panel stays: only the field goes
      e.stopPropagation();
      back();
    }}>
      {version ? <RenameVersion version={version} act={act} onDone={() => { renamedVersion.current = version.version; renameVersion(undefined); }} /> : name === undefined ? (<>
        {act.newVersion && <><Versions song={song} act={act} onRename={(v) => { use(true); renameVersion(v); }} /><hr /></>}
        <Heading>Songs</Heading>
        <Hints song={song} now={now} act={act} />
        <div className="rows" {...arrows}>
          <div className="names">
            {open && <div className="one">
              <span className="name" data-hint={open.name}>{open.name}</span><span className="dim">Open</span>
              {act.copySong && <span className="copy-it"><Button kind="quiet" small label={`Make a copy of ${open.name}`} disabled={!!going} cannot={unsaved} onPress={() => field(open.name)}>Make a copy</Button></span>}
            </div>}
            {others.map((s) => {
              const mine = going?.name === s.name;
              return <div key={s.name}><button type="button" className="one" data-item {...wait} onClick={() => void start({ name: s.name, is: "open" })}><span className="name">{s.name}</span>{mine && opens && <span className="dim" role="status">Opening…</span>}</button>{no?.name === s.name && wrong}</div>;
            })}
          </div>
          {no && !others.some((s) => s.name === no.name) && wrong}
          {looks && <p className="dim" role="status">Looking for your songs…</p>}
          {all && "wrong" in all && <p className="problem" role="alert">{all.wrong}</p>}
          <hr />
          <button type="button" className="one new-song" data-item {...wait} onClick={() => field()}>New song</button>
          {act.renameSong && <button type="button" className="one rename-song" data-item {...wait} onClick={renameForm}>Rename…</button>}
          {onExport && <button type="button" className="one" data-item {...wait} onClick={() => !going && onExport()}>Export…</button>}
          <button type="button" className="one" data-item {...wait} onClick={() => !going && onAbout()}>About this song…</button>
        </div>
      </>) : (<>
        <Field label={renaming ? "Name of this song" : of === undefined ? "Name of the new song" : "Name of the copy"} value={name} problem={no?.name === undefined || !no.field ? undefined : no.wrong} onChange={(to) => { if (!going) { refuse(undefined); type(to); } }} onEnter={make} />
        {of !== undefined && <p className="dim">This opens the copy. “{of}” stays as it is.</p>}
        <div className="buttons"><Button kind="main" cannot={renaming ? unsaved && `This song can’t be saved now. ${(saved as { failing: string }).failing}` : undefined} onPress={make}>{renaming ? "Rename" : opens ? "Opening…" : of === undefined ? "Create" : "Make a copy"}</Button><Button disabled={!!going} onPress={back}>Back</Button></div>
        {no && !no.field && wrong}
        {!renaming && <Hints song={song} now={now} act={act} />}
      </>)}
    </div>
  );
}

/** What changes with another song, and only what's true now. */
function Hints({ song, now, act }: { song: Song; now: Now; act: Act }) {
  const agents = song.people.filter((p) => p.shape !== 0).map((p) => p.name), launched = song.tracks.some((t) => typeof t.launched === "number");
  const all = [
    now.playing && "Opening another song stops playback.",
    launched && !notYet(act, "keep") && "Launched clips aren’t in Song: capture them first.",
    agents.length > 0 && `${agents.length > 1 ? `${agents.slice(0, -1).join(", ")} and ${agents.at(-1)} come` : `${agents[0]} comes`} along.`,
  ].filter((x) => typeof x === "string");
  return all.length > 0 && <div className="hints">{all.map((x) => <p key={x} className="dim">{x}</p>)}</div>;
}
