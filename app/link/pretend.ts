// Stands in for dawai, in tests and the gallery only. It says what it's told to, in the order it's told, and knows no music: an
// edit is done as it was asked, without looking whether it may be.
import type { Connect, Hears, Line } from "./dawai.ts";
import type { Ask, FromDawai, FromWindow, HelloAgain, MadeUp, NodeInfo, Playback, Refused, Step, WindowHello, Whole } from "./messages.ts";
import type { Edit, Fact, Id, Kind, Thing } from "./records.ts";

const TAKES = ["edit", "undo", "cancel", "play", "pause", "jump"];
const LETTERS: Partial<Record<Kind, string>> = { note: "x", clip: "c", track: "t", node: "n", cable: "w" };

export class Pretend {
  readonly heard: FromWindow[] = []; // on the first connection
  readonly again: HelloAgain[] = []; // on the second
  song: Map<string, Thing>;
  version = 1;
  run = "run 1";
  takes = TAKES;
  /** It can't be reached. */
  down = false;
  /** What the window sends goes missing. */
  deaf = false;
  /** After a break it can't say any more what became of a request. */
  forgets = false;
  /** Nothing is answered until `answer` is called. */
  holding = false;
  /** Said to the next request that comes to its answer, instead of doing it. */
  refusal: Pick<Refused, "wrong" | "fix" | "why"> | undefined;
  number = 500;
  playback: Playback = { playing: false, turn: 1, place: { at: 0, running: 0 }, unheard: false };
  people = [{ id: "p1", name: "Anna", person: true }, { id: "a2", name: "Moss", person: false }];
  waiting: Whole["waiting"] = [];
  saving: Whole["saving"] = { saving: "never" };
  next: Whole["next"] = {};
  #nodes: readonly NodeInfo[];
  #all: Hears | undefined;
  #place: Hears | undefined;
  #waits: Ask[] = [];
  #ids = 9000;
  #sent: (Whole["answers"][number])[] = []; // the last answers
  #until = 0;

  constructor(song: readonly Thing[], nodes: readonly NodeInfo[]) {
    this.song = new Map(song.map((x) => [x.id, x]));
    this.#nodes = nodes;
  }

  connect: Connect = {
    all: (to) => this.#line(to, (m) => this.#hear(m as FromWindow), (now) => { this.#all = now; }),
    place: (to) => this.#line(to, (m) => { this.again.push(m as HelloAgain); }, (now) => { this.#place = now; }),
  };
  #line(to: Hears, hear: (m: unknown) => void, set: (to: Hears | undefined) => void): Line {
    queueMicrotask(() => { if (this.down) return to.closed(); set(to); to.opened(); });
    return { send: (text) => { if (!this.down && !this.deaf) hear(JSON.parse(text)); }, close: () => { set(undefined); queueMicrotask(() => to.closed()); } }; // as in a browser, closing it says so too
  }

  say(...all: FromDawai[]) { for (const m of all) this.#all?.heard(JSON.stringify(m)); }
  /** On the second connection. */
  place(at: number, running = at, turn = this.playback.turn) { this.#place?.heard(JSON.stringify({ is: "place", turn, place: { at, running } })); }

  /** The connection breaks. What it heard before still counts. */
  cut(down = false) {
    this.down = down;
    const [a, b] = [this.#all, this.#place];
    this.#all = this.#place = undefined;
    a?.closed();
    b?.closed();
  }
  /** It stopped, and everything with it. */
  restart(song: readonly Thing[]) {
    this.run += "+";
    this.song = new Map(song.map((x) => [x.id, x]));
    this.#waits = []; this.#sent = []; this.#until = 0;
    this.cut();
  }

  #hear(m: FromWindow) {
    this.heard.push(m);
    if (m.is === "hello") return this.#greet(m);
    this.#until = m.ask;
    this.#waits.push(m);
    if (!this.holding) this.answer();
  }

  #greet({ back }: WindowHello) {
    const known = back?.run === this.run && !this.forgets;
    this.say({ is: "hello", version: this.version, run: this.run, window: "w1", you: "p1", takes: this.takes, ...(known && { back: { until: this.#until } }) }, { is: "nodes", nodes: [...this.#nodes] });
    this.whole(known ? this.#sent.filter((a) => a.ask > back!.answered) : []);
  }
  whole(answers: Whole["answers"] = []) {
    const { number, playback, people, waiting, saving, next } = this;
    this.say({ is: "whole", number, song: [...this.song.values()], people, waiting, playback, saving, next, answers });
  }

  /** Answers the oldest requests, or all. */
  answer(many = Infinity) { for (const ask of this.#waits.splice(0, many)) this.#do(ask); }

  #do(m: Ask) {
    const refused = this.refusal, done = (a: Whole["answers"][number]) => { this.#sent.push(a); return a; };
    this.refusal = undefined;
    if (refused) return this.say(done({ is: "refused", ask: m.ask, ...refused }));
    if (m.is === "edit") {
      const ids: Record<MadeUp, Id> = {}, change = this.#edit("p1", m.steps, ids);
      done({ is: "answer", ask: m.ask, number: change.edit, ids });
      return this.say({ is: "change", change, answer: { ask: m.ask, ids } });
    }
    if (m.is === "play" || m.is === "pause" || m.is === "jump") {
      const { place, unheard } = this.playback;
      this.playback = { playing: m.is === "jump" ? this.playback.playing : m.is === "play", turn: this.playback.turn + 1, place: m.is === "jump" ? { ...place, at: m.at } : place, unheard: m.is === "play" ? false : unheard };
      this.say({ is: "playback", playback: this.playback });
    }
    if (m.is === "cancel") this.say({ is: "waiting", waiting: (this.waiting = this.waiting.filter((w) => w.number !== m.number)) });
    this.say(done({ is: "answer", ask: m.ask }));
  }

  /** Someone else does something. */
  by(who: string, ...steps: Step[]) { this.say({ is: "change", change: this.#edit(who, steps, {}) }); }

  #edit(who: string, steps: readonly Step[], ids: Record<MadeUp, Id>): Edit {
    const real = <T>(x: T): T => (typeof x === "string" && x in ids ? (ids[x as unknown as MadeUp] as T) : x), did: Fact[] = [];
    for (const s of steps) {
      if ("make" in s) {
        const id = `${LETTERS[s.make.kind] ?? "n"}${this.#ids++}` as Id;
        ids[s.make.id as MadeUp] = id;
        const made = Object.fromEntries(Object.entries({ ...s.make, id }).map(([k, v]) => [k, real(v)])) as unknown as Thing;
        this.song.set(id, made);
        did.push({ made });
      } else if ("remove" in s) {
        const gone = this.song.get(real(s.remove))!;
        this.song.delete(gone.id);
        did.push({ gone });
      } else {
        const id = real(s.set) as Id, x = structuredClone(this.song.get(id)!) as unknown as { [k: string]: unknown; set?: Record<string, unknown> };
        if (s.field.startsWith("set.")) x.set = { ...x.set, [s.field.slice(4)]: s.now }; else x[s.field] = s.now;
        this.song.set(id, x as unknown as Thing);
        did.push({ set: id, field: s.field, now: s.now as never });
      }
    }
    const edit = ++this.number;
    if (who === "p1") this.say({ is: "next", next: (this.next = { undo: edit }) }); // before the answer, like all that a request causes
    return { edit, after: edit - 1, who, date: 0, bar: 1, title: `changed ${steps.length} ${steps.length === 1 ? "thing" : "things"}`, lines: [], undoes: [], did };
  }
}
