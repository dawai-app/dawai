// The song as this window has it: the records dawai last said, over them the settings that something else than the song sets
// just now or that isn't heard yet, and over those the person's own requests that have no answer yet. So what a person does shows at once, and a refusal, or the whole song again, needs nothing to be put back by hand.
import type { Action, MadeUp, Moved, Ref, Step } from "./messages.ts";
import type { Edit, Fact, Id, Kind, Settings, Thing, Value } from "./records.ts";

type Any = Thing<Kind, Ref>;
export type Of<K extends Kind> = Extract<Any, { kind: K }>;
interface Asked { ask: number; steps: readonly Step[] }

export class Held {
  readonly #said = new Map<Ref, Any>(); // by dawai
  readonly #shown = new Map<Ref, Any>(); // the same, with the requests over it
  readonly #naming = new Map<Ref, Set<Ref>>(); // what's in each record, or names it some other way
  readonly #laid = new Set<Ref>(); // where the two may differ
  #asked: Asked[] = [];
  #moved: readonly Moved[] = [];
  #still: readonly Heard[] = [];
  #changed = new Map<Ref, Any | undefined>(); // as each was when `changes` was last asked

  /** Never change what this gives: anything that's changed gets a new one. */
  get = (id: Ref) => this.#shown.get(id);
  is<K extends Kind>(id: Ref, kind: K) { const x = this.#shown.get(id); return x?.kind === kind ? (x as Of<K>) : undefined; }
  /** As dawai last said it, without what lies over it. */
  said<K extends Kind>(id: Ref, kind: K) { const x = this.#said.get(id); return x?.kind === kind ? (x as Of<K>) : undefined; }
  /** This record with what lies over its settings: where a hand has them. */
  over<K extends Kind>(x: Of<K>): Of<K> {
    for (const step of this.#over()) if ("set" in step && step.set === x.id) x = withField(x, step.field, step.now) as Of<K>;
    return x;
  }
  /** Everything of a kind that names this, such as the notes of a clip. In no order. */
  naming<K extends Kind>(id: Ref, kind: K) {
    const all: Of<K>[] = [];
    for (const by of this.#naming.get(id) ?? []) { const x = this.is(by, kind); if (x) all.push(x); }
    return all;
  }
  /** Everything of a kind. It looks at the whole song, so not on every change. */
  all<K extends Kind>(kind: K) { return [...this.#shown.values()].filter((x): x is Of<K> => x.kind === kind); }

  /** What changed since it was last asked: each record as it was then. What's still the same isn't in it. */
  changes(): ReadonlyMap<Ref, Any | undefined> {
    const all = this.#changed;
    for (const [id, was] of all) if (was === this.#shown.get(id)) all.delete(id);
    this.#changed = new Map();
    return all;
  }

  /** Everything, at any time. Where a record is the same it's kept, so nothing is drawn again for it. */
  whole(song: readonly Thing[], answered: readonly Answered[] = [], moved: readonly Moved[] = []) {
    this.#lay(() => {
      this.#moved = moved;
      const gone = new Set(this.#said.keys());
      for (const x of song) { gone.delete(x.id); this.#say(x.id, x); }
      for (const id of gone) this.#say(id, undefined);
      for (const a of answered) this.#settle(a);
    });
  }

  /** The next change. `answered`: the request of this window that made it. */
  change(edit: Pick<Edit, "did">, answered?: Answered) {
    this.#lay(() => {
      for (const fact of edit.did) this.#do(fact);
      if (answered) this.#settle(answered);
    });
  }

  /** Every setting that's moved or held, and at what. */
  moves(moved: readonly Moved[]) { this.#lay(() => { this.#moved = moved; }); }

  /** The settings that are heard as they were, because the edit that sets them waits. They show what's heard, and so a hand begins
   *  there. Says whether any is different. */
  waits(still: readonly Heard[]) {
    if (JSON.stringify(still) === JSON.stringify(this.#still)) return false;
    this.#lay(() => { this.#still = still; });
    return true;
  }

  /** What lies over the song, the last on top. */
  #over() { return [...this.#still, ...this.#moved, ...this.#asked.flatMap((a) => plain(a.steps))]; }

  /** Whether something lies over what the song has there: where a hand has it, what's heard until an edit lands, or a request that shows. */
  isSet(id: Ref, field: string) { return this.#over().some((s) => "set" in s && s.set === id && s.field === field); }

  /** The same, but for what's only heard until an edit lands. */
  isTaken(id: Ref, field: string) { return [...this.#moved, ...this.#asked.flatMap((a) => plain(a.steps))].some((s) => "set" in s && s.set === id && s.field === field); }

  /** Lays a request over the song. The same number again takes the place of what it asked before. One with an action in it
   *  doesn't show before its answer: only dawai knows what that comes to. */
  ask(ask: number, steps: readonly Step[]) {
    const all = this.#asked, at = all.findIndex((a) => a.ask === ask);
    this.#lay(() => { if (at < 0) all.push({ ask, steps }); else all[at] = { ask, steps }; });
  }
  /** It was refused, or did nothing, or never got there. */
  drop(...asks: number[]) {
    if (asks.length) this.#lay(() => asks.forEach((ask) => this.#settle({ ask })));
  }

  /** It was answered, and changed nothing. What it called something that was there already goes by its id from now on. */
  answer(answered: Answered) { this.#lay(() => this.#settle(answered)); }

  #do(fact: Fact) {
    if ("made" in fact) this.#say(fact.made.id, fact.made);
    else if ("gone" in fact) this.#say(fact.gone.id, undefined);
    else { const x = this.#said.get(fact.set); if (x) this.#say(fact.set, withField(x, fact.field, fact.now)); }
  }

  #settle({ ask, ids = {} }: Answered) {
    this.#asked = this.#asked.filter((a) => a.ask !== ask);
    if (Object.keys(ids).length) this.#asked = this.#asked.map((a) => ({ ...a, steps: a.steps.map((s) => renamed(s, ids)) })); // they may be about its new things
  }

  /** Takes the requests off, does something to what's under them, and lays those that are left over it again. */
  #lay(change: () => void) {
    const under = [...this.#laid];
    this.#laid.clear();
    for (const id of under) this.#show(id, this.#said.get(id));
    change();
    for (const { set, field, now } of [...this.#still, ...this.#moved]) this.#try({ set, field, now });
    for (const { steps } of this.#asked) for (const step of plain(steps)) this.#try(step);
  }

  #try(step: Exclude<Step, Action>) {
    const put = (id: Ref, x: Any | undefined) => { this.#laid.add(id); this.#show(id, x); };
    if ("make" in step) put(step.make.id, step.make);
    else if ("set" in step) {
      const x = this.#shown.get(step.set);
      if (x) put(step.set, withField(x, step.field, step.now)); // otherwise someone else has removed it meanwhile, and dawai will say so
    } else {
      // What goes along is worked out as far as the window can. dawai's answer says what really went.
      const all = [step.remove];
      for (let id = all.pop(); id !== undefined; id = all.pop()) {
        if (!this.#shown.has(id)) continue;
        all.push(...(this.#naming.get(id) ?? []));
        put(id, undefined);
      }
    }
  }

  #say(id: Ref, now: Any | undefined) {
    const was = this.#said.get(id);
    if (was && now && same(was, now)) return;
    if (now) this.#said.set(id, now); else this.#said.delete(id);
    this.#show(id, now);
  }

  #show(id: Ref, now: Any | undefined) {
    const was = this.#shown.get(id), first = this.#changed.get(id);
    if (was === now) return;
    if (!this.#changed.has(id)) this.#changed.set(id, was);
    else if (first && now && same(first, now)) now = first; // back to what it was, such as a request that became a change
    for (const by of was ? named(was) : []) { const all = this.#naming.get(by); all?.delete(id); if (!all?.size) this.#naming.delete(by); }
    for (const by of now ? named(now) : []) { const all = this.#naming.get(by); if (all) all.add(id); else this.#naming.set(by, new Set([id])); }
    if (now) this.#shown.set(id, now); else this.#shown.delete(id);
  }
}

/** What a setting still is, in its own unit. */
export type Heard = Pick<Moved, "set" | "field"> & { now?: Moved["now"] }; // without `now`, the field isn't there

/** A request that got its answer, and what its new things are called now. */
export interface Answered { ask: number; ids?: Record<MadeUp, Id> }

const NAMES = ["in", "row", "from", "to", "node", "on", "rack"]; // the fields that can hold another record's id
const id = (x: unknown): x is Ref => typeof x === "string" && /^(\?.*|main|song|[a-z]\d+)$/.test(x);

/** The records that this one names. A clip's `from` is a time, and a player's or a node's `on` can be yes or no. What a
 *  setting holds isn't in here: a recording can't be removed while it's used. */
function named(x: Any) {
  const all: Ref[] = [];
  for (const field of NAMES) { const by = (x as unknown as Record<string, unknown>)[field]; if (id(by)) all.push(by); }
  return all;
}

/** `field` is such as `pitch` or `set.cutoff`. Without a value it's cleared. */
export function withField(x: Any, field: string, now: Value | { id: MadeUp } | undefined): Any {
  const put = (all: Record<string, unknown>, key: string, value: unknown) => {
    const next = { ...all };
    if (value === undefined) delete next[key]; else next[key] = value;
    return next;
  };
  if (!field.startsWith("set.")) return put(x as object as Record<string, unknown>, field, now) as unknown as Any;
  const set = put((x as { set?: Settings }).set ?? {}, field.slice(4), now);
  return put(x as object as Record<string, unknown>, "set", Object.keys(set).length ? set : undefined) as unknown as Any;
}

/** The steps of a request that shows before its answer. None if there's an action in it. */
const plain = (steps: readonly Step[]) => { const some = steps.filter((s): s is Exclude<Step, Action> => !("do" in s)); return some.length === steps.length ? some : []; };

/** What can be anything in an action, also something that looks like a made-up name. `as` is for new names. */
const WORDS = ["do", "as", "kind", "name", "setting", "then", "value", "field", "tool", "is", "switch", "with"];
/** An action with each name of a record in it put through this. */
function inAction<T>(x: T, to: (name: Ref) => Ref): T {
  if (id(x)) return to(x) as T;
  if (Array.isArray(x)) return x.map((one) => inAction(one, to)) as T;
  if (!x || typeof x !== "object") return x;
  return Object.fromEntries(Object.entries(x).map(([key, one]) => [key, WORDS.includes(key) ? one : inAction(one, to)])) as T;
}

/** What the new things of a request are called until they have ids. */
export const made = (steps: readonly Step[] = []): Ref[] => steps.flatMap((s) => ("make" in s ? [s.make.id] : "do" in s && "as" in s && s.as ? s.as : []));

/** The same step, with what were made-up names by their ids. */
export function renamed(step: Step, ids: Record<MadeUp, Id>): Step {
  const to = <T>(x: T): T => (typeof x === "string" && x.startsWith("?") && x in ids ? (ids[x as unknown as MadeUp] as T) : x);
  const value = <T>(x: T): T => (x && typeof x === "object" && "id" in x ? ({ ...x, id: to(x.id) } as T) : x);
  if ("do" in step) return inAction(step, to);
  if ("remove" in step) return { remove: to(step.remove) };
  if ("set" in step) {
    const now = NAMES.includes(step.field) ? to(step.now) : value(step.now);
    return { set: to(step.set), field: step.field, ...(now === undefined ? {} : { now }) };
  }
  const make = { ...step.make, id: to(step.make.id) } as unknown as Record<string, unknown>;
  for (const field of NAMES) if (field in make) make[field] = to(make[field]);
  if (make.set) make.set = Object.fromEntries(Object.entries(make.set as Settings).map(([k, v]) => [k, value(v)]));
  return { make: make as unknown as Any };
}

/** The made-up names a request uses that it doesn't make itself: another one has to be answered first. */
export function needs(steps: readonly Step[]) {
  const its = new Set(made(steps)), all = new Set<Ref>();
  const use = (x: unknown) => { if (id(x) && x.startsWith("?") && !its.has(x)) all.add(x); };
  const value = (x: unknown) => { if (x && typeof x === "object" && "id" in x) use(x.id); };
  for (const s of steps) {
    if ("do" in s) inAction(s, (name) => { use(name); return name; });
    else if ("remove" in s) use(s.remove);
    else if ("set" in s) { use(s.set); if (NAMES.includes(s.field)) use(s.now); value(s.now); }
    else { named(s.make).forEach(use); Object.values((s.make as { set?: Settings }).set ?? {}).forEach(value); }
  }
  return all as Set<MadeUp>;
}

/** Whether two records say the same, whatever order their fields are in. */
function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return false;
  const x = a as Record<string, unknown>, y = b as Record<string, unknown>, keys = Object.keys(x);
  return keys.length === Object.keys(y).length && keys.every((k) => k in y && same(x[k], y[k]));
}
