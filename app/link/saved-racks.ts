// The racks that are saved for every song: what the window asks of dawai about them, and what the notices say.
import type { Act, FromRack, RacksAdding } from "../views/model.ts";
import type { Place } from "../views/graph/places.ts";
import type { Brought } from "./bring.ts";
import { curly, reason, type telling, type Window } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Racks, Ref, SavedWithout } from "./messages.ts";
import type { Id } from "./records.ts";
import { sayable } from "./refused.ts";

/** dawai says in `takes` that it can save racks. */
export const savesRacks = (takes: ReadonlySet<string>) => takes.has("racks");

/** The list as the window shows it, if it shows any. */
export function savedRacksOf(takes: ReadonlySet<string>, racks?: Racks): Racks | undefined {
  if (!savesRacks(takes) || !racks) return undefined;
  return racks.how === "cant" ? { how: "cant", wrong: curly(racks.wrong), fix: curly(racks.fix) } : racks;
}

/** "Saved Growl to the browser." `name`: what it got. `beside`: the name of the one that had it already. */
export function savedSays(name: string, beside: string | undefined, without: readonly SavedWithout[] = []) {
  const left = without.length > 2 ? `${without.length} connections to the rest of the song` : without.map((w) => `its ${w.is === "sidechain" ? "sidechain from" : "connection to"} ${w.name}`).join(" and ");
  const how = left ? `, without ${left}` : "";
  return beside === undefined ? `Saved ${name} to the browser${how}.` : `Saved as ${name}${how}. ${beside} was there already.`;
}

interface With { dawai: Dawai; ask: Dawai["ask"]; tell: ReturnType<typeof telling>; say: Window["say"]; unsay?: Window["unsay"] }

export function savedRackActs({ dawai, ask, tell, say, unsay }: With): Pick<Act, "saveRack" | "removeSavedRack"> {
  const row = (saved: number) => { const all = dawai.known().racks; return all?.how === "read" ? all.racks.find((r) => r.saved === saved) : undefined; };
  return {
    saveRack: (rack) => {
      const own = dawai.song.is(rack as Ref, "rack")?.name ?? "Rack";
      void ask("save_rack", { id: rack as Id }).then((o) => {
        if (o.is !== "done" || o.saved === undefined) return tell(o, { name: own, done: "saved", doing: "saving" });
        const name = o.name ?? own, beside = o.beside === undefined ? undefined : row(o.beside)?.name || own;
        say({ id: `saved rack ${o.saved}`, text: curly(savedSays(name, beside, o.without)), rack: o.saved });
      });
    },
    removeSavedRack: async (saved) => {
      const name = row(saved)?.name || "the rack", o = await ask("remove_rack", { saved });
      if (o.is === "refused") return { wrong: reason(sayable(o.why)) };
      if (o.is !== "done") return void tell(o, { name, done: "removed", doing: "removing" });
      unsay?.(`saved rack ${saved}`);
      const id = `removed rack ${saved}`;
      say({ id, text: `Removed ${name} from the browser.`, actions: [{ name: "Undo", onPress: () => {
        unsay?.(id);
        void ask("bring_back_rack", { saved }).then((o) => tell(o, { name, done: "brought back", doing: "bringing back" }));
      } }] });
      return { gone: true };
    },
  };
}

type Coming = RacksAdding["coming"];
/** One edit that puts it in, and says so. It answers as `addSound` does. */
type Land = (what: FromRack, to?: string, instead?: boolean, place?: Place) => Promise<{ id?: string; wrong?: string } | void> | void;

/** The saved racks on their way into the song. It outlives the browser. */
export class RackAdds {
  readonly #dawai: Dawai;
  readonly #land: Land;
  readonly #watching = new Set<() => void>();
  readonly #stops = new Map<number, AbortController>();
  #coming: Coming = new Map();
  #queue: Promise<unknown> = Promise.resolve();

  constructor(dawai: Dawai, land: Land) {
    this.#dawai = dawai;
    this.#land = land;
  }

  watch = (look: () => void) => { this.#watching.add(look); return () => { this.#watching.delete(look); }; };
  state = () => this.#coming;
  #tell(coming: Coming) {
    this.#coming = coming;
    for (const look of this.#watching) look();
  }
  #set(saved: number, now?: { wrong?: string; landing?: true }) {
    const coming = new Map(this.#coming);
    if (now) coming.set(saved, now);
    else coming.delete(saved);
    this.#tell(coming);
  }

  /** dawai copies it into the song, and then one edit uses it. One at a time, as dawai takes them. */
  add: RacksAdding["add"] = (what, to, instead, place) => {
    const { saved, name } = what, now = this.#coming.get(saved), nothing = `Nothing was ${instead ? "changed" : "added"}.`;
    if (now && now.wrong === undefined) return Promise.resolve();
    const stop = new AbortController(), songs = this.#dawai.songs;
    const here = () => !stop.signal.aborted && this.#dawai.songs === songs;
    this.#stops.set(saved, stop);
    this.#set(saved, {});
    const done = this.#queue.then(async (): Promise<{ id?: string } | void> => {
      if (!here()) return;
      const got: Brought = await this.#dawai.bringRack(saved, name, instead ? to as Id : undefined, { signal: stop.signal });
      if (!here()) return got.is === "read" ? got.done() : undefined;
      if (got.is === "no") return this.#set(saved, { wrong: `${curly(reason(got))} ${nothing}` });
      this.#set(saved, { landing: true });
      const made = await this.#land(what, to, instead, place);
      got.done();
      if (made?.wrong) return this.#set(saved, { wrong: `${made.wrong} ${nothing}` });
      this.#set(saved);
      return made || undefined;
    });
    this.#queue = done.catch(() => {});
    return done;
  };
  close = (saved: number) => {
    this.#stops.get(saved)?.abort();
    this.#set(saved);
  };
  /** Another song is open. Nothing more of the last one's comes in. */
  moved() {
    for (const stop of this.#stops.values()) stop.abort();
    this.#stops.clear();
    this.#tell(new Map());
  }
}
