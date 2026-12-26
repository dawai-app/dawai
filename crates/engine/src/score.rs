//! Which notes begin in a block, and on which samples. Every note is found from where the song is, so none is lost
//! between two blocks or played twice, however long a loop has gone round.
use crate::place::{Place, Stretch, Times, Turns};
use crate::plan::{Clock, Note, Pattern};
use cut::{Cut, Cutting};
use kit::engine::mix;
use time::{TICKS_PER_QUARTER, Tempos, Ticks};

pub(crate) mod cut;
#[cfg(test)]
mod tests;

/// A note that began before a late plan was taken is played after all if it's no more than this late. That's on top of
/// what the nodes delay, because whoever makes the plan goes by what's heard, and the player is that far ahead of it. It
/// then sounds for at least this long, or for as long as it's written if that's shorter.
const LATE_MS: i64 = 50;

/// How many samples that is.
pub(crate) fn latest(rate: f64) -> i64 {
    rate as i64 * LATE_MS / 1_000
}

/// The notes of one track.
#[derive(Default)]
pub(crate) struct Score {
    /// What all ticks in here count, those that are asked for too. Only a [`Stretch`] can tell which samples they're on.
    counts: Clock,
    patterns: Vec<Pattern>,
    /// How long the longest note of each pattern is, so that one that's already sounding is found without going back to
    /// the start.
    longest: Vec<Ticks>,
    /// As in [`Track`](crate::Track).
    over: Option<Ticks>,
}

/// What happens to notes in a block, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    /// The song goes back at this sample, or has stopped. Every note is let go.
    Back(usize),
    /// The track begins afresh at this sample, as with a launch, or the song goes elsewhere. Every note is let go, and what's left of it rings out
    /// whether later plans have it or not.
    Afresh(usize),
    /// Another plan takes over, the tempo is moved, or the song goes back or elsewhere under a track that plays on. Every note
    /// that sounds asks when it ends now, with [`Turned::ends`].
    Turns(Turned),
    Begins(Begins),
}

impl Event {
    /// The sample of the block it happens on.
    pub fn sample(&self) -> usize {
        match self {
            Event::Back(sample) | Event::Afresh(sample) => *sample,
            Event::Turns(turned) => turned.sample,
            Event::Begins(begins) => begins.sample,
        }
    }
}

/// A moment from which the same ticks are on other samples, or another plan is heard: `stretch` begins there, on this tick of
/// the song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turned {
    pub sample: usize,
    tick: Ticks,
    stretch: Stretch,
}

/// What a node plays from: the notes of its track, and in the block where another plan takes over, also those before that.
#[derive(Clone, Copy)]
pub(crate) struct Scores<'a> {
    pub was: Option<&'a Score>,
    pub now: &'a Score,
    /// What the track played from before this plan. A node that's new to the track has this too, but no `was`.
    pub before: Option<&'a Score>,
    /// The track begins afresh where the plan takes over, as with a launch. Its notes are let go there, and what's held
    /// plays the rest.
    pub afresh: bool,
}

