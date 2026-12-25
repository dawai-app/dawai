use crate::*;

/// A song's signatures and tempo changes, ready to be asked about any position.
///
/// A place before the start, such as a count-in, works too: the first signature and tempo carry on
/// backwards, through bars 0, -1 and so on.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeMap {
    // Both are in order, and never empty: the first of each is at tick 0.
    signatures: Vec<Signature>,
    tempos: Vec<Tempo>,
}

/// A signature, and which bar it starts.
#[derive(Clone, Debug, PartialEq)]
struct Signature {
    at: i64,
    bar: i64,
    top: u32,
    bottom: u32,
}

impl Signature {
    fn beat_length(&self) -> i64 {
        4 * TICKS_PER_QUARTER / self.bottom as i64
    }

    fn bar_length(&self) -> i64 {
        self.top as i64 * self.beat_length()
    }

    /// From one line to the next.
    fn apart(&self, line: Line) -> i64 {
        match line {
            Line::Beat => self.beat_length(),
            Line::Bar => self.bar_length(),
            Line::Bars(bars) => bars.get() as i64 * self.bar_length(),
        }
    }
}

/// A tempo, and when it starts.
#[derive(Clone, Debug, PartialEq)]
struct Tempo {
    at: f64,
    seconds: f64,
    bpm: f64,
    /// How much the tempo rises with each tick. 0 when it holds.
    slope: f64,
}

/// How many ticks go by in a second at 1 quarter note a minute.
const TICKS_A_SECOND: f64 = TICKS_PER_QUARTER as f64 / 60.0;

impl Tempo {
    // While the tempo glides, each tick takes 1 / (tempo * TICKS_A_SECOND) seconds. Added up, that's
    //   seconds = ln(1 + slope * ticks / bpm) / (slope * TICKS_A_SECOND)
    // Below it's written as the time at a steady tempo, times how far the glide bends it. That
    // stays exact for even the slightest glide.

    fn seconds_after(&self, ticks: f64) -> f64 {
        let steady = ticks / (self.bpm * TICKS_A_SECOND);
        let rise = self.slope * ticks / self.bpm;
        if rise == 0.0 {
            return steady;
        }
        steady * (rise.ln_1p() / rise)
    }

    fn ticks_after(&self, seconds: f64) -> f64 {
        let steady = seconds * self.bpm * TICKS_A_SECOND;
        let rise = self.slope * seconds * TICKS_A_SECOND;
        if rise == 0.0 {
            return steady;
        }
        steady * (rise.exp_m1() / rise)
    }
}

impl TimeMap {
    /// Each list can be in any order. Each needs one at the start of the song, and no two at the
    /// same place.
    pub fn new(
        signatures: &[SignatureChange],
        tempos: &[TempoChange],
    ) -> Result<TimeMap, TimeError> {
        Ok(TimeMap {
            signatures: read_signatures(signatures)?,
            tempos: read_tempos(tempos)?,
        })
    }

    /// Whether every position is at the same time in both. The bars can differ.
    pub fn has_the_tempo_of(&self, other: &TimeMap) -> bool {
        self.tempos == other.tempos
    }

    /// When a position is. Takes [`Ticks`], or [`FineTicks`] for a place between two.
    pub fn seconds(&self, position: impl Into<FineTicks>) -> Seconds {
        let ticks = position.into().0;
        let (tempo, next) = part(&self.tempos, |t| t.at <= ticks);
        if ticks < tempo.at {
            return Seconds(ticks / (tempo.bpm * TICKS_A_SECOND));
        }
        let seconds = tempo.seconds + tempo.seconds_after(ticks - tempo.at);
        // Rounding must never put a place after one that comes later.
        Seconds(next.map_or(seconds, |next| seconds.min(next.seconds)))
    }

    /// The position at a time, usually between two ticks.
    pub fn ticks_at_seconds(&self, time: Seconds) -> FineTicks {
        let seconds = time.0;
        let (tempo, next) = part(&self.tempos, |t| t.seconds <= seconds);
        if seconds < tempo.seconds {
            return FineTicks(seconds * tempo.bpm * TICKS_A_SECOND);
        }
        let ticks = tempo.at + tempo.ticks_after(seconds - tempo.seconds);
        FineTicks(next.map_or(ticks, |next| ticks.min(next.at)))
    }

