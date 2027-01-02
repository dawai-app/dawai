//! Whether the Mac still has the time to play the song, and which tracks use the most of it. It's only a warning: nothing is refused
//! or stopped for it. The numbers are the chief architect's (#191), and are in plan/core.md.
use super::{Moves, OpenSong, song_id};
use link::{Busy, HowBusy};
use song::Id;
use speakers::Numbers;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// How often it's looked at.
const SECOND: Duration = Duration::from_secs(1);
/// So long after a device was opened nothing counts: sound comes late there on a Mac that has plenty of time (#318).
const OPENS: Duration = Duration::from_secs(2);
/// A second is hard from this part of the time on, or with so many slow callbacks. Single ones run out of time long before the
/// average does, but one alone can come from anything on the Mac.
const HARD: f64 = 0.8;
const SLOW: u64 = 2;
/// It's nearly all the time there is if so many of the last seconds that are kept were hard.
const HARD_IN: usize = 2;
/// Below this it's easy again.
const EASY: f64 = 0.65;
/// It breaks up if sound came late in so many of the last seconds that are kept. It's over once all of those were easy, or after
/// [`QUIET`].
const LATE_IN: usize = 2;
const KEPT: usize = 5;
/// After so many seconds in a row with no late sound it doesn't break up any more, however much the song uses (#1566). It's this
/// long because a heavy place in a loop comes back every few bars, and the words would change each time.
const QUIET: usize = 20;
/// If the song used less than this on average, something else is to blame, and nothing is said before it breaks up.
const BLAMED: f64 = 0.5;
/// So many tracks are named.
const NAMED: usize = 3;

/// How one second went.
#[derive(Clone, Copy, Debug)]
struct Went {
    /// The part of the time there was that the song took.
    used: f64,
    /// Sound didn't come in time.
    late: bool,
    /// How many callbacks nearly took too long.
    slow: u64,
    /// The song gave no sound, so nobody could hear it break up.
    silent: bool,
}

impl Went {
    fn is_late(&self) -> bool {
        self.late && !self.silent
    }

    fn is_hard(&self) -> bool {
        !self.silent && (self.used >= HARD || self.slow >= SLOW)
    }

    fn is_easy(&self) -> bool {
        self.silent || self.used < EASY && !self.late && self.slow < SLOW
    }
}

#[derive(Debug, Default)]
struct Rule {
    last: VecDeque<Went>,
    /// So many seconds in a row had no late sound.
    quiet: usize,
    now: Option<HowBusy>,
}

impl Rule {
    /// Another second has gone by.
    fn next(&mut self, went: Went) {
        self.quiet = if went.is_late() { 0 } else { self.quiet + 1 };
        self.last.push_back(went);
        if self.last.len() > KEPT {
            self.last.pop_front();
        }
        let last = &self.last;
        let breaks = last.iter().filter(|went| went.is_late()).count() >= LATE_IN;
        let is_blamed =
            last.iter().map(|went| went.used).sum::<f64>() >= BLAMED * last.len() as f64;
        let is_hard = last.iter().filter(|went| went.is_hard()).count() >= HARD_IN;
        let is_easy = last.len() == KEPT && last.iter().all(Went::is_easy);
        // It gets weaker only after a long time with no late sound, so the words don't go back and forth.
        self.now = match self.now {
            Some(_) if is_easy => None,
            Some(HowBusy::Breaking | HowBusy::NotTheSong) if self.quiet >= QUIET => {
                (is_hard && is_blamed).then_some(HowBusy::Nearly)
            }
            None | Some(HowBusy::Nearly) if breaks && !is_blamed => Some(HowBusy::NotTheSong),
            Some(HowBusy::Breaking) => Some(HowBusy::Breaking),
            _ if breaks && is_blamed => Some(HowBusy::Breaking),
            None if is_hard && is_blamed => Some(HowBusy::Nearly),
            now => now,
        };
    }

