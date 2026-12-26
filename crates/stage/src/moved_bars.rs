//! The loop when bars are put into the whole song or taken out of it. The loop isn't in the song, so the edit doesn't move it: the
//! stage does, in the moment the edit lands. It reads [`Change::moved_bars`](song::Change::moved_bars), and that's the same for an
//! undo. "Looping some bars" in plan/core.md has the rules.
use crate::clock::Clock;
use crate::looping::{Kept, Went, has};
use crate::stage::Item;
use crate::{Place, Stage};
use song::MovedBars;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use time::{Next, Ticks, TimeMap};

/// How many moves of the song's place are remembered. They only count for the few hundredths of a second until they're heard.
const HEARD_SOON: usize = 16;

/// What edits did to the loop. The clock is copied for each look ahead, so this is only copied when it changes.
#[derive(Clone, Debug, Default)]
pub(crate) struct MovedLoops {
    known: Arc<Known>,
    /// The newest is last.
    along: VecDeque<WentAlong>,
}

/// The song's place went along with the loop. Whoever plays the song can still be a little before that.
#[derive(Clone, Debug)]
struct WentAlong {
    running: Ticks,
    /// Where the song was right there, before and after.
    was: Ticks,
    now: Ticks,
    bars: Arc<[MovedBars]>,
}

#[derive(Clone, Debug, Default)]
struct Known {
    /// For each edit that moved bars: the newest that has landed of it and of what undoes and redoes it, and whether the bars
    /// are moved by that.
    landed: BTreeMap<u64, (u64, bool)>,
    /// The newest last.
    moves: Vec<LoopMoved>,
}

/// What some bars did to the loop, so that taking them back gives just what it was. It can't be worked out: a loop that lost its
/// first bars begins where they would go in again.
#[derive(Clone, Debug)]
struct LoopMoved {
    edit: u64,
    /// The first change of the group the edit is in.
    group: Option<u64>,
    bars: MovedBars,
    was: Option<Kept>,
    became: Option<Kept>,
}

/// Bars that an edit moves, or that are moved back.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarsMoved {
    edit: u64,
    group: Option<u64>,
    bars: MovedBars,
}

/// How the song's place goes along with a loop that has changed.
#[derive(Clone, Debug)]
pub(crate) struct Along {
    /// How many ticks further on in the song what plays is now.
    pub by: i64,
    /// The song was right where it goes back.
    goes_back: bool,
    /// How far it was before the loop's first tick: a little, within a bar, after another signature.
    before: i64,
    /// What moved while the loop was on.
    bars: Arc<[MovedBars]>,
}

impl BarsMoved {
    pub fn bars(&self) -> MovedBars {
        self.bars
    }
}

impl MovedLoops {
    /// A loop that was gone with its bars doesn't come back over what someone has chosen since.
    pub fn another_is_chosen(&mut self) {
        if self.known.moves.iter().any(|one| one.became.is_none()) {
            let known = Arc::make_mut(&mut self.known);
            known.moves.retain(|one| one.became.is_some());
        }
    }

    /// From here on every place that's asked about has its number of now.
    pub fn forgets_the_places(&mut self) {
        self.along.clear();
    }
}

/// Where the music at this place is now. If it's gone, that's the place where the bars were taken out.
pub(crate) fn moved(at: Ticks, bars: &MovedBars) -> Ticks {
    let until = bars.at.0 - bars.by.0.min(0);
    match at.0 {
        at if at >= until => Ticks(at + bars.by.0),
        at => Ticks(at.min(bars.at.0)),
    }
}

/// The same, and nothing if the music that begins there is gone.
pub(crate) fn still_there(at: Ticks, bars: &MovedBars) -> Option<Ticks> {
    let is_gone = (bars.at.0..bars.at.0 - bars.by.0).contains(&at.0);
    (!is_gone).then(|| moved(at, bars))
}

/// Where the song goes on from this place. If its music is gone, that's where it is.
fn goes_on(at: Ticks, bars: &MovedBars) -> Ticks {
    let is_gone = (bars.at.0 + 1..bars.at.0 - bars.by.0).contains(&at.0);
    if is_gone { at } else { moved(at, bars) }
}