    /// The first tick whose nearest sample is this one or later. The engine plays in blocks of
    /// samples, and a block's ticks are the ones from its own first tick up to, but not including,
    /// the next block's. So each tick is in exactly one block, and its nearest sample is too.
    pub fn first_tick(&self, sample: i64, samples_a_second: f64) -> Ticks {
        self.first_tick_from(sample, samples_a_second, 0.0)
    }

    /// The same for a song that's this `part` of a sample further than its samples say, as [`Course`] has it.
    pub fn first_tick_from(&self, sample: i64, samples_a_second: f64, part: f64) -> Ticks {
        // The ticks that round to a sample start half a sample before it. The nearest tick to there
        // is either the first of them or the one before. Asking which sample it rounds to settles
        // that, so this and `sample_of` can't disagree.
        let edge = Seconds((sample as f64 - 0.5 + part) / samples_a_second);
        let tick = self.ticks_at_seconds(edge).nearest();
        if self.sample_of(tick, samples_a_second, part) >= sample {
            return tick;
        }
        Ticks(tick.0.saturating_add(1))
    }

    /// The sample a tick is heard on, for a song that's this `part` of a sample further than its samples say. Without one it's
    /// [`Seconds::nearest_sample`].
    pub fn sample_of(&self, position: Ticks, samples_a_second: f64, part: f64) -> i64 {
        Self::sample_at(self.seconds(position), samples_a_second, part)
    }

    /// The same for a tick whose time is known already.
    pub fn sample_at(time: Seconds, samples_a_second: f64, part: f64) -> i64 {
        (time.0 * samples_a_second - part).round() as i64
    }

    pub fn bar_beat(&self, position: Ticks) -> BarBeat {
        let (signature, _) = part(&self.signatures, |s| s.at <= position.0);
        let ticks = position.0.saturating_sub(signature.at);
        let into_bar = ticks.rem_euclid(signature.bar_length());
        BarBeat {
            bar: signature.bar + ticks.div_euclid(signature.bar_length()),
            beat: 1.0 + into_bar as f64 / signature.beat_length() as f64,
        }
    }

    /// The nearest tick to a bar and beat. Refuses a place the song doesn't have: a bar before 1,
    /// or a beat that isn't in its bar.
    pub fn ticks_at_bar_beat(&self, place: BarBeat) -> Result<Ticks, TimeError> {
        let BarBeat { bar, beat } = place;
        if bar < 1 {
            return Err(TimeError(format!(
                "There is no bar {bar}. Bars count from 1."
            )));
        }
        let (signature, next) = part(&self.signatures, |s| s.bar <= bar);
        let Signature { top, bottom, .. } = *signature;
        if !(beat >= 1.0 && beat < top as f64 + 1.0) {
            return Err(TimeError(format!(
                "There is no beat {beat} in bar {bar}. That bar is in {top}/{bottom}, so its beats \
                 are 1 to {top}, and places between them such as 1.5."
            )));
        }
        let bars = bar - signature.bar;
        let start = bars
            .checked_mul(signature.bar_length())
            .and_then(|t| t.checked_add(signature.at));
        let Some(start) = start else {
            return Err(TimeError(format!(
                "Bar {bar} is too far away to count in ticks."
            )));
        };
        let ticks = (beat - 1.0) * signature.beat_length() as f64;
        if let Some(next) = next
            && ticks >= (next.at - start) as f64
        {
            let end = 1.0 + (next.at - start) as f64 / signature.beat_length() as f64;
            let end = (end * 1000.0).round() / 1000.0;
            return Err(TimeError(format!(
                "There is no beat {beat} in bar {bar}. A signature change cuts that bar short, just \
                 before beat {end}."
            )));
        }
        Ok(Ticks(start.saturating_add(ticks.round() as i64)))
    }

    /// The two lines that a position is between, or on the first of.
    pub fn between(&self, line: Line, position: Ticks) -> (Ticks, Ticks) {
        let (signature, _) = part(&self.signatures, |s| s.at <= position.0);
        let into = position.0.saturating_sub(signature.at);
        let past = into.rem_euclid(signature.apart(line));
        let next = self.next(line, Ticks(position.0.saturating_add(1)));
        (Ticks(position.0 - past), next)
    }

