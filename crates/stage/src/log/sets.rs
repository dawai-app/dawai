//! What each setting was set to while something else than the song had it: a hand, a ramp or a player. It's beside the log, as
//! what players gave is, and **found by comparing too:** after each step, and after each thing a hand does.
use crate::Stage;
use crate::taken::{Line, Means, Taker};
use song::{Id, Value, Who};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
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

/// One setting, for as long as the same had it at the same. All that one hand does without a break is one of these.
#[derive(Clone, Debug)]
pub struct WasSet {
    pub by: SetBy,
    pub who: Who,
    /// Apart from what cables add. What's in it is by the running clock.
    pub is: IsSet,
    /// Where a hand moved it since, and on which running tick. See [`WasSet::is_at`].
    pub places: Vec<(Ticks, Value)>,
    /// The running tick from which on it was so.
    pub from: Ticks,
    /// Nothing while it still is.
    pub until: Option<Ticks>,
    /// It came after the entry with this number, or with that entry. What time brought, such as a landing, names the entry before.
    pub after: u64,
    /// What the setting was then.
    pub(crate) means: Means,
}

impl WasSet {
    /// What it was set to on a running tick that's in it.
    pub fn is_at(&self, at: Ticks) -> IsSet {
        let count = self.places.partition_point(|(from, _)| *from <= at);
        match count.checked_sub(1) {
            Some(last) => IsSet::Still(self.places[last].1.clone()),
            None => self.is.clone(),
        }
    }

    /// What's after this place wasn't heard.
    fn is_cut(&mut self, at: Ticks) {
        let count = self.places.partition_point(|(from, _)| *from < at);
        self.places.truncate(count);
    }

    /// Lets go of a hand's places from before this one, once that's half of them: a hand can hold a setting for hours.
    fn forgets(&mut self, reach: Ticks) {
        let old = self.places.partition_point(|(from, _)| *from <= reach);
        if old == 0 || old * 2 < self.places.len() {
            return;
        }
        if let Some((from, value)) = self.places.drain(..old).next_back() {
            (self.from, self.is) = (from, IsSet::Still(value));
        }
    }

    /// Goes on like this from a place on, if that's still the same one.
    fn goes_on(&mut self, at: Ticks, now: &WasSet) -> bool {
        let who = |one: &WasSet| (one.by, one.means);
        if who(self) != who(now) || self.who != now.who {
            return false;
        }
        let is_same = match (&self.is, &now.is) {
            // Mostly it's the same loop, and then nobody has to look at each point of it.
            (
                IsSet::Loop {
                    from,
                    long,
                    before,
                    points,
                },
                IsSet::Loop {
                    from: its_from,
                    long: its_long,
                    before: its_before,
                    points: its_points,
                },
            ) => {
                (from, long, before) == (its_from, its_long, its_before)
                    && (Arc::ptr_eq(points, its_points) || points == its_points)
            }
            (IsSet::Still(first), IsSet::Still(value)) => {
                let last = self.places.last().map_or(first, |(_, last)| last);
                if last != value && self.by == SetBy::Hand {
                    self.places.push((at, value.clone()));
                    return true;
                }
                last == value
            }
            (one, other) => one == other,
        };
        is_same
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
    /// Where a hand let go, and the song has had it since at what that hand left, and what the setting was then. See
    /// [`Stage::was_left_by_hand`].
    left: VecDeque<(Ticks, Means)>,
}

impl Row {
    /// It's like this from here on.
    fn goes_on(&mut self, at: Ticks, now: Option<WasSet>) {
        // If the clock went back, it's heard from there.
        let after = self.left.partition_point(|(last, _)| *last <= at);
        for (_, means) in self.left.split_off(after) {
            self.was_left(at, means);
        }
        // Nobody heard what's after this place, if the clock went back to it.
        let mut here = None;
        while let Some(last) = self.all.pop_back_if(|last| last.from >= at) {
            self.bytes -= last.bytes();
            here = (last.from == at).then_some(last);
        }
        let last = self.all.back_mut();
        let last = last.filter(|last| last.until.is_none_or(|until| until >= at));
        if let Some(last) = last {
            last.is_cut(at);
            if now.as_ref().is_some_and(|now| last.goes_on(at, now)) {
                last.until = None;
                return;
            }
            last.until = Some(at);
        }
        let Some(mut now) = now else {
            return;
        };
        // It can have been here before this step.
        if let Some(mut here) = here {
            here.is_cut(at);
            if here.goes_on(at, &now) {
                now.after = here.after;
            }
        }
        self.bytes += now.bytes();
        self.all.push_back(now);
    }

