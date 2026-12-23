//! Where in the song a block is. It's always worked out from how many samples have been played, and never added up, so a
//! loop is as exact after ten hours as at the start.
use kit::BLOCK;
use std::ops::{Deref, DerefMut};
use time::{Seconds, Ticks, TimeMap};

#[cfg(test)]
mod tests;

/// Where to start, and whether to go round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub at: Ticks,
    /// Play from the first to the second again and again. Starting before it plays up to it first. Starting after it
    /// plays on, and never goes round. A plan with another tempo that takes over after the last tick before the second, and
    /// before the song has gone back, makes it go back on that very sample.
    pub round: Option<(Ticks, Ticks)>,
}

impl Start {
    pub fn at(at: Ticks) -> Self {
        Start { at, round: None }
    }
}

/// Turns how many samples have been played into where the song is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Course {
    rate: f64,
    at: Ticks,
    /// How many samples had been played when it began, and the running tick then. The song's own start has 0 for both.
    began: i64,
    ran: i64,
    /// It took over from another one while the song went on, so nothing starts here.
    goes_on: bool,
    /// The song's sample that's played first.
    first: i64,
    round: Option<Round>,
    /// It took over right where the one before it went back, from this tick.
    jumps: Option<Ticks>,
    /// How the running ticks before it went round.
    rounds: Option<Rounds>,
}

/// Which running ticks were played in which time round. It stays the same when another tempo takes over, and when the song
/// goes on without going round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rounds {
    /// The tick it goes back to, and how many it goes back by.
    from: i64,
    long: i64,
    /// What was added to a tick to get the running one, before it first went back.
    running: i64,
}

/// Going round. Each time starts on the sample nearest to where it should, so the times are up to one sample longer or
/// shorter than each other, and never drift.
#[derive(Clone, Copy, Debug)]
struct Round {
    from: Ticks,
    to: Ticks,
    /// The song's sample at `from`.
    first: i64,
    /// How many samples are played before it first goes back. Not a whole number, like the next.
    until: f64,
    long: f64,
}

/// One block, for the nodes that are equally late.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    /// The song starts in this block or after it. What it starts from.
    pub starts: Option<Ticks>,
    /// The song has stopped, and stands still at `beat`.
    pub stands: bool,
    /// The song started or went back somewhere in this block.
    pub jumped: bool,
    /// The song's place at the start of the block, in beats. If it jumped partway through, it's as if it had jumped
    /// before the block: right from the jump on, and up to a block early before that.
    pub beat: f64,
    /// Beats in a sample.
    pub each: f64,
    /// The song's sample at the start of the block, by the same rule.
    pub sample: i64,
    /// Another plan takes over somewhere in this block.
    pub turns: Option<Turns>,
    stretches: [Stretch; 3],
    count: usize,
    /// How the running ticks go round.
    pub rounds: Option<Rounds>,
}

/// The next block and those after it, as far ahead as settings look. In every block they all move up by one, so there is room
/// for more of them, and what is moved is where they begin. Only at the end of that room they are copied to its start.
pub(crate) struct Ahead {
    room: Box<[Place]>,
    first: usize,
    many: usize,
}

impl Ahead {
    pub fn new(many: usize) -> Ahead {
        Ahead {
            room: vec![Place::NOWHERE; many * 4].into(),
            first: 0,
            many,
        }
    }

    /// The next block is over, and this is the new last one.
    pub fn go_on(&mut self, last: Place) {
        self.first += 1;
        if self.first + self.many > self.room.len() {
            self.room.copy_within(self.first.., 0);
            self.first = 0;
        }
        self.room[self.first + self.many - 1] = last;
    }
}

impl Deref for Ahead {
    type Target = [Place];
    fn deref(&self) -> &[Place] {
        &self.room[self.first..self.first + self.many]
    }
}

impl DerefMut for Ahead {
    fn deref_mut(&mut self) -> &mut [Place] {
        &mut self.room[self.first..self.first + self.many]
    }
}

/// Where in a block another plan takes over: its notes and settings are heard from here on. The stretches from here on
/// are marked as `new`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turns {
    pub sample: usize,
    pub tick: Ticks,
    /// The plan was meant for this tick, and came late if it's before `tick`. It's never from before a jump.
    pub since: Ticks,
}