impl Scores<'_> {
    /// Everything that happens in a block. `cutting`: where the track begins afresh, a held note that another had cut off like that
    /// is `cut_off`.
    pub fn block(
        &self,
        place: &Place,
        time: &Times,
        rate: f64,
        cutting: Option<&Cutting>,
        mut take: impl FnMut(Event),
    ) {
        if place.stands {
            take(Event::Back(0));
        }
        let mut turns = place.turns;
        for (i, s) in place.stretches().iter().enumerate() {
            let score = if s.new { Some(self.now) } else { self.was };
            let runs = score.is_some_and(|score| score.counts == Clock::Running);
            let mut afresh = i == 0 && place.starts.is_some();
            if s.jumped_from.is_some() && runs {
                // It plays on. But what sounds ends on another sample now, by the plan that this part of the block is from.
                // If another takes over right here, that one is asked below.
                if !s.new || turns.is_none() {
                    take(Event::Turns(Turned {
                        sample: s.first,
                        tick: s.ticks.0,
                        stretch: *s,
                    }));
                }
            } else if s.jumped_from.is_some() {
                let elsewhere = s.new && turns.is_some_and(|turns| turns.elsewhere);
                take(match elsewhere {
                    true => Event::Afresh(s.first),
                    false => Event::Back(s.first),
                });
                afresh = true;
            } else if s.other_tempo && !(s.new && turns.is_some()) {
                take(Event::Turns(Turned {
                    sample: s.first,
                    tick: s.ticks.0,
                    stretch: *s,
                }));
            }
            if let Some(turns) = turns.take_if(|_| s.new) {
                if self.afresh {
                    take(Event::Afresh(s.first));
                    afresh = true;
                } else if i > 0 || place.starts.is_none() {
                    take(Event::Turns(Turned {
                        sample: turns.sample,
                        tick: turns.tick.song,
                        stretch: *s,
                    }));
                    if !afresh {
                        self.catch_up(&turns, s, (time.of(s), rate), &mut take);
                    }
                }
            }
            let Some(score) = score else {
                continue;
            };
            let time = time.of(s);
            let (from, to) = s.ticks;
            let (from, to) = (score.count(from, s), score.count(to, s));
            let cutting = cutting.filter(|_| afresh);
            let cut = cutting.map(|by| Cut::new(score, from, score.over_in(s), by));
            let mut begins = |played: Played| {
                let mut begins = played.in_block(s, time, rate);
                begins.cut_off = cut.as_ref().is_some_and(|cut| cut.has(score, &played));
                if s.other_tempo {
                    // A move that came late can have put the song past it.
                    let was = s.sample_past(score.in_song(played.from, s), time, rate);
                    if was < s.first as i64 {
                        begins.comes_late(s.first, was, rate);
                    }
                }
                take(Event::Begins(begins));
            };
            // Nothing before it is still sounding.
            if afresh {
                score.sounding(from, &mut begins);
            }
            let fresh = [afresh.then_some(from), score.over_in(s)];
            score.begin((from, to), fresh, &mut begins);
        }
        if let Some(sample) = place.stops {
            take(Event::Back(sample));
        }
    }

    /// The plan came late. Notes it brought that have begun since the moment it was meant for begin now, whole.
    fn catch_up(
        &self,
        turns: &Turns,
        s: &Stretch,
        (time, rate): (Tempos, f64),
        take: &mut impl FnMut(Event),
    ) {
        let score = self.now;
        // What plays on over it has notes from before the song last went back too.
        let since = match score.counts {
            Clock::Song => turns.since,
            Clock::Running => turns.running_since,
        };
        let (until, heard) = (score.count(turns.tick.song, s), score.count(turns.heard, s));
        if since >= until {
            return;
        }
        let over = score.over_in(s);
        score.begin((since, until), [None, over], &mut |played| {
            let (key, right_after) = (played.note.key, Ticks(played.from.0 + 1));
            let began = (played.written, played.from);
            // One that goes by the other clock has none of these: then the track begins afresh.
            // Where all before is over, the plan before can have had it go on, and that has just been let go.
            let is_the_rest = played.written < played.from && Some(played.from) == over;
            let has = |before: &Score| match is_the_rest {
                true => before.plays_the_rest(key, began),
                false => before.ends(key, began, right_after).is_some(),
            };
            // One that the song leaves out was never played, also if the plan before had it.
            if played.from < heard && self.before.is_some_and(has) {
                return;
            }
            let mut begins = played.in_block(s, time, rate);
            let was = s.sample_past(score.in_song(played.from, s), time, rate);
            begins.comes_late(turns.sample, was, rate);
            take(Event::Begins(begins));
        });
    }
}

/// When a sounding note ends by another plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ends {
    /// Counted from the start of the block. It may have gone by.
    At(i64),
    /// The note isn't there any more.
    Gone,
}

impl Turned {
    /// Also for a note that's over, or that was played before the song last went back. That one is still there, so it isn't
    /// gone, but when it ends is no use. Once the song goes round something else, nobody can tell what was played before it last
    /// went back, so that's still there too. And so is what the plan says is over.
    ///
    /// **This is the one place where it's worked out again when a sounding note ends.** While the song is still to go back,
    /// the end of one that plays on over that isn't right yet. But it's never before that, and there it's asked again.
    pub fn ends(&self, scores: &Scores, note: &Written, time: &Times, rate: f64) -> Ends {
        let s = &self.stretch;
        let Some(score) = (if s.new { Some(scores.now) } else { scores.was }) else {
            return Ends::Gone;
        };
        if score.over.is_some_and(|over| note.from < over) {
            return Ends::At(i64::MIN / 2);
        }
        let running = match score.counts {
            // Every running tick is only there once, however often the song went back.
            Clock::Running => 0,
            Clock::Song if note.from < s.known => return Ends::At(i64::MIN / 2),
            Clock::Song => s.running_at(note.from),
        };
        let by = |tick: Ticks| Ticks(tick.0 - running);
        let there = (by(note.at), by(note.from));
        match score.ends(note.key, there, score.count(self.tick, s)) {
            Some(ends) => {
                // It can be past what goes round. Then it's where the song would be if it didn't go back.
                let ends = Ticks(ends.0.saturating_sub(score.counts.more(s.running)));
                Ends::At(s.sample_past(ends, time.of(s), rate))
            }
            None => Ends::Gone,
        }
    }
}

