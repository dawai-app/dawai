// The browser's "Folders": the folders of sounds that a person picked, what each one says, and what stands round the sounds of
// the one that's open. A sound's row is a row like any other: see sounds.tsx.
import { useEffect, type RefObject } from "react";
import { Button, Icon, List, Refusal, Row } from "../../look/index.ts";
import type { PickedFolder } from "../../link/messages.ts";
import type { FoldersHere } from "../model.ts";

export const counted = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

/** What a folder says under its name, and whether "Look again" stands with it. Nothing is broken, so nothing is red. */
export function folderSays(f: PickedFolder): { words?: string; again?: boolean } {
  switch (f.how) {
    case "reading": return { words: `Reading… ${f.so_far.toLocaleString("en-US")} so far` };
    case "quiet": return { words: "Waiting for the Mac. It may be asking you something." };
    case "waiting": return { words: "Waiting for the other folders…" };
    case "others_hang": return { words: "Waiting. Another disk isn’t answering." };
    case "not_answering": return { words: "This disk isn’t answering.", again: true };
    case "not_read": return {};
    case "read": return f.sounds === 0 ? { words: "No sounds in here." } : {};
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

function Says({ folder }: { folder: PickedFolder }) {
  const { words } = folderSays(folder);
  return words ? <span className="state dim" role="status">{words}</span> : null;
}

function AddFolder({ folders }: { folders: FoldersHere }) {
  return (
    <div className="add-folder">
      {folders.canPick && <Button small label="Add a folder" onPress={folders.pick}>+ Folder…</Button>}
      {folders.unpicked && <Refusal text={folders.unpicked} onClose={folders.unpickedClosed} />}
    </div>
  );
}

const full = (text: string) => (/[.!?…]$/.test(text) ? text : `${text}.`);
/** What's wrong with the list itself, for as long as dawai says it. */
const ListWrong = ({ folders }: { folders: FoldersHere }) => (folders.wrong ? <p className="list-wrong" role="status">{[folders.wrong, folders.fix].flatMap((t) => (t ? [full(t).replaceAll("'", "’")] : [])).join(" ")}</p> : null);

/** All the folders that were picked. */
export function FolderList({ folders }: { folders: FoldersHere }) {
  const { list, canPick, refused } = folders;
  if (!list) return null; // dawai hasn't said yet
  return (
    <>
      <ListWrong folders={folders} />
      {list.length === 0 ? <p className="dim none">{canPick ? "Your own sounds, from any folder on this Mac." : "Folders can be added in the Mac app."}</p> : (
        <div className="folders">
          <List label="Folders">
            {list.map((f) => (
              <Row key={f.folder} id={`folder-${f.folder}`} flat title="" hint={f.name}
                refusal={refused?.folder === f.folder ? { text: refused.text, onClose: folders.refusedClosed } : undefined}
                actions={folderSays(f).again ? [{ name: "Look again", label: `Look again in ${f.name}`, onPress: () => folders.lookAgain(f.folder) }] : []}
                what={<><Icon name="folder" /><span className="name" title={f.name}>{f.name}</span>{f.sounds !== undefined && f.how !== "not_read" && f.how !== "reading" && <span className="dim count">{counted(f.sounds, "sound")}</span>}<Says folder={f} /></>} />
            ))}
          </List>
        </div>
      )}
      <AddFolder folders={folders} />
    </>
  );
}

/** Over the sounds of the folder that's open. */
export function FolderTop({ folders, folder, onBack }: { folders: FoldersHere; folder: PickedFolder; onBack: () => void }) {
  return (
    <div className="folder-top">
      <div className="of">
        <Button small kind="quiet" title="Back to the folders (Esc)" onPress={onBack}>‹ Folders</Button>
        <span className="name" title={folder.name}>{folder.name}</span>
        <Button small kind="quiet" label="Look again" onPress={() => folders.lookAgain(folder.folder)}>Look again</Button>
      </div>
      <Says folder={folder} />
      {folders.refused?.folder === folder.folder && <Refusal text={folders.refused.text} onClose={folders.refusedClosed} />}
    </div>
  );
}

/** At the end of a folder's list, each only if it's so. */
export function FolderEnd({ folder: f }: { folder: PickedFolder }) {
  return (
    <>
      {f.only_the_first && <p className="dim end">Only the first 50,000 are shown.</p>}
      {!!f.links && <p className="dim end">{counted(f.links, "link")} {f.links === 1 ? "was" : "were"} left out.</p>}
      {!!f.left_out && <p className="dim end">{counted(f.left_out, "folder")} in it couldn’t be read.</p>}
    </>
  );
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
        const sound = Number(e.target.id.slice("sound-file-".length));
        if (e.isIntersecting) seen.add(sound);
        else seen.delete(sound);
      }
      screen([...seen]);
    }, { root: all.closest(".scrolls") });
    all.querySelectorAll("li[id^='sound-file-'], .more-here").forEach((e) => look.observe(e));
    return () => look.disconnect();
  }, [rows, screen]);
}