/// Two things of which the first belongs to the plan that played before, and the second to the one that plays now.
#[derive(Clone, Copy)]
pub(crate) struct Both<T> {
    pub was: T,
    pub now: T,
}

impl<T: Copy> Both<T> {
    pub fn of(&self, s: &Stretch) -> T {
        if s.new { self.now } else { self.was }
    }
}

/// Part of a block with no jump inside it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Stretch {
    /// Which samples of the block it is.
    pub first: usize,
    pub end: usize,
    /// The song's sample at `first`.
    sample: i64,
    /// Every tick from the first to before the second falls in here, and in no other stretch.
    pub ticks: (Ticks, Ticks),
    /// The place of its last sample, in ticks.
    pub last: f64,
    /// It begins right after a jump back, from this tick.
    pub jumped_from: Option<Ticks>,
    /// What to add to a tick here to get the running one: how many have been played since the start, which never goes back.
    pub running: i64,
    /// It belongs to the plan that plays now. If not, to the one before it, whose last samples these are.
    pub new: bool,
}

/// One time through the song, or through what goes round.
struct Pass {
    /// How many samples had been played when it began, and when the next one begins.
    start: i64,
    end: i64,
    /// The song's sample it begins on.
    sample: i64,
    ticks: (Ticks, Ticks),
    /// It began by going back.
    back: bool,
    /// As in [`Stretch`].
    running: i64,
}

impl Place {
    /// For room that's filled later.
    pub const NOWHERE: Place = Place {
        starts: None,
        stands: false,
        jumped: false,
        beat: 0.0,
        each: 0.0,
        sample: 0,
        turns: None,
        stretches: [Stretch {
            first: 0,
            end: 0,
            sample: 0,
            ticks: (Ticks(0), Ticks(0)),
            last: 0.0,
            jumped_from: None,
            running: 0,
            new: false,
        }; 3],
        count: 0,
        rounds: None,
    };

    /// In order. There are none before the song starts.
    pub fn stretches(&self) -> &[Stretch] {
        &self.stretches[..self.count]
    }

    /// How many beats the song goes on by in a sample. `each` goes on while it stands still, for notes that still ring.
    pub fn song_each(&self) -> f64 {
        if self.stands { 0.0 } else { self.each }
    }

    /// The next block, with the song standing still from its start on. `sample` goes on, so that noise does too.
    pub fn standing(&self) -> Place {
        let long = if self.stands { 0.0 } else { BLOCK as f64 };
        Place {
            starts: None,
            stands: true,
            jumped: false,
            beat: self.beat + self.each * long,
            sample: self.sample + BLOCK as i64,
            turns: None,
            count: 0,
            ..*self
        }
    }
}

impl Stretch {
    /// Which sample of the block a tick in this stretch is heard on.
    pub fn sample_of(&self, tick: Ticks, time: &TimeMap, rate: f64) -> usize {
        // A time round that's a sample short plays its last tick on its last sample.
        let at = self.sample_past(tick, time, rate);
        at.clamp(self.first as i64, self.end as i64 - 1) as usize
    }

    /// The same for a tick after this stretch, if the song goes on to it. It's counted from the start of the block too.
    pub fn sample_past(&self, tick: Ticks, time: &TimeMap, rate: f64) -> i64 {
        self.first as i64 + time.seconds(tick).nearest_sample(rate) - self.sample
    }

    /// What to take from a running tick to get the song's tick in the time round that this one was played in. It can be an
    /// earlier time round than this stretch is in.
    pub fn running_at(&self, played: Ticks, rounds: &Option<Rounds>) -> i64 {
        let Some(rounds) = rounds else {
            return self.running;
        };
        let before = rounds.from - (played.0 - self.running);
        if before <= 0 {
            return self.running;
        }
        // The first time may have begun before the place it goes back to.
        let went_back = (self.running - rounds.running) / rounds.long;
        let times = (before + rounds.long - 1) / rounds.long;
        self.running - times.min(went_back) * rounds.long
    }
}

