use crate::moved::{Moved, Tempos};
use crate::*;

/// What goes round lasts at least this long. If it's shorter, also because of a new tempo, the song plays on through its end.
pub const SHORTEST_ROUND: Seconds = Seconds(0.005);

/// Where a playing song is, on any sample: from one exact place on, by one [`TimeMap`], going round or not.
///
/// It's worked out from that place and never added up, so it's as exact after ten hours as at the start. Whoever has
/// the same course and the same map is on the same tick on every sample. So two that have to agree, such as the clock that
/// says when something lands and the engine that plays it, hand it to each other instead of each working it out.
///
/// It goes by the map's tempos, or by one of its own: see [`moves`](Self::moves).
///
/// It counts the samples that have been played, and running ticks: those that have been played, however often the song
/// went back.
///
/// **While playing:** none of it reserves memory, waits or panics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Course {
    rate: f64,
    began: i64,
    /// The first tick that's played from there on.
    next: Ticks,
    /// What to add to a tick to get the running one, until the song first goes back.
    running: i64,
    /// The song's place right on the sample where it began, in samples of the song. It's seldom a whole number: a new tempo
    /// can come anywhere in a tick. It's never rounded, so any number of new tempos never add up to a drift.
    exact: f64,
    /// The same for finding which sample a tick is on: a whole number, and what it leaves out.
    song: i64,
    part: f64,
    /// What it was asked to go round, and how it does if it can.
    round: Option<(Ticks, Ticks)>,
    goes: Option<Round>,
    /// Someone has moved the tempo, so the map's don't count. The three above are then counted from where it began.
    moved: Option<Moved>,
}

/// Going round. Each time starts on the sample nearest to where it should, so the times are up to one sample longer or
/// shorter than each other, and never drift. While the tempo is moved each can last differently, so then only the ticks count.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Round {
    from: Ticks,
    to: Ticks,
    /// The song's sample at `from`, and the exact place.
    song: i64,
    exact: f64,
    /// How many samples are played before it first goes back. Not a whole number, like the next.
    until: f64,
    long: f64,
}

/// A stretch played without going back: the first from where the course began, and then each time round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    /// How often the song has gone back before it.
    pub number: i64,
    /// The song's ticks in it, up to but not including the second.
    pub ticks: (Ticks, Ticks),
    /// What to add to a tick in it to get the running one.
    pub running: i64,
    /// How many samples have been played when it begins, and when it ends.
    pub begins: i64,
    pub ends: i64,
    /// The song's sample it begins on, and by how much of a sample the song's exact place is past that.
    pub song: i64,
    pub part: f64,
}

/// The first tick that's still to come, and its running tick. Right where the song goes back it's the one it goes back from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Next {
    pub tick: Ticks,
    pub running: Ticks,
}

/// Where the song is right before something else happens on a sample.
struct Here {
    pass: i64,
    next: Ticks,
    running: i64,
    exact: f64,
}

impl Pass {
    /// The song's sample once this many have been played.
    pub fn song_at(&self, played: i64) -> i64 {
        self.song + (played - self.begins)
    }
}

impl Course {
    /// The song begins right on a tick, once this many samples and running ticks have been played. It goes `round` from the
    /// first to the second again and again, once it gets there. If it begins there or after it, it never does.
    pub fn begin(
        at: Ticks,
        round: Option<(Ticks, Ticks)>,
        (played, running): (i64, Ticks),
        map: &TimeMap,
        rate: f64,
    ) -> Course {
        let course = Course {
            rate,
            began: played,
            next: at,
            running: running.0 - at.0,
            exact: map.seconds(at).0 * rate,
            song: map.sample_of(at, rate, 0.0),
            part: 0.0,
            round,
            goes: None,
            moved: None,
        };
        course.going_round(false, map)
    }

