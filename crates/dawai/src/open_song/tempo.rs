//! A tempo that's moved while the song plays. The stage works out where the song is by it, and here each move goes to the
//! player, which goes by the same course on the same sample. It's no plan, so it can come a hundred times a second.
use super::{Heard, OpenSong};
use song::Who;
use stage::Long;
use std::collections::VecDeque;
use time::Course;

/// So many of the last courses are kept for finding where the song was on a sample a moment ago.
const KEPT: usize = 32;

/// What the player has been told of where the song is.
#[derive(Default)]
pub(super) struct Told {
    /// By the stage's clock, the newest last.
    courses: VecDeque<Course>,
    /// It had no room for the last one.
    owes: bool,
}

impl Told {
    pub(super) fn from(course: Course) -> Told {
        Told {
            courses: [course].into(),
            owes: false,
        }
    }

    /// A plan brings this one, or a move.
    pub(super) fn is_told(&mut self, course: Course) {
        self.owes = false;
        if self.courses.len() == KEPT {
            self.courses.pop_front();
        }
        self.courses.push_back(course);
    }

    /// A plan with this one in it was refused. What the song's own tempos say is in no other way for the player, but a moved
    /// one is.
    pub(super) fn is_refused(&mut self, course: &Course) {
        self.owes = course.is_moved();
    }

    /// The one it goes by on this sample of the stage's, or the oldest that's known.
    fn at(&self, sample: i64) -> Option<&Course> {
        let mut all = self.courses.iter().rev();
        all.find(|course| course.began() <= sample)
            .or(self.courses.front())
    }

    pub(super) fn courses(&self) -> Vec<Course> {
        self.courses.iter().copied().collect()
    }
}

impl Heard {
    /// The player goes by this from its first sample on. Says no if that takes a plan.
    fn goes_by(&mut self, course: &Course) -> bool {
        // One that's owed or was refused can have another map, or have the song elsewhere.
        if self.missing.is_some() || self.refused.is_some() && !course.is_moved() {
            return false;
        }
        // By the map of its newest plan. The stage's can have another tempo already that has just landed.
        let map = self.away.back().map_or(&self.time, |plan| &plan.time);
        let counted = course.counted_from(self.since, self.rate.into(), map);
        match self.remote.goes_by(counted) {
            true => self.told.is_told(*course),
            false => self.told.owes = true,
        }
        true
    }
}

impl OpenSong {
    /// A hand has the tempo here now, in quarter notes a minute. See [`stage::Stage::turns_the_tempo`].
    pub fn turns_the_tempo(&mut self, to: f64, who: &Who) {
        self.stage.turns_the_tempo(to, who);
        self.hand_over();
    }

    /// The hand is off, and the tempo stays.
    pub fn lets_go_of_the_tempo(&mut self, who: &Who) {
        self.stage.lets_go_of_the_tempo(who);
    }

    /// See [`stage::Stage::ramps_the_tempo`].
    pub fn ramps_the_tempo(&mut self, to: f64, over: Long, who: &Who) -> bool {
        let does = self.stage.ramps_the_tempo(to, over, who);
        self.hand_over();
        does
    }

    /// See [`stage::Stage::gives_the_tempo_back`].
    pub fn gives_the_tempo_back(&mut self, who: &Who) -> bool {
        let had = self.stage.gives_the_tempo_back(who);
        self.hand_over();
        had
    }

    /// The tempo that's heard now, if it's a moved one. The stage is ahead of that while the song plays.
    pub(super) fn heard_tempo(&self) -> Option<f64> {
        let (stage, map) = (&self.stage, self.stage.time_map());
        let heard = self.heard.as_ref().filter(|_| stage.is_playing());
        let (course, at) = match heard {
            Some(heard) => {
                let now = heard.given() + heard.early as i64 - heard.remote.late() as i64;
                let now = heard.in_stage(now);
                (heard.told.at(now)?, now)
            }
            None => (stage.course(), stage.played()),
        };
        course.is_moved().then(|| course.bpm(at, map))
    }

    /// Hands the player every move of the tempo that began before this sample of the stage's, or all of them. Those that
    /// come with a plan are left to that.
    pub(super) fn follows_the_tempo(&mut self, before: Option<i64>) {
        let moves = self.stage.take_moves(before);
        // What came before a stop that has just landed is still played. Otherwise the next Play begins with it.
        if !self.stage.is_playing() && before.is_none() {
            return;
        }
        for course in &moves {
            let goes = (self.heard.as_mut()).is_none_or(|heard| heard.goes_by(course));
            if !goes {
                let from = match before {
                    // It comes with what has just landed. That can have another map, by which this course is elsewhere.
                    Some(_) => self.stage.now().running,
                    None => course.next(course.began(), self.stage.time_map()).running,
                };
                self.sounds_different(from);
            }
        }
        // The newest one says everything, so only that is asked for again.
        if before.is_none()
            && moves.is_empty()
            && let Some(heard) = &mut self.heard
            && heard.told.owes
        {
            heard.goes_by(self.stage.course());
        }
    }
}

#[cfg(test)]
mod tests;