impl Pass {
    /// The song's sample once this many have been played.
    fn song(&self, played: i64) -> i64 {
        self.sample + (played - self.start)
    }
}

impl Course {
    pub fn new(start: Start, time: &TimeMap, rate: f64) -> Result<Course, String> {
        let exact = |at: Ticks| time.seconds(at).0 * rate;
        let first = |at: Ticks| time.seconds(at).nearest_sample(rate);
        let round = match start.round {
            Some((from, to)) if start.at < to => {
                let long = exact(to) - exact(from);
                if long < BLOCK as f64 + 1.0 {
                    return Err(format!(
                        "Playing round from tick {} to {} is too short. It has to last over {BLOCK} samples.",
                        from.0, to.0
                    ));
                }
                Some(Round {
                    from,
                    to,
                    first: first(from),
                    until: exact(to) - exact(start.at),
                    long,
                })
            }
            _ => None,
        };
        Ok(Course {
            rate,
            at: start.at,
            began: 0,
            ran: 0,
            goes_on: false,
            first: first(start.at),
            rounds: round.as_ref().map(|round| Rounds {
                from: round.from.0,
                long: round.to.0 - round.from.0,
                running: -start.at.0,
            }),
            round,
            jumps: None,
        })
    }

    /// Where another one goes on from, once this many samples have been played: the tick, the running tick, and the tick it
    /// goes back from if it does so right there.
    fn next(&self, played: i64, time: &TimeMap) -> (Ticks, i64, Option<Ticks>) {
        let played = played.max(self.began);
        let pass = self.pass(played);
        let tick = self.tick_in_pass(played, time);
        match &self.round {
            // Past this time round's last tick only the way back is left.
            Some(round) if tick >= round.to => {
                (round.from, pass.running + round.to.0, Some(round.to))
            }
            _ if played == pass.start => {
                let (lowest, highest) = pass.ticks;
                let jumps = if pass.back { Some(highest) } else { self.jumps };
                (lowest, pass.running + lowest.0, jumps)
            }
            _ => (tick, pass.running + tick.0, None),
        }
    }

    /// The same song going on from the tick it has got to once this many samples have been played, but by another tempo
    /// map. What goes round still does, between the same ticks.
    pub fn go_on(&self, played: i64, was: &TimeMap, now: &TimeMap) -> Result<Course, String> {
        let (at, ran, jumps) = self.next(played, was);
        let round = self.round.as_ref().map(|round| (round.from, round.to));
        let course = Course::new(Start { at, round }, now, self.rate)?;
        Ok(Course {
            began: played,
            ran,
            goes_on: true,
            jumps,
            rounds: self.rounds,
            ..course
        })
    }

    /// The block that starts once this many samples have been played. Below 0 it's before the start.
    pub fn block(&self, played: i64, time: &TimeMap) -> Place {
        let end = played + BLOCK as i64;
        let mut stretches = [Stretch::default(); 3];
        let starts = !self.goes_on && (played..end).contains(&self.began);
        let (mut count, mut jumped) = (0, starts);
        let mut from = played.max(self.began);
        let mut pass = self.pass(from);
        // Two are enough: going round takes longer than a block.
        while from < end && count < 2 {
            if count > 0 {
                pass = self.pass(from);
            }
            let until = pass.end.min(end);
            stretches[count] = self.stretch(&pass, from, until, played, time);
            jumped |= stretches[count].jumped_from.is_some();
            count += 1;
            from = until;
        }
        // Counted back from the end of the block, so it's right from the last jump on.
        let after = pass.song(end);
        let beat = |sample| {
            let seconds = Seconds::of_sample(sample, self.rate);
            time.ticks_at_seconds(seconds).0 / time::TICKS_PER_QUARTER as f64
        };
        let sample = after - BLOCK as i64;
        let start = beat(sample);
        Place {
            starts: (!self.goes_on && played <= self.began).then_some(self.at),
            stands: false,
            jumped,
            beat: start,
            each: (beat(after) - start) / BLOCK as f64,
            sample,
            turns: None,
            stretches,
            count,
            rounds: self.rounds,
        }
    }