    /// The next line from a position. A position exactly on a line is its own answer.
    pub fn next(&self, line: Line, position: Ticks) -> Ticks {
        let (signature, next) = part(&self.signatures, |s| s.at <= position.0);
        let apart = signature.apart(line);
        let past = position.0.saturating_sub(signature.at).rem_euclid(apart);
        let found = match past {
            0 => position.0,
            _ => position.0.saturating_add(apart - past),
        };
        // A signature change starts a new bar, and the counting again, so it's a line of each kind.
        Ticks(next.map_or(found, |next| found.min(next.at)))
    }
}

/// The part of the song a place is in, and the part after it. `started` says whether a part starts
/// at or before the place. A place before the song is in the first part.
fn part<T>(parts: &[T], started: impl Fn(&T) -> bool) -> (&T, Option<&T>) {
    let after = parts.partition_point(started).max(1);
    (&parts[after - 1], parts.get(after))
}

fn read_signatures(changes: &[SignatureChange]) -> Result<Vec<Signature>, TimeError> {
    let mut signatures: Vec<Signature> = Vec::with_capacity(changes.len());
    for SignatureChange {
        at: Ticks(at),
        top,
        bottom,
    } in in_order("signature", changes, |c| c.at)?
    {
        let refused = |allowed| {
            Err(TimeError(format!(
                "The signature {top}/{bottom} at tick {at} isn't allowed. {allowed}."
            )))
        };
        if !(1..=32).contains(&top) {
            return refused("The top number can be 1 to 32");
        }
        if ![1, 2, 4, 8, 16, 32].contains(&bottom) {
            return refused("The bottom number can be 1, 2, 4, 8, 16 or 32");
        }
        let bar = signatures.last().map_or(1, |last| {
            let ticks = at - last.at;
            let cut_short = ticks % last.bar_length() != 0;
            last.bar + ticks / last.bar_length() + cut_short as i64
        });
        signatures.push(Signature {
            at,
            bar,
            top,
            bottom,
        });
    }
    Ok(signatures)
}

fn read_tempos(changes: &[TempoChange]) -> Result<Vec<Tempo>, TimeError> {
    let changes = in_order("tempo", changes, |c| c.at)?;
    let mut tempos: Vec<Tempo> = Vec::with_capacity(changes.len());
    for (i, change) in changes.iter().enumerate() {
        let TempoChange {
            at: Ticks(at),
            bpm,
            glides,
        } = *change;
        if !(20.0..=400.0).contains(&bpm) {
            return Err(TimeError(format!(
                "The tempo {bpm} at tick {at} isn't allowed. It can be 20 to 400 quarter notes a \
                 minute."
            )));
        }
        let at = at as f64;
        let seconds = tempos
            .last()
            .map_or(0.0, |last| last.seconds + last.seconds_after(at - last.at));
        let slope = match changes.get(i + 1) {
            Some(next) if glides => (next.bpm - bpm) / (next.at.0 as f64 - at),
            _ => 0.0,
        };
        tempos.push(Tempo {
            at,
            seconds,
            bpm,
            slope,
        });
    }
    Ok(tempos)
}

/// Puts changes in order. Refuses them unless one is at the start and no two are at the same place.
fn in_order<T: Copy>(
    kind: &str,
    changes: &[T],
    at: impl Fn(&T) -> Ticks,
) -> Result<Vec<T>, TimeError> {
    let mut changes = changes.to_vec();
    changes.sort_by_key(&at);
    match changes.first().map(|c| at(c).0) {
        Some(0) => {}
        Some(early) if early < 0 => {
            return Err(TimeError(format!(
                "There is a {kind} change at tick {early}, before the song. The first one has to be \
                 at tick 0, the start."
            )));
        }
        _ => {
            return Err(TimeError(format!(
                "The song has no {kind} at its start. The first one has to be at tick 0."
            )));
        }
    }
    if let Some(pair) = changes.windows(2).find(|pair| at(&pair[0]) == at(&pair[1])) {
        return Err(TimeError(format!(
            "There are two {kind} changes at tick {}. There can be only one at each place.",
            at(&pair[0]).0
        )));
    }
    Ok(changes)
}
