//! What players gave, loop by loop, beside the log: whoever keeps what was heard can't work it out again, because running the code
//! again may give something else. **It's found by comparing too,** each time a step is over.
use crate::Stage;
use crate::stage::KEPT;
use song::Id;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use time::Ticks;
use translator::Note;

/// About how many bytes they may take. The oldest go first.
const MOST: usize = 64 << 20;

/// One loop of a clip with a player that runs, for as long as it played like this.
#[derive(Clone, Debug)]
pub struct LoopPlayed {
    pub track: Id,
    /// Nothing for a player on the song, whose loops are the whole track's.
    pub clip: Option<Id>,
    pub player: Id,
    /// Which loop it is for the player.
    pub n: u64,
    /// The running tick on which the loop begins. It can be before the song came there.
    pub begins: Ticks,
    pub long: Ticks,
    /// The running tick from which on it's heard: the track can go over to it later than it begins.
    pub from: Ticks,
    /// Nothing while it still plays.
    pub until: Option<Ticks>,
    /// What began on the track before this running tick rang out.
    pub over: Ticks,
    /// By place in the loop. Nothing if what's written in the clip played, because the player's wasn't there in time.
    pub notes: Option<Arc<[Note]>>,
    /// It came after the entry with this number, or with that entry if a cue began it.
    pub after: u64,
    /// How many samples had been played when it was over.
    sample: i64,
}

impl LoopPlayed {
    fn is_like(&self, other: &LoopPlayed) -> bool {
        // Two loops with the same notes are still two, so it's by where those are kept.
        let same_notes = match (&self.notes, &other.notes) {
            (Some(one), Some(other)) => Arc::ptr_eq(one, other),
            (one, other) => one.is_none() && other.is_none(),
        };
        let what = |one: &LoopPlayed| (one.clip, one.player, one.n, one.begins, one.long, one.over);
        same_notes && what(self) == what(other)
    }

