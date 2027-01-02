// The browser's folders: those that a person picked, with the songs folder, and what each one says. A sound's row is a row
// like any other, see sounds.tsx, a song's is in songrows.tsx, and what stands where in the list is in tree.tsx.
import { useEffect, type RefObject } from "react";
import { Button, Refusal } from "../../look/index.ts";
import type { PickedFolder } from "../../link/messages.ts";
import type { FoldersHere } from "../model.ts";
import { Fold } from "./fold.tsx";

export const counted = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

/** What a folded folder says it holds: its songs if it has any, and else its sounds. */
export const holds = (f: { sounds?: number; songs?: number }) => (f.songs ? counted(f.songs, "song") : counted(f.sounds!, "sound"));

/** What a folder says under its name, and whether "Look again" stands with it. Nothing is broken, so nothing is red. */
export function folderSays(f: PickedFolder): { words?: string; again?: boolean } {
  switch (f.how) {
    case "reading": return { words: `Reading… ${f.so_far.toLocaleString("en-US")} so far` };
    case "quiet": return { words: "Waiting for the Mac. It may be asking you something." };
    case "waiting": return { words: "Waiting for the other folders…" };
    case "others_hang": return { words: "Waiting. Another disk isn’t answering." };
    case "not_answering": return { words: "This disk isn’t answering.", again: true };
    case "not_read": return {};
    case "read": return f.sounds === 0 && !f.songs ? { words: f.songs === 0 ? "No songs or sounds in here." : "No sounds in here." } : {};
    case "cant": break;
  }
  switch (f.why) {
    case "not_allowed": return { words: "The Mac doesn’t let dawai read this. Allow it in System Settings, under Privacy & Security, Files & Folders.", again: true };
    case "gone": case "not_there": return { words: "This folder isn’t there now.", again: true };
    case "not_answering": return { words: "This disk isn’t answering.", again: true };
    case "only_online": return { words: "Only online. Download it in Finder first.", again: true };
    case "whole_disk": case "home": case "library": return { words: "Something else is there now. Add the folder again." };
    default: return { words: "This folder couldn’t be read.", again: true };
  }
}

const full = (text: string) => (/[.!?…]$/.test(text) ? text : `${text}.`);

/** What's said over the folders' rows: what's wrong with the list itself, or that it has none. */
export function listSays(folders: FoldersHere) {
  const { list, canPick } = folders;
  if (!list) return []; // dawai hasn't said yet
  return [
    ...(folders.wrong ? [<li key="wrong" className="list-wrong"><span role="status">{[folders.wrong, folders.fix].flatMap((t) => (t ? [full(t).replaceAll("'", "’")] : [])).join(" ")}</span></li>] : []),
    ...(list.length === 0 ? [<li key="none" className="dim none">{canPick ? "Your own sounds, from any folder on this Mac." : "Folders can be added in the Mac app."}</li>] : []),
  ];
}

/** A picked folder's row, with what's wrong under its name. */
export function PickedRow({ folders, folder: f, open, onFold }: { folders: FoldersHere; folder: PickedFolder; open: boolean; onFold: (open: boolean) => void }) {
  const { words, again } = folderSays(f), known = f.sounds !== undefined && f.how !== "not_read" && f.how !== "reading";
  return (
    <Fold id={`folder-btn-${f.folder}`} rowId={`folder-${f.folder}`} kind="tree picked" name={f.name} icon="folder" open={open} onFold={onFold} holds={known ? holds(f) : undefined}>
      {words && <span className="state dim" role="status">{words}</span>}
      {again && <Button small kind="quiet" label={`Look again in ${f.name}`} onPress={() => folders.lookAgain(f.folder)}>Look again</Button>}
      {folders.refused?.folder === f.folder && <Refusal text={folders.refused.text} onClose={folders.refusedClosed} />}
    </Fold>
  );
}

/** At the end of what's in an open picked folder, each only if it's so. */
export function endNotes(f: PickedFolder) {
  return [
    ...(f.only_the_first ? ["Only the first 50,000 are shown."] : []),
    ...(f.links ? [`${counted(f.links, "link")} ${f.links === 1 ? "was" : "were"} left out.`] : []),
    ...(f.left_out ? [`${counted(f.left_out, "folder")} in it couldn’t be read.`] : []),
  ];
}

/** "2 folders aren’t read yet." and what reads them. */
export function NotRead({ folders, count }: { folders: FoldersHere; count: number }) {
  return count ? <div className="not-read"><p className="dim" role="status">{counted(count, "folder")} {count === 1 ? "isn’t" : "aren’t"} read yet.</p><Button small onPress={folders.readAll}>{count === 1 ? "Read it" : "Read them"}</Button></div> : null;
}

/** Tells dawai which sounds' rows are on the screen, and asks for more once the end of them is. `rows`: which are drawn. */
export function useScreen(within: RefObject<HTMLElement | null>, rows: string, folders: FoldersHere | undefined) {
  const screen = folders?.screen, more = folders?.more;
  useEffect(() => {
    const all = within.current;
    if (!all || !screen || !rows) return;
    const seen = new Set<number>();
    const look = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (e.target.matches(".more-here")) { if (e.isIntersecting) more!(); continue; }
        const sound = parseInt(e.target.id.slice("sound-file-".length), 10); // one in a song has more after it
        if (e.isIntersecting) seen.add(sound);
        else seen.delete(sound);
      }
      screen([...seen]);
    }, { root: all.closest(".scrolls") });
    all.querySelectorAll("li[id^='sound-file-'], .more-here").forEach((e) => look.observe(e));
    return () => look.disconnect();
  }, [rows, screen]);
}
