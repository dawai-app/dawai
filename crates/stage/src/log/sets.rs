//! What each setting was set to while something else than the song had it: a hand, a ramp or a player. It's beside the log, as
//! what players gave is, and **found by comparing too:** after each step, and after each thing a hand does.
use crate::Stage;
use crate::taken::{Line, Means, Taker};
use song::{Id, Value, Who};
use std::collections::{BTreeMap, VecDeque};
use time::Ticks;
use translator::IsSet;

/// About how many bytes the values may take that players gave. The oldest go first.
const MOST: usize = 64 << 20;

/// What had a setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetBy {
    Hand,
    Ramp,
    Player(Id),
    /// A player had left it there.
    Left,
}

/// One setting, for as long as the same had it at the same. While a hand moves it, each place it comes to is one of these.
#[derive(Clone, Debug)]
pub struct WasSet {
    pub by: SetBy,
    pub who: Who,
    /// Apart from what cables add. What's in it is by the running clock.
    pub is: IsSet,
    /// The running tick from which on it was so.
    pub from: Ticks,
    /// Nothing while it still is.
    pub until: Option<Ticks>,
    /// It came after the entry with this number, or with that entry.
    pub after: u64,
    /// What the setting was then.
    pub(crate) means: Means,
}

impl WasSet {
    fn is_like(&self, other: &WasSet) -> bool {
        self.by == other.by
            && self.who == other.who
            && self.means == other.means
            && self.is == other.is
    }

    /// Only what players give can be much. The rest is as much as a hand can do in ten minutes.
    fn bytes(&self) -> usize {
        match &self.is {
            IsSet::Loop { points, .. } => size_of::<WasSet>() + size_of_val(&**points),
            _ => 0,
        }
    }
}

/// One setting's, in order. None is on top of another, and between two that don't touch the song had it.
#[derive(Clone, Debug, Default)]
struct Row {
    all: VecDeque<WasSet>,
    /// None is missing from here on, besides those that are too old.
    from: Ticks,
    /// See [`WasSet::bytes`].
    bytes: usize,
}

impl Row {
    /// It's like this from here on.
    fn goes_on(&mut self, at: Ticks, now: Option<WasSet>) {
        // Nobody heard what's after this place, if the clock went back to it.
        let mut here = None;
        while let Some(last) = self.all.pop_back_if(|last| last.from >= at) {
            self.bytes -= last.bytes();
            here = (last.from == at).then_some(last);
        }
        let last = self.all.back_mut();
        let last = last.filter(|last| last.until.is_none_or(|until| until >= at));
        if let Some(last) = last {
            if now.as_ref().is_some_and(|now| now.is_like(last)) {
                last.until = None;
                return;
            }
            last.until = Some(at);
        }
        // It can have been here before this step.
        let same = here.filter(|here| now.as_ref().is_some_and(|now| now.is_like(here)));
        let same = same.map(|here| WasSet {
            until: None,
            ..here
        });
        if let Some(new) = same.or(now) {
            self.bytes += new.bytes();
            self.all.push_back(new);
        }
    }

