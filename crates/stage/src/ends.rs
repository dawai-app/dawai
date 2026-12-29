//! What a song that's left playing goes by to stop by itself: whether it has played to its end, what still lies ahead, and what
//! could still begin. "At the end of the song" in plan/core.md has the rules. Whoever plays it knows how quiet it is, and stops it.
//!
//! All of it is by what's sounding, so an edit that waits counts as something that waits, and not by what it will do.
use crate::Stage;
use crate::taken::Taker;
use song::{Kind, Value};
use time::Ticks;

impl Stage {
    /// Whether the song has come to its end here, by playing: where it last began or jumped to is before that. It's asked anew
    /// each time, so a clip that's added further on moves the end. A song with nothing on the timeline has none.
    pub fn has_played_to_its_end(&self, at: Ticks) -> bool {
        let end = self.sound().ends_at();
        end.is_some_and(|end| self.clock.went_to < end && end <= at) && !self.has_more(at)
    }

    /// Whether a clip on the timeline plays here, or a clip, a point of automation or an end that somebody set lies ahead. While
    /// bars go round, that's whatever is in them, and nothing else. After an end that's set there's nothing.
    pub fn has_more(&self, at: Ticks) -> bool {
        let sound = self.sound();
        let (from, to) = self.clock.round().unwrap_or((at, Ticks(i64::MAX)));
        let end = sound.set_end();
        if end.is_some_and(|end| from < end && end <= to) {
            return true;
        }
        let plays = |(clip, _)| sound.plays_at(clip);
        let mut clips = sound.of(Kind::Clip).filter_map(plays);
        if clips.any(|(begins, ends)| begins < to && from < ends) {
            return true;
        }
        let mut points = sound.of(Kind::Point);
        points.any(|(_, point)| {
            let place = point.get("at").and_then(Value::time);
            let is_ahead = |at: Ticks| from <= at && at < to && end.is_none_or(|end| at < end);
            // One in a clip counts with its clip.
            let curve = point.get("in").and_then(Value::id);
            let in_a_clip = || curve.and_then(|curve| sound.get(curve)?.get("in"));
            place.is_some_and(is_ahead) && in_a_clip().is_none()
        })
    }

    /// Whether something could still be heard that nobody has to ask for: bars go round, a clip is launched, a player or a
    /// fade runs, or a change or a cue waits. A player on a clip that's over can't begin again by itself.
    pub fn can_still_begin(&self) -> bool {
        let now = self.now().running;
        let is_fading = || {
            let mut lines = self.taken.0.values();
            lines.any(|line| matches!(line.by, Taker::Ramp { to, .. } if now < to.0))
        };
        self.clock.band().is_some()
            || self.clock.round().is_some()
            || !self.queue.is_empty()
            || self.on_tracks.launched(self.sound()).next().is_some()
            || self.players.may_play()
            || self.clock.tempo_is_moving().1
            || is_fading()
    }

    /// Whether somebody's hand is on a knob, or on the tempo.
    pub fn has_a_hand_on(&self) -> bool {
        let mut lines = self.taken.0.values();
        lines.any(|line| matches!(line.by, Taker::Hand { on: Some(_), .. }))
            || self.clock.tempo_is_moving().0
    }

    /// Where in the song it last began to play or jumped to.
    pub fn went_to(&self) -> Ticks {
        self.clock.went_to
    }

    /// What plays it was made anew here, and that was no jump: it still comes from there.
    pub fn still_went_to(&mut self, place: Ticks) {
        self.clock.went_to = place;
    }
}
