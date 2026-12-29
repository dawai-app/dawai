//! A song that's left playing stops by itself: once it has played to its end and has died away, and after five minutes without a
//! sound. "At the end of the song" in plan/core.md has the rules.
//!
//! The player counts how long the final mix has been quiet, and the stage knows what's still to come. It's by where the song is
//! heard, because the stage is ahead of that: what it has got to may not have sounded yet.
use super::OpenSong;
use link::{Is, StoppedItself};
use song::Who;
use std::collections::BTreeSet;
use time::{Next, Ticks};

/// How long it has to be quiet at the song's end, in seconds.
const DIED_AWAY: i64 = 2;
/// And how long anywhere.
const SILENT: i64 = 5 * 60;
/// How often it's looked at in a second while it's quiet. Going through a large song's automation takes a while.
const LOOKS: i64 = 20;

/// All of these are samples of the player's own.
#[derive(Default)]
pub(super) struct Ends {
    /// Where the song last began or jumped. What was quiet before that doesn't count.
    began: i64,
    /// Until when something landed, or could still begin. The end comes no sooner than two seconds after that.
    held: i64,
    /// Not before this one is it looked at again.
    next: i64,
    stopped: Option<Stopped>,
}

/// It has stopped by itself, and nobody has played it since.
struct Stopped {
    how: StoppedItself,
    at: Ticks,
    /// The agents that were here then and that don't know yet.
    untold: BTreeSet<Who>,
}

impl OpenSong {
    /// The song begins here or has gone elsewhere, or another player has it.
    pub(super) fn quiet_counts_from_here(&mut self) {
        let given = self.heard.as_ref().map_or(0, |heard| heard.given());
        (self.ends.began, self.ends.held, self.ends.next) = (given, given, 0);
    }

    /// Something has landed, and it may not have sounded yet.
    pub(super) fn may_sound_different(&mut self) {
        let given = self.heard.as_ref().map_or(0, |heard| heard.given());
        self.ends.held = given;
    }

    /// Stops the song if its time has come, and says whether it did. While something is heard this costs next to nothing.
    pub(super) fn stops_by_itself(&mut self) -> bool {
        let Some(heard) = self.heard.as_ref().filter(|_| self.stage.is_playing()) else {
            return false;
        };
        let (given, second) = (heard.given(), i64::from(heard.rate));
        let quiet = heard.remote.quiet().min(given - self.ends.began);
        if quiet < DIED_AWAY * second || given < self.ends.next || heard.goes_elsewhere() {
            return false;
        }
        self.ends.next = given + second / LOOKS;
        let next = heard.next();
        let is_touched = self.held.has_a_key() || self.stage.has_a_hand_on();
        if is_touched || self.stage.can_still_begin() {
            self.ends.held = given;
        }
        let has_waited = given - self.ends.held >= DIED_AWAY * second;
        let how = if has_waited && self.stage.has_played_to_its_end(next.tick) {
            StoppedItself::Ended
        } else if quiet >= SILENT * second && !is_touched && !self.stage.has_more(next.tick) {
            StoppedItself::Silent
        } else {
            return false;
        };
        self.stops_as(how, next);
        true
    }

    /// `next` is the first tick that nobody has heard. All of it is one entry in the log, by nobody.
    fn stops_as(&mut self, how: StoppedItself, next: Next) {
        let is_its_own = self.stage.does_itself();
        self.stands_still(None);
        self.stage.was_heard_to(next);
        if how == StoppedItself::Ended {
            self.stage.jump(Ticks(0));
            if let Some(heard) = &mut self.heard {
                // A note that's tried has the automation of where the song is now.
                heard.behind = true;
            }
        }
        if is_its_own {
            self.stage.press_is_over();
        }
        self.turn += 1;
        self.stopped_by = None;
        let here = self.called.keys();
        let here = here.filter(|who| matches!(self.what_it_is(who), Some(Is::Here | Is::Working)));
        self.ends.stopped = Some(Stopped {
            how,
            at: self.stage.now().song,
            untold: here.cloned().collect(),
        });
    }

    /// Somebody plays it, or stops it too.
    pub(super) fn forgets_that_it_stopped(&mut self) {
        self.ends.stopped = None;
    }

    /// How it stopped, if it did so by itself and nobody has done anything about that since.
    pub(super) fn stopped_itself(&self) -> Option<StoppedItself> {
        self.ends.stopped.as_ref().map(|stopped| stopped.how)
    }

    pub(crate) fn has_to_tell_that_it_stopped(&self, who: &Who) -> bool {
        let stopped = self.ends.stopped.as_ref();
        stopped.is_some_and(|stopped| stopped.untold.contains(who))
    }

    /// The same for this agent, once, and where the song stood then.
    pub(crate) fn tells_that_it_stopped(&mut self, who: &Who) -> Option<(StoppedItself, Ticks)> {
        let stopped = self.ends.stopped.as_mut()?;
        stopped
            .untold
            .remove(who)
            .then_some((stopped.how, stopped.at))
    }
}
