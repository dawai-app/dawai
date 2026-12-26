//! Which of the notes that are held where a track begins afresh had been cut off by then, had it played up to there. Only
//! those that are held begin again there, so what cut one off can be long over itself.
use super::{Pattern, Played, Score};
use crate::notes_box::chokes::Groups;
use std::cell::Cell;
use std::ops::RangeInclusive;
use time::Ticks;

/// How many notes and pieces of clips are looked at for one box, at most. If that doesn't settle whether a held note was cut
/// off, it sounds. It's some 20 bars of a busy drum track after the last hit in a held one's group.
const MOST: usize = 1_024;

/// With more boxes than this on a track, they share what so many have.
const BOXES: usize = 16;

/// How the notes of a box cut each other off.
pub(crate) struct Cutting<'a> {
    /// The choke group of each of its keys.
    pub keys: &'a Groups,
    /// Which groups a note of this key chokes, each as a bit.
    pub chokes: &'a dyn Fn(u8) -> u32,
    /// In Mono, the keys it plays. Each new note takes the place of the one before.
    pub mono: Option<RangeInclusive<f32>>,
    /// How many boxes on its track have choke groups.
    pub boxes: usize,
}

impl Cutting<'_> {
    fn is_mono(&self, key: u8) -> bool {
        (self.mono.as_ref()).is_some_and(|keys| keys.contains(&(key as f32)))
    }

    /// The group of a key, as a bit. Nothing if it's in none.
    fn group(&self, key: u8) -> u32 {
        match self.keys[key as usize & 127] {
            0 => 0,
            group => 1 << group,
        }
    }
}

/// What cut others off before a track begins afresh on this tick.
pub(super) struct Cut<'a> {
    by: &'a Cutting<'a>,
    at: Ticks,
    /// What began before this is over.
    over: Option<Ticks>,
    /// Where the last note that choked each group began to sound, and where it's written.
    chokes: [Option<(Ticks, Ticks)>; 32],
    /// In Mono, where the last note is written, and its key.
    last: Option<(Ticks, u8)>,
    /// How many notes and pieces may still be looked at.
    left: Cell<usize>,
}