/// The loop's bars once these have moved, or nothing if all of them are gone. What goes in right at its end isn't in it.
fn loop_moved((from, to): (Ticks, Ticks), bars: &MovedBars) -> Option<(Ticks, Ticks)> {
    let to = match bars.by > Ticks(0) && to <= bars.at {
        true => to,
        false => moved(to, bars),
    };
    let from = moved(from, bars);
    (from < to).then_some((from, to))
}

fn are_the_same(one: &Option<Kept>, other: &Option<Kept>) -> bool {
    let bars = |kept: &Option<Kept>| kept.as_ref().map(|kept| kept.chosen);
    bars(one) == bars(other)
}

impl Stage {
    /// The bars that have moved in what sounds, by these changes that have just landed, in order.
    ///
    /// **An undo can land before what it undoes,** and then that does nothing any more when it lands. So the newest that has landed
    /// decides whether an edit's bars are moved, and they only move when that's different.
    pub(crate) fn bars_that_moved(&mut self, landed: &[u64]) -> Vec<BarsMoved> {
        let mut all: Vec<BarsMoved> = vec![];
        for number in landed {
            if self.change(*number).moved_bars.is_empty() {
                continue;
            }
            let edits = self
                .edits_in(*number)
                .unwrap_or_else(|| vec![(*number, true)]);
            for (edit, does) in edits {
                let still_waits = |item: &Item| item.cue.is_none();
                let waits = self.queue.get(&edit).is_some_and(still_waits);
                let known = Arc::make_mut(&mut self.clock.moved_loops.known);
                let before = known.landed.get(&edit).copied();
                if before.is_some_and(|(newest, _)| newest > *number) {
                    continue;
                }
                known.landed.insert(edit, (*number, does));
                // One that nothing is known of has landed long ago, if it isn't waiting.
                let did = before.map_or(!waits && !does, |(_, did)| did);
                if did == does {
                    continue;
                }
                let change = self.change(edit);
                let group = change.group.as_ref().map(|group| group.first);
                let bars = change.moved_bars.iter().copied();
                let bars: Vec<MovedBars> = match does {
                    true => bars.collect(),
                    false => bars.rev().map(MovedBars::back).collect(),
                };
                for bars in bars {
                    let takes_back =
                        |last: &mut BarsMoved| last.edit == edit && last.bars.back() == bars;
                    // Together they do nothing. One by one, the place in bars that go wouldn't come back with them.
                    if all.pop_if(takes_back).is_none() {
                        all.push(BarsMoved { edit, group, bars });
                    }
                }
            }
        }
        all
    }

    /// These changes waited and are as if they had never been, but what undid them can still land, or be undone. So it's noted how
    /// the bars were without them, or those would be taken for ones that landed long ago.
    pub(crate) fn bars_stay_without(&mut self, gone: &BTreeSet<u64>) {
        let mut were = BTreeMap::new();
        // The oldest last, because the bars are as they were before that one.
        for number in gone.iter().rev() {
            if self.change(*number).moved_bars.is_empty() {
                continue;
            }
            let edits = self.edits_in(*number);
            for (edit, does) in edits.unwrap_or_else(|| vec![(*number, true)]) {
                // One that's gone itself has never moved any.
                were.insert(edit, !does && !gone.contains(&edit));
            }
        }
        // One that still waits says so itself.
        were.retain(|edit, _| !self.queue.contains_key(edit) || gone.contains(edit));
        if were.is_empty() {
            return;
        }
        let known = Arc::make_mut(&mut self.clock.moved_loops.known);
        for (edit, moved) in were {
            // Nothing newer has landed, so whatever does next decides.
            known.landed.entry(edit).or_insert((edit, moved));
        }
    }

    /// The edits with moved bars that this change is about, in the order it does them, and whether it does or undoes each. An
    /// undo of an undo does them again. `None` if one of them isn't in the history any more.
    fn edits_in(&self, number: u64) -> Option<Vec<(u64, bool)>> {
        let mut all = vec![];
        // The next one is last.
        let mut left = vec![(number, true)];
        while let Some((number, does)) = left.pop() {
            let change = self.song.change(number)?;
            // Undoing goes from the newest to the oldest, and that's how they're listed.
            let undoes = change.undoes.iter().map(|undone| (*undone, !does));
            match does {
                _ if change.moved_bars.is_empty() => {}
                _ if change.undoes.is_empty() => all.push((number, does)),
                true => left.extend(undoes.rev()),
                false => left.extend(undoes),
            }
        }
        Some(all)
    }
}

