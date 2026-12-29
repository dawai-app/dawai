//! A song that has come to its end and stopped there by itself, and who still has to be told. The stage stops it: see `ends.rs`
//! there. "At the end of the song" in plan/core.md has the rules.
use super::OpenSong;
use link::Is;
use song::Who;
use std::collections::BTreeSet;
use time::Ticks;

/// It has stopped by itself, and nobody has played it since.
pub(super) struct Ended {
    at: Ticks,
    /// The agents that were here then and that don't know yet.
    untold: BTreeSet<Who>,
}

impl OpenSong {
    /// The stage has just stopped the song at its end, or past it.
    pub(super) fn notes_that_it_ended(&mut self) {
        let here = self.called.keys();
        let here = here.filter(|who| matches!(self.what_it_is(who), Some(Is::Here | Is::Working)));
        self.ended = Some(Ended {
            at: self.stage.now().song,
            untold: here.cloned().collect(),
        });
    }

    /// Somebody plays it, or stops it too.
    pub(super) fn forgets_that_it_ended(&mut self) {
        self.ended = None;
    }

    pub(crate) fn has_to_tell_that_it_ended(&self, who: &Who) -> bool {
        let ended = self.ended.as_ref();
        ended.is_some_and(|ended| ended.untold.contains(who))
    }

    /// Where the song came to its end, for an agent that doesn't know it yet, once.
    pub(crate) fn tells_that_it_ended(&mut self, who: &Who) -> Option<Ticks> {
        let ended = self.ended.as_mut()?;
        ended.untold.remove(who).then_some(ended.at)
    }
}
