use super::{MovedBars, SongDraft, Switched};
use crate::{Id, Refusal, Step};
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
    /// A clip whose loop is twice as long, with a copy in the second half.
    Doubled(Id),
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
    /// Everything that says which note a drum is on, or several drums, and the notes.
    MovedDrums {
        settings: Vec<(Id, String)>,
        from: i64,
        to: i64,
    },
    /// The clip, and the note tool with its main setting, in words.
    Shaped(Id, String),
    Held {
        of: Switched,
        from: Ticks,
        until: Ticks,
    },
    LetGo {
        of: Switched,
        from: Ticks,
        until: Ticks,
    },
    MovedHeld {
        of: Switched,
        from: Ticks,
        to: Ticks,
    },
    /// From when until when it was, and is.
    ResizedHeld {
        of: Switched,
        was: (Ticks, Ticks),
        is: (Ticks, Ticks),
    },
    SplitHeld(Switched, Ticks),
    /// Bars that were put in or taken out.
    MovedBars(MovedBars),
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

    /// What a note tool made of a clip's notes. `with` is the tool with its main setting, such as `Transpose +12 st`.
    pub fn shaped(&mut self, clip: Id, with: String, steps: Vec<Step>) -> Result<(), Refusal> {
        self.larger(|draft| {
            for step in steps {
                draft.step(step)?;
            }
            Ok(((), Deed::Shaped(clip, with)))
        })
    }

    /// The action, if the whole edit is that and nothing else.
    pub(super) fn only_deed(&mut self) -> Option<Deed> {
        let (deed, steps) = self.deed.take()?;
        (steps == self.steps.len()).then_some(deed)
    }
}
