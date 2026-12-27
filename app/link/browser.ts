// What the browser asks of dawai: its search, hearing a sound, and a recording's name and removal.
import type { Act, BrowserActs } from "../views/model.ts";
import { curly, reason, sentence, type Notice, type telling } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import { listening } from "./listen.ts";
import type { Ref } from "./messages.ts";
import { sayable } from "./refused.ts";

interface With {
  dawai: Dawai; ask: Dawai["ask"]; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice;
  rename: (id: string, name: string, group?: string) => Promise<string | undefined>;
}

export function browserActs({ dawai, ask, change, tell, notice, rename }: With): Pick<BrowserActs, "audition" | "renameSample" | "removeSample"> & Pick<Act, "find"> {
  const { song } = dawai, { takes } = dawai.known();
  return {
    ...(takes.has("try_sound") && { audition: listening(dawai, ask) }),
    renameSample: rename,
    removeSample: async (id) => {
      const name = song.is(id as Ref, "sample")?.name ?? "Recording", o = await change([{ remove: id as Ref }]);
      if (o.is === "refused") return { wrong: o.why.why === "in_use" ? sentence(o.why.wrong.replace(/"([^"]*)"/g, "“$1”")).trim() : reason(sayable(o.why)) };
      tell(o, { name, done: "removed", doing: "removing" });
      if (o.is !== "done") return undefined;
      notice("removed recording", `Removed “${name}”.`, o.number, { name });
      return { gone: true };
    },
    ...(takes.has("find") && {
      find: (text, kind) => ask("find", { for: text, ...(kind && { kind }) }).then((o) => (o.is === "done" ? { found: o.found ?? [], more: o.more ?? 0 } : o.is === "refused" ? { wrong: curly(reason(o.why)) } : undefined)),
    }),
  };
}