    fn bytes(&self) -> usize {
        size_of::<LoopPlayed>() + self.notes.as_ref().map_or(0, |notes| size_of_val(&**notes))
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Loops {
    /// By track.
    open: BTreeMap<Id, LoopPlayed>,
    /// In the order they were over.
    over: VecDeque<LoopPlayed>,
    /// Where a track let go of all it had sounding because a player started, stopped or came late, on the running clock. There's
    /// at most one for each time that loops change.
    afresh: BTreeSet<(Ticks, Id)>,
    bytes: usize,
    /// None is missing from here on, besides those that are too old.
    from: Ticks,
}

impl Loops {
    /// These play from here on. `played` is how many samples have been.
    fn goes_on(&mut self, at: Ticks, played: i64, mut now: BTreeMap<Id, LoopPlayed>) {
        // Nobody heard what's after this place, if the clock went back to it.
        self.afresh.retain(|(there, _)| *there <= at);
        if self.over.back().is_some_and(|one| one.until > Some(at)) {
            self.over.retain(|one| one.from < at);
            for one in &mut self.over {
                one.until = one.until.min(Some(at));
            }
            self.bytes = self.over.iter().map(LoopPlayed::bytes).sum();
        }
        for (track, mut one) in std::mem::take(&mut self.open) {
            if now.get(&track).is_some_and(|now| now.is_like(&one)) {
                now.remove(&track);
                one.from = one.from.min(at);
                self.open.insert(track, one);
            } else if one.from < at {
                (one.until, one.sample) = (Some(at), played);
                self.bytes += one.bytes();
                self.over.push_back(one);
            }
        }
        for (track, one) in now {
            // The one before can go on, once the clock went back over where the next began.
            let last = self.over.iter().rposition(|other| other.track == track);
            let last = last.filter(|last| {
                let last = &self.over[*last];
                last.until == Some(at) && last.is_like(&one)
            });
            let again = last.and_then(|last| self.over.remove(last));
            let one = match again {
                Some(again) => {
                    self.bytes -= again.bytes();
                    LoopPlayed {
                        until: None,
                        ..again
                    }
                }
                None => one,
            };
            self.open.insert(track, one);
        }
    }

    fn lets_go(&mut self, played: i64, kept: i64, most: usize) {
        while let Some(first) = self.over.front()
            && (self.bytes > most || played - first.sample > kept)
        {
            self.bytes -= first.bytes();
            self.from = self.from.max(first.until.unwrap_or(first.from));
            self.over.pop_front();
        }
        let from = self.from;
        self.afresh.retain(|(at, _)| *at >= from);
    }
}

impl Stage {
    /// Every loop of a clip while a player ran on it, as far back as [`Stage::loops_go_back_to`] says. For each track they're in
    /// order.
    pub fn loops_played(&self) -> impl Iterator<Item = &LoopPlayed> {
        let loops = &self.log.loops;
        loops.over.iter().chain(loops.open.values())
    }

    /// The tracks that began afresh because of a player between these running ticks, and where.
    pub(crate) fn began_afresh(&self, from: Ticks, to: Ticks) -> impl Iterator<Item = (Ticks, Id)> {
        let all = self.log.loops.afresh.iter().copied();
        all.filter(move |(at, _)| (from..to).contains(at))
    }

    /// A track begins afresh here. What's only looked at ahead isn't heard.
    pub(crate) fn notes_afresh(&mut self, track: Id) {
        if !self.log.is_looking {
            let at = self.now().running;
            self.log.loops.afresh.insert((at, track));
        }
    }

    /// From this running tick on, all is known that sounded: the log is, and what players gave.
    pub fn loops_go_back_to(&self) -> Ticks {
        self.log_goes_back_to().max(self.log.loops.from)
    }

    /// A step is over, so the loops can be others.
    pub(super) fn notes_loops(&mut self) {
        let (at, played) = (self.now().running, self.played());
        let after = self.song.next_number() - 1;
        let now = self.loops_heard().into_iter().map(|heard| {
            let one = LoopPlayed {
                track: heard.track,
                clip: heard.clip,
                player: heard.player,
                n: heard.n,
                begins: heard.begins,
                long: heard.long,
                from: at,
                until: None,
                over: heard.over,
                notes: heard.notes,
                after,
                sample: played,
            };
            (heard.track, one)
        });
        let now = now.collect();
        let kept = (KEPT * self.clock.rate()) as i64;
        self.log.loops.goes_on(at, played, now);
        self.log.loops.lets_go(played, kept, MOST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use song::Kind;

    fn one(track: Id, n: u64, begins: i64, notes: usize) -> LoopPlayed {
        let note = Note {
            at: Ticks(0),
            long: Ticks(240),
            key: 36,
            velocity: 100,
        };
        LoopPlayed {
            track,
            clip: Some(track),
            player: track,
            n,
            begins: Ticks(begins),
            long: Ticks(100),
            from: Ticks(begins),
            until: None,
            over: Ticks(begins),
            notes: Some(vec![note; notes].into()),
            after: 0,
            sample: begins,
        }
    }

    fn all(loops: &Loops) -> Vec<(u64, i64, Option<i64>)> {
        let all = loops.over.iter().chain(loops.open.values());
        all.map(|one| (one.n, one.from.0, one.until.map(|until| until.0)))
            .collect()
    }

    #[test]
    fn a_loop_nobody_heard_is_gone_and_the_one_before_goes_on() {
        let track = Id::new(Kind::Track, 1);
        let (first, second) = (one(track, 1, 0, 1), one(track, 2, 100, 1));
        let mut loops = Loops::default();
        let now = |one: &LoopPlayed| BTreeMap::from([(track, one.clone())]);
        loops.goes_on(Ticks(0), 0, now(&first));
        loops.goes_on(Ticks(100), 100, now(&second));
        assert_eq!(all(&loops), [(1, 0, Some(100)), (2, 100, None)]);
        // Something else lands, and it's still the same loop.
        loops.goes_on(Ticks(120), 120, now(&second));
        assert_eq!(all(&loops), [(1, 0, Some(100)), (2, 100, None)]);
        loops.goes_on(Ticks(90), 120, now(&first));
        assert_eq!(all(&loops), [(1, 0, None)]);
        loops.goes_on(Ticks(100), 130, now(&second));
        loops.goes_on(Ticks(150), 180, BTreeMap::new());
        assert_eq!(all(&loops), [(1, 0, Some(100)), (2, 100, Some(150))]);
    }

    #[test]
    fn the_oldest_go_first_and_it_says_how_far_back_it_reaches() {
        let track = Id::new(Kind::Track, 1);
        let mut loops = Loops::default();
        for n in 0..10 {
            let at = n * 100;
            let now = BTreeMap::from([(track, one(track, n as u64, at, 50))]);
            loops.goes_on(Ticks(at), at, now);
        }
        let each = loops.over[0].bytes();
        assert_eq!(loops.bytes, 9 * each);
        loops.lets_go(900, 10_000, 4 * each);
        assert_eq!((loops.over.len(), loops.from), (4, Ticks(500)));
        loops.lets_go(900, 200, 4 * each);
        // The seventh was over at 700, which is just young enough.
        assert_eq!((loops.over.len(), loops.from), (3, Ticks(600)));
        assert_eq!(loops.bytes, 3 * each);
    }
}
