use super::SongDraft;
use crate::{Id, Refusal};
use time::Ticks;

/// The one larger action that an edit was, for its title: what changed doesn't say which clip was moved, and which were only in
/// the way. It's a hint. What the title says is only ever what changed too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Clips.
    Moved(Vec<Id>),
    /// Tempos, signatures and sections.
    MovedMarks(Vec<Id>),
    /// Each clip and its copy.
    Copied(Vec<(Id, Id)>),
    /// A new clip.
    Put(Id),
    /// A clip that starts or ends somewhere else.
    Trimmed(Id),
    /// A clip, and its second part.
    Split(Id, Id),
    Cleared {
        tracks: Vec<Id>,
        from: Ticks,
        until: Ticks,
    },
    CopiedBars {
        from: Ticks,
        until: Ticks,
        to: Ticks,
        copies: Vec<Id>,
    },
    /// A track, and its copy.
    CopiedTrack(Id, Id),
}

impl SongDraft<'_> {
    /// Does all of an action or none, and keeps what it was if nothing came before it.
    pub(super) fn larger<T>(
        &mut self,
        act: impl FnOnce(&mut Self) -> Result<(T, Deed), Refusal>,
    ) -> Result<T, Refusal> {
        let is_first = self.steps.is_empty();
        let (done, deed) = self.whole(act)?;
        if is_first {
            self.deed = Some((deed, self.steps.len()));
        }
        Ok(done)
    }

    /// The action, if the whole edit is that and nothing else.
    pub(super) fn only_deed(&mut self) -> Option<Deed> {
        let (deed, steps) = self.deed.take()?;
        (steps == self.steps.len()).then_some(deed)
    }
}
