//! Where in the song a block is. It's always worked out from how many samples have been played, and never added up, so a
//! loop is as exact after ten hours as at the start.
use crate::plan::Clock;
use kit::BLOCK;
use std::ops::{Deref, DerefMut};
use time::{Next, Pass, Seconds, Ticks, TimeMap};

#[cfg(test)]
mod tests;

/// Where to start, and whether to go round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub at: Ticks,
    /// Play from the first to the second again and again. Starting before it plays up to it first. Starting after it
    /// plays on, and never goes round.
    pub round: Option<(Ticks, Ticks)>,
}

impl Start {
    pub fn at(at: Ticks) -> Self {
        Start { at, round: None }
    }
}

/// Turns how many samples have been played into where the song is, for a block at a time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Course {
    of: time::Course,
    /// It took over from another one while the song went on, so nothing starts here.
    goes_on: bool,
    /// How the running ticks before it went round.
    rounds: Option<Rounds>,
    /// The first running tick of which `rounds` can tell where in the song it was. It has another way of going round since.
    known: Ticks,
}

/// Which running ticks were played in which time round. It stays the same when another tempo takes over, and when the song
/// goes on without going round.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rounds {
    /// The tick it goes back to, and how many it goes back by.
    from: i64,
    long: i64,
    /// What was added to a tick to get the running one, before it first went back.
    running: i64,
}

/// A tick of the song, and what to add to it to get the running one. The song can be on a tick many times, and each time the
/// running one is another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Spot {
    pub song: Ticks,
    pub running: i64,
}

impl Clock {
    /// How much more it counts than the song's tick, where that's what to add to get the running one.
    pub(crate) fn more(self, running: i64) -> i64 {
        match self {
            Clock::Song => 0,
            Clock::Running => running,
        }
    }

    /// Where this is, as the clock counts.
    pub(crate) fn count(self, at: Spot) -> Ticks {
        Ticks(at.song.0 + self.more(at.running))
    }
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
    /// What to add to a tick of the song to get the running one, also while the song stands still. By the same rule too.
    pub running: i64,
    /// Another plan takes over somewhere in this block.
    pub turns: Option<Turns>,
    /// The song stops on this sample of the block, and stands still from the next block on.
    pub stops: Option<usize>,
    stretches: [Stretch; 3],
    count: usize,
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
    pub tick: Spot,
    /// The plan was meant for this tick, and came late if it's before `tick`. It's never from before a jump.
    pub since: Ticks,
    /// The same as a running tick, and that can be from before a jump.
    pub running_since: Ticks,
    /// Everything before this tick was played by the plan before. It's before `tick` if a new tempo that came late has put
    /// the song forward.
    pub heard: Ticks,
    /// The song's tick there by the course before. It's another one if the song goes somewhere else. Right where the song goes
    /// back it's the end of what was played until then, and not the start of what comes next.
    pub until: Spot,
    /// The song has gone to a place that it doesn't get to by itself. What sounds is let go, and rings out whatever plan
    /// comes: from there on nobody can tell which note it was.
    pub elsewhere: bool,
}

/// A moment that's still to come when the plan for it is taken. So what slides or fades can be over by then.
#[derive(Clone, Copy)]
pub(crate) struct Coming<'a> {
    /// The sample it's on, and how many have been played.
    pub at: i64,
    pub played: i64,
    /// The song's tick from there on.
    pub tick: Spot,
    /// As [`Way::skips`].
    pub skips: bool,
    /// How many samples late each of the places runs.
    pub late: &'a [usize],
}

impl Coming<'_> {
    /// The sample it's on for what runs in this place. Nothing, if it's in the next block already.
    pub fn at(&self, place: usize) -> Option<i64> {
        let at = self.at + self.late[place] as i64;
        (at >= self.played + BLOCK as i64).then_some(at)
    }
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
    /// The song's sample at `first`, and how much further it is than that.
    sample: i64,
    part: f64,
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
    rounds: Option<Rounds>,
    /// As in [`Course`].
    pub known: Ticks,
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
        running: 0,
        turns: None,
        stops: None,
        stretches: [Stretch {
            first: 0,
            end: 0,
            sample: 0,
            part: 0.0,
            ticks: (Ticks(0), Ticks(0)),
            last: 0.0,
            jumped_from: None,
            running: 0,
            new: false,
            rounds: None,
            known: Ticks(0),
        }; 3],
        count: 0,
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
            stops: None,
            count: 0,
            ..*self
        }
    }
}