    /// Whether the tracks may have to be named, now or in a moment.
    fn may_blame(&self) -> bool {
        match self.now {
            Some(how) => how != HowBusy::NotTheSong,
            None => self
                .last
                .iter()
                .any(|went| went.is_hard() || went.is_late()),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Watch {
    rule: Rule,
    /// The last look, and what was counted by then.
    before: Option<(Instant, Numbers)>,
    /// How long each track took, since that may matter.
    took: HashMap<Id, u64>,
    /// The tracks that use the most. Once they're known they stay as they are until it's over.
    most: Vec<Id>,
}

impl OpenSong {
    /// Looks once a second whether the Mac can still keep up. Says whether that's news.
    pub fn looks_how_busy(&mut self, now: Instant) -> bool {
        let Moves::Speakers(speakers) = &self.moves else {
            return false;
        };
        let is_soon = |at: Instant| now.saturating_duration_since(at) < SECOND;
        if self.busy.before.is_some_and(|(at, _)| is_soon(at)) {
            return false;
        }
        let numbers = speakers.numbers();
        let Some((_, before)) = self.busy.before.replace((now, numbers)) else {
            return false;
        };
        let was = self.is_busy();
        let allowed = numbers.allowed.saturating_sub(before.allowed);
        if allowed.is_zero() {
            // The device has no song to play.
            self.busy.rule = Rule::default();
        } else if numbers.open >= OPENS + numbers.played.saturating_sub(before.played) {
            let took = numbers.took.saturating_sub(before.took);
            self.busy.rule.next(Went {
                used: took.as_secs_f64() / allowed.as_secs_f64() / numbers.part,
                late: late(&numbers) > late(&before),
                slow: numbers.slow.saturating_sub(before.slow),
                silent: numbers.sounds == before.sounds,
            });
        }
        self.finds_the_most();
        was != self.is_busy()
    }

    /// Has the player measure its tracks for as long as someone may have to be named, and no longer.
    fn finds_the_most(&mut self) {
        if self.busy.rule.now.is_none() {
            self.busy.most.clear();
        }
        let is_known = self.busy.most.iter().any(|id| self.is_there(*id));
        let wanted = self.busy.rule.may_blame() && !is_known;
        let Some(heard) = &self.heard else { return };
        heard.remote.time_tracks(wanted);
        let times = heard.remote.track_times();
        if !wanted {
            self.busy.took.clear();
            return;
        }
        for (node, took) in times {
            let track = song_id(node).and_then(|node| self.stage.sound().get(node)?.owner());
            if let Some(track) = track.filter(|track| took > 0 && self.is_there(*track)) {
                *self.busy.took.entry(track).or_default() += took;
            }
        }
        if self.busy.rule.now.is_some() {
            self.busy.most = the_most(self.busy.took.drain());
        }
    }

    fn is_there(&self, track: Id) -> bool {
        self.stage.song().records().get(track).is_some()
    }

    /// For trying the warning: see [`speakers::Counts::warns_as_if`].
    pub fn warns_as_if(&mut self, part: f64) {
        if let Moves::Speakers(speakers) = &self.moves {
            speakers.warns_as_if(part);
        }
    }

    /// Nothing while the Mac keeps up.
    pub fn is_busy(&self) -> Option<Busy> {
        let how = self.busy.rule.now?;
        let most = self.busy.most.iter().copied();
        let tracks = match how {
            HowBusy::NotTheSong => vec![],
            _ => most.filter(|id| self.is_there(*id)).collect(),
        };
        Some(Busy { how, tracks })
    }
}

/// The few that took longest, the longest first.
fn the_most(took: impl Iterator<Item = (Id, u64)>) -> Vec<Id> {
    let mut all: Vec<(Id, u64)> = took.collect();
    all.sort_by_key(|(id, took)| (std::cmp::Reverse(*took), *id));
    all.into_iter().take(NAMED).map(|(id, _)| id).collect()
}

/// How often sound came late while there was something to hear.
fn late(numbers: &Numbers) -> u64 {
    let overloads = numbers.overloads.zip(numbers.early_overloads);
    let overloads = overloads.map_or(0, |(all, early)| all.saturating_sub(early));
    let tried = if numbers.part < 1.0 {
        numbers.over_part
    } else {
        0
    };
    numbers.dropouts.saturating_sub(numbers.early_dropouts) + overloads + tried
}

#[cfg(test)]
mod tests {
    use super::*;
    use HowBusy::{Breaking, Nearly, NotTheSong};

    /// What it says after each of these seconds: how much was used, in percent, `+2` if two callbacks were slow, `!` if sound came
    /// late, and `_` if the song was silent.
    fn says(seconds: &str) -> Vec<Option<HowBusy>> {
        let mut rule = Rule::default();
        let each = seconds.split(' ').map(|second| {
            let (used, slow) = second.split_once('+').unwrap_or((second, "0"));
            let number = |text: &str| text.trim_end_matches(['!', '_']).parse::<u32>().unwrap();
            rule.next(Went {
                used: f64::from(number(used)) / 100.0,
                late: second.contains('!'),
                slow: number(slow).into(),
                silent: second.contains('_'),
            });
            rule.now
        });
        each.collect()
    }

    #[test]
    fn the_three_tracks_that_use_the_most_are_named_and_the_largest_first() {
        let track = |n| Id::new(song::Kind::Track, n);
        let took = [(1, 5), (2, 90), (3, 7), (4, 300), (5, 1)].map(|(n, took)| (track(n), took));
        assert_eq!(the_most(took.into_iter()), [4, 2, 3].map(track));
        assert_eq!(the_most(took.into_iter().take(1)), [track(1)]);
    }

    #[test]
    fn it_warns_after_a_while_and_stops_once_its_easy() {
        let (no, nearly, breaks, other) = (None, Some(Nearly), Some(Breaking), Some(NotTheSong));
        for (seconds, wanted) in [
            // Two of the last five, and in between it stays as it is.
            ("79 80 79 80 79", vec![no, no, no, nearly, nearly]),
            ("80 79 79 79 79 80", vec![no; 6]),
            // Slow callbacks count too, but not one alone, and not if the song has little to do with it.
            (
                "60+2 60 60 60 60+2 60",
                [vec![no; 4], vec![nearly; 2]].concat(),
            ),
            ("60+1 60+1 60+1 60+1 60+1", vec![no; 5]),
            ("40+9 40+9 40+9 40+9 40+9", vec![no; 5]),
            (
                "60+2 60+2 60+1 60+1 60+1 60+2 60+1 60+1 60+1 60+1 60+1",
                [vec![no], vec![nearly; 9], vec![no]].concat(),
            ),
            // Nobody hears silence break up. Something that rings can, also after Pause.
            ("90!_ 90!_ 90!_", vec![no; 3]),
            (
                "90! 90! 90 90_ 90_ 90_ 90_ 90_",
                [vec![no], vec![breaks; 6], vec![no]].concat(),
            ),
            (
                "90 90 70 64 64 64 64 65 64 64 64 64 64 90",
                [vec![no], vec![nearly; 11], vec![no; 2]].concat(),
            ),
            // One late sound is nothing, nor is one every five seconds.
            ("60 60! 60 60 60 60 60! 60", vec![no; 8]),
            // One every four seconds is.
            ("60! 60 60 60 60! 60", vec![no, no, no, no, breaks, breaks]),
            // The stronger words stay until it's over.
            (
                "85 85 85! 85! 70 60 60 60 60 60",
                [vec![no], vec![nearly; 2], vec![breaks; 6], vec![no]].concat(),
            ),
            // The song has little to do with it, until it has.
            (
                "20! 20! 20 90! 90! 90 20 20 20 20 20",
                [vec![no], vec![other; 4], vec![breaks; 5], vec![no]].concat(),
            ),
        ] {
            assert_eq!(says(seconds), wanted, "{seconds}");
        }
    }

    #[test]
    fn it_stops_saying_that_it_breaks_up_once_no_sound_was_late_for_a_while() {
        let (nearly, breaks, other) = (Some(Nearly), Some(Breaking), Some(NotTheSong));
        let after = |late: &str, second: &str, times| late.to_string() + &second.repeat(times);
        // What it says from the second late sound on: this for so many seconds, and then that.
        for (seconds, first, times, then) in [
            // It still takes nearly all the time there is, by the average or by slow callbacks, or it doesn't.
            (after("90! 90!", " 90", 25), breaks, 20, nearly),
            (after("70! 70!", " 70+2", 25), breaks, 20, nearly),
            (after("70! 70!", " 70", 25), breaks, 20, None),
            // The song had little to do with it, and grew once the late ones were a while ago.
            (after("20! 20! 20 20 20", " 90", 25), other, 20, nearly),
            // A heavy place in a loop comes back every eight seconds.
            (
                after("90! 90!", " 90 90 90 90 90 90 90! 90!", 5),
                breaks,
                41,
                None,
            ),
            (
                after("70! 70!", " 70 70 70 70 70 70 70! 70!", 5),
                breaks,
                41,
                None,
            ),
            // One late sound just before the end starts it again, but not one that nobody could hear.
            (
                after("90! 90!", " 90", 18) + &after(" 90!", " 90", 22),
                breaks,
                39,
                nearly,
            ),
            (
                after("90! 90!", " 90", 18) + &after(" 90!_", " 90", 5),
                breaks,
                20,
                nearly,
            ),
        ] {
            let said = says(&seconds);
            let wanted = |n| if n < times { first } else { then };
            let wanted: Vec<_> = (0..said.len() - 1).map(wanted).collect();
            assert_eq!(said[0], None, "{seconds}");
            assert_eq!(said[1..], wanted, "{seconds}");
        }
    }
}