impl<'a> Cut<'a> {
    pub fn new(score: &Score, at: Ticks, over: Option<Ticks>, by: &'a Cutting) -> Cut<'a> {
        let mut cut = Cut {
            by,
            at,
            over,
            chokes: [None; 32],
            last: None,
            left: Cell::new(MOST * BOXES / by.boxes.max(BOXES)),
        };
        let i = (score.patterns).partition_point(|pattern| pattern.to_or_never() <= at);
        if score.patterns.get(i).is_none_or(|p| p.from > at) {
            return cut;
        }
        // The groups of the held notes, and whether one is in Mono.
        let (mut groups, mut mono, mut since) = (0, false, at);
        score.on(i, at, &mut |played| {
            let key = played.note.key;
            let (group, is_mono) = (by.group(key), by.is_mono(key));
            if played.written < at && (group > 0 || is_mono) {
                (groups, mono) = (groups | group, mono | is_mono);
                since = since.min(cut.sounds_since(score, &played));
            }
        });
        // Only the last note that chokes a group matters. A held one nearly always does so itself, so it's soon found.
        let mut asked = [None; 128];
        cut.back(score, i, since, &mut |cut, played| {
            let key = played.note.key;
            if mono && by.is_mono(key) {
                (cut.last, mono) = (Some((played.written, key)), false);
            }
            let chokes = asked[key as usize & 127].get_or_insert_with(|| (by.chokes)(key));
            let mut found = *chokes & groups;
            groups &= !found;
            while found > 0 {
                cut.chokes[found.trailing_zeros() as usize] = Some((played.from, played.written));
                found &= found - 1;
            }
            mono || groups > 0
        });
        cut
    }

    /// Whether this note, which would begin again, had been cut off. Notes written on the same tick don't choke each other, but in
    /// Mono only the last of them sounds.
    pub fn has(&self, score: &Score, played: &Played) -> bool {
        if played.written >= self.at || played.from != self.at {
            return false;
        }
        let key = played.note.key;
        if self.by.is_mono(key) && self.last.is_some_and(|last| last != (played.written, key)) {
            return true;
        }
        let group = self.by.group(key);
        let choked = self.chokes[group.trailing_zeros() as usize & 31].filter(|_| group > 0);
        choked.is_some_and(|began| {
            let since = self.sounds_since(score, played);
            began.1 != played.written && began > (since, played.written)
        })
    }

    /// One more note or piece is looked at, if it may be.
    fn looks(&self) -> bool {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        left > 0
    }

    /// Since when a held note has sounded, had the track played up to here. In a clip that was trimmed into it, that's where the
    /// clip begins, unless the one before it had the same note.
    fn sounds_since(&self, score: &Score, played: &Played) -> Ticks {
        let at = self.at;
        let mut i = (score.patterns).partition_point(|pattern| pattern.to_or_never() <= at);
        let mut since = played.written;
        while let Some(pattern) = score.patterns.get(i)
            && played.written < pattern.from
        {
            if !self.looks() {
                return at;
            }
            if self.over == Some(pattern.from) || !score.goes_on_from_before(i, played) {
                since = pattern.from;
                break;
            }
            i -= 1;
        }
        since.max(self.over.unwrap_or(since))
    }

    /// The notes that began before here in the pattern `i` and those it follows, from the last one back to this tick, until `take`
    /// says it's enough. All that's held here since then is of one time round.
    fn back(
        &mut self,
        score: &Score,
        mut i: usize,
        since: Ticks,
        take: &mut impl FnMut(&mut Self, Played) -> bool,
    ) {
        let mut until = self.at;
        while since < until {
            let pattern = &score.patterns[i];
            if pattern.from < until {
                let (round, _) = pattern.round_at(Ticks(until.0 - 1));
                let into = |tick: Ticks| Ticks(tick.0 - pattern.began(round));
                let before = |tick: Ticks| pattern.notes.partition_point(|n| n.at < into(tick));
                let from = before(since.max(pattern.from));
                for note in pattern.notes[from..before(until)].iter().rev() {
                    if !self.looks() || !take(self, Played::new(pattern, round, *note, None)) {
                        return;
                    }
                }
            }
            if pattern.from < since {
                return;
            }
            if pattern.from < until && !self.back_over_the_rests(score, i, pattern, take) {
                return;
            }
            if i == 0 || !score.follows(i) {
                return;
            }
            (i, until) = (i - 1, pattern.from);
        }
    }

    /// The same for the notes that a clip was trimmed into: they begin with it.
    fn back_over_the_rests(
        &mut self,
        score: &Score,
        i: usize,
        pattern: &Pattern,
        take: &mut impl FnMut(&mut Self, Played) -> bool,
    ) -> bool {
        let (round, into) = pattern.round_at(pattern.from);
        let first = (pattern.notes).partition_point(|n| n.at.0 <= into - score.longest[i].0);
        let end = pattern.notes.partition_point(|n| n.at.0 < into);
        for note in pattern.notes[first.min(end)..end].iter().rev() {
            if !self.looks() {
                return false;
            }
            let played = Played::new(pattern, round, *note, Some(pattern.from));
            let is_over = played.ends <= pattern.from;
            let goes_on = self.over != Some(pattern.from) && score.goes_on_from_before(i, &played);
            if !is_over && !goes_on && !take(self, played) {
                return false;
            }
        }
        true
    }
}

impl Score {
    /// Whether the pattern before `i` held this note right up to where that one begins.
    fn goes_on_from_before(&self, i: usize, played: &Played) -> bool {
        let last = || Ticks(self.patterns[i].from.0 - 1);
        self.follows(i) && self.same(i - 1, last(), played).is_some()
    }
}
