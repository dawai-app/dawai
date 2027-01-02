// History's lines: how a change goes into the list, and the older ones that are asked for a page at a time, everyone's or one
// person's. One page at a time: the next is never asked for before the last has come.
import type { Outcome, Happened } from "./dawai.ts";
import type { Asks, Beside, Older } from "./messages.ts";
import type { Id } from "./records.ts";

/** What dawai gives with the song, and what a window holds before it has asked for older ones. */
export const KEPT = 200;
/** No list is ever longer than this. */
export const MOST = 2000;
/** "Show it" goes this far back. */
const PAGES = 5;

export interface Theirs { who: string; lines: readonly Happened[]; beside: readonly Beside[]; more: boolean }
export interface History {
  paged?: true; // older lines are in `happened`, so it holds up to `MOST`
  more?: boolean; // there may be older ones than `happened` has
  who?: string; // whose are picked. Everyone's without it
  theirs?: Theirs; // the picked one's, or the one before until the first page has come
  asking?: { who?: string; before?: number; stale?: true }; // the page that's on its way. `stale`: what it was for is gone
  failed?: boolean;
  came?: { n: number; count: number; older?: true }; // one more for each page and each pick, to be read aloud
}

/** One line for each change, and one for a whole group. An undo isn't a line of its own: it marks what it undid. Newest first. */
export function listed(all: readonly Happened[], newest: Pick<Happened, "change" | "together" | "tracks" | "clips">, most = KEPT): Happened[] {
  const { change } = newest, undoes = new Set(change.undoes), here = (h: Happened) => undoes.has(h.redone ?? h.change.edit) || undoes.has(h.change.edit), again = (h: Happened) => !!h.undone && undoes.has(h.undone.by);
  const line = ({ change, together, tracks, clips }: typeof newest): Happened => ({ change, ...(together && { together }), ...(tracks && { tracks }), ...(clips?.length && { clips }) });
  if (all.some((h) => here(h) || again(h))) return all.map((h) => (again(h) ? { ...line(h), redone: change.edit } : here(h) ? { ...line(h), undone: { by: change.edit, who: change.who } } : h));
  const { group } = change;
  return [line(newest), ...all.filter((h) => !group || h.change.group?.first !== group.first || h.change.who !== change.who)].slice(0, most);
}

/** Whether a change marks one of these lines. */
const marks = (all: readonly Happened[], undoes: readonly number[] = []) => all.some((h) => undoes.includes(h.redone ?? h.change.edit) || undoes.includes(h.change.edit) || (!!h.undone && undoes.includes(h.undone.by)));

/** One person's list after a change. `everyone`: the list of all, from before it, which knows whose line an undo marks. */
export function theirsAfter(theirs: Theirs, everyone: readonly Happened[], newest: Parameters<typeof listed>[1], most = MOST): Theirs {
  const { change } = newest;
  if (!marks(theirs.lines, change.undoes) && (change.who !== theirs.who || marks(everyone, change.undoes))) return theirs;
  const lines = listed(theirs.lines, newest, most);
  return { ...theirs, lines, more: theirs.more || (lines.length === most && theirs.lines.length === most) };
}

/** The list with a page under it. A line of an undo or a redo that the page shows as a mark on its own line goes. */
export function joined(held: readonly Happened[], page: Older): Happened[] {
  const lines = page.happened.map(({ change, tracks, together, undone, redone }): Happened => ({ change, ...(together && { together }), ...(tracks && { tracks }), ...(undone && { undone }), ...(redone !== undefined && { redone }) })).reverse();
  const by = new Set(lines.flatMap((l) => [l.undone?.by, l.redone])), about = new Set(lines.map((l) => l.change.edit));
  const kept = held.filter((h) => !by.has(h.change.edit) && !h.change.undoes?.some((n) => about.has(n)));
  const have = new Set(kept.map((h) => h.change.edit)), group = ({ change: c }: Happened) => (c.group ? `${c.who} ${c.group.first}` : undefined), groups = new Set(kept.map(group));
  return [...kept, ...lines.filter((l) => !have.has(l.change.edit) && (group(l) === undefined || !groups.has(group(l))))].slice(0, MOST);
}

/** Both, each once, newest first. */
export const besides = (a: readonly Beside[], b: readonly Beside[]): Beside[] => [...new Map([...a, ...b].map((x) => [x.id, x])).values()].sort((x, y) => y.id - x.id);

