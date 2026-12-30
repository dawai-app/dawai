//! Which moment something lands on, and working that out again.
use crate::clock::Clock;
use crate::stage::Item;
use crate::{Place, Refused, Stage, Told, When};
use song::{Id, Kind, Value};
use std::cmp::Reverse;
use std::num::NonZeroU32;
use time::{BarBeat, Line, Ticks, TimeMap};

/// As far ahead as bar lines are counted.
const MOST_BARS: usize = 10_000;
const FOUR: NonZeroU32 = NonZeroU32::MIN.saturating_add(3);

impl Stage {
    /// The moment something asked for now lands on. `None` if the song never gets there, because it's going round.
    pub(crate) fn work_out(&self, asked: When) -> Result<Option<Ticks>, Refused> {
        let now = self.now();
        let line = |line| Ok(Some(self.clock.next_line(line, now.running)));
        match asked {
            When::Now => Ok(Some(now.running)),
            When::Beat => line(Line::Beat),
            When::Bar => line(Line::Bar),
            When::FourBars => line(Line::Bars(FOUR)),
            When::Loop => match self.top_of_the_round(&self.clock, now.running) {
                Some(top) => Ok(Some(top)),
                None => line(Line::Bars(FOUR)),
            },
            When::AtBar(bar) => {
                let start = BarBeat { bar, beat: 1.0 };
                let start = self.clock.map().ticks_at_bar_beat(start);
                let start = start.map_err(|e| {
                    let wrong = e.to_string();
                    Refused::stage(wrong.trim_end_matches('.'), "Ask for another bar")
                })?;
                // While the song goes round, one that has just gone by can come again.
                let gone = now.song > start;
                if gone && let Some(again) = comes_round(&self.clock, start, now.running) {
                    return Ok(Some(again));
                }
                if gone {
                    let next = self.clock.next_line(Line::Bar, now.running);
                    let next = self.clock.map().bar_beat(self.clock.place(next).song).bar;
                    let wrong = format!("Bar {bar} has already gone by");
                    let fix = format!("The next one is bar {next}");
                    return Err(Refused::stage(wrong, fix));
                }
                Ok(reaches(&self.clock, start, now.running))
            }
        }
    }

    /// The moment for something whose own has gone by while its recording was loading, and whether the bar it asked
    /// for has gone by too, so that it's the next bar.
    pub(crate) fn work_out_late(&self, asked: When) -> (Option<Ticks>, bool) {
        let next_bar = || Some(self.clock.next_line(Line::Bar, self.now().running));
        match self.work_out(asked) {
            Ok(moment) => (moment, false),
            Err(_) => (next_bar(), true),
        }
    }

    /// Whether the bar it asks for is behind the song now.
    pub(crate) fn has_gone_by(&self, asked: When) -> bool {
        let start = start_of(self.clock.map(), asked);
        start.is_some_and(|start| self.now().song > start)
    }

    /// When the longest thing that's going round next comes back to its start. It's the same for whatever asks, so that what
    /// comes in by it is in step with the rest. `None` if nothing goes round.
    ///
    /// If two are equally long it's the looping bars, then the clip that was launched first, then the one with the lower id.
    fn top_of_the_round(&self, clock: &Clock, running: Ticks) -> Option<Ticks> {
        let clips = self.on_tracks.launched(self.sound());
        let clips = clips.filter_map(|(clip, since)| {
            let record = self.sound().get(clip)?;
            let time = |field| record.get(field).and_then(Value::time).map(|t| t.0);
            let (long, into) = (time("loop")?, time("from").unwrap_or(0));
            // A pause can take the clock back to before it was launched.
            let played = (running.0 - since.0).max(0);
            // One that was launched right here has to come back first.
            let left = match (into + played).rem_euclid(long) {
                0 if played > 0 => 0,
                done => long - done,
            };
            Some((long, since, clip, Ticks(since.0 + played + left)))
        });
        let clip = clips.min_by_key(|(long, since, clip, _)| (Reverse(*long), *since, *clip));
        // Only what goes round now, not bars that the song still has to come to. Their start counts if the song is right on it.
        let bars = clock.course().goes_round();
        let bars = bars.filter(|(from, _)| *from <= clock.place(running).song);
        let bars = bars.filter(|(from, to)| clip.is_none_or(|(long, ..)| to.0 - from.0 >= long));
        match bars {
            Some((from, _)) => comes_round(clock, from, running),
            None => clip.map(|(.., top)| top),
        }
    }

