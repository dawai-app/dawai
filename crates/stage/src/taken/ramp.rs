//! Ramps: a setting goes from where it is to another value, evenly on its own scale, and stays there.
use super::{Line, Taker, setting};
use crate::said::Long;
use crate::stage::Item;
use crate::{Act, Stage, Told};
use song::{Hold, Id, Records, Scale, Who};
use std::collections::BTreeMap;
use time::{BarBeat, Ticks};

/// The ramps of one moment. They begin once everything else of that moment is done, so a ramp together with a launch, or with
/// turning automation on, is a ramp. Of two for one setting the last one asked for counts.
#[derive(Default)]
pub(crate) struct Ramps {
    /// Where each setting was heard just before this moment, and in which unit. What lands here, or takes the song elsewhere,
    /// doesn't count.
    was: BTreeMap<(Id, String), (&'static str, f32)>,
    begin: BTreeMap<(Id, String), Ramp>,
}

struct Ramp {
    cue: u64,
    who: Who,
    to: f64,
    unit: Option<&'static str>,
    over: Long,
}

/// Whether a ramp can bring a setting there. A choice or a switch has nothing between two values.
pub(crate) fn can_ramp(records: &Records, node: Id, id: &str, to: f64) -> bool {
    setting(records, node, id).is_some_and(|setting| {
        let is_in_range = match setting.holds {
            Hold::Number { low, high } => (low..=high).contains(&to),
            Hold::Whole { low, high } => (low as f64..=high as f64).contains(&to),
            _ => false,
        };
        is_in_range && setting.scale != Scale::Never
    })
}

/// What the numbers in these ramps are in.
pub(crate) fn units(records: &Records, acts: &[Act]) -> BTreeMap<(Id, String), &'static str> {
    let ramps = acts.iter().filter_map(|act| match act {
        Act::Ramp {
            node, setting: id, ..
        } => {
            let unit = setting(records, *node, id)?.unit;
            Some(((*node, id.clone()), unit))
        }
        _ => None,
    });
    ramps.collect()
}

impl Ramps {
    pub fn asked(&mut self, number: u64, item: &Item, act: &Act) {
        let Act::Ramp {
            node,
            setting,
            to,
            over,
        } = act
        else {
            return;
        };
        let which = (*node, setting.clone());
        let units = item.cue.as_ref().map(|cue| &cue.units);
        let ramp = Ramp {
            cue: number,
            who: item.who.clone(),
            to: *to,
            unit: units.and_then(|units| units.get(&which).copied()),
            over: *over,
        };
        self.begin.insert(which, ramp);
    }

    /// The settings that this cue has a ramp for.
    pub fn of(&self, number: u64) -> impl Iterator<Item = (Id, String)> + '_ {
        let all = self.begin.iter();
        all.filter(move |(_, ramp)| ramp.cue == number)
            .map(|(which, _)| which.clone())
    }
}

impl Stage {
    /// For the ramps that are due, before anything else of this moment is done.
    pub(crate) fn ramps_that_are_due(&self) -> Ramps {
        let due = self.queue.values().filter(|item| item.due);
        let acts = due.flat_map(|item| item.cue.iter().flat_map(|cue| &cue.acts));
        let was = acts.filter_map(|act| match act {
            Act::Ramp { node, setting, .. } => {
                let is = self.is_at(*node, setting)?;
                Some(((*node, setting.clone()), (self.unit(*node, setting)?, is)))
            }
            _ => None,
        });
        Ramps {
            was: was.collect(),
            begin: BTreeMap::new(),
        }
    }

    /// Everything else of this moment is done, a jump too. Gives the settings that have a ramp now.
    pub(crate) fn begin(&mut self, ramps: Ramps) -> Vec<(Id, String)> {
        let (now, mut began) = (self.now(), vec![]);
        for (which, ramp) in ramps.begin {
            let (node, id) = &which;
            let is_held = self
                .hand_on(*node, id)
                .is_some_and(|hand| *hand != ramp.who);
            if is_held {
                continue;
            }
            // 30 % of one node would be 30 dB of the next.
            let unit = self.unit(*node, id);
            if unit.is_none() || unit != ramp.unit || !can_ramp(self.sound(), *node, id, ramp.to) {
                let (node, setting) = which;
                self.tell(&ramp.who, ramp.cue, Told::RampDoesntFit { node, setting });
                continue;
            }
            // What has only just come into the song was nowhere before, nor was a setting whose node was swapped here for one that
            // has it in another unit.
            let was = ramps.was.get(&which);
            let was = was.filter(|(was_in, _)| Some(*was_in) == unit);
            let Some(from) = was.map(|(_, was)| *was).or_else(|| self.is_at(*node, id)) else {
                continue;
            };
            let long = self.long(ramp.over, now.song);
            let by = Taker::Ramp {
                cue: ramp.cue,
                from: (now.running, from.into()),
                to: (Ticks(now.running.0 + long.0), ramp.to),
            };
            if self.takes(*node, id, by, &ramp.who) {
                began.push(which);
            }
        }
        began
    }

    /// So many bars end on the line of a bar if they begin on one, whatever signatures come between.
    pub(crate) fn long(&self, over: Long, from: Ticks) -> Ticks {
        let map = self.time_map();
        let line = |bar| map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
        match over {
            Long::Ticks(ticks) => ticks,
            Long::Bars(bars) => {
                let bar = map.bar_beat(from).bar;
                match (line(bar), line(bar + i64::from(bars))) {
                    (Ok(first), Ok(last)) => Ticks(last.0 - first.0),
                    // There's no such bar in any song, so it was refused before.
                    _ => Ticks(0),
                }
            }
        }
    }

    /// Ends a ramp that's still on its way, right where it is. Says whether there was one. While its node is swapped for one that
    /// has the setting in another unit, there's none: it's not in the list either, and is back once the swap is undone.
    pub(crate) fn ends_ramp(&mut self, node: Id, id: &str) -> bool {
        let now = self.now().running;
        let (Some(is), Some(now_in)) = (self.is_at(node, id), self.unit(node, id)) else {
            return false;
        };
        match self.taken.0.get_mut(&(node, id.to_string())) {
            Some(Line {
                by: Taker::Ramp { from, to, .. },
                means,
                ..
            }) if means.unit == now_in && now < to.0 => {
                (*from, *to) = ((now, is.into()), (now, is.into()));
                true
            }
            _ => false,
        }
    }
}