    /// The first tick that's on or after a sample, going round as the blocks do. Before the start it's the start.
    pub fn tick(&self, played: i64, time: &TimeMap) -> Ticks {
        let tick = self.tick_in_pass(played, time);
        match &self.round {
            // It's past this time round's last tick, so the next one is where it goes back to.
            Some(round) if tick >= round.to => round.from,
            _ => tick,
        }
    }

    /// The same, but past this time round's last tick it's where the round ends.
    fn tick_in_pass(&self, played: i64, time: &TimeMap) -> Ticks {
        let played = played.max(self.began);
        let pass = self.pass(played);
        let (lowest, highest) = pass.ticks;
        let tick = time.first_tick(pass.song(played), self.rate);
        tick.clamp(lowest, highest)
    }

    fn stretch(&self, pass: &Pass, from: i64, until: i64, played: i64, time: &TimeMap) -> Stretch {
        let (lowest, highest) = pass.ticks;
        let tick = |at| (time.first_tick(pass.song(at), self.rate)).clamp(lowest, highest);
        let last = Seconds::of_sample(pass.song(until - 1), self.rate);
        let jumps = self.jumps.filter(|_| from == self.began);
        // The ends of a pass are ticks, not samples. A pass may be a sample short, and its last tick still counts.
        let begins = from == pass.start;
        let first = if begins { lowest } else { tick(from) };
        let end = if until == pass.end {
            highest
        } else {
            tick(until)
        };
        Stretch {
            first: (from - played) as usize,
            end: (until - played) as usize,
            sample: pass.song(from),
            ticks: (first, end),
            last: (time.ticks_at_seconds(last).0).clamp(lowest.0 as f64, highest.0 as f64),
            jumped_from: (pass.back && begins).then_some(highest).or(jumps),
            running: pass.running,
            new: false,
        }
    }

    /// The time through the song that this sample is in.
    fn pass(&self, played: i64) -> Pass {
        let once = Pass {
            start: self.began,
            end: i64::MAX,
            sample: self.first,
            ticks: (self.at, Ticks(i64::MAX)),
            back: false,
            running: self.ran - self.at.0,
        };
        let Some(round) = &self.round else {
            return once;
        };
        let start =
            |times: i64| self.began + (round.until + times as f64 * round.long).round() as i64;
        if played < start(0) {
            return Pass {
                end: start(0),
                ticks: (self.at, round.to),
                ..once
            };
        }
        // How often it had already gone back before this pass. Rounding can put it one out either way.
        let since = (played - self.began) as f64;
        let mut times = ((since - round.until) / round.long).floor() as i64;
        if start(times) > played {
            times -= 1;
        }
        if start(times + 1) <= played {
            times += 1;
        }
        Pass {
            start: start(times),
            end: start(times + 1),
            sample: round.first,
            ticks: (round.from, round.to),
            back: true,
            running: self.ran + round.to.0 - self.at.0 + times * (round.to.0 - round.from.0)
                - round.from.0,
        }
    }
}

/// The course of a song whose plan is changed while it plays.
pub(crate) struct Way {
    now: Course,
    turn: Option<Turn>,
}

/// Where another plan takes over.
#[derive(Clone, Copy)]
struct Turn {
    /// How many samples have been played by then, and the song's tick there.
    at: i64,
    tick: Ticks,
    /// As in [`Turns`].
    since: Ticks,
    /// The course from there on, if its tempo map is another one.
    then: Option<Course>,
}

impl Way {
    pub fn new(course: Course) -> Self {
        Way {
            now: course,
            turn: None,
        }
    }

    /// Another plan takes over once this many samples have been played. It was `asked` for on this one. `tempo` is whether its tempo map is another one.
    pub fn turn(&mut self, at: i64, asked: i64, tempo: bool, time: Both<&TimeMap>) {
        let since = asked.max(self.now.pass(at).start).min(at);
        let then = tempo.then(|| self.now.go_on(at, time.was, time.now));
        self.turn = Some(Turn {
            at,
            // In what goes round, the last samples after its last tick still belong to its end, and not to its start.
            tick: self.now.tick_in_pass(at, time.was),
            since: self.now.tick_in_pass(since, time.was),
            // What goes round can be too short at the new tempo. Then it goes on without going round.
            then: then.map(|then| then.unwrap_or_else(|_| self.now.once(at, time))),
        });
    }

