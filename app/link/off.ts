// What a notice says when turning automation back on ended a ramp or stopped a player, or had to leave a knob alone.

/** A ramp that ended, or with `player`, a setting's own player that stopped. `whose`: "Moss's", or "Your". */
export interface Ended { whose: string; name: string; player?: boolean }
/** A setting that was left out, because somebody has hold of it. */
export interface Left { who: string; name: string }

const many = (n: number, one: string) => (n === 1 ? `a ${one}` : `${n} ${one}s`);

/** Undefined when there's nothing to say: the button going away says it. There's never more than one notice. */
export function backOnNotice(ended: readonly Ended[], left: readonly Left[] = []): string | undefined {
  const [one] = ended, ramps = ended.filter((e) => !e.player).length, players = ended.length - ramps;
  const what = !one ? undefined
    : ended.length === 1 ? `${one.whose} ${one.player ? "player" : "ramp"} on ${one.name} ${one.player ? "stopped" : "ended"}.`
    : !players ? `${ramps} ramps ended.`
    : !ramps ? `${players} players stopped.`
    : `${many(ramps, "ramp")} and ${many(players, "player")} ended.`.replace(/^a /, "A ");
  const still = left.map((l) => `${l.who} has hold of ${l.name}, so its automation is still off.`);
  return [...(what ? ["Automation is back on.", what] : []), ...still].join(" ") || undefined;
}
