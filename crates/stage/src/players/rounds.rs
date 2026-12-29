//! Where the loops of a clip begin, by what its track plays and where the song goes.
use super::On;
use crate::{OnTrack, Stage};
use song::{Id, Records, Value};
use std::num::NonZeroU32;
use time::{Line, Ticks};

/// A player on a setting or on the song has a loop for each of the song's fours of bars. They're counted from the last change of signature.
pub(super) const FOURS: Line = Line::Bars(NonZeroU32::new(4).unwrap());

/// One time round of a clip while it plays, or four bars of the song. When the song goes back or elsewhere it's another, also in the same place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Round {
    /// A launched clip goes by the running clock.
    pub is_launched: bool,
    /// Where it begins, by the clock the clip goes by. That can be before the clip does, or before the song came here.
    pub from: Ticks,
    pub long: Ticks,
    /// How much further the running clock is than that one.
    pub apart: i64,
}

/// A sixteenth of a beat. On a shorter loop what's written plays: a loop of one tick would come round about two thousand times a
/// second, and each would have to be asked for and planned.
const SHORTEST: i64 = time::TICKS_PER_QUARTER / 16;

/// How a clip plays now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plays {
    /// It goes by the running clock then, and otherwise by the song's.
    pub is_launched: bool,
    pub from: i64,
    pub to: i64,
    pub long: i64,
    /// Where one of its rounds would begin.
    pub zero: i64,
}

impl Plays {
    pub fn is_on(&self, at: i64) -> bool {
        (self.from..self.to).contains(&at)
    }

    /// The first place from here on, and before the end, where one of its loops begins or the last one ends.
    fn next(&self, from: i64, end: i64) -> Option<i64> {
        let at = match from <= self.from {
            true => self.from,
            false => {
                let rounds = (from - self.zero + self.long - 1).div_euclid(self.long);
                (self.zero + rounds * self.long).min(self.to)
            }
        };
        (from <= at && at < end).then_some(at)
    }
}

/// Whether the loop of this clip is too short for a player, in this copy of the song.
pub fn is_too_short(song: &Records, clip: Id) -> bool {
    let long = song.value(clip, "loop").and_then(|long| long.time());
    long.is_some_and(|long| long.0 < SHORTEST)
}

impl Stage {
    /// Nothing if its track plays something else, or if its loop is too short for a player.
    fn plays_clip(&self, clip: Id) -> Option<Plays> {
        self.plays_at_any_length(clip)
            .filter(|plays| plays.long >= SHORTEST)
    }

    /// Whether what's written plays on this clip now only because its loop is too short for a player.
    pub(super) fn is_too_short_now(&self, clip: Id) -> bool {
        let Some(plays) = self.plays_at_any_length(clip) else {
            return false;
        };
        let now = self.now();
        let at = match plays.is_launched {
            true => now.running.0,
            false => now.song.0,
        };
        plays.long < SHORTEST && plays.is_on(at)
    }

    pub(crate) fn plays_at_any_length(&self, clip: Id) -> Option<Plays> {
        let record = self.sound().get(clip)?;
        let time = |field| record.get(field).and_then(Value::time).map(|at| at.0);
        let long = time("loop").filter(|long| *long > 0)?;
        let into = time("from").unwrap_or(0).rem_euclid(long);
        let (is_launched, from, to) = match self.on_tracks.of(record.owner()?) {
            OnTrack::Timeline => {
                let (from, to) = self.sound().plays_at(clip)?;
                (false, from.0, to.0)
            }
            OnTrack::Clip {
                clip: on, since, ..
            } if *on == clip => (true, since.0, i64::MAX),
            OnTrack::Clip { .. } | OnTrack::Nothing { .. } => return None,
        };
        Some(Plays {
            is_launched,
            from,
            to,
            long,
            zero: from - into,
        })
    }

    /// The loop of this clip that a running tick is in.
    pub(super) fn round_at(&self, clip: Id, running: Ticks) -> Option<Round> {
        let plays = self.plays_clip(clip)?;
        let apart = match plays.is_launched {
            true => 0,
            false => self.course().pass_of(running).running,
        };
        let at = running.0 - apart;
        plays.is_on(at).then(|| Round {
            is_launched: plays.is_launched,
            from: Ticks(plays.zero + (at - plays.zero).div_euclid(plays.long) * plays.long),
            long: Ticks(plays.long),
            apart,
        })
    }

    /// The loop of this player that a running tick is in.
    pub(super) fn round_of(&self, player: Id, running: Ticks) -> Option<Round> {
        match self.on(player)? {
            On::Clip(clip) => self.round_at(clip, running),
            On::Setting(_) | On::Song => Some(self.fours_at(running)),
        }
    }

    /// The four bars that a running tick is in. While some bars go round they're still the song's own, and each time round is
    /// another loop. What's outside the bars that go round is never reached, so nothing is heard of that part.
    pub(super) fn fours_at(&self, running: Ticks) -> Round {
        let apart = self.course().pass_of(running).running;
        let (from, to) = self.fours_in_the_song(Ticks(running.0 - apart));
        Round {
            is_launched: false,
            from,
            long: Ticks(to.0 - from.0),
            apart,
        }
    }

    /// The four bars that this place is in: a loop of a player on the song or on a setting.
    pub fn fours_in_the_song(&self, at: Ticks) -> (Ticks, Ticks) {
        self.time_map().between(FOURS, at)
    }

    /// Where the next four bars begin after this running tick, or the song goes back.
    pub(super) fn next_fours(&self, after: Ticks) -> Ticks {
        let first = self.course().pass_of(after);
        let next = self
            .time_map()
            .next(FOURS, Ticks(after.0 + 1 - first.running));
        match self.course().after(&first) {
            Some(back) if next >= first.ticks.1 => Ticks(back.ticks.0.0 + back.running),
            _ => Ticks(next.0 + first.running),
        }
    }

    /// The next running tick on which a loop of a running player begins, or its clip ends.
    pub(crate) fn next_loop(&self) -> Option<Ticks> {
        let after = self.players.seen;
        let next = |on| match on {
            On::Clip(clip) => self.next_of(clip, after),
            On::Setting(_) | On::Song => Some(self.next_fours(after)),
        };
        let all = self.players.runs.keys().filter_map(|id| self.on(*id));
        all.filter_map(next).min()
    }

    fn next_of(&self, clip: Id, after: Ticks) -> Option<Ticks> {
        let plays = self.plays_clip(clip)?;
        if plays.is_launched {
            return plays.next(after.0 + 1, i64::MAX).map(Ticks);
        }
        let first = self.course().pass_of(after);
        let begins = after.0 + 1 - first.running;
        if let Some(at) = plays.next(begins, first.ticks.1.0) {
            return Some(Ticks(at + first.running));
        }
        // Where the song goes back a loop begins too, if the clip plays there. If it only played up to there, its loop ends.
        // After that time round it's all the same.
        let next = self.course().after(&first)?;
        let (from, end) = (next.ticks.0.0, next.ticks.1.0);
        let at = match plays.is_on(from) || plays.is_on(first.ticks.1.0 - 1) {
            true => Some(from),
            false => plays.next(from, end),
        };
        at.map(|at| Ticks(at + next.running))
    }
}
