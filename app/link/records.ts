// The song's records and changes, written exactly as in a song's files: plan/song-format.md says what each field is. They
// follow the table in crates/song/src/kinds.rs. Times are in quarter notes, and settings in their real unit.

/** Such as `t3`. The song itself is `song` and the final mix is `main`. */
export type Id = "song" | "main" | `${"b" | "g" | "s" | "t" | "k" | "r" | "a" | "c" | "x" | "n" | "i" | "w" | "v" | "p" | "y"}${number}`;

/** What a setting or a curve holds. A recording, or a slice of one, is `{ id }`. `ticks` is a time that three decimals can't
 *  say, and `whole`, `number`, `switch` and `text` are for a value of a sort that its field doesn't usually hold. */
export type Value = number | string | boolean | { id: Id } | { ticks: number } | { whole: number } | { number: number | string } | { switch: boolean } | { text: string };
/** Only what was set. The rest is at the start that the list of nodes gives. */
export type Settings = Record<string, Value>;

type Then = "hold" | "line";

/** Each kind's own fields. `R` is how another record is named: by its id, or in a request also by a made-up name. */
export interface Kinds<R = Id> {
  song: { name: string; key?: string; aim?: number; about?: string; end?: number };
  tempo: { at: number; bpm: number; then: Then };
  signature: { at: number; top: number; bottom: number };
  section: { at: number; name: string };
  track: { name: string; colour: number; order: number };
  row: { name: string; order: number };
  /** A name round some of a track's nodes. `on` is only there while the whole rack is off. */
  rack: { in: R; name: string; on?: boolean };
  sample: { name: string; file: string; source?: string; rate: number; frames: number; channels: number; root?: number; beats?: number; loop_from?: number; loop_to?: number };
  /** On the timeline it has `at` and `for`, and in the grid `row`, which can have a signature beside it. */
  clip: { in: R; name: string; loop: number; from: number } & ({ row: R; top?: number; bottom?: number; at?: never; for?: never } | { at: number; for: number; row?: never });
  note: { in: R; at: number; pitch: number; len: number; vel: number };
  node: { in: R; is: string; own?: true; name: string; on: boolean; x?: number; y?: number; tempo?: number; set?: Settings; rack?: R; pinned?: boolean };
  entry: { in: R; list: string; order?: number; set?: Settings };
  cable: { from: R; tap?: "raw" | "before" | "after"; to: R; into?: string; amount?: number };
  curve: { in?: R; node: R; setting: string };
  point: { in: R; at: number; value: Value; then: Then };
  player: { name: string; on: R; setting?: string; code: string; seed: number; by: string };
}
export type Kind = keyof Kinds;
export type Thing<K extends Kind = Kind, R = Id> = { [k in K]: { id: R; kind: k } & Kinds<R>[k] }[K];

/** One small thing a change did. A setting's field is such as `set.cutoff`. Without `now` the field was cleared. */
export type Fact = { made: Thing } | { gone: Thing } | { set: Id; field: string; was?: Value; now?: Value };

/** A change from before this window had the song: what a list shows of it, and not what it did. */
export interface Past extends Pick<Edit, "edit" | "who" | "date" | "bar" | "called" | "title" | "undoes">, Partial<Pick<Edit, "lines">> { group?: { first: number }; did?: undefined }
/** One change, as a line of a song's history has it. */
export interface Edit {
  edit: number;
  after: number; // the change before it. For the file: the window has no use for it
  who: string; // whoever did it, by their permanent id
  player?: Id; // it did this, and `who` started it
  date: number; // milliseconds since the start of 1970
  bar: number;
  called?: string; // an agent's own title. It goes before `title`
  title: string; // goes after a name: `changed Bass Cutoff from 400 Hz to 900 Hz`
  lines: string[];
  group?: { first: number; name: string; place: number };
  undoes: number[];
  ends?: number; // the group this undo ended. For the file
  // Bars that it put into the whole song at `at`, or took out from there on, in order: all that comes after is `by` beats later.
  // `bar` is the bar there and `bars` how many, as they were counted right then. If they went out, `by` and `bars` are below zero
  moved_bars?: { at: number; by: number; bar: number; bars: number }[];
  did: Fact[];
}
