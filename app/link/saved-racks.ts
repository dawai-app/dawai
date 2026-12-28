// The racks that are saved for every song: what the window asks of dawai about them, and what the notices say.
import type { Act } from "../views/model.ts";
import { curly, reason, type telling, type Window } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Racks, Ref, SavedWithout } from "./messages.ts";
import type { Id } from "./records.ts";
import { sayable } from "./refused.ts";

/** dawai says in `takes` that it can. Nothing shows until all of saving racks works whole (#1915): tests switch this on. */
export const SHOWN = { racks: false };
export const savesRacks = (takes: ReadonlySet<string>) => SHOWN.racks && takes.has("racks");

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