    fn lets_go_of_the_first(&mut self) {
        if let Some(first) = self.all.pop_front() {
            self.bytes -= first.bytes();
            self.from = self.from.max(first.until.unwrap_or(first.from));
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Sets {
    rows: BTreeMap<(Id, String), Row>,
}

impl Sets {
    fn goes_on(&mut self, which: &(Id, String), at: Ticks, now: Option<WasSet>) {
        if now.is_none() && !self.rows.contains_key(which) {
            return;
        }
        let row = self.rows.entry(which.clone()).or_default();
        row.goes_on(at, now);
    }

    /// `reach` is how far back the log goes. A setting that nothing is known of since then has no row.
    fn lets_go(&mut self, reach: Ticks, most: usize) {
        for row in self.rows.values_mut() {
            let is_old = |one: &WasSet| one.until.is_some_and(|until| until <= reach);
            while row.all.front().is_some_and(is_old) {
                row.lets_go_of_the_first();
            }
        }
        self.rows
            .retain(|_, row| !row.all.is_empty() || row.from > reach);
        while self.bytes() > most {
            let theirs = self.rows.values_mut().filter_map(|row| {
                let mut old = row.all.iter().filter(|one| one.until.is_some());
                let from = old.find(|one| one.bytes() > 0)?.from;
                Some((from, row))
            });
            // What still goes on stays, however much it is.
            let Some((from, row)) = theirs.min_by_key(|(from, _)| *from) else {
                return;
            };
            // What came before it on this setting goes with it, so that nothing is missing in between.
            while row.all.front().is_some_and(|first| first.from <= from) {
                row.lets_go_of_the_first();
            }
        }
    }

    fn bytes(&self) -> usize {
        self.rows.values().map(|row| row.bytes).sum()
    }
}

impl Stage {
    /// What a setting was set to by anything but the song, in order, as far back as [`Stage::set_goes_back_to`] says. In between
    /// it had what its curves gave, or what's stored.
    pub fn was_set(&self, node: Id, setting: &str) -> impl Iterator<Item = &WasSet> {
        let row = self.log.sets.rows.get(&(node, setting.to_string()));
        row.into_iter().flat_map(|row| &row.all)
    }

    /// Every setting that [`Stage::was_set`] knows something of.
    pub fn were_set(&self) -> impl Iterator<Item = (Id, &str)> {
        let rows = self.log.sets.rows.keys();
        rows.map(|(node, setting)| (*node, setting.as_str()))
    }

    /// From this running tick on, nothing is missing that had this setting.
    pub fn set_goes_back_to(&self, node: Id, setting: &str) -> Ticks {
        let row = self.log.sets.rows.get(&(node, setting.to_string()));
        self.log_goes_back_to()
            .max(row.map_or(Ticks(0), |row| row.from))
    }

    fn is_set_now(&self, which: &(Id, String), line: &Line) -> Option<WasSet> {
        let line = self.in_force(line);
        Some(WasSet {
            by: match line.by {
                Taker::Hand { .. } => SetBy::Hand,
                Taker::Ramp { .. } => SetBy::Ramp,
                Taker::Player { player } => SetBy::Player(player),
                Taker::Left { .. } => SetBy::Left,
            },
            who: line.who.clone(),
            is: self.is_set((which.0, &which.1), line)?,
            from: self.now().running,
            until: None,
            after: self.song.next_number() - 1,
            means: line.means,
        })
    }

    /// A hand has done something to this one.
    pub(crate) fn notes_the_setting(&mut self, which: &(Id, String)) {
        if self.log.is_looking {
            return;
        }
        let now = self.taken.0.get(which);
        let now = now.and_then(|line| self.is_set_now(which, line));
        let at = self.now().running;
        self.log.sets.goes_on(which, at, now);
    }

    /// A step is over, so any of them can be set otherwise.
    pub(super) fn notes_settings(&mut self) {
        let known = self.log.sets.rows.iter();
        let gone = known.filter(|(which, row)| {
            // One that nothing had, and nothing has, can still have to be cut off where the clock went back to.
            !row.all.is_empty() && !self.taken.0.contains_key(*which)
        });
        let gone = gone.map(|(which, _)| (which.clone(), None));
        let taken = self.taken.0.iter();
        let taken = taken.map(|(which, line)| (which.clone(), self.is_set_now(which, line)));
        let all: Vec<_> = gone.chain(taken).collect();
        let at = self.now().running;
        for (which, now) in all {
            self.log.sets.goes_on(&which, at, now);
        }
        let reach = self.log_goes_back_to();
        self.log.sets.lets_go(reach, MOST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use song::{Hold, Kind};
    use translator::Then;

    fn one(by: SetBy, from: i64, points: usize) -> WasSet {
        let value = Value::Number(from as f64);
        WasSet {
            by,
            who: Who::new("p1"),
            is: match by {
                SetBy::Player(_) => IsSet::Loop {
                    from: Ticks(from),
                    long: Ticks(100),
                    before: value.clone(),
                    points: vec![(Ticks(0), value, Then::Hold); points].into(),
                },
                _ => IsSet::Still(value),
            },
            from: Ticks(from),
            until: None,
            after: 0,
            means: Means {
                unit: "Hz",
                holds: Hold::Switch,
            },
        }
    }

    fn all(row: &Row) -> Vec<(i64, Option<i64>)> {
        let all = row.all.iter();
        all.map(|one| (one.from.0, one.until.map(|until| until.0)))
            .collect()
    }

    #[test]
    fn what_nobody_heard_is_gone_and_what_was_before_goes_on() {
        let first = one(SetBy::Hand, 0, 0);
        let mut row = Row::default();
        row.goes_on(Ticks(0), Some(first.clone()));
        // Two places of a hand on one tick, such as while the song stands still: the newest counts.
        row.goes_on(Ticks(50), Some(one(SetBy::Hand, 50, 0)));
        let newer = WasSet {
            from: Ticks(50),
            ..one(SetBy::Hand, 51, 0)
        };
        row.goes_on(Ticks(50), Some(newer.clone()));
        assert_eq!(all(&row), [(0, Some(50)), (50, None)]);
        assert!(row.all[1].is_like(&newer));
        // It was given back, and the clock went back over that, and then over both.
        row.goes_on(Ticks(80), None);
        assert_eq!(all(&row), [(0, Some(50)), (50, Some(80))]);
        row.goes_on(Ticks(70), None);
        assert_eq!(all(&row), [(0, Some(50)), (50, Some(70))]);
        row.goes_on(Ticks(90), None);
        assert_eq!(all(&row), [(0, Some(50)), (50, Some(70))]);
        row.goes_on(Ticks(40), Some(first.clone()));
        assert_eq!(all(&row), [(0, None)]);
        row.goes_on(Ticks(60), None);
        // The song had it in between.
        let again = WasSet {
            from: Ticks(75),
            ..first
        };
        row.goes_on(Ticks(75), Some(again));
        assert_eq!(all(&row), [(0, Some(60)), (75, None)]);
    }

    #[test]
    fn what_players_gave_goes_first_and_costs_no_other_knob() {
        let player = Id::new(Kind::Player, 1);
        let [theirs, hands] = [1, 2].map(|n| (Id::new(Kind::Node, n), "cutoff".to_string()));
        let mut sets = Sets::default();
        for at in (0..1_000).step_by(100) {
            let gave = one(SetBy::Player(player), at, 50);
            sets.goes_on(&theirs, Ticks(at), Some(gave));
            sets.goes_on(&hands, Ticks(at), Some(one(SetBy::Hand, at, 0)));
        }
        let each = sets.rows[&theirs].all[0].bytes();
        assert_eq!(sets.bytes(), 10 * each);
        sets.lets_go(Ticks(0), 4 * each);
        assert_eq!(sets.bytes(), 4 * each);
        assert_eq!(all(&sets.rows[&theirs])[0], (600, Some(700)));
        assert_eq!(sets.rows[&theirs].from, Ticks(600));
        assert_eq!(sets.rows[&hands].all.len(), 10);
        // Both are old, but for what still goes on.
        sets.lets_go(Ticks(4_000), 4 * each);
        assert_eq!((sets.bytes(), sets.rows[&hands].all.len()), (each, 1));
        for which in [&theirs, &hands] {
            sets.goes_on(which, Ticks(5_000), None);
        }
        sets.lets_go(Ticks(8_000), 4 * each);
        assert_eq!((sets.bytes(), sets.rows.len()), (0, 0));
    }
}
