// The menu under the song's name asks for a name here: of a new song and the folder to save it in, the same for "Save as",
// or a new one for this song.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, Field, Icon, Progress } from "../look/index.ts";
import { notYet, type Act, type InFolder, type NotOpened, type Now, type Saved, type Song } from "./model.ts";

export type Asked = "new" | "save_as" | "rename";

/** A "Save as" that's on its way, or that was refused. It's kept by whoever has the panel, as shutting that stops nothing.
 *  `was`: what the song was called. `called`: the folder, as it was shown, and `at` as it was chosen. */
export interface SaveAs { name: string; was: string; called: string; at?: InFolder; wrong?: NotOpened }
export interface SavingAs {
  is?: SaveAs;
  /** It's been asked for and has no answer. */
  going: boolean;
  start: (to: SaveAs) => void;
  stop: () => void;
  /** What was wrong isn't any more: something was changed. */
  forget: () => void;
}

type FormProps = {
  asked: Asked; /** The folder for a new song, if it was asked for in one. */ into?: InFolder; song: Song; now: Now; act: Act; saved: Saved; saving: SavingAs;
  /** The person has asked for another song, or it turned out that none comes. */
  onChoosing: (choosing: boolean) => void;
  onRenamed: () => void; onBack: () => void;
};
export function SongForm({ asked, into, song, now, act, saved, saving, onChoosing, onRenamed, onBack }: FormProps) {
  const at = useRef<HTMLDivElement>(null);
  /** The "Save as" that was on its way, or refused, when the form came. */
  const [before] = useState(asked === "save_as" ? saving.is : undefined);
  const [name, type] = useState(asked === "rename" ? song.name : before?.name ?? ""), typed = useRef(asked === "rename" || !!before);
  const [folder, choose] = useState<InFolder | undefined>(before ? before.at : into), [called, call] = useState(before?.called ?? ""), [unread, unreadable] = useState<string>();
  const [own, refuse] = useState<NotOpened>(), [opening, go] = useState(false), [long, slow] = useState(false);
  const saves = asked === "save_as", going = saves ? saving.going : opening, no = saves ? own ?? saving.is?.wrong : own;
  /** The proposed name that's on its way. */
  const coming = useRef<Promise<string | undefined>>(undefined);
  const here = useRef(true);
  useEffect(() => { here.current = true; return () => { here.current = false; }; }, []);
  useEffect(() => {
    if (!going) return;
    const t = setTimeout(() => slow(true), 500);
    return () => { clearTimeout(t); slow(false); };
  }, [going]);
  // Cancel goes with the bar, and the keyboard with it.
  const was = useRef(going);
  useLayoutEffect(() => {
    if (was.current && !going && (document.activeElement === document.body || !document.activeElement)) at.current!.querySelector("input")!.focus();
    was.current = going;
  }, [going]);
  // A free name comes a moment later, and again for each other folder. It never takes the place of what's been typed.
  useEffect(() => {
    if (asked === "rename" || (before && folder === before.at)) return;
    let still = true;
    coming.current = act.freeName!(folder, asked).then((got) => {
      if (!still || !got) return undefined;
      if ("wrong" in got) {
        unreadable(got.wrong);
        return undefined;
      }
      unreadable(undefined);
      if (got.in) call(got.in);
      if (!typed.current) type(got.name);
      return got.name;
    });
    return () => { still = false; };
  }, [folder]);
  // What's proposed is selected, so typing takes its place.
  useLayoutEffect(() => { const input = at.current!.querySelector("input")!; if (!typed.current && document.activeElement === input) input.select(); }, [name]);
  useLayoutEffect(() => { at.current!.querySelector("input")!.select(); }, []);
  // dawai would refuse it: the song is saved before another one opens.
  const failing = typeof saved === "object" ? saved.failing : undefined;
  const press = async () => {
    if (going || (asked === "rename" && failing !== undefined)) return;
    // Nothing to do, and nothing for History. A frame later, or this Enter goes on to press the name in the top bar, which opens the menu again.
    if (asked === "rename" && name.trim() === song.name) return void requestAnimationFrame(onRenamed);
    refuse(undefined);
    if (!saves) go(true);
    // Enter is enough, also before the proposed name has come.
    const to = typed.current ? name : (await coming.current) ?? name;
    if (saves) return saving.start({ name: to, was: song.name, called, at: folder });
    if (asked !== "rename") onChoosing(true);
    const wrong = await (asked === "new" ? act.newSong!(to, folder) : act.renameSong!(to));
    if (!wrong) {
      if (asked === "rename" && here.current) onRenamed();
      return; // else the other song is on its way, and all of this goes
    }
    onChoosing(false);
    if (!here.current) return asked === "rename" ? act.notRenamed?.(wrong) : act.notOpened?.(to, wrong); // it was closed meanwhile
    go(false);
    // Whatever is wrong with a new name, it stays in the field.
    refuse(asked === "rename" ? { ...wrong, field: true } : wrong);
  };
  const chooseFolder = async () => {
    if (going) return;
    const got = await act.chooseFolder!();
    if (!got || !here.current) return;
    if ("wrong" in got) return unreadable(got.wrong);
    refuse(undefined);
    saving.forget();
    unreadable(undefined);
    call(got.name);
    choose({ save_in: got.folder });
  };
  return (
    <div ref={at} className="song-form" onKeyDown={(e) => {
      if (e.key !== "Escape") return;
      e.preventDefault(); // the panel stays: only the form goes
      e.stopPropagation();
      if (!going || saves) onBack(); // a "Save as" goes on by itself
    }}>
      <Field label={asked === "rename" ? "Name of this song" : "Name of the new song"} value={name} problem={no?.field ? no.wrong : undefined}
        onChange={(to) => { if (going) return; typed.current = true; refuse(undefined); saving.forget(); type(to); }} onEnter={() => void press()} />
      {asked !== "rename" && (called || act.chooseFolder) && <div className="save-in">
        <span className="dim">Save in</span>
        <span className="folder"><Icon name="folder" /><span className="name">{called}</span></span>
        {act.chooseFolder && <Button small disabled={going} onPress={() => void chooseFolder()}>Choose…</Button>}
      </div>}
      {unread && <p className="problem" role="alert">{unread}</p>}
      {saves && <p className="dim">You go on in the new song. “{going ? saving.is!.was : song.name}” stays as it is now.</p>}
      {saves && going && song.savingAs !== undefined && <Progress name={`Copying recordings, ${Math.round(song.savingAs * 100)} %`} done={song.savingAs} onCancel={saving.stop} />}
      <div className="buttons">
        <Button kind="main" cannot={asked === "rename" && failing !== undefined ? `This song can’t be saved now. ${failing}` : undefined} onPress={() => void press()}>{asked === "rename" ? "Rename" : saves ? (going && long ? "Saving…" : "Save") : going && long ? "Opening…" : "Create"}</Button>
        <Button disabled={going && !saves} onPress={onBack}>Back</Button>
      </div>
      {no && !no.field && <p className="problem" role="alert">{no.wrong}</p>}
      {asked === "new" && <Hints song={song} now={now} act={act} />}
    </div>
  );
}

/** What changes with another song, and only what's true now. */
export function Hints({ song, now, act }: { song: Song; now: Now; act: Act }) {
  const agents = song.people.filter((p) => p.shape !== 0).map((p) => p.name), launched = song.tracks.some((t) => typeof t.launched === "number");
  const all = [
    now.playing && "Opening another song stops playback.",
    launched && !notYet(act, "keep") && "Launched clips aren’t in Song: capture them first.",
    agents.length > 0 && `${agents.length > 1 ? `${agents.slice(0, -1).join(", ")} and ${agents.at(-1)} come` : `${agents[0]} comes`} along.`,
  ].filter((x) => typeof x === "string");
  return all.length > 0 && <div className="hints">{all.map((x) => <p key={x} className="dim">{x}</p>)}</div>;
}