/// Which note it is that a voice plays, for when the plan changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Written {
    pub key: u8,
    /// The running tick it's written to begin on. With its key, that says which note it is.
    pub at: Ticks,
    /// The running tick it began to sound on.
    pub from: Ticks,
    /// It came late, and no plan that still has it ends it before this sample. For any other note it's long gone.
    pub least: i64,
}

impl Written {
    pub const NOWHERE: Written = Written {
        key: 60,
        at: Ticks(0),
        from: Ticks(0),
        least: i64::MIN / 2,
    };

    /// `least` counted from another sample, which is this one now.
    pub fn counted_from(self, sample: i64) -> Written {
        Written {
            least: self.least + sample,
            ..self
        }
    }
}

/// A note that begins to sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Begins {
    pub note: Note,
    /// The sample of the block.
    pub sample: usize,
    /// The sample it's let go on, counted from the start of the block.
    pub ends: i64,
    /// It's a note of the plan that plays now, not of the one before.
    pub new: bool,
    /// Its `least` is counted from the start of the block too.
    pub written: Written,
    /// How many beats of it have gone by already, when the song starts partway through it.
    pub gone: f64,
    /// The same in seconds.
    pub since: f64,
    /// Where its random numbers come from: its key, and where in the song it's written. So a clip that's cut in
    /// two sounds as it did.
    pub seed: u32,
    /// It's held where the track begins afresh, but another note had cut it off by then. So it isn't heard.
    pub cut_off: bool,
}

impl Begins {
    /// It should have begun on the sample `was`, and begins on this one. It ends where it's written to, but a short hit still
    /// counts, also when it's over already.
    fn comes_late(&mut self, sample: usize, was: i64, rate: f64) {
        self.sample = sample;
        let long = self.ends - was;
        self.written.least = sample as i64 + long.min(latest(rate));
        self.ends = self.ends.max(self.written.least);
    }
}

impl Score {
    pub fn new(patterns: Vec<Pattern>) -> Result<Score, String> {
        let counts = patterns.first().map(|p| p.counts).unwrap_or_default();
        if patterns.iter().any(|pattern| pattern.counts != counts) {
            return Err("the notes of a track have to go by one clock, all of them".into());
        }
        for (i, pattern) in patterns.iter().enumerate() {
            check(pattern, patterns.get(i + 1))?;
        }
        let longest = |pattern: &Pattern| {
            pattern
                .notes
                .iter()
                .map(|n| n.long)
                .max()
                .unwrap_or_default()
        };
        Ok(Score {
            counts,
            longest: patterns.iter().map(longest).collect(),
            patterns,
            over: None,
        })
    }

    /// What began before this running tick is over.
    pub fn over_before(self, over: Option<Ticks>) -> Score {
        Score { over, ..self }
    }

    /// The song's tick, from one as its notes count it.
    fn in_song(&self, counted: Ticks, s: &Stretch) -> Ticks {
        Ticks(counted.0 - self.counts.more(s.running))
    }

    /// The tick from which on nothing before it is still sounding, as its notes count it.
    fn over_in(&self, s: &Stretch) -> Option<Ticks> {
        let over = self.over?;
        Some(self.count(Ticks(over.0.saturating_sub(s.running)), s))
    }

    /// Whether the rest of a note begins on the second of these ticks that's written on the first.
    fn plays_the_rest(&self, key: u8, (written, from): (Ticks, Ticks)) -> bool {
        let mut plays = false;
        self.begin((from, Ticks(from.0 + 1)), [None; 2], &mut |played| {
            plays |= (played.note.key, played.written) == (key, written);
        });
        plays
    }

    /// What its notes go by. One without any goes by neither.
    pub fn counts(&self) -> Option<Clock> {
        (!self.patterns.is_empty()).then_some(self.counts)
    }

    fn count(&self, tick: Ticks, s: &Stretch) -> Ticks {
        self.counts.count(s.spot(tick))
    }

    /// The notes that sound from one tick to before another, by the ticks they count. One that's held already begins on the
    /// first.
    pub fn notes(&self, from: Ticks, to: Ticks) -> Vec<Note> {
        let mut notes = vec![];
        let mut take = |played: Played| {
            notes.push(Note {
                at: played.from,
                long: Ticks(played.ends.0 - played.from.0),
                ..played.note
            });
        };
        if from < to {
            self.sounding(from, &mut take);
            self.begin((from, to), [Some(from), None], &mut take);
        }
        notes
    }

