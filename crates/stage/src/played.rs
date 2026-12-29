//! Which whole bars of the song were played since a change landed. An agent asks that to know whether anyone
//! can have heard it. "The log" in plan/core.md has the rules.
use crate::{Stage, time_map};
use song::Who;
use std::collections::HashSet;
use time::{Line, Ticks, TimeMap};

/// Since when the bars in a [`PlayedSince`] count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    /// Since the change landed.
    Landed,
    /// It landed longer ago than the log goes back, so it's as far as that goes: ten minutes of playing.
    TooLongAgo,
    /// It was in the song already when that was opened.
    Opened,
}

/// See [`Stage::played_since`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayedSince {
    pub since: Since,
    /// Each once, as the song has them now, and the one that was played last comes last.
    pub bars: Vec<i64>,
}

/// The whole bars in this stretch of the song.
fn whole_bars(map: &TimeMap, from: i64, to: i64) -> Vec<i64> {
    let next = |at| map.next(Line::Bar, Ticks(at)).0;
    let (mut all, mut line) = (vec![], next(from));
    loop {
        let end = next(line + 1);
        if end > to {
            return all;
        }
        all.push(map.bar_beat(Ticks(line)).bar);
        line = end;
    }
}

impl Stage {
    /// Of the edits and undos by this one that aren't undone, the one that landed last. That needn't be the newest: one can
    /// wait, and land after it.
    pub fn last_landed_by(&self, who: &Who) -> Option<u64> {
        let counts = |number: &u64| {
            let change = self.song.change(*number);
            change.is_some_and(|c| c.by.who == *who) && self.song.undone_by(*number).is_none()
        };
        let landed = self.log_from_the_newest().flat_map(|noted| {
            let edits = noted.landed.iter().rev();
            edits.flat_map(|together| together.edits.iter().rev())
        });
        let mut landed = landed.copied();
        landed.find(counts).or_else(|| {
            let is_old = |number: &u64| *number <= self.opened_with.max(self.log.gone);
            let all = self.song.since(0).rev().map(|change| change.number);
            let mut old = all.skip_while(|number| !is_old(number));
            old.find(|number| counts(number) && !self.queue.contains_key(number))
        })
    }

    /// The whole bars that were played since this change landed, up to the running tick that's heard now. A bar
    /// counts if all of it was played in one go: a pause in the middle doesn't break it, and a jump does. `None` if the change
    /// hasn't landed, or never did.
    pub fn played_since(&self, number: u64, now: Ticks) -> Option<PlayedSince> {
        let all = &self.log.all;
        let reach = self.log_goes_back_to();
        let too_long_ago = (Since::TooLongAgo, reach);
        let has_it = |noted: &crate::Noted| {
            let mut landed = noted.landed.iter();
            landed.any(|together| together.edits.contains(&number))
        };
        let (since, from) = match all.iter().rposition(has_it) {
            Some(at) => {
                // The clock can have gone back since then, by what nobody heard. The change stayed landed.
                let running = all.range(at..).map(|noted| noted.at.running).min();
                match running.filter(|running| *running >= reach) {
                    Some(running) => (Since::Landed, running),
                    None => too_long_ago,
                }
            }
            None if self.queue.contains_key(&number) => return None,
            None if number <= self.log.gone => too_long_ago,
            None if number > self.opened_with => return None,
            None if reach > Ticks(0) => too_long_ago,
            None => (Since::Opened, reach),
        };
        Some(PlayedSince {
            since,
            bars: self.bars_played(from, now),
        })
    }

    fn bars_played(&self, from: Ticks, now: Ticks) -> Vec<i64> {
        // What was played in one go: from, to, and how much further the running clock is than the song. The newest first.
        let mut runs: Vec<(i64, i64, i64)> = vec![];
        self.passes_back(now, from.0, |passes, _| {
            for pass in passes.into_iter().rev() {
                match runs.last_mut() {
                    Some((from, _, apart)) if *from == pass.to && *apart == pass.apart => {
                        *from = pass.from;
                    }
                    _ => runs.push((pass.from, pass.to, pass.apart)),
                }
            }
            true
        });
        let map = time_map(self.song.records());
        let (mut seen, mut bars) = (HashSet::new(), vec![]);
        for (from, to, apart) in runs {
            let here = whole_bars(&map, from - apart, to - apart).into_iter();
            bars.extend(here.rev().filter(|bar| seen.insert(*bar)));
        }
        bars.reverse();
        bars
    }
}
