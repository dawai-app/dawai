//! A moment that was, found again by walking back from now.
use super::{Did, Facts, Moves, Noted};
use crate::{OnTrack, Stage};
use song::{Fact, Id, Records, Who};
use std::collections::BTreeMap;
use time::Ticks;

/// What sounded at a moment, right after everything that happened on it.
#[derive(Clone, Debug)]
pub struct Then {
    /// The running tick.
    pub at: Ticks,
    pub course: Moves,
    /// What each track was told to play, also one that's gone by then. The others followed the timeline.
    pub tracks: BTreeMap<Id, OnTrack>,
    /// The tracks that were soloed, and who did it, also one that was gone from the song by then.
    pub soloed: BTreeMap<Id, Who>,
    /// The song as it sounded.
    pub sound: Records,
    /// Every entry from this one on is undone here.
    before: u64,
}

impl Then {
    /// Where the song was.
    pub fn song(&self) -> Ticks {
        self.course.at(self.at)
    }

    /// Goes further back, to this running tick. So whoever wants many moments begins with the last and never walks a stretch
    /// twice. `None` if it isn't known any more.
    pub fn back_to(mut self, stage: &Stage, running: Ticks) -> Option<Then> {
        if running > self.at || running < stage.log_goes_back_to() {
            return None;
        }
        let all = &stage.log.all;
        let end = all.partition_point(|noted| noted.number < self.before);
        // By number, and not by tick: the clock can have gone back over something that stayed.
        let later = all.range(..end).rev();
        for noted in later.take_while(|noted| noted.at.running > running) {
            self.undo(noted, stage)?;
            self.before = noted.number;
        }
        self.at = running;
        Some(self)
    }

    fn undo(&mut self, noted: &Noted, stage: &Stage) -> Option<()> {
        for did in &noted.did {
            match did {
                Did::Course { was, .. } => self.course = *was,
                Did::Loop { .. } => {}
                Did::Solo { was, .. } => self.soloed.clone_from(was),
                Did::Track { track, was, .. } => match was {
                    OnTrack::Timeline => drop(self.tracks.remove(track)),
                    was => drop(self.tracks.insert(*track, was.clone())),
                },
            }
        }
        let facts = noted.facts(stage)?.into_iter().rev();
        let facts: Vec<Fact> = facts.map(Fact::reversed).collect();
        if !facts.is_empty() {
            self.sound.apply(facts).ok()?;
        }
        Some(())
    }

    /// The entries that are undone here, the oldest first.
    pub(crate) fn later<'a>(&self, stage: &'a Stage) -> impl Iterator<Item = &'a Noted> {
        stage.log.since(self.before.saturating_sub(1))
    }
}

impl Noted {
    /// Everything that landed in it, in order. `None` if that isn't kept any more.
    pub(crate) fn facts(&self, stage: &Stage) -> Option<Vec<Fact>> {
        self.facts_that(stage, |_| true)
    }

    /// Only some of them, so that nobody copies a thousand notes to find one tempo.
    pub(crate) fn facts_that(&self, stage: &Stage, are: fn(&Fact) -> bool) -> Option<Vec<Fact>> {
        let mut all = vec![];
        for together in &self.landed {
            match &together.facts {
                Facts::Own(own) => all.extend(own.iter().filter(|fact| are(fact)).cloned()),
                Facts::Gone => return None,
                Facts::AsMade => {
                    for number in &together.edits {
                        let facts = stage.song.change(*number)?.facts.iter();
                        all.extend(facts.filter(|fact| are(fact)).cloned());
                    }
                }
            }
        }
        Some(all)
    }
}

impl Stage {
    /// Every entry but the edits that wait, the newest first.
    pub(crate) fn log_from_the_newest(&self) -> impl Iterator<Item = &Noted> {
        self.log.all.iter().rev()
    }

    /// How the song goes now, without the copy of it that's in [`Stage::then`].
    pub(crate) fn course_known(&self) -> Moves {
        self.log.known.course
    }

    /// What sounds now, to walk back from with [`Then::back_to`].
    pub fn then(&self) -> Then {
        Then {
            at: self.now().running,
            course: self.log.known.course,
            tracks: self.log.known.tracks.clone(),
            soloed: self.log.known.soloed.clone(),
            sound: self.sound().clone(),
            before: u64::MAX,
        }
    }
}
