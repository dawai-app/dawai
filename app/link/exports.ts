// What a person sends and reads when they export the song: the requests, and which tracks get a file in a set of stems.
import type { Act, Exports, Picking, SaveIn, Stems } from "../views/model.ts";
import type { Dawai, Known } from "./dawai.ts";
import type { Id } from "./records.ts";

/** Which tracks get a file, and why the others don't, so far as the song alone tells: one that turns out silent gets none. */
export function stemsOf(dawai: Pick<Dawai, "song" | "known">): Stems {
  const { song } = dawai, tracks = dawai.known().music?.tracks ?? [];
  const trackOf = (id: Id) => { let at = id; for (let n = song.is(at, "node"); n; n = song.is(at, "node")) at = n.in as Id; return at; };
  const cables = song.all("cable");
  const sends = cables.filter((c) => c.to === "main" || song.is(c.to as Id, "track")).map((c) => ({ from: trackOf(c.from as Id), at: c.from as string, tap: c.tap, to: c.to as string }));
  // Whether the track's mute silences what goes this way: taken after it, straight from the track or through a send.
  const muteStops = (c: (typeof sends)[number]) => {
    const into = c.at === c.from ? [c] : cables.filter((o) => o.to === c.at && o.from !== c.at);
    return into.length > 0 && into.every((o) => o.from === c.from && o.tap === "after");
  };
  const goes = (track: string) => [...new Set(sends.filter((c) => c.from === track && c.to !== track).map((c) => c.to))];
  const stems: Stems = { files: 0, without: [] };
  for (const t of tracks) {
    const to = goes(t.id), heard = t.placed.length > 0 || sends.some((c) => c.to === t.id && c.from !== t.id);
    if (!heard) stems.without.push({ name: t.name, why: "silent" });
    else if (t.muted && sends.every((c) => c.from !== t.id || c.to !== "main" || muteStops(c))) stems.without.push({ name: t.name, why: "muted" });
    else if (to.includes("main")) stems.files++;
    else if (!to.length) stems.without.push({ name: t.name, why: "nowhere" });
    else stems.without.push({ name: t.name, why: "in", into: to.map((id) => tracks.find((o) => o.id === id)?.name ?? "another track") });
  }
  return stems;
}

/** The folder the person chose for exports. One for the window, whatever song is open. */
export class ExportFolder implements SaveIn {
  #dawai: Pick<Dawai, "known" | "watch">;
  #pick: () => Promise<Picking>;
  #state: ReturnType<SaveIn["state"]> = { picking: false };
  #told = new Set<() => void>();
  #sent = new Map<number, number>(); // the folder of each export that has one, until it has ended
  #started: string | undefined; // the dawai that knows these numbers

  constructor(dawai: Pick<Dawai, "known" | "watch">, pick: () => Promise<Picking>) {
    this.#dawai = dawai;
    this.#pick = pick;
  }

  watch = (changed: () => void) => { this.#told.add(changed); return () => void this.#told.delete(changed); };
  state = () => this.#state;
  #tell(more: Partial<ReturnType<SaveIn["state"]>>) {
    this.#state = { ...this.#state, ...more };
    this.#told.forEach((f) => f());
  }

  /** Follows dawai, also while nothing of this is shown. */
  attend = () => this.#dawai.watch(this.#look);

  // A dawai that started again knows no number. A folder that an export failed in can't be used.
  #look = () => {
    const { started, exports } = this.#dawai.known();
    if (started !== this.#started) {
      this.#sent.clear();
      if (this.#state.chosen) this.#tell({ chosen: undefined });
      this.#started = started;
    }
    for (const e of exports) {
      const folder = this.#sent.get(e.export);
      if (folder === undefined || e.how === "waiting" || e.how === "going") continue;
      this.#sent.delete(e.export);
      if (e.how === "failed" && this.#state.chosen?.folder === folder) this.#tell({ chosen: undefined });
    }
  };

  sent(id: number, folder: number) {
    this.#sent.set(id, folder);
    this.#look();
  }

  choose = async (): Promise<Picking> => {
    if (this.#state.picking) return {};
    this.#look();
    this.#tell({ picking: true });
    const got = await this.#pick().catch((): Picking => ({ wrong: "dawai couldn't open the Mac's dialog", fix: "Try again" }));
    const { folder, name } = got;
    this.#tell({ picking: false, ...(folder !== undefined && name !== undefined && { chosen: { folder, name } }) });
    return got;
  };

  useExports = () => this.#tell({ chosen: undefined });
}

export function exportActs({ dawai, ask, say, reason, saveIn }: { dawai: Dawai; ask: Dawai["ask"]; say: (why: string) => void; reason: (why: { wrong: string; fix?: string }) => string; saveIn?: ExportFolder }): Pick<Act, keyof Exports> {
  return {
    ...(saveIn && { saveIn: { watch: saveIn.watch, state: saveIn.state, useExports: saveIn.useExports, choose: () => saveIn.choose().then((got) => (got.wrong ? { wrong: reason({ wrong: got.wrong, fix: got.fix }) } : got)) } }),
    exportStems: () => stemsOf(dawai),
    startExport: (what) => ask("export", what).then((o) => {
      if (o.is === "done" && o.export !== undefined) {
        if (what.folder !== undefined) saveIn?.sent(o.export, what.folder);
        return { export: o.export };
      }
      if (o.is === "refused") return { wrong: reason(o.why), field: o.why.field };
      return o.is === "gone" ? undefined : { wrong: "The connection to dawai broke, so that may not have happened." };
    }),
    cancelExport: (id) => void ask("cancel_export", { export: id }).then((o) => { if (o.is === "refused") say(reason(o.why)); }),
    ...(dawai.known().takes.has("show_export") && { showExport: (id: number) => ask("show_export", { export: id }).then((o) => (o.is === "refused" ? reason(o.why) : undefined)) }),
  };
}

export const exportsOf = ({ exports, takes }: Pick<Known, "exports" | "takes">) => (takes.has("export") ? exports : undefined);
