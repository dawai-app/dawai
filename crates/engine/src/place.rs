//! Where in the song a block is. It's always worked out from how many samples have been played, and never added up, so a
//! loop is as exact after ten hours as at the start.
use crate::plan::Clock;
use kit::BLOCK;
use std::collections::VecDeque;
use time::{Next, Pass, Seconds, Tempos, Ticks, TimeMap};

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

/// The most stretches a block can have: it can have a jump, another plan and a move of the tempo in it, one of each.
const STRETCHES: usize = 4;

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
    stretches: [Stretch; STRETCHES],
    count: usize,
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

/// What turns ticks into samples, for every stretch of a block: the maps of the plan that played before and of the one that
/// plays now, and the courses with a moved tempo.
#[derive(Clone, Copy)]
pub(crate) struct Times<'a> {
    was: &'a TimeMap,
    now: &'a TimeMap,
    legs: Option<&'a VecDeque<Leg>>,
}

impl<'a> Times<'a> {
    /// With one plan alone, and no moved tempo.
    #[cfg(test)]
    pub fn by(map: &'a TimeMap) -> Self {
        Times {
            was: map,
            now: map,
            legs: None,
        }
    }

    pub fn of(&self, s: &Stretch) -> Tempos<'a> {
        let map = if s.new { self.now } else { self.was };
        let Some(legs) = self.legs.filter(|_| s.is_moved) else {
            return Tempos::Song(map);
        };
        let first = legs.front().map_or(0, |leg| leg.number);
        match legs.get(s.leg.wrapping_sub(first) as usize) {
            Some(leg) => leg.course.of.tempos(s.running, map),
            None => Tempos::Song(map),
        }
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
    /// Which course it goes by, and whether that has a tempo of its own.
    leg: u64,
    is_moved: bool,
    /// The tempo is moved right where it begins, so the ticks that follow are on other samples than before.
    pub other_tempo: bool,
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
            leg: 0,
            is_moved: false,
            other_tempo: false,
        }; STRETCHES],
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