    /// The same song from the same exact place, by another map, once this many samples have been played. It's on the same part
    /// of the same tick. What goes round still does, between the same ticks. With a moved tempo it's the same course.
    pub fn go_on(&self, played: i64, was: &TimeMap, now: &TimeMap) -> Course {
        if self.moved.is_some() {
            return *self;
        }
        let here = self.here(played, was);
        let place = was.ticks_at_seconds(Seconds(here.exact / self.rate));
        let exact = now.seconds(place).0 * self.rate;
        self.goes_from(&here, played.max(self.began), exact, now)
    }

    /// The same song from the same exact place, with a tempo of its own once this many samples have been played. It goes from
    /// the tempo it has there to `to`, in a line over the running ticks until that one, and then it stays there. The map's
    /// tempos don't count any more, wherever the song goes, until it's [`given_back`](Self::given_back).
    pub fn moves(&self, to: f64, until: Ticks, played: i64, map: &TimeMap) -> Course {
        let here = self.here(played, map);
        let moved = Moved::new(
            self.running_place(&here, map),
            (self.bpm(played, map), to),
            until.0 as f64,
        );
        let course = Course {
            moved: Some(moved),
            ..*self
        };
        course.starts_from(&here, played.max(self.began), 0.0, map)
    }

    /// The map's tempos count again, from the same part of the same tick on.
    pub fn given_back(&self, played: i64, map: &TimeMap) -> Course {
        if self.moved.is_none() {
            return *self;
        }
        let here = self.here(played, map);
        let place = self.running_place(&here, map) - here.running as f64;
        let exact = map.seconds(FineTicks(place)).0 * self.rate;
        let course = Course {
            moved: None,
            ..*self
        };
        course.starts_from(&here, played.max(self.began), exact, map)
    }

    /// The same course with the moved tempo that the other one has on the running tick where this one begins, if it has any. So a
    /// jump keeps it.
    pub fn as_fast_as(&self, other: &Course, map: &TimeMap) -> Course {
        let Some(moved) = &other.moved else {
            return *self;
        };
        let here = Here {
            pass: 0,
            next: self.next,
            running: self.running,
            exact: 0.0,
        };
        let course = Course {
            moved: Some(moved.from((self.next.0 + self.running) as f64)),
            ..*self
        };
        course.starts_from(&here, self.began, 0.0, map)
    }

    /// Whether it has a tempo of its own.
    pub fn is_moved(&self) -> bool {
        self.moved.is_some()
    }

    /// The tempo once this many samples have been played, in quarter notes a minute.
    pub fn bpm(&self, played: i64, map: &TimeMap) -> f64 {
        let here = self.here(played, map);
        let place = self.running_place(&here, map);
        match &self.moved {
            Some(moved) => moved.bpm(place),
            None => map.bpm(FineTicks(place - here.running as f64)),
        }
    }

    /// What turns the song's ticks into time where this is what to add to one to get the running one.
    pub fn tempos<'a>(&'a self, running: i64, map: &'a TimeMap) -> Tempos<'a> {
        match &self.moved {
            Some(moved) => Tempos::Moved(moved, running),
            None => Tempos::Song(map),
        }
    }

    /// The running tick there, usually between two.
    fn running_place(&self, here: &Here, map: &TimeMap) -> f64 {
        let seconds = Seconds(here.exact / self.rate);
        let place = self.tempos(here.running, map).ticks_at_seconds(seconds);
        place.0 + here.running as f64
    }

    /// The same song from the same exact place, going round another stretch from then on, or none. If it's past the end of that
    /// it never goes round. Right at the end of the one it goes round it still goes back, if only the start is another.
    pub fn go_round(&self, round: Option<(Ticks, Ticks)>, played: i64, map: &TimeMap) -> Course {
        let here = self.here(played, map);
        let course = Course {
            round,
            goes: self
                .goes
                .filter(|goes| round.is_some_and(|(_, to)| to == goes.to)),
            ..*self
        };
        course.goes_from(&here, played.max(self.began), here.exact, map)
    }

