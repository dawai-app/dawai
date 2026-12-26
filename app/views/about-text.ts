// What's typed in About and not yet known to be in the song, and when it's saved. It's kept apart from the panel: it stays
// while another tab is open, and `Live` keeps it when another song is opened, to say what wasn't saved.
import type { Person } from "../look/index.ts";

/** At most this many characters. crates/song/src/kinds.rs holds it. */
export const LONGEST = 2000;
/** So long after the last key, what's typed is saved. */
const AFTER = 3000;

/** As the song keeps it: one kind of line end, and nothing at all for a text of only spaces. */
export const asKept = (text: string) => (text.trim() ? text.replace(/\r\n|[\r\v\f\u0085\u2028\u2029]/g, "\n") : "");
export const length = (text: string) => [...asKept(text)].length;

/** Puts the text in the song. Nothing back: it can't be asked now. `done`: it's in. */
export type Send = (text: string, group: string) => Promise<{ is: string }> | undefined;

export class AboutText {
  #base = ""; // the song's text, as it was last seen or saved
  #draft: string | undefined; // what's in the box, if that may not be the song's
  #sent: string | undefined; // on its way
  #focused = false;
  #group: string | undefined; // one for each visit to the box, so that's one thing to undo
  #timer: ReturnType<typeof setTimeout> | undefined;
  #epoch = 0; // another for each song
  #send: Send = () => undefined;
  #song = "";
  #of: number | undefined; // which song that is: another number for each that's opened
  #watching = new Set<() => void>();
  #n = 0;
  /** Someone else's text, which came while something was typed and not saved. */
  theirs: { text: string; by?: Person } | undefined;
  /** What was typed in a song that was closed before it was saved. */
  lost: { song: string; text: string } | undefined;
  /** The notice that it isn't saved has been closed. */
  hushed = false;

  watch = (look: () => void) => { this.#watching.add(look); return () => { this.#watching.delete(look); }; };
  version = () => this.#n;
  #tell() { this.#n++; this.#watching.forEach((look) => look()); }

  get text() { return this.#draft ?? this.#base; }
  get unsaved() { return this.#draft !== undefined && asKept(this.#draft) !== this.#base; }
  /** Unsaved, and nothing is about to save it. */
  get stuck() { return this.unsaved && !this.#timer && this.#sent !== asKept(this.#draft!); }

  /** The song's text now. `by`: who last changed it. `of`: another for another song, whose text must not meet what was typed
   *  in the one before. */
  see(of: number, song: string, name: string, by: Person | undefined, send: Send) {
    if (this.#of !== undefined && of !== this.#of) this.#another();
    this.#of = of;
    this.#send = send;
    this.#song = name;
    // Our own on its way. It may yet be refused, so it isn't the song's until it's answered.
    if (song === this.#sent) return;
    const draft = this.#draft === undefined ? undefined : asKept(this.#draft);
    if (song === draft) {
      if (song === this.#base && !this.theirs) return;
      this.#base = song;
      this.theirs = undefined;
      if (!this.#focused) this.#draft = undefined;
    } else if (song === this.#base) return; // nothing new
    else {
      this.#group = undefined; // theirs stays one Undo away
      if (draft === undefined || draft === this.#base) this.#draft = this.theirs = undefined;
      else this.theirs = { text: song, ...(by && { by }) };
      this.#base = song;
    }
    this.#tell();
  }

  /** The window is going. Saves what can be, and waits for the answer. False: something typed would be lost with it. */
  async leaving(wait = 3000) {
    this.save();
    if (this.#sent !== undefined) await new Promise<void>((done) => {
      const over = () => { clearTimeout(late); stop(); done(); };
      const late = setTimeout(over, wait), stop = this.watch(() => { if (this.#sent === undefined) over(); });
    });
    return !this.unsaved && !this.lost;
  }

  focus() { this.#focused = true; this.#group = undefined; }
  type(text: string) {
    this.#draft = text;
    this.hushed = false;
    this.#wait();
    this.#tell();
  }
  /** The keyboard has left the box, or the panel has gone. */
  leave() {
    this.#focused = false;
    this.save();
    if (this.#draft !== undefined && asKept(this.#draft) === this.#base && this.#sent === undefined) this.#draft = undefined;
    this.#tell();
  }
  #wait(after = AFTER) {
    this.#stop();
    this.#timer = setTimeout(() => { this.#timer = undefined; this.save(); this.#tell(); }, after);
  }
  #stop() { clearTimeout(this.#timer); this.#timer = undefined; }

  save() {
    this.#stop();
    const value = this.#draft === undefined ? undefined : asKept(this.#draft);
    if (value === undefined || this.theirs || value === (this.#sent ?? this.#base) || length(value) > LONGEST) return;
    // Not the time alone: two visits can begin within a millisecond.
    const epoch = this.#epoch, answer = this.#send(value, (this.#group ??= `about ${Date.now()} ${this.#n}`));
    if (!answer) return;
    this.#sent = value;
    void answer.then((o) => {
      if (epoch !== this.#epoch) return;
      if (this.#sent === value) this.#sent = undefined;
      if (o.is === "done") {
        this.#base = value;
        if (!this.#focused && this.#draft !== undefined && asKept(this.#draft) === value) this.#draft = undefined;
      }
      this.#tell();
    });
  }

  keepMine() {
    this.theirs = undefined;
    this.#group = undefined;
    this.save();
    this.#tell();
  }
  dropMine() {
    this.#stop();
    this.#draft = this.theirs = undefined;
    this.#tell();
  }
  closeLost() { this.lost = undefined; this.#tell(); }
  hush() { this.hushed = true; this.#tell(); }

  /** Another song is here. */
  #another() {
    if (this.unsaved) this.lost = { song: this.#song, text: this.#draft! };
    this.#stop();
    this.#epoch++;
    this.#base = "";
    this.#draft = this.#sent = this.#group = this.theirs = undefined;
    this.#focused = this.hushed = false;
    this.#tell();
  }
}

/** What the Mac app asks the page before it closes its window or quits: see app/shell/main.ts. */
export interface Leaving { dawaiLeaving?: () => Promise<boolean> }

/** Nothing typed goes with the window without a word. A browser can't wait, so it saves, and asks in its own words if that
 *  can't be done. `there`: whether dawai can be asked. */
export function heldOnLeaving(about: AboutText, there: () => boolean, page: EventTarget & Leaving) {
  const before = (e: Event) => {
    about.save();
    if (about.lost || about.stuck || (about.unsaved && !there())) e.preventDefault();
  };
  page.addEventListener("beforeunload", before);
  page.dawaiLeaving = () => about.leaving();
  return () => { page.removeEventListener("beforeunload", before); delete page.dawaiLeaving; };
}
