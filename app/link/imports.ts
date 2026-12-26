// The sound files a person drops on the window, or chooses with "Import a file…": each comes into dawai in its turn, and one
// edit puts it in the song. All of one drop is one group, so one undo takes them back.
import { curly, reason } from "./act.ts";
import type { FileHere } from "./bring.ts";
import type { Dawai, Outcome } from "./dawai.ts";
import type { Ref, Step } from "./messages.ts";
import type { Id } from "./records.ts";
import type { Arriving } from "../views/model.ts";

export interface Dropped { file: FileHere; folder?: boolean }
/** One drop. `to`: the track with no sound that it was dropped on, until a file is on it, and then `on` has its name. */
interface Drop { group: string; songs: number; to?: string; on?: string; came: string[]; here: string[]; number?: number; told?: boolean }
interface Row extends Arriving { file: FileHere; folder?: boolean; drop: Drop; stop: AbortController }

/** The reason without the file's name at its start: its row shows the name right above. */
function unnamed(why: string, name: string) {
  const called = curly(name.split(/\s+/).filter(Boolean).join(" ")); // as dawai writes it
  if (why.startsWith(`${called}: `)) return why.slice(called.length + 2);
  // What a recording would be called has no ending.
  const start = [called, `${called.replace(/\.[^.]*$/, "")} needs`].find((s) => why.startsWith(`${s} `));
  return start ? `It${why.slice(start.replace(/ needs$/, "").length)}` : why;
}

export class Imports {
  readonly #dawai: Dawai;
  readonly #say: (text: string, number?: number) => void;
  readonly #watching = new Set<() => void>();
  #all: Row[] = [];
  #rows: readonly Arriving[] = [];
  #ids = 0;
  #busy = false;

  /** `say`: a notice at the bottom. `number`: the change it's about, to undo. */
  constructor(dawai: Dawai, say: (text: string, number?: number) => void) {
    this.#dawai = dawai;
    this.#say = say;
  }

