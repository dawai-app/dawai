// The note tools: a button for each in dawai's list, and no tool is named here. What becomes of the notes is up to dawai.
import { notYet, type NoteTool } from "../model.ts";
import { tools, type ToolPart } from "../slot.ts";

export default tools({
  order: 10,
  name: "Note tools",
  buttons: (p) => (p.song.noteTools ?? []).filter((t) => !(p.track.rows && t.pitch)).map((t) => button(t, p)),
});

/** A tool that asks for nothing but the grid works with one press. The others have a panel, which isn't built yet. */
function button(t: NoteTool, { track, clip, notes, stretch, grid, step, act }: ToolPart) {
  const at = t.settings.some((s) => s.id === t.grid) ? t.grid : undefined, one = t.settings.every((s) => s.id === at);
  const off = track.noNotes ? "Nothing on this track plays notes" : !clip?.id ? "There’s no clip" : !clip.notes.length ? "The clip has no notes" : at && grid.by === "off" ? "The grid is off" : undefined;
  return {
    id: t.id, name: t.name, ...(t.about && { about: t.about }), off, cannot: one ? undefined : notYet(act, "panels"),
    press: one ? () => void act.shape(clip!.id!, t, at ? { [at]: step() } : {}, notes?.length ? { notes } : stretch && { from: stretch[0], until: stretch[1] }) : undefined,
  };
}
