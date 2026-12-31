// Files held over the window and dropped on it.
import { useEffect, useRef, useState } from "react";
import { dragging } from "../drag.ts";
import type { Sides } from "../layout.ts";
import type { Importing, Song, Trouble } from "../model.ts";

/** What's said while a file is held over the window. `box`: the track it would go on. Without it, into the song. */
interface Held { text: string; box?: { left: number; top: number; width: number; height: number } }
const hasFiles = (e: DragEvent) => !!e.dataTransfer?.types.includes("Files");
/** Read at once: after the drop the browser has let go of them. */
const filesOf = (data: DataTransfer) => [...data.items].flatMap((item) => {
  if (item.kind !== "file") return [];
  const folder = item.webkitGetAsEntry?.()?.isDirectory, file = item.getAsFile();
  return file ? [{ file, ...(folder && { folder }) }] : [];
});

/** What's dropped where nothing takes it. Without this the browser would leave dawai and open the file. A sound file is
 *  imported, and while it's held over the window that's said where it would go. */
export function useDrop({ song, importing, onDrop, trouble, setSide }: { song: Song; importing?: Importing; onDrop?: (e: DragEvent) => void; trouble?: Trouble; setSide: (side: keyof Sides, open: boolean) => void }) {
  const [held, hold] = useState<Held>();
  const dropped = useRef({ song, importing, onDrop });
  dropped.current = { song, importing, onDrop };
  useEffect(() => {
    // Words dragged into a field are the field's. A file isn't: the browser would open that too.
    const takes = (e: DragEvent) => !e.defaultPrevented && (hasFiles(e) || !(e.target as HTMLElement).matches?.("input, textarea"));
    /** The track under the pointer, if it has no sound. */
    const free = (e: DragEvent) => {
      const at = (e.target as Partial<Element>).closest?.("[data-drop-track]"), id = at?.getAttribute("data-drop-track");
      return dropped.current.song.tracks.some((t) => t.id === id && t.free) ? { track: id!, box: at!.getBoundingClientRect() } : undefined;
    };
    const imports = (e: DragEvent) => !trouble && !!dropped.current.importing && hasFiles(e);
    const over = (e: DragEvent) => {
      dragging(true);
      if (!takes(e)) return void hold(undefined);
      e.preventDefault();
      e.dataTransfer!.dropEffect = imports(e) || (!trouble && dropped.current.onDrop) ? "copy" : "none";
      if (!imports(e)) return void hold(undefined);
      const on = free(e), { left, top, width, height } = on?.box ?? {};
      const next: Held = on ? { text: "Add a Sampler with it", box: { left: left!, top: top!, width: width!, height: height! } } : { text: "Import" };
      hold((was) => (JSON.stringify(was) === JSON.stringify(next) ? was : next)); // it's said again and again
    };
    const drop = (e: DragEvent) => {
      dragging(false);
      hold(undefined);
      if (!takes(e)) return;
      e.preventDefault();
      if (trouble) return;
      const files = imports(e) ? filesOf(e.dataTransfer!) : [];
      if (!files.length) return dropped.current.onDrop?.(e);
      setSide("browser", true);
      dropped.current.importing!.add(files, free(e)?.track);
    };
    const leave = (e: DragEvent) => {
      if (e.relatedTarget) return;
      dragging(false);
      hold(undefined);
    }; // it has left the window
    addEventListener("dragover", over);
    addEventListener("drop", drop);
    addEventListener("dragleave", leave);
    return () => {
      dragging(false);
      hold(undefined);
      removeEventListener("dragover", over);
      removeEventListener("drop", drop);
      removeEventListener("dragleave", leave);
    };
  }, [trouble]);
  return held;
}