  watch = (look: () => void) => { this.#watching.add(look); return () => { this.#watching.delete(look); }; };
  rows = () => this.#rows;

  /** `to`: the track it was dropped on, if that has no sound. */
  add(files: readonly Dropped[], to?: string) {
    const drop: Drop = { group: `import ${Date.now()} ${++this.#ids}`, songs: this.#dawai.songs, to, came: [], here: [] };
    for (const { file, folder } of files) {
      this.#all.push({ id: ++this.#ids, name: file.name, waits: true, file, drop, stop: new AbortController(), ...(folder && { folder, waits: false, refused: "Drop the files in it, not the folder." }) });
    }
    this.#tell();
    void this.#run();
  }

  cancel(id: number) {
    const row = this.#all.find((r) => r.id === id);
    if (!row || row.landing) return; // the edit is on its way: it's undone instead
    this.#remove(row);
    row.stop.abort();
    this.#done(row.drop);
  }

  /** Takes away a row that says why. */
  close(id: number) {
    const row = this.#all.find((r) => r.id === id);
    if (row) this.#remove(row);
  }

  /** Another song is open. Nothing more of the last one's comes in, and that's said. */
  moved() {
    const old = this.#all.filter((r) => r.drop.songs !== this.#dawai.songs);
    if (!old.length) return;
    this.#all = this.#all.filter((r) => !old.includes(r));
    for (const r of old) r.stop.abort();
    this.#tell();
    const lost = old.filter((r) => !r.folder && !r.refused);
    if (lost.length) this.#say(`Another song was opened, so ${lost.length === 1 ? lost[0]!.name : `${lost.length} files`} didn’t come in.`);
  }

  /** dawai has stopped working on this song, so nothing more comes in. */
  fault() {
    const left = this.#all.filter((r) => !r.refused);
    for (const r of left) {
      // One whose edit is on its way may be in.
      this.#refuse(r, "dawai stopped working on this song before this file was in.", r.landing);
      r.stop.abort();
    }
  }

  async #run() {
    if (this.#busy) return;
    this.#busy = true;
    for (let row; (row = this.#all.find((r) => r.waits)); ) {
      await this.#bring(row);
      this.#done(row.drop);
    }
    this.#busy = false;
  }

  /** Whether it's still wanted: it wasn't cancelled or refused, and its song is still the one that's open. */
  #wanted = (row: Row) => this.#all.includes(row) && !row.refused && row.drop.songs === this.#dawai.songs;

  async #bring(row: Row) {
    row.waits = false;
    row.done = 0;
    this.#tell();
    if (!this.#wanted(row)) return;
    const got = await this.#dawai.bring(row.file, { signal: row.stop.signal, far: (part) => {
      const done = Math.floor(part * 100) / 100; // a large file says it more often than anyone can see
      if (done === row.done) return;
      row.done = done;
      this.#tell();
    } });
    if (got.is === "no") { if (this.#wanted(row)) this.#refuse(row, curly(reason(got))); return; }
    if (this.#wanted(row)) await this.#land(row, got.file, got.name, got.same);
    got.done();
  }

  /** The one edit for a file that dawai has. `same`: the recording of the song that's this file already. */
  async #land(row: Row, file: string, name: string, same?: Id) {
    const { drop } = row;
    // By now it may have a sound, or be gone: then the file only goes into the song.
    let on = this.#dawai.known().music?.tracks.find((t) => t.id === drop.to && t.free);
    const steps = (): Step[] => [
      ...(same ? [] : [{ do: "add_sample", as: "?sample", file } as const]),
      ...(on ? [{ do: "add_sound", as: "?new", sample: same ?? "?sample", to: on.id as Ref } as const] : []),
    ];
    const called = () => (same ? this.#dawai.song.is(same as Ref, "sample")?.name ?? name : name);
    if (!steps().length) return this.#landed(row, () => drop.here.push(called()));
    row.landing = true;
    this.#tell();
    let outcome: Outcome = await this.#dawai.edit(steps(), drop.group);
    if (outcome.is === "refused" && on && row.drop.songs === this.#dawai.songs) {
      on = undefined;
      if (!steps().length) return this.#landed(row, () => drop.here.push(called()));
      outcome = await this.#dawai.edit(steps(), drop.group);
    }
    if (!this.#wanted(row)) return;
    if (outcome.is === "refused") return this.#refuse(row, curly(reason(outcome.why)));
    if (outcome.is === "not made") return this.#refuse(row, "The connection to dawai broke.");
    if (outcome.is !== "done") return this.#refuse(row, "The connection to dawai broke. Look whether it came in.", true);
    const { number, ids } = outcome;
    this.#landed(row, () => {
      drop.number = number;
      const sample = (same ?? ids?.["?sample"]) as Ref | undefined, called = (sample && this.#dawai.song.is(sample, "sample")?.name) || name;
      drop.came.push(called);
      if (on) { drop.on = on.name; drop.to = undefined; } // the rest go into the song
    });
  }

  #landed(row: Row, note: () => void) {
    note();
    this.#remove(row);
  }

  /** Says what came of a drop, once nothing of it is on its way. */
  #done(drop: Drop) {
    const { came, here, on, number } = drop;
    if (drop.told || drop.songs !== this.#dawai.songs || this.#all.some((r) => r.drop === drop && !r.refused)) return;
    drop.told = true;
    const says = [
      came.length > 1 ? `Imported ${came.length} files.` : came.length ? (on ? `${on} now plays ${came[0]}.` : `Imported ${came[0]}.`) : "",
      here.length > 1 ? `${here.length} files are in this song already.` : here.length ? `${here[0]} is in this song already.` : "",
    ].filter(Boolean).join(" ");
    if (says) this.#say(curly(says), came.length ? number : undefined);
  }

  #refuse(row: Row, why: string, unsure = false) {
    row.refused = unnamed(why, row.name);
    row.unsure = unsure;
    row.waits = row.landing = false;
    this.#tell();
  }

  #remove(row: Row) {
    this.#all = this.#all.filter((r) => r !== row);
    this.#tell();
  }

  #tell() {
    this.#rows = this.#all.map(({ id, name, done, waits, landing, refused, unsure }) => ({ id, name, done, waits, landing, refused, unsure }));
    for (const look of this.#watching) look();
  }
}