    /// When the note with this key ends that's written on the first of these ticks, if there is one. On the second it began
    /// to sound, and it did so before `at`.
    fn ends(&self, key: u8, (written, from): (Ticks, Ticks), at: Ticks) -> Option<Ticks> {
        let before = Ticks(at.0 - 1);
        // In a clip that was trimmed into the note, it's written before the clip begins. So first where the song is, or
        // where it began if it's over.
        let there = [before, from, written].map(|tick| {
            let i = (self.patterns).partition_point(|pattern| pattern.to_or_never() <= tick);
            let pattern = self.patterns.get(i).filter(|p| p.from <= tick)?;
            let (round, _) = pattern.round_at(tick);
            let note = pattern.written(round, written, key)?;
            Some((i, Played::new(pattern, round, note, None)))
        });
        let (i, played) = there.into_iter().flatten().next()?;
        Some(self.goes_on(i, played).ends)
    }

    /// The notes that are held at this tick and began before it.
    fn sounding(&self, at: Ticks, take: &mut impl FnMut(Played)) {
        let i = self
            .patterns
            .partition_point(|pattern| pattern.to_or_never() <= at);
        // One that begins right here is found with the notes that do.
        if (self.patterns.get(i)).is_some_and(|pattern| pattern.from < at) {
            self.held(i, at, take);
        }
    }

    /// The notes of the pattern `i` that are held at this tick and began before it.
    fn held(&self, i: usize, at: Ticks, take: &mut impl FnMut(Played)) {
        self.on(i, at, &mut |played| {
            if played.written < at {
                take(self.goes_on(i, played));
            }
        });
    }

    /// A note that's held to the very end of its pattern goes on where the next one follows straight on and has the same
    /// note. So nobody hears that a clip was cut in two.
    fn goes_on(&self, mut i: usize, mut played: Played) -> Played {
        while self.follows(i + 1) && self.patterns[i + 1].from == played.ends {
            i += 1;
            let Some(ends) = self.same(i, played.ends, &played) else {
                break;
            };
            played.ends = ends;
        }
        played
    }

    /// Whether the pattern `i` begins right where the one before it ends.
    fn follows(&self, i: usize) -> bool {
        let before = i.checked_sub(1).and_then(|before| self.patterns[before].to);
        before.is_some() && self.patterns.get(i).map(|pattern| pattern.from) == before
    }

    /// When this note ends in the pattern `i`, if it's on there at this tick.
    fn same(&self, i: usize, at: Ticks, played: &Played) -> Option<Ticks> {
        let pattern = &self.patterns[i];
        let (round, _) = pattern.round_at(at);
        let same = pattern.at_tick(round, played.written, played.note.key);
        let ends = same.map(|n| Played::new(pattern, round, *n, Some(at)).ends);
        ends.filter(|ends| *ends > at).last()
    }

    /// The notes of the pattern `i` that are on at this tick, also those that begin on it. Each ends with its pattern.
    fn on(&self, i: usize, at: Ticks, take: &mut impl FnMut(Played)) {
        let (pattern, longest) = (&self.patterns[i], self.longest[i]);
        let (round, into) = pattern.round_at(at);
        let first = (pattern.notes).partition_point(|n| n.at.0 <= into - longest.0);
        for note in pattern.notes[first..].iter().take_while(|n| n.at.0 <= into) {
            let played = Played::new(pattern, round, *note, Some(at));
            if played.ends > at {
                take(played);
            }
        }
    }

    /// The notes that begin from one tick to before another. `fresh`: where nothing from before is still held.
    fn begin(
        &self,
        (start, end): (Ticks, Ticks),
        fresh: [Option<Ticks>; 2],
        take: &mut impl FnMut(Played),
    ) {
        let first = self.patterns.partition_point(|p| p.to_or_never() <= start);
        for (i, pattern) in self.patterns.iter().enumerate().skip(first) {
            if pattern.from >= end {
                break;
            }
            if pattern.from >= start {
                // One that the pattern before held right up to here is still sounding.
                let goes_on = self.follows(i) && !fresh.contains(&Some(pattern.from));
                let last = Ticks(pattern.from.0 - 1);
                self.held(i, pattern.from, &mut |played| {
                    if !goes_on || self.same(i - 1, last, &played).is_none() {
                        take(played);
                    }
                });
            }
            let into = |tick: Ticks| tick.0 - pattern.from.0 + pattern.into.0;
            let from = into(start.max(pattern.from));
            let to = into(end.min(pattern.to_or_never()));
            let mut round = from.div_euclid(pattern.round.0);
            while round * pattern.round.0 < to {
                let began = round * pattern.round.0;
                let (from, to) = (from - began, (to - began).min(pattern.round.0));
                let first = pattern.notes.partition_point(|n| n.at.0 < from);
                for note in pattern.notes[first..].iter().take_while(|n| n.at.0 < to) {
                    take(self.goes_on(i, Played::new(pattern, round, *note, None)));
                }
                round += 1;
            }
        }
    }
}

