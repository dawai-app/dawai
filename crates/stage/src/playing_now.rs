//! What's playing now, for its next four bars: all that a render needs beside the song to play them where nobody hears it. It's
//! only worked out, so nothing that plays is different by it. `hear` in plan/tools.md has the rules.
//!
//! **It counts as a player does that begins with the run-in:** its ticks are running ones, and the first is 0. So what's launched
//! stays in step, and some bars that go round come as often as they do.
use crate::Stage;
use song::{Id, Records, Who};
use time::{Course, Line, Ticks, TimeMap};
use translator::{IsSet, Performed};

/// Some bars are played from the last bar line that's at least this long before them, in seconds, and that part is thrown away. So
/// echoes and held notes from before are in them.
pub const RUN_IN: f64 = 4.0;

const BARS: usize = 4;

/// See [`Stage::playing_now`].
#[derive(Clone, Debug, PartialEq)]
pub struct PlayingNow {
    /// What each track plays, and what has each setting.
    pub performed: Performed,
    /// The tracks that are soloed.
    pub soloed: Vec<Id>,
    /// The players whose loop is repeated.
    pub repeated: Vec<Id>,
    /// Where in the song the run-in begins, and what goes round.
    pub begins: Ticks,
    pub round: Option<(Ticks, Ticks)>,
    /// The bars, after the run-in.
    pub from: Ticks,
    pub to: Ticks,
    course: Course,
    map: TimeMap,
}

/// The stretches of the song that are played without going back.
pub(crate) struct Passes {
    /// What the stage's running clock says where they begin.
    pub began: Ticks,
    /// Where they end, counted from there.
    pub to: Ticks,
    /// From one tick of the song to another, and what to add to one to count from the beginning.
    pub each: Vec<(Ticks, Ticks, i64)>,
}

impl Passes {
    /// From the first tick of the song that's in them to the last.
    pub fn all_there_is(&self) -> (Ticks, Ticks) {
        let first = self.each.iter().map(|pass| pass.0).min();
        let end = self.each.iter().map(|pass| pass.1).max();
        (first.unwrap_or_default(), end.unwrap_or_default())
    }
}

fn passes(course: &Course, (from, to): (Ticks, Ticks)) -> Vec<(Ticks, Ticks, i64)> {
    let mut all = vec![];
    let mut next = Some(course.pass_of(from));
    while let Some(pass) = next {
        let first = pass.ticks.0.max(Ticks(from.0 - pass.running));
        let end = pass.ticks.1.min(Ticks(to.0 - pass.running));
        if first >= end {
            break;
        }
        all.push((first, end, pass.running));
        next = course.after(&pass);
    }
    all
}

impl PlayingNow {
    /// The stretches of the song from one tick to another, and what to add to a tick there to get one that's counted here.
    pub fn passes(&self, from: Ticks, to: Ticks) -> Vec<(Ticks, Ticks, i64)> {
        passes(&self.course, (from, to))
    }

    /// Where in the song a tick is.
    pub fn place(&self, at: Ticks) -> Ticks {
        Ticks(at.0 - self.course.pass_of(at).running)
    }

    /// How many samples have been played by then.
    pub fn sample(&self, at: Ticks, rate: u32) -> i64 {
        self.course_at(rate).sample_of(at, &self.map)
    }

    /// The song's course, for a player with so many samples a second.
    pub fn course_at(&self, rate: u32) -> Course {
        (self.course).counted_from((0, Ticks(0)), rate.into(), &self.map)
    }

    /// The settings that were moved and are held or left there, and those on a ramp that still goes on in these bars.
    pub fn moved(&self) -> (Vec<(Id, &str)>, Vec<(Id, &str)>) {
        let (mut left, mut ramps) = (vec![], vec![]);
        for (node, its) in &self.performed.settings {
            for (setting, is) in its {
                let one = (*node, setting.as_str());
                match is {
                    IsSet::Line { to, .. } if to.0 > self.from => ramps.push(one),
                    _ => left.push(one),
                }
            }
        }
        left.sort_unstable();
        ramps.sort_unstable();
        (left, ramps)
    }
}

