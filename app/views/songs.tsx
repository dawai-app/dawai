// The song's name in the top bar, and the small menu it opens: where the song is, its versions (`versions.tsx`), a new song
// (`songform.tsx`), one of the last ones (`recent.tsx`), and this one's "Save as", new name, export and About. Also what the Mac's
// menu asks of these. Another song opens in place of this one, and then the whole window begins afresh. So when it works
// there's nothing left here to say so.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, Icon, off as rests, PanelUnder, useArrows } from "../look/index.ts";
import type { Act, InFolder, Now, Picking, RecentSong, Saved, Song, Version } from "./model.ts";
import { Recent, type NotFound } from "./recent.tsx";
import { SongForm, type Asked, type SaveAs, type SavingAs } from "./songform.tsx";
import { RenameVersion, Versions } from "./versions.tsx";

declare global {
  interface Window {
    /** For the Mac app, whose File menu has "Open Recent": see shell/main.ts. */
    dawaiRecent?: () => Promise<readonly RecentSong[] | null>;
  }
}

/** Said in the console when the list of recent songs can be asked for: see shell/main.ts. */
const RECENT = "dawai: recent songs";

/** The person has chosen another song here, so the keyboard goes to the name of the one that comes. */
let chosen = false;
const choosing = (is: boolean) => { chosen = is; };

/** Opens "Save as" from somewhere else in the window, as where it says that the song can't be saved. */
export const askSaveAs = () => { dispatchEvent(new CustomEvent("dawai-save-as", { cancelable: true })); };

/** What the panel shows: the menu, what a form asks for, or the last songs. `n`: told apart when it's asked for again. */
type Page = { is: "menu" | Asked | "recent"; refused?: NotFound; at?: InFolder; n: number };