    /// The plan before is heard nowhere any more.
    pub fn over(&mut self) {
        if let Some(then) = self.turn.take().and_then(|turn| turn.then) {
            self.now = then;
        }
    }

    /// The block that starts once this many samples have been played.
    pub fn block(&self, played: i64, time: Both<&TimeMap>) -> Place {
        let Some(turn) = &self.turn else {
            return self.now.block(played, time.now).all_new();
        };
        if turn.at >= played + BLOCK as i64 {
            return self.now.block(played, time.was);
        }
        let then = match &turn.then {
            Some(then) => then.block(played, time.now),
            None => self.now.block(played, time.was),
        };
        if turn.at < played {
            return then.all_new();
        }
        let sample = (turn.at - played) as usize;
        // If the song goes back right there, the other plan is heard from where it goes back to, and nothing came late.
        let back = turn.then.as_ref().filter(|then| then.jumps.is_some());
        let mut place = Place {
            turns: Some(Turns {
                sample,
                tick: back.map_or(turn.tick, |then| then.at),
                since: back.map_or(turn.since, |then| then.at),
            }),
            count: 0,
            jumped: false,
            ..then
        };
        let was = self.now.block(played, time.was);
        for s in was.stretches() {
            if s.first < sample {
                place.add(s.until(sample, turn.tick, &self.now, played, time.was));
            }
        }
        for s in then.stretches() {
            if s.end > sample {
                place.add(Stretch {
                    new: true,
                    ..s.from(sample, turn.tick)
                });
            }
        }
        place.jumped =
            then.starts.is_some() || (place.stretches().iter()).any(|s| s.jumped_from.is_some());
        place
    }

    /// As [`Course::tick`].
    pub fn tick(&self, played: i64, time: Both<&TimeMap>) -> Ticks {
        match &self.turn {
            Some(turn) if played < turn.at => self.now.tick(played, time.was),
            Some(Turn {
                then: Some(then), ..
            }) => then.tick(played, time.now),
            _ => self.now.tick(played, time.now),
        }
    }
}

impl Course {
    /// Going on without going round.
    fn once(&self, played: i64, time: Both<&TimeMap>) -> Course {
        let (at, ran, jumps) = self.next(played, time.was);
        Course {
            at,
            began: played,
            ran,
            goes_on: true,
            first: time.now.seconds(at).nearest_sample(self.rate),
            round: None,
            jumps,
            rounds: self.rounds,
            rate: self.rate,
        }
    }
}

impl Place {
    pub fn all_new(mut self) -> Place {
        self.stretches.iter_mut().for_each(|s| s.new = true);
        self
    }

    fn add(&mut self, stretch: Stretch) {
        if let Some(room) = self.stretches.get_mut(self.count) {
            *room = stretch;
            self.count += 1;
        }
    }
}

impl Stretch {
    /// Its part before this sample of the block, which is where this tick is.
    fn until(
        &self,
        sample: usize,
        tick: Ticks,
        course: &Course,
        played: i64,
        time: &TimeMap,
    ) -> Stretch {
        if self.end <= sample {
            return *self;
        }
        let last = course
            .pass(played + self.first as i64)
            .song(played + sample as i64 - 1);
        let last = time
            .ticks_at_seconds(Seconds::of_sample(last, course.rate))
            .0;
        Stretch {
            end: sample,
            ticks: (self.ticks.0, tick.max(self.ticks.0)),
            last: last.clamp(self.ticks.0.0 as f64, self.ticks.1.0 as f64),
            ..*self
        }
    }

    /// Its part from there on. If it begins right there, it's all of it, with the jump it begins with.
    fn from(&self, sample: usize, tick: Ticks) -> Stretch {
        if self.first >= sample {
            return *self;
        }
        Stretch {
            first: sample,
            sample: self.sample + (sample - self.first) as i64,
            ticks: (tick.min(self.ticks.1), self.ticks.1),
            jumped_from: None,
            ..*self
        }
    }
}