impl Place {
    /// If the song stands still, it does so at this tick: somebody went there. Nothing is played by it, and the running clock
    /// stays where it is.
    pub fn stand_at(&mut self, tick: Ticks) {
        if self.stands {
            let ticks = |beat: f64| (beat * time::TICKS_PER_QUARTER as f64).round() as i64;
            self.running += ticks(self.beat) - tick.0;
            self.beat = tick.0 as f64 / time::TICKS_PER_QUARTER as f64;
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
    pub fn sample_of(&self, tick: Ticks, time: Tempos, rate: f64) -> usize {
        self.sample_at(time.seconds(tick), rate)
    }

    /// The same for a tick whose time is known already.
    pub fn sample_at(&self, time: Seconds, rate: f64) -> usize {
        // A time round that's a sample short plays its last tick on its last sample.
        let at = self.first as i64 + TimeMap::sample_at(time, rate, self.part) - self.sample;
        at.clamp(self.first as i64, self.end as i64 - 1) as usize
    }

    /// The same for a tick after this stretch, if the song goes on to it. It's counted from the start of the block too.
    pub fn sample_past(&self, tick: Ticks, time: Tempos, rate: f64) -> i64 {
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
        let mut stretches = [Stretch::default(); STRETCHES];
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
        // Where a moved tempo begins its count starts anew, and noise would come again each time.
        let sample = if self.of.is_moved() { played } else { sample };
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
        let tempos = self.of.tempos(pass.running, time);
        tempos.ticks_at_seconds(seconds).0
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
            leg: 0,
            is_moved: self.of.is_moved(),
            other_tempo: false,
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
    /// The song stands still, and from now on at this tick.
    pub stands_at: Option<Ticks>,
}

impl Timing {
    /// The song was stopped before it could begin again.
    pub fn never_begins(&mut self) {
        if std::mem::take(&mut self.begins) {
            self.course = None;
        }
    }
}

/// The song's place before and after something. If it isn't in the time round any more that it was in, this is where that ended.
fn jumps((was, now): (Next, Next)) -> Option<Ticks> {
    // How much more has been played than the song's place says. It's another number in every time round.
    let more = |next: Next| next.running.0 - next.tick.0;
    (more(now) != more(was)).then_some(was.tick)
}

/// The course of a song whose tempo can change while it plays, and the map it goes by.
pub(crate) struct Way {
    /// In order, and there's always one. Each counts until the next one begins, and it's kept until the latest node has got
    /// there, and for a little longer.
    legs: VecDeque<Leg>,
    map: TimeMap,
    /// The running tick from which the song has gone on to the last of `legs` without going back.
    unbroken: Ticks,
    turn: Option<Turn>,
    /// How many samples have been played when the song stops.
    stops: i64,
}

/// How many courses there's room for, and how many of those are kept free of moves of the tempo, so that a plan always finds
/// one.
const LEGS: usize = 64 + FOR_PLANS;
const FOR_PLANS: usize = 16;
/// How many are kept in any case.
const KEPT: usize = 32;

/// One course, and from which sample on it counts.
#[derive(Clone, Copy)]
pub(crate) struct Leg {
    /// Each has one more than the one before.
    number: u64,
    from: i64,
    course: Course,
    /// The tempo was moved here.
    moved: Option<MovedHere>,
}

/// Where the tempo is moved, apart from any plan.
#[derive(Clone, Copy)]
struct MovedHere {
    /// The song's tick there by the course before.
    until: Ticks,
    /// The first tick that's played from here on. That's before the song's place if the move came late and put it forward.
    begins: Ticks,
    /// As in [`Turn`].
    jumps: Option<Ticks>,
    /// It came late, so it can leave something out.
    is_late: bool,
}

/// How the song goes on from one course to another.
struct Goes {
    /// The time round it's in by the new one, and the first tick of that.
    pass: Pass,
    begins: Ticks,
    /// It isn't in any time round that the course before gets to.
    elsewhere: bool,
    /// The running tick from which it has gone on without going back.
    first: Ticks,
}

impl Goes {
    /// `again`: the song stood still, and begins again here. `unbroken` is as in [`Way`], by the course before.
    fn on(
        (own, follows): (&time::Course, &time::Course),
        at: i64,
        map: &TimeMap,
        again: bool,
        unbroken: Ticks,
    ) -> Goes {
        let pass = follows.pass(at);
        let begins = follows.tick_in(&pass, at, map);
        // A course that begins here is still in the time round that the song was in.
        let begins_on = Ticks(begins.0 + pass.running);
        let mut before = own.pass_of(begins_on);
        if before.running != pass.running {
            // After its last tick only the way back is left, and that's still to come.
            before = own.pass_of(Ticks(begins_on.0 - 1));
        }
        let elsewhere = again || before.running != pass.running;
        let first = if pass.number > 0 || elsewhere {
            Ticks(pass.ticks.0.0 + pass.running)
        } else if before.number > 0 {
            Ticks(before.ticks.0.0 + before.running)
        } else {
            unbroken
        };
        Goes {
            pass,
            begins,
            elsewhere,
            first,
        }
    }
}

/// Where another plan takes over.
struct Turn {
    /// How many samples have been played by then, and the song's tick there, by the course before.
    at: i64,
    tick: Spot,
    /// The song stopped here, and begins again at `at`.
    stopped: Option<i64>,
    /// The map until then.
    was: TimeMap,
    /// The song isn't in the time round any more that it was in, and that ended here.
    jumps: Option<Ticks>,
    /// As in [`Turns`].
    elsewhere: bool,
    begins: Spot,
    /// As in [`Turns`].
    until: Spot,
    since: Ticks,
    running_since: Ticks,
    heard: Ticks,
}

impl Way {
    pub fn new(course: Course, map: TimeMap) -> Self {
        let mut legs = VecDeque::with_capacity(LEGS);
        legs.push_back(Leg {
            number: 0,
            from: i64::MIN,
            course,
            moved: None,
        });
        Way {
            legs,
            unbroken: course.of.next(course.of.began(), &map).running,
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

    /// The first sample from this one on that another plan can take over on. The tempo has been moved for the samples before that,
    /// and what a late move leaves out begins on a sample of its own.
    pub fn may_turn(&self, at: i64) -> i64 {
        match self
            .legs
            .iter()
            .rev()
            .find_map(|leg| Some((leg.from, leg.moved?)))
        {
            Some((from, moved)) if from > at || from == at && moved.is_late => from + 1,
            _ => at,
        }
    }

    /// The maps of before the moment and from there on, and every course.
    pub fn times(&self) -> Times<'_> {
        Times {
            was: self.turn.as_ref().map_or(&self.map, |turn| &turn.was),
            now: &self.map,
            legs: Some(&self.legs),
        }
    }

    /// The course that counts from this sample on.
    fn leg(&self, sample: i64) -> &Leg {
        let after = self.legs.partition_point(|leg| leg.from <= sample);
        &self.legs[after.max(1) - 1]
    }

    /// The course that counts right before this sample.
    fn leg_before(&self, sample: i64) -> &Leg {
        self.leg(sample.saturating_sub(1))
    }

    /// The course that counted on the sample `then`, if only the tempo was moved between that and `now`. If a plan has brought
    /// another one meanwhile, it's that: the map from before it may be gone.
    fn leg_back(&self, now: i64, then: i64) -> &Leg {
        let after = self.legs.partition_point(|leg| leg.from <= now).max(1);
        let mut back = self.legs.range(..after).rev();
        let is_it = |leg: &&Leg| leg.from <= then || leg.moved.is_none();
        back.find(is_it).unwrap_or(&self.legs[0])
    }

    /// From which sample on the course after this one counts.
    fn next_from(&self, leg: &Leg) -> Option<i64> {
        let first = self.legs.front().map_or(0, |leg| leg.number);
        let next = self.legs.get((leg.number + 1 - first) as usize);
        next.map(|next| next.from)
    }

    /// The map that counts from this sample on.
    fn map(&self, sample: i64) -> &TimeMap {
        match &self.turn {
            Some(turn) if sample < turn.at => &turn.was,
            _ => &self.map,
        }
    }

    /// The song goes by this course from a sample on, in the place of any that would have begun there or later.
    fn goes(&mut self, from: i64, course: Course, moved: Option<MovedHere>) {
        while self.legs.back().is_some_and(|leg| leg.from >= from) {
            self.legs.pop_back();
        }
        if self.legs.len() == LEGS {
            // It never gets here: moves leave room, and a plan is only taken once the one before is over everywhere.
            self.legs.pop_front();
        }
        let number = self.legs.back().map_or(0, |leg| leg.number + 1);
        self.legs.push_back(Leg {
            number,
            from,
            course,
            moved,
        });
    }

    /// Whether there's room for another move of the tempo. A course is only let go once the latest node has passed it, so with
    /// one that runs very late a move can have to wait.
    pub fn has_room(&self) -> bool {
        self.legs.len() < LEGS - FOR_PLANS
    }

    /// Nothing that plays now asks any more for what was played before this sample. Some are kept even so: with the next plan
    /// a node can run later than any does now.
    pub fn forget(&mut self, before: i64) {
        while self.legs.len() > KEPT && self.legs.get(1).is_some_and(|leg| leg.from <= before) {
            self.legs.pop_front();
        }
    }

    /// The tempo is moved: the song follows this course from its first sample on, or from `played` on if it comes late. It's in
    /// the same place there, and goes on by another tempo. Says from which sample, if anything is different.
    ///
    /// If it's late and puts the song forward, what's left out begins at once, also where the song goes back meanwhile. If the
    /// song would have to go back in time, it waits. So no tick is left out or played twice.
    pub fn follow(&mut self, given: &time::Course, played: i64) -> Option<i64> {
        let mut at = given.began();
        // The sample before it is still to come, for what's left of a time round that's over by now. A move that comes in time can
        // leave something out too, if those before it had to wait for a plan.
        if at <= played && played > 0 {
            at = played + 1;
        }
        // It was asked for after the plan, so it doesn't come before that.
        if let Some(turn) = self.turn.as_ref().filter(|turn| turn.at >= at) {
            at = turn.at + 1;
        }
        // A block has room for one of them.
        if let Some(last) = self.legs.iter().rfind(|leg| leg.moved.is_some())
            && at > last.from
        {
            at = at.max(last.from + BLOCK as i64);
        }
        if at >= self.stops {
            return None; // it stands still, and begins again by a course that a plan brings
        }
        let (map, leg) = (self.map(at), *self.leg(at));
        let own = &leg.course;
        if given.agrees(&own.of, at, map) {
            return None;
        }
        let next = own.of.next(at, map);
        let of = given.taken_at(at, next.running, map);
        let there = Goes::on((&own.of, &of), at, map, false, self.unbroken);
        let is_same = of.round() == own.of.round() && !there.elsewhere;
        // The song itself starts here.
        let is_start = !own.goes_on && at <= own.of.began();
        let jumps = jumps((next, of.next(at, map)));
        // What it leaves out in this time round begins with it, and what it leaves out in the one before comes right before it.
        // The course itself can have begun further on than that.
        let heard = Ticks(next.running.0 - there.pass.running);
        // Also right on the sample where it goes back.
        let goes_back = there.pass.running != next.running.0 - next.tick.0;
        let first = match of.goes_round() {
            _ if !goes_back => heard,
            Some((from, _)) => heard.max(from),
            None => heard.max(there.pass.ticks.0),
        };
        let moved = MovedHere {
            until: if goes_back && own.of.goes_round().is_some() {
                own.of.pass(at).ticks.1
            } else {
                own.tick_in_pass(at, map)
            },
            begins: first.min(there.begins),
            is_late: given.began() < at,
            jumps,
        };
        let course = Course {
            of,
            goes_on: !is_start,
            rounds: match is_same {
                true => own.rounds,
                false => Rounds::of(&of),
            },
            known: if is_same { own.known } else { there.first },
        };
        self.unbroken = there.first;
        if is_start {
            self.goes(i64::MIN, course, None);
        } else {
            // One that would have begun right here was never heard, but where the song was before that still counts.
            let moved = if leg.from == at {
                leg.moved
            } else {
                Some(moved)
            };
            self.goes(at, course, moved);
        }
        Some(at)
    }

    /// Another plan takes over once this many samples have been played. It was `asked` for on this one, and what began before
    /// `oldest` isn't played any more. Says whether the song gets to what's ahead at another time than before.
    pub fn turn(&mut self, at: i64, asked: i64, oldest: i64, timing: &mut Timing) -> bool {
        let Some(map) = timing.map.take() else {
            return false;
        };
        let was = std::mem::replace(&mut self.map, map);
        let map = &self.map;
        let begins_again = timing.begins;
        // Where it stands still nothing is played, also if only the tempo changes there.
        let over = at.min(self.stops);
        let before = self.leg(over).course;
        let own = &before.of;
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
            // A moved tempo goes on, whatever the song's is.
            None => (timing.tempo && !own.is_moved()).then(|| own.go_on(over, &was, map)),
        };
        let follows = of.as_ref().unwrap_or(own);
        // By the same course it's still where it stands, however long ago it stopped.
        let there = if of.is_none() { over } else { at };
        let Goes {
            pass,
            begins,
            elsewhere,
            first,
        } = Goes::on((own, follows), there, map, begins_again, self.unbroken);
        self.unbroken = first;
        // What has begun since then, and what the song would leave out because it's put forward.
        let on = |played| match &given {
            Some(given) if played >= given.began() => given.running_tick(played, map),
            _ => (self.leg_back(over, played).course.of).running_tick_back(played, &was),
        };
        let new = timing.since.map_or(on(asked), |since| since.min(on(asked)));
        let running_since = new.min(heard).max(on(oldest));
        let since = running_since.max(first);
        let in_song = |running: Ticks| Ticks(running.0 - pass.running);
        let same = of.is_none_or(|of| of.round() == own.round()) && !elsewhere;
        let tick = Spot {
            song: before.tick_in_pass(over, &was),
            running: own.pass(over.max(own.began())).running,
        };
        let until = self.leg_before(over).course.end_before(over, tick);
        let jumps = match begins_again {
            true => Some(next.tick),
            false => jumps((next, follows.next(there, map))),
        };
        let then = of.map(|of| Course {
            of,
            goes_on: true,
            rounds: match same {
                true => before.rounds,
                false => Rounds::of(&of),
            },
            known: if same { before.known } else { first },
        });
        self.turn = Some(Turn {
            at,
            tick,
            until,
            stopped: begins_again.then_some(self.stops),
            jumps,
            elsewhere,
            begins: Spot {
                song: begins,
                running: pass.running,
            },
            since: in_song(since).min(begins),
            running_since,
            heard: in_song(heard),
            was,
        });
        if let Some(then) = then {
            self.goes(at, then, None);
        }
        if begins_again {
            self.stops = i64::MAX;
        }
        then.is_some()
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
        Some(self.turn.take()?.was)
    }

    /// The block by one course, with the plan that counts from `sample` on.
    fn by(&self, leg: &Leg, sample: i64, played: i64) -> Place {
        let mut place = leg.course.block(played, self.map(sample));
        let new = self.turn.as_ref().is_none_or(|turn| turn.at <= sample);
        for s in &mut place.stretches[..place.count] {
            (s.leg, s.new) = (leg.number, new);
        }
        place
    }

    /// The block that starts once this many samples have been played, if the song doesn't stop.
    fn block(&self, played: i64) -> Place {
        let end = played + BLOCK as i64;
        let is_in = |at: i64| (played..end).contains(&at);
        let turn = self.turn.as_ref().filter(|turn| is_in(turn.at));
        let last = self.leg(end - 1);
        let then = self.by(last, end - 1, played);
        if turn.is_none() && !is_in(last.from) {
            return then;
        }
        // The song starts by the course that counts first, or by the plan's. The tempo can be moved right after that.
        let first = turn.map_or(played, |turn| turn.at);
        let starts = self.by(self.leg(first), first, played).starts;
        let mut place = Place {
            starts,
            turns: turn.map(|turn| Turns {
                sample: (turn.at - played) as usize,
                tick: turn.begins,
                since: turn.since,
                running_since: turn.running_since,
                heard: turn.heard,
                until: turn.until,
                elsewhere: turn.elsewhere,
            }),
            count: 0,
            jumped: false,
            ..then
        };
        let mut from = match turn {
            // While it stands still there's nothing before the moment.
            Some(turn) if turn.stopped.is_some_and(|stopped| stopped <= played) => turn.at,
            _ => played,
        };
        while from < end {
            let leg = self.leg(from);
            // Where another plan or another course comes next.
            let next = [turn.map(|turn| turn.at), self.next_from(leg)];
            let next = next.into_iter().flatten().filter(|at| *at > from).min();
            let until = next.unwrap_or(end).min(end);
            self.add_part(&mut place, leg, (from, until), played);
            from = until;
        }
        place.jumped =
            starts.is_some() || (place.stretches().iter()).any(|s| s.jumped_from.is_some());
        place
    }

    /// Adds what's played by this course from one sample of a block to before another.
    fn add_part(&self, place: &mut Place, leg: &Leg, (from, until): (i64, i64), played: i64) {
        let (first, end) = ((from - played) as usize, (until - played) as usize);
        let turn = |at: i64| self.turn.as_ref().filter(|turn| turn.at == at);
        let moved = leg.moved.filter(|_| leg.from == from);
        // The first tick from here on, and where the time round ended that the song isn't in any more.
        let begins = match (turn(from), moved) {
            (Some(turn), Some(moved)) => Some((moved.begins, turn.jumps)),
            (Some(turn), None) => Some((turn.begins.song, turn.jumps)),
            (None, moved) => moved.map(|moved| (moved.begins, moved.jumps)),
        };
        let mut jumps = begins.and_then(|(_, jumps)| jumps);
        for s in self.by(leg, from, played).stretches() {
            if s.end <= first || s.first >= end {
                continue;
            }
            let mut s = *s;
            if let Some((tick, _)) = begins {
                s = s.from(first, tick);
                s.jumped_from = s.jumped_from.or(jumps.take());
            }
            if let Some(moved) = moved.filter(|_| s.first == first) {
                s.other_tempo = true;
                // A late move can leave some out, and they begin here.
                s.ticks.0 = moved.begins.min(s.ticks.0);
            }
            if s.end > end {
                let tick = match (turn(until), self.leg(until).moved) {
                    (Some(turn), _) => turn.tick.song,
                    (None, Some(moved)) => moved.until,
                    (None, None) => s.ticks.1,
                };
                s = s.until(end, tick, &leg.course, played, self.map(from));
            }
            place.add(s);
        }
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
        let course = &self.leg_before(stops).course;
        let map = self.map(stops.saturating_sub(1));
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
        match &self.turn {
            Some(turn) if played < turn.at => {
                let stopped = played.min(self.stops_before(turn));
                self.leg(stopped).course.next(stopped, &turn.was)
            }
            turn => {
                let stopped = played.min(self.stops);
                let turned = turn.as_ref().map_or(stopped, |turn| stopped.max(turn.at));
                self.leg(turned).course.next(stopped, &self.map)
            }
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