impl Stage {
    /// What's playing now, for its next four bars, from the next bar line on or from this one. If nothing plays it's what Play would
    /// give. `song` is the copy that's to be played: it can have edits that don't sound yet, but no cue that still waits counts.
    pub fn playing_now(&self, song: &Records) -> PlayingNow {
        if !self.is_playing() {
            let mut plays = self.clone();
            plays.clock.goes_to(self.play_begins_at());
            plays.begins_clips_anew(&Who::new(Who::ANY_PERSON));
            return plays.plays_next(song);
        }
        self.plays_next(song)
    }

    fn plays_next(&self, song: &Records) -> PlayingNow {
        let map = crate::time_map(song);
        let mut clock = self.clock.clone();
        if *clock.map() != map {
            let now = clock.now();
            clock.use_map(map.clone(), now);
        }
        let from = clock.next_line(Line::Bar, clock.now().running);
        let mut to = from;
        for _ in 0..BARS {
            to = clock.next_line(Line::Bar, Ticks(to.0 + 1));
        }
        let round = clock.course().goes_round();
        let (begins, early) = self.run_in(clock.place(from).song, round, &map);
        let began = Ticks(from.0 - early);
        clock.begin(begins, round, began);
        let played = clock.played();
        let course = clock
            .course()
            .counted_from((played, began), clock.rate(), &map);

        let to = Ticks(to.0 - began.0);
        let all = Passes {
            began,
            to,
            each: passes(&course, (Ticks(0), to)),
        };
        PlayingNow {
            performed: self.repeated(song, &all),
            soloed: {
                let mut alone = self.heard_alone();
                alone.retain(|track| song.get(*track).is_some());
                alone
            },
            repeated: self.players_repeated(),
            begins,
            round,
            from: Ticks(early),
            to,
            course,
            map,
        }
    }

    /// Where in the song to begin, so that it's a bar line and early enough, and how many ticks before `at` that is. Where some bars
    /// go round, what's before them is their end.
    fn run_in(&self, at: Ticks, round: Option<(Ticks, Ticks)>, map: &TimeMap) -> (Ticks, i64) {
        let beats = RUN_IN * self.tempo() / 60.0;
        let long = (beats * time::TICKS_PER_QUARTER as f64).ceil() as i64;
        let line = |at: i64| map.between(Line::Bar, Ticks(at)).0;
        match round.filter(|(from, to)| (*from..*to).contains(&at)) {
            Some((from, to)) => {
                let there = from.0 + (at.0 - long - from.0).rem_euclid(to.0 - from.0);
                let begins = line(there).max(from);
                (begins, long + there - begins.0)
            }
            None if at.0 <= long => (Ticks(0), at.0),
            None => {
                let begins = line(at.0 - long);
                (begins, at.0 - begins.0)
            }
        }
    }

    /// Everything that's performed, with each player's loop that plays now for as long as it takes.
    fn repeated(&self, song: &Records, passes: &Passes) -> Performed {
        let mut performed = self.performed(passes.began);
        performed.players = self.loops_repeated(passes);
        for ((node, setting), loops) in self.settings_repeated(passes) {
            if let Some(its) = performed.settings.get_mut(&node) {
                its.remove(&setting);
            }
            let its = performed.first_loops.entry(node).or_default();
            its.insert(setting, loops);
        }
        // 90 % on one kind of node isn't 90 dB on another, and a swap of it can still wait.
        let is = |records: &Records, node| records.value(node, "is");
        let is_same = |node: &Id| is(song, *node) == is(self.sound(), *node);
        performed.settings.retain(|node, _| is_same(node));
        performed.first_loops.retain(|node, _| is_same(node));
        performed.settings.retain(|_, its| !its.is_empty());
        performed
    }
}