    fn was_left(&mut self, at: Ticks, means: Means) {
        let is_known = |last: &(Ticks, Means)| last.0 >= at && last.1 == means;
        if !self.left.back().is_some_and(is_known) {
            self.left.push_back((at, means));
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
    /// The song's tempo, which is no node's.
    tempo: Row,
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
        for row in self.rows.values_mut().chain([&mut self.tempo]) {
            let is_old = |one: &WasSet| one.until.is_some_and(|until| until <= reach);
            while row.all.front().is_some_and(is_old) {
                row.lets_go_of_the_first();
            }
            if let Some(first) = row.all.front_mut() {
                first.forgets(reach);
            }
            while row.left.front().is_some_and(|(at, _)| *at <= reach) {
                row.left.pop_front();
            }
        }
        self.rows
            .retain(|_, row| !row.all.is_empty() || !row.left.is_empty() || row.from > reach);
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

    /// Whether a hand let go of it between these running ticks, and left it to the song at another value. Then [`Stage::was_set`]
    /// can have nothing of that hand: it can take a setting, turn it and let go before the song is a tick further.
    pub fn was_left_by_hand(&self, node: Id, setting: &str, within: (Ticks, Ticks)) -> bool {
        self.left_by_hand(node, setting, within).next().is_some()
    }

    /// What the setting was each time.
    pub(crate) fn left_by_hand(
        &self,
        node: Id,
        setting: &str,
        (from, to): (Ticks, Ticks),
    ) -> impl Iterator<Item = &Means> {
        let row = self.log.sets.rows.get(&(node, setting.to_string()));
        let all = row.into_iter().flat_map(|row| &row.left);
        let all = all.filter(move |(at, _)| from < *at && *at < to);
        all.map(|(_, means)| means)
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
            places: vec![],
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

    /// A hand has let go of this one here, and what's stored is what it left.
    pub(crate) fn notes_what_a_hand_left(&mut self, which: &(Id, String)) {
        let means = self.taken.0.get(which).map(|line| line.means);
        if let Some(means) = means.filter(|_| !self.log.is_looking) {
            let at = self.now().running;
            let row = self.log.sets.rows.entry(which.clone()).or_default();
            row.was_left(at, means);
        }
    }

    /// The same for the tempo: what a hand or a ramp had it at. In between it was the song's, or on its way back to that.
    pub fn tempo_was_set(&self) -> impl Iterator<Item = &WasSet> {
        self.log.sets.tempo.all.iter()
    }

    /// Someone has moved the tempo or given it back, or a step is over.
    pub(crate) fn notes_the_tempo(&mut self) {
        if self.log.is_looking {
            return;
        }
        let (at, now) = (self.now().running, self.tempo_is_set());
        self.log.sets.tempo.goes_on(at, now);
    }

    /// A step is over, so any of them can be set otherwise.
    pub(super) fn notes_settings(&mut self) {
        let known = self.log.sets.rows.iter();
        let gone = known.filter(|(which, row)| {
            // One that nothing had, and nothing has, can still have to be cut off where the clock went back to.
            !(row.all.is_empty() && row.left.is_empty()) && !self.taken.0.contains_key(*which)
        });
        let gone = gone.map(|(which, _)| (which.clone(), None));
        let taken = self.taken.0.iter();
        let taken = taken.map(|(which, line)| (which.clone(), self.is_set_now(which, line)));
        let all: Vec<_> = gone.chain(taken).collect();
        let at = self.now().running;
        for (which, now) in all {
            self.log.sets.goes_on(&which, at, now);
        }
        self.notes_the_tempo();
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
            places: vec![],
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
        let hand = |from: i64, x: f64| WasSet {
            is: IsSet::Still(x.into()),
            ..one(SetBy::Hand, from, 0)
        };
        let mut row = Row::default();
        row.goes_on(Ticks(0), Some(hand(0, 1.0)));
        // Two places on one tick, such as while the song stands still: the newest counts.
        row.goes_on(Ticks(50), Some(hand(50, 2.0)));
        row.goes_on(Ticks(50), Some(hand(50, 3.0)));
        assert_eq!(all(&row), [(0, None)]);
        let is = |row: &Row, at: i64| row.all[0].is_at(Ticks(at));
        let places = [0, 49, 50, 60].map(|at| is(&row, at));
        assert_eq!(places, [1.0, 1.0, 3.0, 3.0].map(|x| IsSet::Still(x.into())));
        // It was given back, and the clock went back over that, and then over the second place too.
        row.goes_on(Ticks(80), None);
        assert_eq!(all(&row), [(0, Some(80))]);
        row.goes_on(Ticks(70), None);
        row.goes_on(Ticks(90), None);
        assert_eq!(all(&row), [(0, Some(70))]);
        row.goes_on(Ticks(40), Some(hand(40, 1.0)));
        assert_eq!(all(&row), [(0, None)]);
        assert_eq!(row.all[0].places, []);
        row.goes_on(Ticks(60), None);
        // The song had it in between.
        row.goes_on(Ticks(75), Some(hand(75, 1.0)));
        assert_eq!(all(&row), [(0, Some(60)), (75, None)]);
        // Of what a hand did long ago, only the last place stays.
        for at in 1..=10 {
            row.goes_on(Ticks(75 + at), Some(hand(75 + at, at as f64)));
        }
        let last = row.all.back_mut().unwrap();
        last.forgets(Ticks(78));
        assert_eq!((last.from, last.places.len()), (Ticks(75), 9));
        last.forgets(Ticks(81));
        assert_eq!((last.from, last.places.len()), (Ticks(81), 4));
        assert_eq!(last.is_at(Ticks(82)), IsSet::Still(7.0.into()));
        assert_eq!(last.is_at(Ticks(81)), IsSet::Still(6.0.into()));
        row.goes_on(Ticks(75), Some(hand(75, 1.0)));
        // A value that isn't a hand's is one of its own each time.
        let left = |from: i64, x: f64| WasSet {
            by: SetBy::Left,
            ..hand(from, x)
        };
        row.goes_on(Ticks(80), Some(left(80, 1.0)));
        row.goes_on(Ticks(90), Some(left(90, 2.0)));
        assert_eq!(all(&row)[1..], [(75, Some(80)), (80, Some(90)), (90, None)]);
    }

    #[test]
    fn what_players_gave_goes_first_and_costs_no_other_knob() {
        let player = Id::new(Kind::Player, 1);
        let [theirs, hands] = [1, 2].map(|n| (Id::new(Kind::Node, n), "cutoff".to_string()));
        let mut sets = Sets::default();
        for at in (0..1_000).step_by(100) {
            let gave = one(SetBy::Player(player), at, 50);
            sets.goes_on(&theirs, Ticks(at), Some(gave));
            sets.goes_on(&hands, Ticks(at), Some(one(SetBy::Left, at, 0)));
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

    /// What nobody heard, because the clock went back, is heard from there. And what's too old is let go of.
    #[test]
    fn where_a_hand_let_go_goes_back_with_the_clock() {
        let which = (Id::new(Kind::Node, 1), "level".to_string());
        let mut sets = Sets::default();
        let row = sets.rows.entry(which.clone()).or_default();
        for at in [50, 90, 90, 95] {
            row.was_left(Ticks(at), one(SetBy::Hand, 0, 0).means);
        }
        let left = |sets: &Sets| -> Vec<i64> {
            let row = sets.rows.get(&which).into_iter();
            row.flat_map(|row| &row.left).map(|(at, _)| at.0).collect()
        };
        assert_eq!(left(&sets), [50, 90, 95]);
        sets.goes_on(&which, Ticks(80), None);
        assert_eq!(left(&sets), [50, 80]);
        sets.lets_go(Ticks(60), MOST);
        assert_eq!(left(&sets), [80]);
        sets.lets_go(Ticks(80), MOST);
        assert!(sets.rows.is_empty());

        // Another node took its place in between, so it was two kinds of setting.
        let percent = one(SetBy::Hand, 0, 0).means;
        let level = Means {
            unit: "dB",
            ..percent
        };
        let row = sets.rows.entry(which.clone()).or_default();
        row.was_left(Ticks(60), percent);
        row.was_left(Ticks(70), level);
        sets.goes_on(&which, Ticks(50), None);
        let all = [(Ticks(50), percent), (Ticks(50), level)];
        assert_eq!(sets.rows[&which].left, all);
    }
}