/** The line that a change is in: its own, that of what it undid or brought back, or that of its group. */
export const lineWith = (lines: readonly Happened[], n: number) => lines.find((h) => h.change.edit === n || h.redone === n || h.undone?.by === n) ?? lines.find(({ change: g }) => g.group && g.group.first <= n && n <= g.edit);

interface Holds { history: History; happened: readonly Happened[]; beside: readonly Beside[]; gone: Partial<Record<Id, string>>; takes: ReadonlySet<string> }

/** Asks for older lines and puts them where they belong. */
export class Paging {
  #coming: Promise<void> = Promise.resolve();
  readonly known: () => Holds;
  readonly tell: (part: Partial<Holds>) => void;
  readonly ask: (more: Asks["older"]) => Promise<Outcome>;
  constructor(known: Paging["known"], tell: Paging["tell"], ask: Paging["ask"]) { this.known = known; this.tell = tell; this.ask = ask; }

  /** The next page of what's picked, if there is one. While one is on its way, that one. Also "Try again". */
  older(): Promise<void> {
    const { history: h, happened, takes } = this.known();
    if (!takes.has("older")) return Promise.resolve();
    if (h.asking) return this.#coming;
    const first = h.who !== undefined && h.theirs?.who !== h.who;
    const lines = h.who === undefined ? happened : h.theirs?.lines ?? [];
    if (!first && (!(h.who === undefined ? h.more : h.theirs!.more) || lines.length >= MOST || !lines.length)) return Promise.resolve();
    const asking = { ...(h.who !== undefined && { who: h.who }), ...(!first && { before: lines.at(-1)!.change.edit }) };
    this.tell({ history: { ...h, asking, failed: false } });
    return (this.#coming = this.ask({ ...asking }).then((o) => this.#came(asking, o)));
  }

  #came(asking: NonNullable<History["asking"]>, o: Outcome) {
    const known = this.known(), { asking: now, ...h } = known.history, { who, before } = asking;
    if (now !== asking) return; // there's another song
    // Whoever was picked meanwhile has no page yet, so theirs is asked for now.
    const owed = () => (h.who !== undefined && h.theirs?.who !== h.who ? this.older() : undefined);
    // What it was for has gone meanwhile, or another is picked: a page of everyone's is good either way.
    if (asking.stale || (who !== undefined && who !== h.who)) {
      this.tell({ history: h });
      return who === h.who ? undefined : owed();
    }
    const page = o.is === "done" ? o.older : undefined;
    if (!page) {
      this.tell({ history: who === h.who ? { ...h, failed: true } : h });
      return who === h.who ? undefined : owed();
    }
    const came = { n: (h.came?.n ?? 0) + 1, count: page.happened.length, ...(before !== undefined && { older: true as const }) }, gone = { ...page.gone, ...known.gone };
    if (who === undefined) {
      this.tell({ gone, happened: joined(known.happened, page), beside: besides(known.beside, page.beside), history: { ...h, paged: true, more: !!page.more, ...(h.who === undefined && { came }) } });
      return owed();
    }
    const held = before === undefined ? undefined : h.theirs;
    this.tell({ gone, history: { ...h, theirs: { who, lines: joined(held?.lines ?? [], page), beside: besides(held?.beside ?? [], page.beside), more: !!page.more }, came } });
  }

  /** From the menu: one person's by their id, or everyone's. */
  pick(who?: string) {
    const { history: h, happened } = this.known();
    if (who === h.who) return;
    const { who: _, failed: __, theirs, ...rest } = h;
    this.tell({ history: { ...rest, ...(who === undefined ? { came: { n: (h.came?.n ?? 0) + 1, count: happened.length } } : { who, ...(theirs && { theirs }) }) } });
    if (who !== undefined) void this.older();
  }

  /** "Show it": everyone's, as far back as the change, five pages at most. The line it's in, unless that's further back. */
  async reveal(n: number): Promise<number | undefined> {
    this.pick();
    // One person's page that's on its way is waited for, and isn't one of the five.
    if (this.known().history.asking?.who !== undefined) await this.#coming;
    for (let pages = 0; ; pages++) {
      const { happened, history } = this.known(), line = lineWith(happened, n);
      if (line) return line.change.edit;
      const oldest = happened.at(-1)?.change.edit;
      if (pages === PAGES || !history.more || oldest === undefined || oldest <= n) return undefined;
      await this.older();
      if (this.known().history.failed || this.known().history.who !== undefined) return undefined;
    }
  }
}
