// What's said when turning automation back on ended a ramp or stopped a player, or had to leave a knob alone: in a notice, and in
// What's happened.

/** A ramp that ended, or with `player`, a setting's own player that stopped. `whose`: "Moss’s", or "Your". */
export interface Ended { whose: string; name: string; player?: boolean }
/** A setting that was left out, because somebody has hold of it. */
export interface Left { who: string; name: string }
/** How many others there were, which nobody names. */
export interface More { ramps: number; players: number; left: number }

const NO_MORE: More = { ramps: 0, players: 0, left: 0 };
const many = (n: number, one: string) => (n === 1 ? `a ${one}` : `${n} ${one}s`);
const alone = (one: Ended) => `${one.whose} ${one.player ? "player" : "ramp"} on ${one.name} ${one.player ? "stopped" : "ended"}.`;

/** Its line in What's happened, after the name of whoever did it: "turned automation back on. Moss’s ramp on Bass cutoff ended."
 *  Of several it names each, since the notice only counts them. `track`: it was only for that one's. */
export function backOnLine(ended: readonly Ended[], left: readonly Left[] = [], track?: string, more = NO_MORE): string {
  const others = more.ramps + more.players;
  const each = [...ended.map((e) => `${e.whose === "Your" ? "your" : e.whose} ${e.player ? "player" : "ramp"} on ${e.name}`), ...(others ? [`${others} more`] : [])];
  const all = [
    ...(each.length > 1 ? [`These ended: ${each.slice(0, -1).join(", ")} and ${each.at(-1)}.`] : ended.map(alone)),
    ...left.map((l) => `${l.who} had hold of ${l.name}, so its automation stayed off.`), ...(more.left ? [`So did that of ${more.left} more.`] : []),
  ];
  return [`turned automation back on${track === undefined ? "" : ` for ${track}`}${all.length ? "." : ""}`, ...all].join(" ");
}

/** Undefined when there's nothing to say: the button going away says it. There's never more than one notice. */
export function backOnNotice(ended: readonly Ended[], left: readonly Left[] = [], more = NO_MORE): string | undefined {
  const named = ended.filter((e) => e.player).length, players = named + more.players, ramps = ended.length - named + more.ramps;
  const what = !(ramps + players) ? undefined
    : ramps + players === 1 && ended[0] ? alone(ended[0])
    : !players ? `${ramps} ramps ended.`
    : !ramps ? `${players} players stopped.`
    : `${many(ramps, "ramp")} and ${many(players, "player")} ended.`.replace(/^a /, "A ");
  const still = [...left.map((l) => `${l.who} has hold of ${l.name}, so its automation is still off.`), ...(more.left ? [`So is that of ${more.left} more.`] : [])];
  return [...(what ? ["Automation is back on.", what] : []), ...still].join(" ") || undefined;
}
