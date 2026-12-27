// "Record automation": turning it on and off, and the designer's words for what was recorded.
import { barAt } from "../views/bars.ts";
import type { Act, Said } from "../views/model.ts";
import type { telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Recorded, Ref } from "./messages.ts";
import type { Id } from "./records.ts";

/** What the sentences are about. */
export interface Names {
  setting: (set: Id, field: string) => string;
  clip: (id: Id) => string;
  bar: (beat: number) => number; // in the song, or in a clip from its start
}

/** The notice's words. Nothing if nothing was recorded. */
export function recordedSays(recorded: readonly Recorded[], names: Names): string | undefined {
  // One setting can have been written into several lines.
  const settings = new Map<string, Recorded[]>();
  for (const line of recorded) settings.set(`${line.set} ${line.field}`, [...(settings.get(`${line.set} ${line.field}`) ?? []), line]);
  const [one] = settings.values();
  if (!one) return undefined;
  const clips = recorded.filter((line) => line.in !== undefined);
  // A clip's parts count from its own start, so they're no bars of the song: there are none where the two are mixed.
  const bars = () => {
    const parts = recorded.flatMap((line) => line.parts), from = names.bar(Math.min(...parts.map((p) => p.from))), to = names.bar(Math.max(...parts.map((p) => p.until)) - 0.001);
    return from === to ? `, bar ${from}` : `, bars ${from}–${to}`;
  };
  const name = (lines: readonly Recorded[]) => names.setting(lines[0]!.set, lines[0]!.field);
  const newInSong = [...settings.values()].filter((lines) => lines.some((line) => line.first && line.in === undefined));
  if (settings.size > 1) {
    const follow = newInSong.length === 0 ? "" : newInSong.length === 1 ? ` ${name(newInSong[0]!)} now follows a line for the whole song.`
      : ` ${newInSong.length === 2 ? `${name(newInSong[0]!)} and ${name(newInSong[1]!)}` : `${newInSong.length} of them`} now follow lines for the whole song.`;
    return `Recorded ${settings.size} settings${clips.length ? "" : bars()}.${follow}`;
  }
  const where = (line: Recorded) => (line.in === undefined ? "the song" : `“${names.clip(line.in)}”`);
  // The clips first: "in “Answer” and in the song".
  const [a, b] = [...one].sort((x, y) => Number(x.in === undefined) - Number(y.in === undefined));
  const at = one.length > 2 ? ` in ${one.length} places`
    : b ? ` in ${where(a!)} and ${b.in === undefined ? "in " : ""}${where(b)}`
    : a!.in === undefined ? "" : ` in ${where(a!)}`;
  const follow = newInSong.length ? " It now follows a line for the whole song." : one.length === 1 && a!.first ? " It now follows the clip’s line." : "";
  return `Recorded ${name(one)}${at}${one.length === 1 || !clips.length ? bars() : ""}.${follow}`;
}

export function recordActs({ dawai, ask, tell, notice }: { dawai: Dawai; ask: Dawai["ask"]; tell: ReturnType<typeof telling>; notice: (id: string, text: string, number?: number, more?: { name?: string; lane?: Said["lane"] }) => void }): Pick<Act, "record"> {
  const { song } = dawai;
  /** As its lane has it, such as "Filter: Cutoff". A track's own level or mute is called with the track. */
  const setting = (set: Id, field: string) => {
    const id = field.slice("set.".length), node = song.is(set as Ref, "node");
    return (node?.own ? undefined : dawai.lane(`${set} ${id}`)?.name) ?? dawai.called(set, id)[0];
  };
  /** The track it's on, if it's on one. */
  const track = (set: Id) => {
    for (let at = set as Ref, node; (node = song.is(at, "node")); at = node.in as Ref) if (song.is(node.in as Ref, "track")) return node.in as string;
    return undefined;
  };
  return {
    record: (on) => void ask("record", { set: on ? "on" : "off" }).then((o) => {
      if (o.is !== "done") return void tell(o, { name: "Recording", bare: true, done: `turned ${on ? "on" : "off"}`, doing: `turning ${on ? "on" : "off"}` });
      const { music } = dawai.known(), [first] = o.recorded ?? [];
      if (!music || !first) return;
      const text = recordedSays(o.recorded!, { setting, clip: (id) => song.is(id as Ref, "clip")?.name ?? "a clip", bar: (beat) => barAt(music, beat) });
      notice("recorded", text!, o.number, { name: "The recording", lane: { id: `${first.set} ${first.field.slice("set.".length)}`, track: track(first.set) } });
    }),
  };
}
