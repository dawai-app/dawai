//! Which of the notes that are held where a track begins afresh had been cut off by then, had it played up to there. Only
//! those that are held begin again there, so what cut one off can be long over itself.
use super::{Pattern, Played, Score};
use crate::notes_box::chokes::Groups;
use crate::plan::Note;
use std::cell::Cell;
use std::ops::RangeInclusive;
use time::Ticks;

/// How many notes and pieces of clips are looked at for one box, at most. If that doesn't settle whether a held note was cut
/// off, it sounds. It's some 10 bars of a busy drum track after the last hit in a held one's group.
/// On GitHub's machine 16 boxes that each look at so many take some 0.02 ms, in a block that lasts 0.667 ms.
const MOST: usize = 512;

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
    /// The groups that a held note is in and whose last choke isn't found yet, and whether Mono's last note is still to be found.
    groups: u32,
    mono: bool,
    /// What each key chokes, once that has been asked.
    asked: [Option<u32>; 128],
    /// The keys that can't matter any more, because less and less is still to be found.
    done: [bool; 128],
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
            groups: 0,
            mono: false,
            asked: [None; 128],
            done: [false; 128],
            left: Cell::new(MOST * BOXES / by.boxes.max(BOXES)),
        };
        let i = (score.patterns).partition_point(|pattern| pattern.to_or_never() <= at);
        let Some(pattern) = score.patterns.get(i).filter(|p| p.from <= at) else {
            return cut;
        };
        let (round, into) = pattern.round_at(at);
        let mut since = at;
        for note in before(pattern, into, score.longest[i]) {
            let (group, is_mono) = (by.group(note.key), by.is_mono(note.key));
            if group == 0 && !is_mono {
                continue;
            }
            let played = Played::new(pattern, round, *note, Some(at));
            if played.ends > at {
                (cut.groups, cut.mono) = (cut.groups | group, cut.mono | is_mono);
                since = since.min(cut.sounds_since(score, &played));
            }
        }
        cut.back(score, i, since);
        cut
    }

    /// Whether it still matters that this key was played.
    #[inline]
    fn matters(&mut self, key: u8) -> bool {
        let (by, at) = (self.by, key as usize & 127);
        if self.done[at] {
            return false;
        }
        let chokes = *self.asked[at].get_or_insert_with(|| (by.chokes)(key));
        let matters = chokes & self.groups > 0 || self.mono && by.is_mono(key);
        self.done[at] = !matters;
        matters
    }

    /// The last note that's still to be found for its key. Says whether there are others to find. Only the last one that chokes a
    /// group matters, and a held note nearly always chokes its own, so this is soon over.
    fn finds(&mut self, played: &Played) -> bool {
        let key = played.note.key;
        if self.mono && self.by.is_mono(key) {
            (self.last, self.mono) = (Some((played.written, key)), false);
        }
        let mut found = self.asked[key as usize & 127].unwrap_or(0) & self.groups;
        self.groups &= !found;
        while found > 0 {
            self.chokes[found.trailing_zeros() as usize] = Some((played.from, played.written));
            found &= found - 1;
        }
        self.mono || self.groups > 0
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

    /// Goes through the notes that began before here, in the pattern `i` and those it follows, from the last one back to this tick
    /// or until all is found. All that's held here since then is of one time round.
    fn back(&mut self, score: &Score, mut i: usize, since: Ticks) {
        let mut until = self.at;
        while since < until {
            let pattern = &score.patterns[i];
            if pattern.from < until {
                let (round, into) = pattern.round_at(Ticks(until.0 - 1));
                let first = into + 1 - (until.0 - since.max(pattern.from).0);
                let first = pattern.notes.partition_point(|n| n.at.0 < first);
                let end = pattern.notes.partition_point(|n| n.at.0 <= into);
                // As many as may still be looked at.
                let left = self.left.get();
                let most = first.max(end.saturating_sub(left));
                for (looked, note) in (1..).zip(pattern.notes[most..end].iter().rev()) {
                    if self.matters(note.key)
                        && !self.finds(&Played::new(pattern, round, *note, None))
                    {
                        self.left.set(left - looked);
                        return;
                    }
                }
                self.left.set(left - (end - most));
                if most > first {
                    return;
                }
                // Those that the clip was trimmed into begin with it.
                if pattern.from >= since && !self.back_over_the_rests(score, i) {
                    return;
                }
            }
            if pattern.from <= since || !score.follows(i) {
                return;
            }
            (i, until) = (i - 1, pattern.from);
        }
    }

    /// Says whether there are others to find, and may be.
    fn back_over_the_rests(&mut self, score: &Score, i: usize) -> bool {
        let pattern = &score.patterns[i];
        let (round, into) = pattern.round_at(pattern.from);
        for note in before(pattern, into, score.longest[i]).iter().rev() {
            if !self.looks() {
                return false;
            }
            if !self.matters(note.key) {
                continue;
            }
            let played = Played::new(pattern, round, *note, Some(pattern.from));
            let is_over = played.ends <= pattern.from;
            let goes_on = self.over != Some(pattern.from) && score.goes_on_from_before(i, &played);
            if !is_over && !goes_on && !self.finds(&played) {
                return false;
            }
        }
        true
    }
}

/// The notes that are written before this tick of a pattern's round and can still be held there.
fn before(pattern: &Pattern, into: i64, longest: Ticks) -> &[Note] {
    let first = (pattern.notes).partition_point(|n| n.at.0 <= into - longest.0);
    let end = pattern.notes.partition_point(|n| n.at.0 < into);
    &pattern.notes[first.min(end)..end]
}

impl Score {
    /// Whether the pattern before `i` held this note right up to where that one begins.
    fn goes_on_from_before(&self, i: usize, played: &Played) -> bool {
        let last = || Ticks(self.patterns[i].from.0 - 1);
        self.follows(i) && self.same(i - 1, last(), played).is_some()
    }
}
