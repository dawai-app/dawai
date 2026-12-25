// What a person does to a macro's list, as requests to dawai, and what the notices say of it.
import type { Act } from "../views/model.ts";
import { curly, reason, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import { removedBy } from "./who.ts";

interface With { dawai: Dawai; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice }

export const deletedMacro = (name: string, moves: number) => `Deleted ${name}.${moves ? ` It moved ${moves === 1 ? "1 thing" : `${moves} things`}.` : ""}`;

export function macroActs({ dawai, change, tell, notice }: With): Pick<Act, "setAmount" | "unlink" | "removeMacro" | "lostMacro"> {
  const { song } = dawai;
  /** Of one connection. Why not stands under its row. */
  const link = async (id: string, step: Step, done: string, doing: string) => {
    const w = song.is(id as Ref, "cable"), from = w && song.is(w.from, "node");
    if (!from) return;
    const o = await change([step]);
    if (o.is === "refused") return reason(o.why);
    tell(o, { name: from.name, done, doing });
  };
  return {
    setAmount: (id, amount) => link(id, { set: id as Ref, field: "amount", now: amount }, "changed", "changing"),
    unlink: (id) => link(id, { remove: id as Ref }, "changed", "changing"),
    removeMacro: async (id, name, moves) => {
      if (!song.is(id as Ref, "node")) return;
      const o = await change([{ remove: id as Ref }]);
      if (o.is !== "done") return tell(o, { name, done: "deleted", doing: "deleting" });
      notice("deleted macro", curly(deletedMacro(name, moves)), o.number, { name });
    },
    lostMacro: (id, name) => {
      const { happened, people, you } = dawai.known(), by = removedBy(happened, id);
      // Your own, or nobody knows: nothing to say.
      if (by && by.who !== you) notice("lost macro", curly(`${people.find((p) => p.id === by.who)?.name ?? "Someone"} removed “${name}”.`), by.number, { back: "Undo theirs" });
    },
  };
}
