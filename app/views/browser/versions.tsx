// The open song's versions in Files, under its sounds: newest first, the five newest and then the rest, and "New version".
// A double-click, Enter or the row's menu opens one, as the song's menu does (`../versions.tsx`), and the menu renames one
// where its name stands. A narrow window has
// no button for the menu on the row. The arrow, or Right, opens a version up to the sounds it uses: they're read then.
// The one that's open stays in sight, also when it's older than those that show.
import { useState, type ReactNode } from "react";
import { ActionsAt, Button, Icon, Rename, Row } from "../../look/index.ts";
import "./versions.css";
import { dayMade, whenMade } from "../days.ts";
import { closes, insideKey, versionName, type Act, type FoldersHere, type Song, type Version } from "../model.ts";
import { useOpening } from "../versions.tsx";
import { Fold } from "./fold.tsx";
import { FIRST_VERSIONS as FIRST } from "./tree.tsx";

/** The rows of the group, and the menu that's open on one. `shown`: the song stands open. `open`: the group does. */
export function useVersionRows(song: Song, act: Act, folders: FoldersHere | undefined, shown: boolean, open: boolean, onFold: (open: boolean) => void) {
  const { versions, on } = song.versions ?? { versions: undefined, on: undefined };
  const { opening, long, no, refuse, idle, start } = useOpening(song, act);
  const [every, setEvery] = useState(false), [menu, setMenu] = useState<{ version: number; x: number; y: number }>(), [renaming, setRenaming] = useState<number>();
  const chosen = menu && versions?.find((v) => v.version === menu.version);
  const arrows = !!folders?.takesInside && song.number !== undefined;
  const unfolded = (v: Version) => arrows && !v.cant && folders!.unfolded.has(`v${v.version}`);
  const read = (v: Version) => folders!.inside.get(insideKey(song.number!, v.version));
  const unfold = (v: Version, to: boolean) => {
    folders!.unfold(`v${v.version}`, to);
    if (to) folders!.look(song.number!, v.version);
  };
  // The first few, and the one that's open if it's further down.
  const listed = every ? versions ?? [] : (versions ?? []).filter((v, n) => n < FIRST || v.version === on?.version);
  const rest = (versions?.length ?? 0) - listed.length;
  /** The menu, under `at` or where the pointer is. It closes onto what had the keyboard, and so does the name field: so
   *  that's the row, however it was opened. */
  const opens = (v: Version, at?: { x: number; y: number }) => {
    const row = document.getElementById(`version-${v.version}`)!;
    row.focus();
    // A narrow window doesn't show the button, and then it's under the row.
    const button = row.querySelector(".top > button"), r = (button?.getClientRects().length ? button : row).getBoundingClientRect();
    setMenu({ version: v.version, ...(at ?? { x: r.left, y: r.bottom + 4 }) });
  };
  const row = (v: Version) => {
    const name = versionName(v), is = on?.version === v.version;
    const by = v.by && v.by !== "You" ? `by ${v.by}` : undefined;
    const side = v.cant ? (v.cant === "newer" ? "Newer dawai" : "Damaged")
      : opening === v.version && long ? "Opening…" : is ? "Now" : v.date ? dayMade(v.date) : "";
    const said = [is && (on!.changed ? "Open now, changed" : "Open now"), v.date ? whenMade(v.date) : undefined, by].filter(Boolean).join(", ");
    return (
      <Row key={`version ${v.version}`} id={`version-${v.version}`} flat title="" past={!!v.cant} hint={said || name}
        what={<>{arrows && (v.cant ? <span className="arrow" /> : <button type="button" className="arrow" aria-expanded={unfolded(v)} aria-label={`Sounds in ${name}`} onClick={() => unfold(v, !unfolded(v))}><Icon name={unfolded(v) ? "down" : "right"} /></button>)}{renaming === v.version
          ? <Rename label={`Name of ${name}`} name={name} onDone={(to) => closes(to && to !== name ? act.nameVersion!(v.version, to) : undefined, () => setRenaming(undefined))} />
          : <span className="name" data-hint={said ? `${name}: ${said}` : name}>{name}</span>}<span className="dim">{side}</span>{is && <i data-on hidden />}</>}
        refusal={no?.version === v.version ? { text: no.wrong, onClose: () => refuse(undefined) } : undefined}
        actions={v.cant || renaming === v.version ? [] : [{ name: "⋯", label: `${name} menu`, onPress: () => opens(v) }]} />
    );
  };
  // The button goes, so the keyboard goes on to the first of those that came.
  const more = () => {
    const next = versions!.find((v) => !listed.includes(v))!.version;
    setEvery(true);
    requestAnimationFrame(() => document.getElementById(`version-${next}`)?.focus({ focusVisible: true } as FocusOptions));
  };
  /** What stands under one that's opened up. */
  const within = (v: Version, sounds: (version: number) => ReactNode) => {
    if (!unfolded(v)) return null;
    const got = read(v), text = got?.why ?? (!got?.sounds ? "Reading…" : got.sounds.length ? undefined : "No sounds");
    return text === undefined ? sounds(v.version) : <li key={`in ${v.version}`} className="dim none under deeper"><span role="status">{text}</span></li>;
  };
  const rows = (sounds: (version: number) => ReactNode) => act.newVersion && shown ? (
    <>
      <Fold key="fold versions" id="versions" name="Versions" depth={1} open={open} holds={versions?.length} onFold={onFold}>
        {open && <Button small onPress={() => act.newVersion!()}>New version</Button>}
      </Fold>
      {open && listed.map((v) => [row(v), within(v, sounds)])}
      {open && rest > 0 && <li className="show-more deeper"><button type="button" data-item onClick={more}>Show {rest} more</button></li>}
      {open && versions && !versions.length && <li className="dim none under deeper">No versions yet</li>}
    </>
  ) : null;
  const of = (at: Element) => versions?.find((v) => `version-${v.version}` === at.closest("li[id^='version-']")?.id && !v.cant);
  return {
    rows,
    /** The sounds of those that are opened up. */
    sounds: (open ? listed.filter(unfolded) : []).map((v) => [v.version, read(v)?.sounds ?? []] as const),
    /** Right or Left on a row. False if there's nothing to do. */
    unfold: (at: Element, to: boolean) => {
      const v = versions?.find((v) => `version-${v.version}` === at.id && !v.cant);
      if (!v || !arrows || unfolded(v) === to) return false;
      unfold(v, to);
      return true;
    },
    menu: chosen && <ActionsAt at={menu!} label={`${versionName(chosen)} menu`} onClose={() => setMenu(undefined)} items={[
      { name: "Open", disabled: !idle(chosen), onPress: () => void start(chosen) },
      { name: "Rename…", onPress: () => setRenaming(chosen.version) },
    ]} />,
    /** A double-click or Enter on a row. */
    start: (at: Element) => { const v = of(at); if (v) void start(v); },
    /** Right-click or Cmd Enter on a row. False if it isn't one. */
    opens: (at: Element, x?: number, y?: number) => {
      const v = of(at);
      if (v) opens(v, x === undefined ? undefined : { x, y: y! });
      return !!at.closest("li[id^='version-']");
    },
  };
}
