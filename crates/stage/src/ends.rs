//! Where the song stops by itself, and what keeps it going past that. "At the end of the song" in plan/core.md has the rules.
//!
//! The end is a moment like any other: `next_moment` has it, so the stage gets there on its exact tick. What's due right there
//! lands first, and only then it's asked whether the song still ends there.
use crate::clock::Clock;
use crate::{Stage, Told};
use song::{Fact, Kind};
use time::Ticks;

/// Whether this can move the song's end.
pub(crate) fn moves_the_end(fact: &Fact) -> bool {
    matches!(fact.id().kind(), Kind::Clip | Kind::Song)
}

impl Stage {
    /// The running tick on which the song stops by itself, as things are now: where it comes to its end, or right here if it's
    /// past that. None if something keeps it going, or if there's nothing on the timeline and no end is set.
    pub(crate) fn stops_on(&self) -> Option<Ticks> {
        self.stops_on_by(&self.clock)
    }

    /// The same if this were the clock.
    pub(crate) fn stops_on_by(&self, clock: &Clock) -> Option<Ticks> {
        let end = self.end.filter(|_| !self.is_kept_going())?;
        let now = clock.now();
        // Bars that go round before the end, or right at it, keep the song from ever stopping there. It's in them, or comes to them.
        let round = clock.course().goes_round();
        if round.is_some_and(|(from, _)| from <= end.max(now.song)) {
            return None;
        }
        // So it goes straight on until there.
        Some(Ticks(now.running.0 + (end.0 - now.song.0).max(0)))
    }

    /// Whether somebody has started what plays on past the song's end wherever that is: a launched clip, or a player that isn't on
    /// a clip. One on a clip is over with that, or goes round with it once it's launched. A change or a cue that waits
    /// doesn't count, nor does a ramp or a hand.
    fn is_kept_going(&self) -> bool {
        self.on_tracks.launched(self.sound()).next().is_some() || self.has_a_player_on_the_song()
    }

    /// If the song is at its end here or past it, and nothing keeps it going, it stops. If somebody has just pressed Play here, it
    /// begins at the play marker instead, or at its start if it would stop there too. It's asked once everything has landed
    /// that's due, and says whether it did one of those.
    pub(crate) fn may_end(&mut self) -> bool {
        let now = self.now().running;
        if !self.is_playing() || self.stops_on().is_none_or(|at| at > now) {
            return false;
        }
        if self.clock.began == Some(now) {
            self.goes_to(self.play_begins_at());
            return true;
        }
        self.stops();
        // As after a Pause: or the next Play would be stopped or moved by what was asked before.
        self.takes_out_what_turns(&Told::SongEnded);
        true
    }

    /// The song's end has to be known again, because this has landed.
    pub(crate) fn finds_the_end(&mut self) {
        self.end = self.sound().ends_at();
    }
}
