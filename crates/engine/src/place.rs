//! Where in the song a block is. It's always worked out from how many samples have been played, and never added up, so a
//! loop is as exact after ten hours as at the start.
use kit::BLOCK;
use time::{Seconds, Ticks, TimeMap};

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

/// Turns how many samples have been played into where the song is.
pub(crate) struct Course {
    rate: f64,
    at: Ticks,
    /// The song's sample that's played first.
    first: i64,
    round: Option<Round>,
}

/// Going round. Each time starts on the sample nearest to where it should, so the times are up to one sample longer or
/// shorter than each other, and never drift.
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
    stretches: [Stretch; 2],
    count: usize,
}

/// Part of a block with no jump inside it.
#[derive(Clone, Copy, Debug, Default)]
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
            first: first(start.at),
            round,
        })
    }

    /// The block that starts once this many samples have been played. Below 0 it's before the start.
    pub fn block(&self, played: i64, time: &TimeMap) -> Place {
        let end = played + BLOCK as i64;
        let mut stretches = [Stretch::default(); 2];
        let (mut count, mut jumped) = (0, (played..end).contains(&0));
        let mut from = played.max(0);
        let mut pass = self.pass(from);
        // Two are enough: going round takes longer than a block.
        while from < end && count < stretches.len() {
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
            starts: (played <= 0).then_some(self.at),
            stands: false,
            jumped,
            beat: start,
            each: (beat(after) - start) / BLOCK as f64,
            sample,
            stretches,
            count,
        }
    }

    /// The first tick that's on or after a sample, going round as the blocks do. Before the start it's the start.
    pub fn tick(&self, played: i64, time: &TimeMap) -> Ticks {
        let played = played.max(0);
        let pass = self.pass(played);
        let (lowest, highest) = pass.ticks;
        let tick = time.first_tick(pass.song(played), self.rate).max(lowest);
        match &self.round {
            // It's past this time round's last tick, so the next one is where it goes back to.
            Some(round) if tick >= highest => round.from,
            _ => tick,
        }
    }

    fn stretch(&self, pass: &Pass, from: i64, until: i64, played: i64, time: &TimeMap) -> Stretch {
        let (lowest, highest) = pass.ticks;
        let tick = |at| (time.first_tick(pass.song(at), self.rate)).clamp(lowest, highest);
        let last = Seconds::of_sample(pass.song(until - 1), self.rate);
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
            jumped_from: (pass.back && begins).then_some(highest),
            running: pass.running,
        }
    }

    /// The time through the song that this sample is in.
    fn pass(&self, played: i64) -> Pass {
        let once = Pass {
            start: 0,
            end: i64::MAX,
            sample: self.first,
            ticks: (self.at, Ticks(i64::MAX)),
            back: false,
            running: -self.at.0,
        };
        let Some(round) = &self.round else {
            return once;
        };
        let start = |times: i64| (round.until + times as f64 * round.long).round() as i64;
        if played < start(0) {
            return Pass {
                end: start(0),
                ticks: (self.at, round.to),
                ..once
            };
        }
        // How often it had already gone back before this pass. Rounding can put it one out either way.
        let mut times = ((played as f64 - round.until) / round.long).floor() as i64;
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
            running: round.to.0 - self.at.0 + times * (round.to.0 - round.from.0) - round.from.0,
        }
    }
}
