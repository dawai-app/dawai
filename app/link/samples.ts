// "Turn into a sample": which bars are asked for, and what the notices say of it. dawai records them.
import { barAt } from "../views/bars.ts";
import type { Act } from "../views/model.ts";
import { curly, sentence, type Notice, type telling, type Window } from "./act.ts";
import type { Dawai } from "./dawai.ts";
import type { Id } from "./records.ts";

interface With { dawai: Dawai; ask: Dawai["ask"]; tell: ReturnType<typeof telling>; named: (id: string) => string | undefined; notice: Notice; say: Window["say"] }

const NOTICE = "made sample";

export function sampleActs({ dawai, ask, tell, named, notice, say, unsay }: With & Pick<Window, "unsay">): Pick<Act, "sample"> {
  return {
    sample: (of, from, to, tail) => {
      const { music } = dawai.known(), name = named(of);
      if (!music || name === undefined) return;
      // Whole bars, so that it can go round.
      const first = barAt(music, from), last = barAt(music, to - 0.001);
      say({ id: NOTICE, stays: true, text: `Recording ${first === last ? `bar ${first}` : `bars ${first}–${last}`} of ${name}…` });
      void ask("make_sample", { of: of as Id, bars: { first, last }, ...(tail && { tail }) }).then((o) => {
        if (o.is !== "done" || o.sample === undefined) {
          unsay?.(NOTICE);
          return tell(o, { name, done: "turned into a sample", doing: "turning into a sample" });
        }
        const made = dawai.song.is(o.sample, "sample")?.name ?? "a sample";
        notice(NOTICE, `Made “${curly(made)}”. It’s in Sounds.${(o.notes ?? []).map(sentence).join("")}`, o.number, { name: made });
      });
    },
  };
}