/// A note in one time round, by the ticks its pattern counts.
struct Played {
    counts: Clock,
    note: Note,
    /// Where it's written, and where it starts to sound. They differ only when the song starts partway through it.
    written: Ticks,
    from: Ticks,
    ends: Ticks,
}

impl Played {
    fn new(pattern: &Pattern, round: i64, note: Note, from: Option<Ticks>) -> Self {
        let began = pattern.began(round);
        let written = Ticks(began + note.at.0);
        let ends = (written.0.saturating_add(note.long.0)).min(began + pattern.round.0);
        Played {
            counts: pattern.counts,
            note,
            written,
            from: from.unwrap_or(written),
            ends: Ticks(ends).min(pattern.to_or_never()),
        }
    }

    /// One that has played since before the song last went back can be written before what goes round, or before the song's
    /// start. Nothing is wrong with that.
    fn in_block(&self, s: &Stretch, time: Tempos, rate: f64) -> Begins {
        // Once for all three: where the song goes back, every held note comes through here for every box.
        let more = self.counts.more(s.running);
        let song = |tick: Ticks| Ticks(tick.0.saturating_sub(more));
        let (written, from, ends) = (song(self.written), song(self.from), song(self.ends));
        let at = written.0;
        let begins = time.seconds(from);
        let seed = [self.note.key as u32, at as u32, (at >> 32) as u32];
        Begins {
            note: self.note,
            sample: s.sample_at(begins, rate),
            ends: s.sample_past(ends, time, rate),
            new: s.new,
            written: Written {
                key: self.note.key,
                at: Ticks(written.0 + s.running),
                from: Ticks(from.0 + s.running),
                ..Written::NOWHERE
            },
            gone: (self.from.0 - self.written.0) as f64 / TICKS_PER_QUARTER as f64,
            since: begins.0 - time.seconds(written).0,
            seed: seed.into_iter().fold(0, mix),
            cut_off: false,
        }
    }
}

impl Pattern {
    fn to_or_never(&self) -> Ticks {
        self.to.unwrap_or(Ticks(i64::MAX))
    }

    /// Which time round it is at this tick, and how many ticks into it.
    fn round_at(&self, at: Ticks) -> (i64, i64) {
        let into = at.0 - self.from.0 + self.into.0;
        (into.div_euclid(self.round.0), into.rem_euclid(self.round.0))
    }

    /// The notes with this key that are written on this tick, by the song's ticks. It goes straight there, because a clip
    /// can have thousands of notes and be cut in hundreds of pieces.
    fn at_tick(&self, round: i64, written: Ticks, key: u8) -> impl Iterator<Item = &Note> {
        let written = Ticks(written.0 - self.began(round));
        let first = self.notes.partition_point(|n| n.at < written);
        let there = self.notes[first..].iter();
        there
            .take_while(move |n| n.at == written)
            .filter(move |n| n.key == key)
    }

    /// The longest of them.
    fn written(&self, round: i64, written: Ticks, key: u8) -> Option<Note> {
        self.at_tick(round, written, key)
            .max_by_key(|n| n.long)
            .copied()
    }

    /// The tick this time round begins on, by the song's ticks.
    fn began(&self, round: i64) -> i64 {
        self.from.0 - self.into.0 + round * self.round.0
    }
}

fn check(pattern: &Pattern, next: Option<&Pattern>) -> Result<(), String> {
    let from = pattern.from.0;
    let wrong = |what: &str| Err(format!("the notes from tick {from} on {what}"));
    if pattern.to.is_some_and(|to| to <= pattern.from) {
        return wrong("end before they begin");
    }
    if next.is_some_and(|next| next.from < pattern.to_or_never()) {
        return wrong("go on after the next ones begin");
    }
    if pattern.round.0 < 1 || pattern.into.0 < 0 {
        return wrong("have to go round in 1 tick or more, and can't begin before their start");
    }
    if pattern.notes.windows(2).any(|n| n[0].at > n[1].at) {
        return wrong("aren't in order");
    }
    for note in pattern.notes.iter() {
        let fits = note.at.0 >= 0 && note.long.0 > 0;
        if !fits || note.key > 127 || !(1..=127).contains(&note.velocity) {
            return wrong(&format!("have one that can't be played: {note:?}"));
        }
    }
    Ok(())
}