/** `onExport` and `onAbout` show those at the right. No `onExport`: this song can't be exported. */
export function Songs({ song, now, act, off, saved, onExport, onAbout }: { song: Song; now: Now; act: Act; off: boolean; saved: Saved; onExport?: () => void; onAbout: () => void }) {
  const at = useRef<HTMLSpanElement>(null), [under, open] = useState<HTMLElement>();
  const button = () => at.current!.querySelector("button")!;
  // With little room the button gives way, and then the panel is where it would be.
  const where = () => (getComputedStyle(button()).visibility === "hidden" ? at.current! : button());
  const [page, turn] = useState<Page>({ is: "menu", n: 0 });
  const show = (is: Page["is"], refused?: NotFound, at?: InFolder) => {
    document.querySelector<HTMLDialogElement>("dialog.shortcuts")?.close();
    turn((was) => ({ is, refused, at, n: was.n + 1 }));
    open((was) => was ?? where());
  };
  const shut = () => open(undefined);
  const saveAs = useSaveAs(act, !!under && !off && page.is === "save_as", () => { renamed.current = true; shut(); });
  const home = () => button().focus({ focusVisible: true } as FocusOptions);
  const renamed = useRef(false);
  useEffect(() => {
    if (under || !renamed.current) return;
    renamed.current = false;
    home();
  }, [under]);
  useEffect(() => {
    if (!chosen) return;
    chosen = false;
    if (document.activeElement === document.body) home();
  }, []);
  /** "Open…": the Mac's own dialog. */
  const choose = async () => {
    shut();
    const got = await act.chooseSong!();
    if (!got) return void home();
    if ("wrong" in got) return act.notOpened?.("That song", got);
    choosing(true);
    const wrong = await act.openSong!({ song: got.song });
    if (!wrong) return;
    choosing(false);
    act.notOpened?.(got.name, wrong);
  };
  /** One from "Open Recent" in the Mac's menu. Its list can be from before dawai was started anew, and a number is only good
   *  until it stops: so it's looked up again, by the name and folder too. One that isn't there any more: the list is shown. */
  const openRecent = async (was: RecentSong) => {
    const got = await act.recentSongs!();
    if (!got || "wrong" in got) return show("recent");
    const same = got.filter((s) => s.name === was.name && s.in === was.in), row = same.find((s) => s.song === was.song) ?? same[0];
    if (!row) return show("recent");
    choosing(true);
    const wrong = await act.openSong!(row.song === undefined ? row.name : { song: row.song });
    if (!wrong) return;
    choosing(false);
    show("recent", { song: row, why: wrong });
  };
  /** A double-click in Finder: as one from "Open Recent". `name`: what its folder is called. */
  const openBrought = async (got: Picking & { name: string }) => {
    const one = act.broughtSong!(got);
    if (!one) return;
    if ("wrong" in one) return act.notOpened?.(got.name, one);
    choosing(true);
    const wrong = await act.openSong!({ song: one.song });
    if (!wrong) return;
    choosing(false);
    show("recent", { song: one, why: wrong });
  };
  const toggle = () => (under || off ? shut() : show("menu"));
  // Cmd O is the Mac's dialog, and in a browser, which has none, the menu. Cmd N asks for a new song's name.
  // Shift Cmd S is "Save as".
  const keys = { o: () => void (act.chooseSong ? choose() : toggle()), n: () => { if (act.newSong) show("new"); }, S: () => { if (act.saveAs) show("save_as"); } };
  const latest = useRef(keys);
  latest.current = keys;
  useEffect(() => {
    // Also from a field. A browser would open a file.
    const key = (e: KeyboardEvent) => {
      const key = e.key.toLowerCase(), does = !e.shiftKey && (key === "o" || key === "n") ? key : e.shiftKey && key === "s" ? "S" : undefined;
      if (!does || !(e.metaKey || e.ctrlKey) || e.altKey) return;
      e.preventDefault();
      if (!e.repeat && !off) latest.current[does]();
    };
    addEventListener("keydown", key, true);
    return () => removeEventListener("keydown", key, true);
  }, [off]);
  // The Mac's File menu, where no key does it (see shell/main.ts), and other places in the window. Taking an event says that it's been heard.
  const asks: Record<string, ((e: Event) => void) | undefined> = {
    "dawai-rename": act.renameSong && (() => show("rename")),
    "dawai-save-as": act.saveAs && (() => show("save_as")),
    // A folder's "New song…" in the browser, with that folder.
    "dawai-new": act.newSong && ((e) => show("new", undefined, (e as CustomEvent<InFolder>).detail)),
    "dawai-export": onExport && (() => { document.querySelector<HTMLDialogElement>("dialog.shortcuts")?.close(); shut(); onExport(); }),
    "dawai-recent": act.openSong && ((e) => void openRecent((e as CustomEvent<RecentSong>).detail)),
    "dawai-open": act.openSong && act.broughtSong && ((e) => void openBrought((e as CustomEvent<Picking & { name: string }>).detail)),
  };
  const heard = useRef(asks);
  heard.current = asks;
  useEffect(() => {
    if (off) return;
    const names = ["dawai-rename", "dawai-save-as", "dawai-new", "dawai-export", "dawai-recent", "dawai-open"];
    const asked = (e: Event) => {
      const does = heard.current[e.type];
      if (!does) return;
      e.preventDefault();
      does(e);
    };
    names.forEach((n) => addEventListener(n, asked));
    return () => { names.forEach((n) => removeEventListener(n, asked)); };
  }, [off]);
  useEffect(() => {
    const recent = act.recentSongs;
    if (!recent) return;
    window.dawaiRecent = () => recent().then((got) => (got && !("wrong" in got) ? got : null));
    // The app listens for this, and then asks. The title alone can change before the new song's window is there.
    console.debug(RECENT);
    return () => { delete window.dawaiRecent; };
  }, [act]);
  useEffect(() => { if (off) shut(); }, [off]);
  return (
    <span ref={at} className="song-name" {...rests(off)}>
      <Button kind="quiet" label={`${song.name}. Open another, or start a new one.`} title={act.chooseSong ? undefined : "(⌘O)"} onPress={toggle}><span className="name">{song.name}</span></Button>
      {under && !off && <PanelUnder under={under} label="Song" onClose={shut}>
        <Panel song={song} now={now} act={act} saved={saved} saving={saveAs} page={page} onPage={(is) => turn((was) => ({ is, n: was.n + 1 }))}
          onOpen={() => void choose()} onRenamed={() => { renamed.current = true; shut(); }}
          onExport={onExport && (() => { shut(); onExport(); })} onAbout={() => { shut(); onAbout(); }} />
      </PanelUnder>}
    </span>
  );
}

/** The "Save as" that this window has asked for. `seen`: its form is on the screen, so what's wrong is said there, and it shuts
 *  with it when it works. */