impl Stretch {
    pub fn spot(&self, tick: Ticks) -> Spot {
        Spot {
            song: tick,
            running: self.running,
        }
    }

    /// Which sample of the block a tick in this stretch is heard on.
    pub fn sample_of(&self, tick: Ticks, time: &TimeMap, rate: f64) -> usize {
        self.sample_at(time.seconds(tick), rate)
    }

    /// The same for a tick whose time is known already.
    pub fn sample_at(&self, time: Seconds, rate: f64) -> usize {
        // A time round that's a sample short plays its last tick on its last sample.
        let at = self.first as i64 + TimeMap::sample_at(time, rate, self.part) - self.sample;
        at.clamp(self.first as i64, self.end as i64 - 1) as usize
    }

    /// The same for a tick after this stretch, if the song goes on to it. It's counted from the start of the block too.
    pub fn sample_past(&self, tick: Ticks, time: &TimeMap, rate: f64) -> i64 {
        self.first as i64 + time.sample_of(tick, rate, self.part) - self.sample
    }

    /// What to take from a running tick to get the song's tick in the time round that this one was played in. It can be an
    /// earlier time round than this stretch is in.
    pub fn running_at(&self, played: Ticks) -> i64 {
        let Some(rounds) = &self.rounds else {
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

impl Course {
    pub fn new(start: Start, time: &TimeMap, rate: f64) -> Result<Course, String> {
        let of = time::Course::begin(start.at, start.round, (0, Ticks(0)), time, rate);
        if let Some((from, to)) = start.round
            && start.at < to
            && of.goes_round().is_none()
        {
            return Err(format!(
                "Playing round from tick {} to {} is too short. It has to last {} ms or more.",
                from.0,
                to.0,
                time::SHORTEST_ROUND.0 * 1000.0
            ));
        }
        Ok(Course {
            of,
            goes_on: false,
            rounds: Rounds::of(&of),
            known: Ticks(i64::MIN),
        })
    }

    /// The block that starts once this many samples have been played. Below 0 it's before the start.
    pub fn block(&self, played: i64, time: &TimeMap) -> Place {
        let end = played + BLOCK as i64;
        let began = self.of.began();
        let mut stretches = [Stretch::default(); 3];
        let starts = !self.goes_on && (played..end).contains(&began);
        let (mut count, mut jumped) = (0, starts);
        let mut from = played.max(began);
        let mut pass = self.of.pass(from);
        // Two are enough: going round takes longer than a block.
        while from < end && count < 2 {
            if count > 0 {
                pass = self.of.pass(from);
            }
            let until = pass.ends.min(end);
            stretches[count] = self.stretch(&pass, from, until, played, time);
            jumped |= stretches[count].jumped_from.is_some();
            count += 1;
            from = until;
        }
        // Counted back from the end of the block, so it's right from the last jump on.
        let after = pass.song_at(end);
        let beat = |sample| self.ticks_at(&pass, sample, time) / time::TICKS_PER_QUARTER as f64;
        let sample = after - BLOCK as i64;
        let start = beat(sample);
        Place {
            starts: (!self.goes_on && played <= began).then_some(pass.ticks.0),
            stands: false,
            jumped,
            beat: start,
            each: (beat(after) - start) / BLOCK as f64,
            sample,
            running: pass.running,
            turns: None,
            stops: None,
            stretches,
            count,
        }
    }

    /// The song's place on one of its samples, usually between two ticks.
    fn ticks_at(&self, pass: &Pass, sample: i64, time: &TimeMap) -> f64 {
        let seconds = Seconds((sample as f64 + pass.part) / self.of.rate());
        time.ticks_at_seconds(seconds).0
    }

    /// The first tick that's on or after a sample, going round as the blocks do. Before the start it's the start.
    pub fn next(&self, played: i64, time: &TimeMap) -> Next {
        let next = self.of.next(played, time);
        match self.of.goes_round() {
            // It's past this time round's last tick, so the next one is where it goes back to.
            Some((from, to)) if next.tick >= to => Next { tick: from, ..next },
            _ => next,
        }
    }

    /// The same, but past this time round's last tick it's where the round ends.
    fn tick_in_pass(&self, played: i64, time: &TimeMap) -> Ticks {
        let played = played.max(self.of.began());
        self.of.tick_in(&self.of.pass(played), played, time)
    }

    /// Where what's played before this sample ends, if `tick` is the next one there.
    fn end_before(&self, played: i64, tick: Spot) -> Spot {
        let pass = self.of.pass(played.max(self.of.began()));
        let (lowest, highest) = pass.ticks;
        if pass.number == 0 || tick.song != lowest {
            return tick;
        }
        Spot {
            song: highest,
            running: lowest.0 + pass.running - highest.0,
        }
    }

    fn stretch(&self, pass: &Pass, from: i64, until: i64, played: i64, time: &TimeMap) -> Stretch {
        let (lowest, highest) = pass.ticks;
        // The ends of a pass are ticks, not samples. A pass may be a sample short, and its last tick still counts.
        let tick = |at| self.of.tick_in(pass, at, time);
        let last = self.ticks_at(pass, pass.song_at(until - 1), time);
        let back = pass.number > 0 && from == pass.begins;
        Stretch {
            first: (from - played) as usize,
            end: (until - played) as usize,
            sample: pass.song_at(from),
            part: pass.part,
            ticks: (tick(from), tick(until)),
            last: last.clamp(lowest.0 as f64, highest.0 as f64),
            jumped_from: back.then_some(highest),
            running: pass.running,
            new: false,
            rounds: self.rounds,
            known: self.known,
        }
    }
}

impl Rounds {
    fn of(course: &time::Course) -> Option<Rounds> {
        let (from, to) = course.goes_round()?;
        Some(Rounds {
            from: from.0,
            long: to.0 - from.0,
            running: course.pass(course.began() - 1).running,
        })
    }
}

/// How the song goes on: by which map, and from where. It's a thing of its own. A plan can bring one along.
pub(crate) struct Timing {
    /// Afterwards it's the map that isn't needed any more.
    pub map: Option<TimeMap>,
    /// The map has other tempos than the one before.
    pub tempo: bool,
    /// Where the song is, from whoever says when things land. Without one it goes on from where it is.
    pub course: Option<time::Course>,
    /// The running tick from which the plan has something new, if that can be before the moment it's asked for.
    pub since: Option<Ticks>,
    /// The song has stopped, and begins again where the course does. That's said and not worked out: right where it stopped, the
    /// course would look like the one before.
    pub begins: bool,
}

impl Timing {
    /// The song was stopped before it could begin again.
    pub fn never_begins(&mut self) {
        if std::mem::take(&mut self.begins) {
            self.course = None;
        }
    }
}

/// The course of a song whose tempo can change while it plays, and the map it goes by.
pub(crate) struct Way {
    now: Course,
    map: TimeMap,
    /// The running tick from which the song has gone on to `now` without going back.
    unbroken: Ticks,
    turn: Option<Turn>,
    /// How many samples have been played when the song stops.
    stops: i64,
}

/// Where another plan takes over.
struct Turn {
    /// How many samples have been played by then, and the song's tick there, by the course before.
    at: i64,
    tick: Spot,
    /// What was played by the course before ends here. That's earlier than `at` if the song stood still.
    over: i64,
    /// The song stopped here, and begins again at `at`.
    stopped: Option<i64>,
    /// The map until then.
    was: TimeMap,
    /// The course from there on, if it's another one.
    then: Option<Course>,
    /// The song isn't in the time round any more that it was in, and that ended here.
    jumps: Option<Ticks>,
    /// As in [`Turns`].
    elsewhere: bool,
    begins: Spot,
    since: Ticks,
    running_since: Ticks,
    heard: Ticks,
}

impl Way {
    pub fn new(course: Course, map: TimeMap) -> Self {
        Way {
            unbroken: course.of.next(course.of.began(), &map).running,
            now: course,
            map,
            turn: None,
            stops: i64::MAX,
        }
    }

    /// The song stops once this many samples have been played, if it doesn't sooner. If it's about to begin again, it stops
    /// there at the earliest, so that nothing of it is heard.
    pub fn stop(&mut self, at: i64) {
        let turn = self.turn.as_ref().filter(|turn| turn.stopped.is_some());
        let first = turn.map_or(i64::MIN, |turn| turn.at);
        self.stops = self.stops.min(at).max(first);
    }

    /// The first sample on which it can begin again. No block has both the stop and that in it, however late it runs.
    pub fn may_begin(&self) -> i64 {
        match self.stops {
            i64::MAX => i64::MIN,
            stops => stops + BLOCK as i64,
        }
    }

    /// The maps of before the moment and from there on.
    pub fn times(&self) -> Both<&TimeMap> {
        Both {
            was: self.turn.as_ref().map_or(&self.map, |turn| &turn.was),
            now: &self.map,
        }
    }

    /// Another plan takes over once this many samples have been played. It was `asked` for on this one, and what began before
    /// `oldest` isn't played any more. Says whether the song gets to what's ahead at another time than before.
    pub fn turn(&mut self, at: i64, asked: i64, oldest: i64, timing: &mut Timing) -> bool {
        let Some(map) = timing.map.take() else {
            return false;
        };
        let was = std::mem::replace(&mut self.map, map);
        let map = &self.map;
        let own = &self.now.of;
        let begins_again = timing.begins;
        // Where it stands still nothing is played, also if only the tempo changes there.
        let over = at.min(self.stops);
        let next = own.next(over, &was);
        let heard = next.running;
        // Where the song is by the course that's given. If that's where it is already, nothing changes.
        let given = timing.course.take();
        let given =
            given.filter(|given| begins_again || timing.tempo || !given.agrees(own, at, map));
        let of = match &given {
            // If it comes late, the song is where it would have been.
            Some(given) if begins_again => Some(*given),
            Some(given) => Some(given.taken_at(at, heard, map)),
            None => timing.tempo.then(|| own.go_on(over, &was, map)),
        };
        let follows = of.as_ref().unwrap_or(own);
        let pass = follows.pass(at);
        let begins = follows.tick_in(&pass, at, map);
        // A course that begins here is still in the time round that the song was in.
        let begins_on = Ticks(begins.0 + pass.running);
        let mut before = own.pass_of(begins_on);
        if before.running != pass.running {
            // After its last tick only the way back is left, and that's still to come.
            before = own.pass_of(Ticks(begins_on.0 - 1));
        }
        // It isn't in any time round that the course before gets to.
        let elsewhere = begins_again || before.running != pass.running;
        let first = if pass.number > 0 || elsewhere {
            Ticks(pass.ticks.0.0 + pass.running)
        } else if before.number > 0 {
            Ticks(before.ticks.0.0 + before.running)
        } else {
            self.unbroken
        };
        self.unbroken = first;
        // What has begun since then, and what the song would leave out because it's put forward.
        let on = |played| match &given {
            Some(given) if played >= given.began() => given.running_tick(played, map),
            _ => own.running_tick_back(played, &was),
        };
        let new = timing.since.map_or(on(asked), |since| since.min(on(asked)));
        let running_since = new.min(heard).max(on(oldest));
        let since = running_since.max(first);
        // How much more has been played than the song's place says. It's another number in every time round.
        let more = |next: Next| next.running.0 - next.tick.0;
        let in_song = |running: Ticks| Ticks(running.0 - pass.running);
        let same = of.is_none_or(|of| of.round() == own.round()) && !elsewhere;
        self.turn = Some(Turn {
            at,
            tick: Spot {
                song: self.now.tick_in_pass(over, &was),
                running: own.pass(over.max(own.began())).running,
            },
            over,
            stopped: begins_again.then_some(self.stops),
            jumps: (begins_again || more(follows.next(at, map)) != more(next)).then_some(next.tick),
            elsewhere,
            begins: Spot {
                song: begins,
                running: pass.running,
            },
            since: in_song(since).min(begins),
            running_since,
            heard: in_song(heard),
            then: of.map(|of| Course {
                of,
                goes_on: true,
                rounds: match same {
                    true => self.now.rounds,
                    false => Rounds::of(&of),
                },
                known: if same { self.now.known } else { first },
            }),
            was,
        });
        if begins_again {
            self.stops = i64::MAX;
        }
        self.turn.as_ref().is_some_and(|turn| turn.then.is_some())
    }

    /// The song's tick from which the next plan counts, if one is about to.
    pub fn begins(&self) -> Option<Spot> {
        self.turn.as_ref().map(|turn| turn.begins)
    }

    /// Where the plan takes over, the song leaves something out or isn't in the time round any more that it was in. Nobody could
    /// see that coming.
    pub fn skips(&self) -> bool {
        (self.turn.as_ref())
            .is_some_and(|turn| turn.heard != turn.begins.song || turn.jumps.is_some())
    }

    /// The plan before is heard nowhere any more. It gives back the map of that.
    pub fn over(&mut self) -> Option<TimeMap> {
        let turn = self.turn.take()?;
        if let Some(then) = turn.then {
            self.now = then;
        }
        Some(turn.was)
    }

    /// The block that starts once this many samples have been played, if the song doesn't stop.
    fn block(&self, played: i64) -> Place {
        let Some(turn) = &self.turn else {
            return self.now.block(played, &self.map).all_new();
        };
        if turn.at >= played + BLOCK as i64 {
            return self.now.block(played, &turn.was);
        }
        let then = turn.then.as_ref().unwrap_or(&self.now);
        let then = then.block(played, &self.map);
        if turn.at < played {
            return then.all_new();
        }
        let sample = (turn.at - played) as usize;
        let mut place = Place {
            turns: Some(Turns {
                sample,
                tick: turn.begins,
                since: turn.since,
                running_since: turn.running_since,
                heard: turn.heard,
                until: self.now.end_before(turn.over, turn.tick),
                elsewhere: turn.elsewhere,
            }),
            count: 0,
            jumped: false,
            ..then
        };
        let was = self.now.block(played, &turn.was);
        // While it stands still there's nothing before the moment.
        let stood = turn.stopped.is_some_and(|stopped| stopped <= played);
        for s in was.stretches() {
            if s.first < sample && !stood {
                place.add(s.until(sample, turn.tick.song, &self.now, played, &turn.was));
            }
        }
        let mut jumps = turn.jumps;
        for s in then.stretches() {
            if s.end > sample {
                let s = s.from(sample, turn.begins.song);
                place.add(Stretch {
                    new: true,
                    jumped_from: s.jumped_from.or(jumps.take()),
                    ..s
                });
            }
        }
        place.jumped =
            then.starts.is_some() || (place.stretches().iter()).any(|s| s.jumped_from.is_some());
        place
    }

    /// The same with nothing from where the song stops on. Nothing at all, if that's before the block or it hasn't begun again.
    pub fn block_until(&self, played: i64) -> Option<Place> {
        let stops = match &self.turn {
            Some(turn) if turn.at >= played + BLOCK as i64 => self.stops_before(turn),
            _ => self.stops,
        };
        if played >= stops {
            return None;
        }
        let whole = self.block(played);
        if stops >= played + BLOCK as i64 {
            return Some(whole);
        }
        let sample = (stops - played) as usize;
        let (course, map) = match &self.turn {
            Some(turn) if stops <= turn.at => (&self.now, &turn.was),
            Some(turn) => (turn.then.as_ref().unwrap_or(&self.now), &self.map),
            None => (&self.now, &self.map),
        };
        let tick = course.tick_in_pass(stops, map);
        let mut place = Place {
            stops: Some(sample),
            count: 0,
            ..whole
        };
        for s in whole.stretches().iter().filter(|s| s.first < sample) {
            place.add(s.until(sample, tick, course, played, map));
        }
        place.jumped =
            whole.starts.is_some() || (place.stretches().iter()).any(|s| s.jumped_from.is_some());
        Some(place)
    }

    /// As [`Course::next`]. Where the song stands still, that's where it stopped.
    pub fn next(&self, played: i64) -> Next {
        let stopped = played.min(self.stops);
        match &self.turn {
            Some(turn) if played < turn.at => self
                .now
                .next(played.min(self.stops_before(turn)), &turn.was),
            Some(Turn {
                then: Some(then), ..
            }) => then.next(stopped, &self.map),
            _ => self.now.next(stopped, &self.map),
        }
    }

    /// When the course before this turn stops.
    fn stops_before(&self, turn: &Turn) -> i64 {
        self.stops.min(turn.stopped.unwrap_or(i64::MAX))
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
        let pass = course.of.pass(played + self.first as i64);
        let last = course.ticks_at(&pass, pass.song_at(played + sample as i64 - 1), time);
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