impl Clock {
    /// The loop goes along with its music, and says how the song's place does. `None` if the loop is as it was: then the song's
    /// place keeps its number.
    pub fn moves_the_loop(&mut self, all: &[BarsMoved]) -> Option<Along> {
        let band = self.band();
        let (at, goes_back) = (self.to_come(), band.is_some() && self.is_going_back());
        let (mut place, mut changed, mut while_on) = (at, false, vec![]);
        for BarsMoved { edit, group, bars } in all {
            let is_on = self.kept.as_ref().is_some_and(|kept| kept.is_on);
            let takes_back = |one: &LoopMoved| {
                let its_own = one.edit == *edit || group.is_some() && one.group == *group;
                its_own && one.bars.back() == *bars && are_the_same(&one.became, &self.kept)
            };
            let known = &self.moved_loops.known.moves;
            let back = known.iter().rposition(takes_back);
            let now = match (back.map(|n| known[n].was.clone()), &self.kept) {
                // Whoever has turned it on or off since, it stays that way.
                (Some(Some(was)), Some(kept)) => Some(Kept {
                    chosen: was.chosen,
                    ..kept.clone()
                }),
                (Some(was), _) => was,
                (None, None) => None,
                (None, Some(kept)) => loop_moved(kept.chosen, bars).map(|chosen| Kept {
                    chosen,
                    ..kept.clone()
                }),
            };
            if is_on {
                place = goes_on(place, bars);
                while_on.push(*bars);
            }
            if are_the_same(&now, &self.kept) {
                continue;
            }
            changed = true;
            let was = std::mem::replace(&mut self.kept, now);
            let known = Arc::make_mut(&mut self.moved_loops.known);
            if let Some(back) = back {
                known.moves.remove(back);
            }
            known.moves.push(LoopMoved {
                edit: *edit,
                group: *group,
                bars: *bars,
                was,
                became: self.kept.clone(),
            });
        }
        changed.then(|| Along {
            by: place.0 - at.0,
            goes_back,
            before: band.map_or(0, |(from, _)| (from.0 - at.0).max(0)),
            bars: while_on.into(),
        })
    }

    /// The song's place goes along with what it plays, and goes round the loop's bars where they are now. It's never a person who
    /// chooses a loop.
    pub fn goes_with_the_loop(&mut self, along: Along, map: TimeMap, from: Place) -> Went {
        let went = self.goes_round_it(&along, map, from);
        if !along.bars.is_empty() {
            let went_along = WentAlong {
                running: from.running,
                was: from.song,
                now: self.now().song,
                bars: along.bars,
            };
            let all = &mut self.moved_loops.along;
            all.push_back(went_along);
            if all.len() > HEARD_SOON {
                all.pop_front();
            }
        }
        went
    }

    fn goes_round_it(&mut self, along: &Along, map: TimeMap, from: Place) -> Went {
        match along.by {
            0 => self.use_map(map, from),
            by => self.goes_along(by, map, from),
        }
        let Some(band) = self.band() else {
            return match self.round() {
                None => Went::No,
                Some(_) => {
                    self.go_round(None);
                    Went::Round
                }
            };
        };
        let at = self.to_come();
        let is_there = has(band, at) || (1..=along.before).contains(&(band.0.0 - at.0));
        let went = if along.goes_back {
            // Wherever its end is now, it was about to begin again.
            self.jump(band.0, Some(band));
            Went::Elsewhere
        } else if self.round() == Some(band) {
            Went::No
        } else if is_there {
            self.go_round(Some(band));
            Went::Round
        } else {
            return Went::Outside;
        };
        match self.is_long_enough() {
            false if went == Went::No => Went::Round,
            _ => went,
        }
    }

    /// The place where nobody has heard the song yet, as the song is now: it can have gone along with the loop since. Right on
    /// the tick where it did, whoever plays the song may know that already, and then the place has its new number.
    pub fn went_along_since(&self, next: Next) -> Ticks {
        let all = self.moved_loops.along.iter();
        all.fold(next.tick, |at, one| match one.running.cmp(&next.running) {
            Ordering::Less => at,
            Ordering::Equal if at == one.was => one.now,
            Ordering::Equal => at,
            Ordering::Greater => one.bars.iter().fold(at, goes_on),
        })
    }
}
