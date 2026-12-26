// Makes a sample from what's heard of the track. dawai records it, the same way as for agents.
import { barAt } from "../bars.ts";
import { notYet } from "../model.ts";
import { tools } from "../slot.ts";
import { barsToTake, endings } from "../totake.ts";

export default tools({
  order: 20,
  name: "Turn into a sample",
  buttons: ({ act, song, track, clip, bars }) => {
    const take = barsToTake(song, bars, { track, clip }), button = { id: "sample", name: "Turn into a sample", cannot: notYet(act, "sample") };
    if ("why" in take) return [{ ...button, off: take.why }];
    const first = barAt(song, take.from), last = barAt(song, take.to - 0.001);
    return [{ ...button, about: `Records ${first === last ? `bar ${first}` : `bars ${first}–${last}`} of ${track.name}, with its effects`, items: endings((tail) => act.sample(track.id, take.from, take.to, tail)) }];
  },
});