    /// The same song from the same part of a tick, but that tick is this many further on in it now, by another map. The running
    /// ticks go on as they were. Nothing goes round any more until it's asked to.
    pub fn goes_along(&self, by: i64, played: i64, was: &TimeMap, now: &TimeMap) -> Course {
        let here = self.here(played, was);
        let exact = match self.moved {
            Some(_) => here.exact,
            None => {
                let place = was.ticks_at_seconds(Seconds(here.exact / self.rate));
                now.seconds(FineTicks(place.0 + by as f64)).0 * self.rate
            }
        };
        let here = Here {
            next: Ticks(here.next.0 + by),
            running: here.running - by,
            ..here
        };
        let course = Course {
            round: None,
            goes: None,
            ..*self
        };
        course.goes_from(&here, played.max(self.began), exact, now)
    }

    /// This course for whoever takes it late, with everything before the running tick `heard` played already. No tick is
    /// played twice: if the song would have to go back, it waits until this course gets to `heard`.
    pub fn taken_at(&self, played: i64, heard: Ticks, map: &TimeMap) -> Course {
        let here = self.here(played, map);
        if here.next.0 + here.running >= heard.0 {
            return *self;
        }
        let mut pass = self.pass_of(heard);
        // It hasn't gone back yet, so that's still to come.
        if pass.number > 0 && heard.0 == pass.ticks.0.0 + pass.running {
            pass = self.nth(pass.number - 1);
        }
        let rounds = (pass.number - here.pass) as f64;
        // A moved tempo counts running ticks, and those only go on.
        let long = self.goes.filter(|_| self.moved.is_none());
        let exact = here.exact - rounds * long.map_or(0.0, |round| round.long);
        let there = Here {
            pass: pass.number,
            next: Ticks(heard.0 - pass.running),
            running: pass.running,
            exact,
        };
        self.goes_from(&there, played.max(self.began), exact, map)
    }

    /// The same course by another count: that of a player that began once this many samples and running ticks had been played,
    /// and has this many samples a second.
    pub fn counted_from(
        &self,
        (played, running): (i64, Ticks),
        rate: f64,
        map: &TimeMap,
    ) -> Course {
        let moved = self.moved.map(|moved| moved.counted_from(running));
        let running = self.running - running.0;
        if rate == self.rate {
            return Course {
                began: self.began - played,
                running,
                moved,
                ..*self
            };
        }
        let began = (self.began - played) as f64 / self.rate * rate;
        // It begins on a whole sample there too, so the song's place is the one on that.
        let exact = self.exact / self.rate * rate + (began.round() - began);
        let here = Here {
            pass: 0,
            next: self.next,
            running,
            exact,
        };
        let course = Course {
            rate,
            moved,
            ..*self
        };
        course.goes_from(&here, began.round() as i64, exact, map)
    }

    fn goes_from(&self, here: &Here, played: i64, exact: f64, map: &TimeMap) -> Course {
        let Some(moved) = &self.moved else {
            return self.starts_from(here, played, exact, map);
        };
        let place = moved.place(exact / self.rate);
        let course = Course {
            moved: Some(moved.from(place)),
            ..*self
        };
        course.starts_from(here, played, 0.0, map)
    }

    /// `exact` is as in [`Course`]: with a moved tempo it's 0, because that begins here too.
    fn starts_from(&self, here: &Here, played: i64, exact: f64, map: &TimeMap) -> Course {
        let course = Course {
            began: played,
            next: here.next,
            running: here.running,
            exact,
            song: exact.round() as i64,
            part: exact - exact.round(),
            ..*self
        };
        course.going_round(self.goes.is_some(), map)
    }

    /// `did`: it went round before too, so it can be past the last tick of what goes round, with only the way back left.
    fn going_round(mut self, did: bool, map: &TimeMap) -> Course {
        let exact = |at| map.seconds(at).0 * self.rate;
        self.goes = self.round.and_then(|(from, to)| {
            let gets_there = self.next < to || did && self.next == to;
            let long = exact(to) - exact(from);
            let goes = gets_there && self.is_long_enough((from, to), map);
            goes.then(|| Round {
                from,
                to,
                song: map.sample_of(from, self.rate, 0.0),
                exact: exact(from),
                until: exact(to) - self.exact,
                long,
            })
        });
        self
    }