function useSaveAs(act: Act, seen: boolean, done: () => void): SavingAs {
  const [is, set] = useState<SaveAs>(), [going, go] = useState(false);
  const busy = useRef(false), stopped = useRef(false), latest = useRef({ seen, done });
  latest.current = { seen, done };
  return {
    is, going,
    start: async (to) => {
      if (busy.current) return;
      busy.current = true;
      stopped.current = false;
      set(to);
      go(true);
      const wrong = await act.saveAs!(to.name, to.at);
      busy.current = false;
      go(false);
      const { seen, done } = latest.current;
      set(wrong && !stopped.current && seen ? { ...to, wrong } : undefined);
      if (!wrong && seen) done();
      if (wrong && !stopped.current && !seen) act.notSaved!(to.name, wrong);
    },
    stop: () => { stopped.current = true; act.stopSaveAs!(); },
    forget: () => { if (!busy.current) set(undefined); },
  };
}

type PanelProps = { song: Song; now: Now; act: Act; saved: Saved; saving: SavingAs; page: Page; onPage: (is: Page["is"]) => void; onOpen: () => void; onRenamed: () => void; onExport?: () => void; onAbout: () => void };
function Panel({ song, now, act, saved, saving, page, onPage, onOpen, onRenamed, onExport, onAbout }: PanelProps) {
  const panel = useRef<HTMLDivElement>(null), arrows = useArrows<HTMLDivElement>("list");
  /** The version whose name is being changed, and the one to go back to after. */
  const [version, renameVersion] = useState<Version>(), renamedVersion = useRef<number>(undefined);
  useLayoutEffect(() => {
    if (version || renamedVersion.current === undefined) return;
    panel.current?.querySelector<HTMLElement>(`[data-version="${renamedVersion.current}"]`)?.focus();
    renamedVersion.current = undefined;
  }, [version]);
  useEffect(() => { renameVersion(undefined); }, [page.n]);
  // A refusal has been read once the form is left.
  useEffect(() => { if (page.is !== "save_as") saving.forget(); }, [page.is]);
  /** The item that led away from the menu, where the keyboard goes back to. */
  const from = useRef("new-song");
  // Back in the menu. As the menu opens it isn't shown yet, and the panel under the name puts the keyboard there: `data-first`.
  useLayoutEffect(() => { if (page.is === "menu") panel.current?.querySelector<HTMLElement>(`.${from.current}`)?.focus(); }, [page.is]);
  // A form shown in place of another takes the keyboard.
  useLayoutEffect(() => { panel.current?.querySelector<HTMLInputElement>(".song-form input")?.focus(); }, [page.n]);
  const away = (is: Page["is"], item: string) => () => { from.current = item; onPage(is); };
  const back = () => onPage("menu");
  return (
    <div ref={panel} className={"songs-panel" + (act.newVersion ? " versioned" : "")}>
      {version ? <RenameVersion version={version} act={act} onDone={() => { renamedVersion.current = version.version; renameVersion(undefined); }} />
        : page.is === "recent" ? <Recent key={page.n} song={song} now={now} act={act} refused={page.refused} onChoosing={choosing} onBack={back} />
        : page.is !== "menu" ? <SongForm key={page.n} asked={page.is} into={page.at} song={song} now={now} act={act} saved={saved} saving={saving} onChoosing={choosing} onRenamed={onRenamed} onBack={back} />
        : (<>
          <div className="where">
            <span className="name" data-hint={song.name}>{song.name}</span>
            {song.songIn && <span className="dim in">In {song.songIn}</span>}
          </div>
          {act.newVersion && <><Versions song={song} act={act} onRename={renameVersion} /><hr /></>}
          <div className="rows" {...arrows}>
            {act.newSong && <button type="button" className="one new-song" data-item data-first={from.current === "new-song" || undefined} onClick={away("new", "new-song")}>New song…</button>}
            {act.chooseSong && <button type="button" className="one" data-item onClick={onOpen}>Open…</button>}
            {act.recentSongs && <button type="button" className="one open-recent" data-item onClick={away("recent", "open-recent")}
              onKeyDown={(e) => { if (e.key === "ArrowRight") { e.preventDefault(); away("recent", "open-recent")(); } }}>Open Recent<Icon name="right" /></button>}
            {act.saveAs && <button type="button" className="one save-as" data-item onClick={away("save_as", "save-as")}>Save as…
              {saving.going && <span className="dim in">{song.savingAs === undefined ? "Saving…" : `${Math.round(song.savingAs * 100)} %`}</span>}</button>}
            {act.renameSong && <button type="button" className="one rename-song" data-item onClick={away("rename", "rename-song")}>Rename…</button>}
            {onExport && <button type="button" className="one" data-item onClick={onExport}>Export…</button>}
            <button type="button" className="one" data-item onClick={onAbout}>About this song…</button>
          </div>
        </>)}
    </div>
  );
}
