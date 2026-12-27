//! A moment that was, found again by walking back from now.
use super::{Did, Facts, Moves, Noted, Pass, Ran};
use crate::{OnTrack, Stage};
use song::{Fact, Id, Records, Who};
use std::collections::{BTreeMap, HashSet};
use time::Ticks;

/// What sounded at a moment, right after everything that happened on it.
#[derive(Clone, Debug)]
pub struct Then {
    /// The running tick.
    pub at: Ticks,
    pub course: Moves,
    /// What each track was told to play, also one that's gone by then. The others followed the timeline.
    pub tracks: BTreeMap<Id, OnTrack>,
    /// The players that ran, or had. Nobody had started the others.
    pub players: BTreeMap<Id, Ran>,
    /// The tracks that were soloed, and who did it, also one that was gone from the song by then.
    pub soloed: BTreeMap<Id, Who>,
    /// The song as it sounded.
    pub sound: Records,
    /// Every entry from this one on is undone here.
    before: u64,
    /// For the tests: how many facts didn't have to be undone, and how often undoing in one go was refused.
    #[doc(hidden)]
    pub left_out: usize,
    #[doc(hidden)]
    pub refused: usize,
}

impl Then {
    /// Where the song was.
    pub fn song(&self) -> Ticks {
        self.course.at(self.at)
    }

    /// Goes further back, to this running tick. So whoever wants many moments begins with the last and never walks a stretch
    /// twice. `None` if it isn't known any more.
    ///
    /// What landed on the way is undone in one go, without what was made since then and is gone again: a large edit and its
    /// undo leave nothing to do.
    pub fn back_to(mut self, stage: &Stage, running: Ticks) -> Option<Then> {
        let on_the_way = self.on_the_way_to(stage, running)?;
        let mut facts = vec![];
        for noted in &on_the_way {
            facts.extend(noted.each_fact(stage)?.into_iter().rev());
        }
        let all = facts.len();
        let facts = self.that_matter(facts);
        let left_out = all - facts.len();
        if !facts.is_empty() && self.sound.apply_again(facts).is_err() {
            // It's all or nothing, so the sound is still as it was.
            self.refused += 1;
            return self.back_to_step_by_step(stage, running);
        }
        self.left_out += left_out;
        for noted in on_the_way {
            self.undo_what_was_performed(noted);
        }
        self.at = running;
        Some(self)
    }

    /// The same, entry by entry. It takes much longer after large edits, and the tests compare both.
    #[doc(hidden)]
    pub fn back_to_step_by_step(mut self, stage: &Stage, running: Ticks) -> Option<Then> {
        for noted in self.on_the_way_to(stage, running)? {
            let facts = noted.facts(stage)?.into_iter().rev();
            let facts: Vec<Fact> = facts.map(Fact::reversed).collect();
            if !facts.is_empty() {
                self.sound.apply_again(facts).ok()?;
            }
            self.undo_what_was_performed(noted);
        }
        self.at = running;
        Some(self)
    }

    /// The entries to undo to get there, the newest first. `None` if it's later than this, or too long ago.
    fn on_the_way_to<'a>(&self, stage: &'a Stage, running: Ticks) -> Option<Vec<&'a Noted>> {
        if running > self.at || running < stage.log_goes_back_to() {
            return None;
        }
        let all = &stage.log.all;
        let end = all.partition_point(|noted| noted.number < self.before);
        // By number, and not by tick: the clock can have gone back over something that stayed.
        let later = all.range(..end).rev();
        Some(
            later
                .take_while(|noted| noted.at.running > running)
                .collect(),
        )
    }

    /// Turns these round, the newest first, but for those about a record that's there at neither end.
    fn that_matter(&self, facts: Vec<&Fact>) -> Vec<Fact> {
        // Asked of this copy, because the song also has what still waits.
        let is_here = |id: Id| self.sound.get(id).is_some();
        // What was there then and isn't here. The oldest fact about it decides, and that comes last.
        let mut only_then = HashSet::new();
        for fact in &facts {
            match fact {
                Fact::Gone(id, _) if !is_here(*id) => drop(only_then.insert(*id)),
                Fact::Made(id, _) => drop(only_then.remove(id)),
                _ => {}
            }
        }
        let matters = |fact: &&Fact| only_then.contains(&fact.id()) || is_here(fact.id());
        let facts = facts.into_iter().filter(matters);
        facts.map(|fact| fact.clone().reversed()).collect()
    }

    fn undo_what_was_performed(&mut self, noted: &Noted) {
        for did in &noted.did {
            match did {
                Did::Course { was, .. } => self.course = *was,
                Did::Loop { .. } => {}
                Did::Player { player, was, .. } => match was {
                    Ran::No => drop(self.players.remove(player)),
                    was => drop(self.players.insert(*player, was.clone())),
                },
                Did::Solo { was, .. } => self.soloed.clone_from(was),
                Did::Track { track, was, .. } => match was {
                    OnTrack::Timeline => drop(self.tracks.remove(track)),
                    was => drop(self.tracks.insert(*track, was.clone())),
                },
            }
        }
        self.before = noted.number;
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
        let all = self.each_fact(stage)?.into_iter();
        Some(all.filter(|fact| are(fact)).cloned().collect())
    }

    fn each_fact<'a>(&'a self, stage: &'a Stage) -> Option<Vec<&'a Fact>> {
        let mut all = vec![];
        for together in &self.landed {
            match &together.facts {
                Facts::Own(own) => all.extend(own),
                Facts::Gone => return None,
                Facts::AsMade => {
                    for number in &together.edits {
                        all.extend(&stage.song.change(*number)?.facts);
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

    /// Walks back over how the song went, from this running tick to that one: the stretches after each entry, the oldest of them
    /// first, and then the entry. The last ones come without an entry. What the clock went back over wasn't heard, so nothing goes
    /// past where something later begins. It ends sooner if `each` says no.
    pub(crate) fn passes_back(
        &self,
        moment: Ticks,
        reach: i64,
        mut each: impl FnMut(Vec<Pass>, Option<&Noted>) -> bool,
    ) {
        let mut course = self.course_known();
        let mut to = moment.0.min(self.now().running.0);
        for noted in self.log_from_the_newest() {
            let from = noted.at.running.0.max(reach);
            let passes = course.passes(from, to);
            to = to.min(from);
            if to <= reach {
                each(passes, None);
                return;
            }
            if !each(passes, Some(noted)) {
                return;
            }
            for did in &noted.did {
                if let Did::Course { was, .. } = did {
                    course = *was;
                }
            }
        }
        each(course.passes(reach, to), None);
    }

    /// What sounds now, to walk back from with [`Then::back_to`].
    pub fn then(&self) -> Then {
        Then {
            at: self.now().running,
            course: self.log.known.course,
            tracks: self.log.known.tracks.clone(),
            players: self.log.known.players.clone(),
            soloed: self.log.known.soloed.clone(),
            sound: self.sound().clone(),
            before: u64::MAX,
            left_out: 0,
            refused: 0,
        }
    }
}
