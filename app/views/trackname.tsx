// A track's name, with the shape of whoever else just changed it right after it.
import { JustChanged } from "../look/index.ts";
import type { Track } from "./model.ts";

type Named = Pick<Track, "name" | "changed" | "coming">;
/** The name gives way, never the shape. What it's in has to say `nameAloud`. */
export const TrackName = ({ track: t }: { track: Named }) => (t.changed ? <><span className="cut">{t.name}</span><JustChanged {...t.changed} /></> : t.name);
export const nameAloud = (t: Named) => `${t.name}${t.changed ? `, just changed by ${t.changed.by.name}` : ""}${t.coming?.whole ? ", waiting to land" : ""}`;