    /// Whether this can go round at its tempo, wherever the song is.
    pub fn is_long_enough(&self, (from, to): (Ticks, Ticks), map: &TimeMap) -> bool {
        // In seconds, so that it's the same whatever the rate is.
        let lasts = match &self.moved {
            _ if from >= to => return false,
            Some(moved) => moved.shortest(to.0 - from.0),
            None => map.seconds(to).0 - map.seconds(from).0,
        };
        lasts >= SHORTEST_ROUND.0
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// How many samples had been played where it begins.
    pub fn began(&self) -> i64 {
        self.began
    }

    /// What it was asked to go round.
    pub fn round(&self) -> Option<(Ticks, Ticks)> {
        self.round
    }

    /// The same, if the song ever gets to its end and goes back.
    pub fn goes_round(&self) -> Option<(Ticks, Ticks)> {
        self.goes.map(|round| (round.from, round.to))
    }

    /// Whether both have the song in the same place on this sample, to within half a sample, and going round alike.
    pub fn agrees(&self, other: &Course, played: i64, map: &TimeMap) -> bool {
        if self.round != other.round || self.goes.is_some() != other.goes.is_some() {
            return false;
        }
        if self.moved.is_some() != other.moved.is_some() {
            return false;
        }
        let (a, b) = (self.here(played, map), other.here(played, map));
        // One of them can have gone back already, by a sample.
        let (rounds, long) = match self.goes {
            _ if a.running == b.running => (0, 0.0),
            Some(round)
                if (a.running - b.running) % (round.to.0 - round.from.0) == 0
                    && a.next.min(b.next) >= round.from =>
            {
                let ticks = round.to.0 - round.from.0;
                ((a.running - b.running) / ticks, round.long)
            }
            _ => return false,
        };
        if let (Some(one), Some(two)) = (&self.moved, &other.moved) {
            let places = [self.running_place(&a, map), other.running_place(&b, map)];
            return one.agrees(two, places, 0.5 / self.rate);
        }
        (a.exact - b.exact + rounds as f64 * long).abs() < 0.5
    }

    /// What's still to come once this many samples have been played, for whoever goes on from there in another way.
    pub fn next(&self, played: i64, map: &TimeMap) -> Next {
        let here = self.here(played, map);
        Next {
            tick: here.next,
            running: Ticks(here.next.0 + here.running),
        }
    }

    fn here(&self, played: i64, map: &TimeMap) -> Here {
        let played = played.max(self.began);
        let mut pass = self.pass(played);
        // Right where it goes back, that's still to come.
        if pass.number > 0 && pass.begins == played {
            pass = self.nth(pass.number - 1);
        }
        let since = (played - self.began) as f64;
        let exact = match &self.goes {
            Some(round) if pass.number > 0 && self.moved.is_none() => {
                round.exact + since - round.until - (pass.number - 1) as f64 * round.long
            }
            _ => self.exact + since,
        };
        Here {
            pass: pass.number,
            next: self.tick_in(&pass, played, map),
            running: pass.running,
            exact,
        }
    }

    /// How many samples have been played when it has gone back once more than this often.
    fn ends(&self, round: &Round, times: i64) -> i64 {
        let after = match &self.moved {
            Some(moved) => moved.sample_of(self.goes_back_on(round, times), self.rate),
            None => (round.until + times as f64 * round.long).round() as i64,
        };
        // A tick that's still to come has a sample, however late a new tempo came.
        let least = i64::from(times == 0 && self.next < round.to);
        self.began + after.max(least)
    }

    /// The running tick on which it goes back once more than this often.
    fn goes_back_on(&self, round: &Round, times: i64) -> i64 {
        self.running + round.to.0 + times * (round.to.0 - round.from.0)
    }

    fn nth(&self, number: i64) -> Pass {
        let first = Pass {
            number: 0,
            ticks: (self.next, Ticks(i64::MAX)),
            running: self.running,
            begins: self.began,
            ends: i64::MAX,
            song: self.song,
            part: self.part,
        };
        match &self.goes {
            None => first,
            Some(round) if number <= 0 => Pass {
                ticks: (self.next, round.to),
                ends: self.ends(round, 0),
                ..first
            },
            Some(round) => Pass {
                number,
                ticks: (round.from, round.to),
                running: self.running + number * (round.to.0 - round.from.0),
                begins: self.ends(round, number - 1),
                ends: self.ends(round, number),
                song: match &self.moved {
                    Some(moved) => moved.sample_of(self.goes_back_on(round, number - 1), self.rate),
                    None => round.song,
                },
                part: 0.0,
            },
        }
    }

    /// The stretch that the next sample is in, once this many have been played. Before the course begins it's the first.
    pub fn pass(&self, played: i64) -> Pass {
        let Some(round) = &self.goes else {
            return self.nth(0);
        };
        if played < self.ends(round, 0) {
            return self.nth(0);
        }
        let since = (played - self.began) as f64;
        // Rounding can put it one out either way.
        let gone = match &self.moved {
            Some(moved) => {
                let place = moved.place(since / self.rate) - self.goes_back_on(round, 0) as f64;
                place / (round.to.0 - round.from.0) as f64
            }
            None => (since - round.until) / round.long,
        };
        let mut times = gone.floor() as i64;
        if self.ends(round, times) > played {
            times -= 1;
        }
        if self.ends(round, times + 1) <= played {
            times += 1;
        }
        self.nth(times + 1)
    }

    /// The stretch a running tick is in.
    pub fn pass_of(&self, running: Ticks) -> Pass {
        let past = |to: Ticks| running.0 - self.running - to.0;
        match &self.goes {
            Some(round) if past(round.to) >= 0 => {
                self.nth(1 + past(round.to) / (round.to.0 - round.from.0))
            }
            _ => self.nth(0),
        }
    }

    /// The stretch after this one, if the song goes back at its end.
    pub fn after(&self, pass: &Pass) -> Option<Pass> {
        self.goes.map(|_| self.nth(pass.number + 1))
    }

    /// The first tick of a stretch that's on the next sample or later, once this many have been played. Past its last tick
    /// it's where it ends.
    pub fn tick_in(&self, pass: &Pass, played: i64, map: &TimeMap) -> Ticks {
        let (first, end) = pass.ticks;
        // The ends of a stretch are ticks, not samples.
        if played <= pass.begins {
            return first;
        }
        if played >= pass.ends {
            return end;
        }
        self.tempos(pass.running, map)
            .first_tick_from(pass.song_at(played), self.rate, pass.part)
            .clamp(first, end)
    }

    /// The first running tick that's on the next sample or later, once this many have been played. So each is on exactly one.
    pub fn running_tick(&self, played: i64, map: &TimeMap) -> Ticks {
        let pass = self.pass(played);
        Ticks(self.tick_in(&pass, played, map).0 + pass.running)
    }

    /// The same, but before the course begins it's where the song was if it came here by this map and without going back.
    pub fn running_tick_back(&self, played: i64, map: &TimeMap) -> Ticks {
        if played >= self.began {
            return self.running_tick(played, map);
        }
        let song = self.song - (self.began - played);
        let tempos = self.tempos(self.running, map);
        let tick = tempos.first_tick_from(song, self.rate, self.part);
        Ticks(tick.min(self.next).0 + self.running)
    }

    /// The first sample on which a running tick is played, or where the course begins, if the tick is from before that.
    pub fn sample_of(&self, running: Ticks, map: &TimeMap) -> i64 {
        if running.0 <= self.next.0 + self.running {
            return self.began;
        }
        self.place_of(running, map).0
    }

    /// How many samples have been played when a running tick is, and where the song is then.
    pub fn place_of(&self, running: Ticks, map: &TimeMap) -> (i64, Ticks) {
        let pass = self.pass_of(running);
        let song = Ticks(running.0 - pass.running);
        let tempos = self.tempos(pass.running, map);
        let sample = pass.begins + tempos.sample_of(song, self.rate, pass.part) - pass.song;
        // A time round that's a sample short plays its last tick on its last sample.
        (sample.min(pass.ends - 1).max(pass.begins), song)
    }
}