    /// Gives everything that's waiting its moment again, after the song's course has changed at this running tick.
    pub(crate) fn work_out_again(&mut self, before: &Clock, running: Ticks) {
        // Once what goes round is the loop, or nothing, there's nowhere to take the song.
        if !self.clock.is_outside() {
            self.queue.retain(|_, item| !item.own);
        }
        let mut moved = vec![];
        for (number, item) in self.queue.iter().filter(|(_, item)| !item.due) {
            let (moment, missed) = self.moment_again(item, before, &self.clock, running);
            let from = item.moment.map(|at| before.place(at));
            let to = moment.map(|at| self.clock.place(at));
            let bar = |clock: &Clock, at: Option<Place>| at.map(|at| clock.map().bar_beat(at.song));
            let (was, is) = (bar(before, from), bar(&self.clock, to));
            let went_by = missed && !item.missed;
            // With a new signature the same place can be in another bar.
            if from != to || was != is || went_by {
                let what = match item.asked {
                    When::AtBar(bar) if went_by => Told::WentBy { bar, to },
                    _ => Told::Moved { from, to, was, is },
                };
                moved.push((*number, (moment, missed), what));
            }
        }
        for (number, new, what) in moved {
            let item = self.queue.get_mut(&number).expect("it's in the queue");
            (item.moment, item.missed) = new;
            // Nobody asked for one that the stage made itself.
            if !item.own {
                let who = item.who.clone();
                self.tell(&who, number, what);
            }
        }
        let mut taken_back = std::mem::take(&mut self.taken_back);
        taken_back.retain(|_, items| {
            items.retain(|item| item.moment.is_none_or(|at| at > running));
            !items.is_empty()
        });
        for item in taken_back.values_mut().flatten() {
            (item.moment, item.missed) = self.moment_again(item, before, &self.clock, running);
        }
        self.taken_back = taken_back;
    }

    /// The moment of one that's waiting by another course than before, both as they are at this running tick. And whether the
    /// bar it asked for is behind for good, so that it's the next bar.
    pub(crate) fn moment_again(
        &self,
        item: &Item,
        before: &Clock,
        clock: &Clock,
        running: Ticks,
    ) -> (Option<Ticks>, bool) {
        let bars_to_go = || bar_lines(before, running, item.moment.unwrap_or(running)).max(1);
        let after = |bars: usize| {
            let mut at = clock.next_line(Line::Bar, running);
            for _ in 1..bars {
                at = clock.next_line(Line::Bar, Ticks(at.0 + 1));
            }
            at
        };
        let asked = if item.missed { When::Bar } else { item.asked };
        let moment = match asked {
            When::Now => running,
            When::Beat => clock.next_line(Line::Beat, running),
            When::Bar | When::FourBars => after(bars_to_go()),
            When::Loop => {
                let top = self.top_of_the_round(clock, running);
                top.unwrap_or_else(|| after(bars_to_go()))
            }
            When::AtBar(_) => {
                let Some(start) = start_of(clock.map(), asked) else {
                    return (None, false);
                };
                if !item.next_time {
                    return (reaches(clock, start, running), false);
                }
                match comes_round(clock, start, running) {
                    Some(again) => again,
                    // It doesn't come again, and nothing waits for ever.
                    None => return (Some(clock.next_line(Line::Bar, running)), true),
                }
            }
        };
        (Some(moment), item.missed)
    }
}

/// Where the bar begins that this asks for.
fn start_of(map: &TimeMap, asked: When) -> Option<Ticks> {
    let When::AtBar(bar) = asked else {
        return None;
    };
    map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 }).ok()
}

/// The first time the song is at or past a place.
fn reaches(clock: &Clock, start: Ticks, running: Ticks) -> Option<Ticks> {
    clock.find(running, |from, _| Some(from.max(start)))
}

/// The next time the song is right at a place.
fn comes_round(clock: &Clock, start: Ticks, running: Ticks) -> Option<Ticks> {
    clock.find(running, |from, _| (from <= start).then_some(start))
}

/// Whether every moment is worked out again when a change of this lands. A new signature moves the bars, and with a new
/// tempo the length of a launched clip's loop is looked up as it sounds then.
pub(crate) fn moves_moments(id: Id) -> bool {
    matches!(id.kind(), Kind::Tempo | Kind::Signature)
}

/// How many bar lines there are from one running tick to another, with both counted.
fn bar_lines(clock: &Clock, from: Ticks, to: Ticks) -> usize {
    let first = clock.next_line(Line::Bar, from);
    let next = |at: &Ticks| Some(clock.next_line(Line::Bar, Ticks(at.0 + 1)));
    let lines = std::iter::successors(Some(first), next);
    lines.take(MOST_BARS).take_while(|at| *at <= to).count()
}
