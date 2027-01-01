// What a person does to levels, pans, mutes, solos and sends, as requests to dawai.
import type { MixerActs, SentOn, channels } from "../views/model.ts";
import { curly, reason, type Notice, type telling, type Window } from "./act.ts";
import type { Dawai, Outcome } from "./dawai.ts";
import type { Ref, Refused, Step } from "./messages.ts";
import type { Of } from "./held.ts";
import type { Id } from "./records.ts";
import { reader } from "./shown.ts";
import { atPlace, roundOf, written } from "./units.ts";
import { madeByOther, removedBy } from "./who.ts";

interface With {
  dawai: Dawai; ask: Dawai["ask"]; change: Dawai["edit"]; tell: ReturnType<typeof telling>; notice: Notice; say: Window["say"];
  window: Pick<Window, "gesture" | "letGo">;
  edit: (what: { name: string; done: string; doing: string }, steps: Step[]) => Promise<Outcome>;
  turn: (id: string, which: string, at: number, called?: string, exact?: number) => Promise<Outcome> | undefined;
  own: (track: string, is: string) => Of<"node"> | undefined;
  sounds: () => ReturnType<typeof channels>;
  left: (track: string, o: Outcome) => boolean;
  cannot: ReadonlySet<string>;
}

export function mixerActs({ dawai, ask, change, tell, notice, say, window: { gesture, letGo }, edit, turn, own, sounds, left, cannot }: With): MixerActs {
  const { song } = dawai, { takes } = dawai.known();
  const changed = (name: string) => ({ name, done: "changed", doing: "changing" });
  /** A send being made, or the one last made by a hand. `level`: where that hand has its knob now. */
  let sent: { from: string; to: string; group: string; level: number; busy: boolean } | undefined;
  const sendScale = () => dawai.known().nodes.find((n) => n.id === "feed")?.settings.find((s) => s.id === "level");
  /** Why dawai didn't send or move a track, and who else had just done what's in the way. */
  const refusedSend = (refusal: Refused): SentOn => {
    const { happened, people, you } = dawai.known(), why = refusal.why === "in_the_way" ? "there" : refusal.why === "loop" ? "loop" : "other";
    const by = madeByOther(happened, why === "loop" ? (refusal.causes ?? []).flatMap((c) => c.id ?? []) : refusal.id ? [refusal.id] : [], you);
    return { refused: why, text: reason(refusal), ...(by && { who: people.find((p) => p.id === by)?.name ?? "Someone" }) };
  };
  /** A level or a pan of a track, or Master's level. */
  const strip = (track: string, setting: "level" | "pan", value: number, exact?: number) => {
    const going = dawai.known().going.find((g) => g.track.id === track), n = own(track, "level") ?? going?.strip;
    if (n) turn(n.id, setting, value, `${song.is(track as Ref, "track")?.name ?? going?.track.name} ${setting}`, exact);
  };
  return {
    level: (track, value, exact) => strip(track, "level", value, exact),
    pan: (track, value, exact) => strip(track, "pan", value, exact),
    mute: (track) => {
      const n = own(track, "mute");
      if (!n) return;
      const muted = n.set?.mute !== true;
      if (muted && track === "main") return; // Master is never muted from here, only let be heard again
      void edit(changed(`${song.is(track as Ref, "track")?.name} mute`), [{ set: n.id, field: "set.mute", now: muted }]);
    },
    muteTracks: (tracks, muted) => {
      const steps = tracks.flatMap((track): Step[] => { const n = own(track, "mute"); return n && (n.set?.mute === true) !== muted ? [{ set: n.id, field: "set.mute", now: muted }] : []; });
      if (steps.length) void edit({ name: steps.length === 1 ? "1 track" : `${steps.length} tracks`, done: muted ? "muted" : "unmuted", doing: muted ? "muting" : "unmuting" }, steps);
    },
    // Solo isn't a change to the song, so each is asked for on its own.
    soloTracks(tracks, soloed) {
      const now = dawai.known().solo?.tracks;
      for (const track of tracks) if (!!now?.some((s) => s.track === track) !== soloed) this.solo(track);
    },
    solo: (track) => {
      if (cannot.has("solo")) return say({ id: "no solo", text: "dawai can’t solo tracks yet." });
      const name = song.is(track as Ref, "track")?.name ?? dawai.known().going.find((g) => g.track.id === track)?.track.name, on = dawai.known().solo?.tracks.some((s) => s.track === track);
      if (name === undefined) return;
      void ask(on ? "unsolo" : "solo", { track: track as Id }).then((o) => { if (!left(track, o)) tell(o, { name, done: on ? "unsoloed" : "soloed", doing: on ? "unsoloing" : "soloing" }); });
    },
    // Nothing is said when it can't be sent: the window says that the connection broke, and the slider goes back to what dawai has.
    volume: (to) => dawai.ask("volume", { to }),
    clearSolo: () => void ask("unsolo", { all: true }).then((o) => tell(o, { name: "Solo", done: "cleared", doing: "clearing" })),
    sendLevel: (feed, value, called, exact) => void turn(feed, "level", value, called, exact),
    unsent: () => { const s = sendScale(); return s ? { value: 0, text: written(s, -Infinity), read: reader(s, written(s, -Infinity)), round: roundOf(s) } : { value: 0, text: "off" }; },
    // The send is made once. A hand that moves on meanwhile only says where, and that's set when it's there: all one group, so
    // one undo. Making it anew at each move would cut its sound each time.
    sendNew: (track, to, at, called, exact) => {
      const s = sendScale();
      if (!s) return;
      const level = exact ?? atPlace(s, at) as number, group = `send ${gesture()} ${track} ${to}`, what = changed(called);
      const feed = () => sounds().find((t) => t.id === track)?.goes?.find((g) => g.to === to && g.send)?.send?.node as Ref | undefined;
      if (sent?.busy && sent.from === track && sent.to === to) return void (sent.level = level);
      const set = (is: Ref, now: number, group: string) => void change([{ set: is, field: "set.level", now }], group, letGo()).then((o) => tell(o, what));
      const made = sent?.group === group ? feed() : undefined;
      if (made) return set(made, level, group);
      const mine = { from: track, to, group, level, busy: true as boolean };
      sent = mine;
      void change([{ do: "send", from: track as Ref, to: to as Ref, level }], group, letGo()).then((o) => {
        mine.busy = false;
        tell(o, what);
        const is = o.is === "done" ? feed() : undefined;
        if (is && mine.level !== level) set(is, mine.level, group);
      });
    },
    sendTap: (cables, tap, called) => void edit(changed(called), cables.map((id): Step => ({ set: id as Ref, field: "tap", now: tap }))),
    // A `feed` with no cable left goes with its last one, and its curves too. So one undo brings back all of it.
    stopSending: (cable, called) => void edit({ name: called, done: "removed", doing: "removing" }, [{ remove: cable as Ref }]),
    sendOn: async (track, to, level, effect) => {
      const send = { do: "send" as const, from: track as Ref, ...(level !== undefined && { level }) };
      const made: Step[] = to !== "new" ? [] : !effect ? [{ do: "add_track", as: "?track" }] : [
        { do: "add_track", as: "?track", name: dawai.known().sounds.find((s) => s.id === effect)?.name ?? (effect === "room" ? "Room" : "Echo") },
        { do: "add_node", as: "?effect", is: effect, in: "?track" },
        // All of it through the effect: what's left dry would only be the track a second time.
        { set: "?effect", field: "set.mix", now: 100 },
      ];
      const o = await change([...made, { ...send, to: to === "new" ? "?track" : (to as Ref) }]);
      if (o.is === "done") return { to: to === "new" ? o.ids!["?track"]! : to };
      if (o.is !== "refused") return void tell(o, { name: song.is(track as Ref, "track")?.name ?? "Track", done: "sent on", doing: "sending on" });
      return refusedSend(o.why);
    },
    moveOn: async (track, to) => {
      const goes = dawai.known().music?.tracks.find((t) => t.id === track)?.goes ?? [];
      // The plain cables to Master, which now go elsewhere. A cable that's gone can't be set, so if someone else has just
      // taken the track off Master, the whole edit is refused. Removing it and making another wouldn't be.
      const master = goes.filter((g) => g.to === "main" && !g.send), there = goes.find((g) => g.to === to), name = song.is(track as Ref, "track")?.name ?? "Track";
      if (!master.length) return;
      const target = (to === "new" ? "?track" : to) as Ref;
      const steps: Step[] = to === "new" ? [{ do: "add_track", as: "?track" }]
        // It goes there already, by the plain cable: then only the way to Master ends.
        : there && !there.send ? master.map((g): Step => ({ remove: g.id as Ref }))
        : [
          ...(there ? [{ remove: there.id as Ref }] : []),
          // Only to be refused if someone has just sent it there, which would have it heard twice: made and taken away again.
          { do: "send", from: track as Ref, to: target, as: "?check" }, { remove: "?check" },
        ];
      if (!there || there.send) steps.push(...master.map((g): Step => ({ set: g.id as Ref, field: "to", now: target })));
      const o = await change(steps);
      if (o.is === "done") {
        const id = to === "new" ? o.ids!["?track"]! : to;
        notice("moved on", curly(`${name} now goes to ${song.is(id as Ref, "track")?.name ?? "Track"}, not straight to Master.`), o.number);
        return { to: id };
      }
      if (o.is !== "refused") return void tell(o, { name, done: "moved", doing: "moving" });
      const lost = master.find((g) => !song.is(g.id as Ref, "cable"));
      if (!lost) return refusedSend(o.why);
      const { happened, people, you } = dawai.known(), by = removedBy(happened, lost.id), who = by && by.who !== you ? (people.find((p) => p.id === by.who)?.name ?? "Someone") : undefined;
      return { refused: "other", text: `${who ? `${who} just took ${name} off Master` : `${name} no longer goes straight to Master`}, so it wasn’t moved.` };
    },
    whoRemoved: (track, name) => {
      const { happened, people, you } = dawai.known(), by = removedBy(happened, track);
      if (!by || by.who === you) return undefined;
      const undo = takes.has("undo") ? () => void ask("undo", { number: by.number }).then((o) => tell(o, { name, done: "undone", doing: "undoing" })) : undefined;
      return { who: people.find((p) => p.id === by.who)?.name ?? "Someone", ...(undo && { undo }) };
    },
    clearClipped: () => dawai.clearClipped(),
  };
}
