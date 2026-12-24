//! A moment that was, found again by walking back from now.
use super::{Did, Facts, Moves, Noted, Ran};
use crate::{OnTrack, Stage};
use song::{Fact, Id, Records};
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
    /// The players that ran, or had. Nobody had started the others.
    pub players: BTreeMap<Id, Ran>,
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
                Did::Player { player, was, .. } => match was {
                    Ran::No => drop(self.players.remove(player)),
                    was => drop(self.players.insert(*player, was.clone())),
                },
                Did::Track { track, was, .. } => match was {
                    OnTrack::Timeline => drop(self.tracks.remove(track)),
                    was => drop(self.tracks.insert(*track, was.clone())),
                },
            }
        }
        for together in noted.landed.iter().rev() {
            let mut facts = vec![];
            match &together.facts {
                Facts::Own(own) => facts.extend(own.iter().rev().cloned()),
                Facts::Gone => return None,
                Facts::AsMade => {
                    for number in together.edits.iter().rev() {
                        facts.extend(stage.song.change(*number)?.facts.iter().rev().cloned());
                    }
                }
            }
            let facts = facts.into_iter().map(Fact::reversed).collect();
            self.sound.apply(facts).ok()?;
        }
        Some(())
    }
}

impl Stage {
    /// What sounds now, to walk back from with [`Then::back_to`].
    pub fn then(&self) -> Then {
        Then {
            at: self.now().running,
            course: self.log.known.course,
            tracks: self.log.known.tracks.clone(),
            players: self.log.known.players.clone(),
            sound: self.sound().clone(),
            before: u64::MAX,
        }
    }
}
