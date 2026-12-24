//! Changing the notes of a clip with a note tool, for whoever puts an edit together: an agent's `edit`, and the window.
use note_tools::{Refusal as ToolRefusal, Tool, Which};
use song::{Id, SongDraft, Value};

/// How many notes all the note tools of one edit may be given together: it's done on the song's thread, which everyone
/// waits for. It's for whoever puts the edit together to hold to.
pub const MOST_SHAPED: usize = 5_000;

/// What a note tool did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shaped {
    /// How many notes it was given.
    pub given: usize,
    /// How many of those are still there and different.
    pub changed: usize,
    /// The notes that were taken out, because another landed on the same start and pitch.
    pub went: Vec<Id>,
}

/// Why it did nothing, in the tool's words or the song's.
#[derive(Clone, Debug, PartialEq)]
pub enum NotShaped {
    Tool(ToolRefusal),
    Song(song::Refusal),
}

/// Does what this tool makes of these notes, as steps in the draft. All it looks at is in the draft, so earlier steps
/// count, and the same draft and settings always give the same. A setting that isn't given is where it starts.
///
/// If it's refused, the draft may be left halfway: throw it away, and the whole edit with it.
pub fn shape(
    draft: &mut SongDraft,
    clip: Id,
    which: &Which,
    tool: &Tool,
    settings: &[(&str, Value)],
) -> Result<Shaped, NotShaped> {
    let shaped = note_tools::shape(draft.records(), clip, which, tool, settings);
    let shaped = shaped.map_err(NotShaped::Tool)?;
    for step in shaped.steps {
        draft.step(step).map_err(NotShaped::Song)?;
    }
    Ok(Shaped {
        given: shaped.given,
        changed: shaped.changed,
        went: shaped.went,
    })
}
