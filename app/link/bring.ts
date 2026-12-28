// Brings a sound file into dawai, over a connection of its own: see the end of messages.ts. The file is only read, and dawai
// never learns where it is.
import type { Clock, Connect } from "./dawai.ts";
import type { Id } from "./records.ts";
import { PIECE, type AboutFile, type CantBring, type HelloFile, type HelloRack, type HelloSound, type Read } from "./messages.ts";

/** What it needs of a browser's `File`. */
export type FileHere = Pick<File, "name" | "size"> & { slice: (from: number, until: number) => Pick<Blob, "arrayBuffer"> };
/** A sound in a folder that a person picked: dawai has its number, and reads it itself. `name` is only for what's said. */
export interface SoundThere { sound: number; name: string }
/** A saved rack, by its number: dawai copies it into the song. `instead`: the track whose sound it will take the place of. */
export interface SavedThere { saved: number; name: string; instead?: Id }
/** `far`: how much dawai has, from 0 to 1. It reads the file after that, which takes a moment. `signal` stops it: then nothing is
 *  left of it in dawai. */
export interface Bringing { far?: (part: number) => void; signal?: AbortSignal }
/** `read`: one edit can use it now, with `add_sample` and this `file`. Call `done` once that's answered, or if there won't be one:
 *  whatever no edit used goes then. `no`: with why not, for a person. `unreadable`: this window couldn't read the file, such as
 *  when it's a folder or has gone. */
export type Brought = Omit<Read, "is"> & { is: "read"; done: () => void } | { is: "no"; why: CantBring | "unreadable" | "cancelled"; wrong: string; fix: string };

/** The window's last file can still be going when the next one comes. So often it's tried again, and after so many milliseconds. */
const TRIES = 20, AGAIN = 250;
const no = (why: (Brought & { is: "no" })["why"], wrong: string, fix = "Try again"): Brought => ({ is: "no", why, wrong, fix });
export const cut = (name: string) => no("stopped", `${name}: The connection to dawai ended before it was in`);

export function bring(connect: Connect["file"], clock: Clock, hello: Omit<HelloFile, "is" | "secret" | "file">, file: FileHere | SoundThere | SavedThere, { far, signal }: Bringing = {}): Promise<Brought> {
  return new Promise((end) => {
    let over = false, tries = 0, size = "slice" in file ? file.size : 0, close = () => {};
    const ends = (what: Brought) => {
      if (over) return;
      over = true;
      signal?.removeEventListener("abort", cancel);
      if (what.is === "no") close();
      end(what);
    };
    const cancel = () => ends(no("cancelled", `${file.name} was cancelled`));
    const open = () => {
      let again = false; // this one is done with, and another is tried
      const line = connect({
        opened: (secret) => line.send(JSON.stringify("saved" in file
          ? { is: "hello", ...hello, secret, saved: file.saved, ...(file.instead && { instead: file.instead }) } satisfies HelloRack
          : "sound" in file
          ? { is: "hello", ...hello, secret, sound: file.sound } satisfies HelloSound
          : { is: "hello", ...hello, secret, file: { name: file.name, bytes: file.size } } satisfies HelloFile)),
        heard: (text) => {
          if (over || again) return;
          const m = JSON.parse(text) as AboutFile;
          switch (m.is) {
            case "ready": return "sound" in file ? void (size = m.bytes ?? 0) : void ("slice" in file && next(0));
            case "took":
              if (size) far?.(m.bytes / size);
              return void ("slice" in file && m.bytes < file.size && next(m.bytes));
            case "read": return ends({ ...m, done: () => line.close() });
            case "no":
              if (!("why" in m)) return ends(cut(file.name)); // it's another dawai by now, and the window hears that by itself
              if (m.why !== "busy" || ++tries > TRIES) return ends(no(m.why, m.wrong, m.fix));
              again = true;
              line.close();
              clock.later(() => { if (!over) open(); }, AGAIN);
          }
        },
        closed: () => { if (!again) ends(cut(file.name)); },
      });
      close = () => line.close();
      const next = async (from: number) => {
        if (!("slice" in file)) return;
        const piece = await file.slice(from, from + PIECE).arrayBuffer().catch(() => undefined);
        if (over) return;
        if (piece?.byteLength) line.send(piece);
        else ends(no("unreadable", `${file.name} can't be read`, "Look whether it's still there, and that it's a file and not a folder"));
      };
    };
    if (signal?.aborted) return cancel();
    signal?.addEventListener("abort", cancel);
    open();
  });
}
