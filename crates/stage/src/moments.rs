//! Which moment something lands on, and working that out again.
use crate::clock::Clock;
use crate::stage::Item;
use crate::{OnTrack, Place, Refused, Stage, Told, When};
use song::{Id, Kind, Value};
use std::num::NonZeroU32;
use time::{BarBeat, Line, Ticks, TimeMap};

/// As far ahead as bar lines are counted.
const MOST_BARS: usize = 10_000;
const FOUR: NonZeroU32 = NonZeroU32::MIN.saturating_add(3);

impl Stage {
    /// The moment something asked for now lands on. `None` if the song never gets there, because it's going round.
    pub(crate) fn work_out(&self, asked: When, clips: &[Id]) -> Result<Option<Ticks>, Refused> {
        let now = self.now();
        let line = |line| Ok(Some(self.clock.next_line(line, now.running)));
        match asked {
            When::Now => Ok(Some(now.running)),
            When::Beat => line(Line::Beat),
            When::Bar => line(Line::Bar),
            When::FourBars => line(Line::Bars(FOUR)),
            When::Loop => {
                let end = self.end_of_loop(&self.clock, clips, now);
                end.map(Some).ok_or_else(|| {
                    let wrong = "None of the clips this touches is playing";
                    Refused::stage(wrong, "Ask for bar instead of loop")
                })
            }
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
    pub(crate) fn work_out_late(&self, asked: When, clips: &[Id]) -> (Option<Ticks>, bool) {
        let next_bar = || Some(self.clock.next_line(Line::Bar, self.now().running));
        match self.work_out(asked, clips) {
            Ok(moment) => (moment, false),
            Err(_) => (next_bar(), true),
        }
    }

    /// Whether the bar it asks for is behind the song now.
    pub(crate) fn has_gone_by(&self, asked: When) -> bool {
        let start = start_of(self.clock.map(), asked);
        start.is_some_and(|start| self.now().song > start)
    }

    /// Where the longest of these clips that's playing next comes to the end of its loop.
    fn end_of_loop(&self, clock: &Clock, clips: &[Id], now: Place) -> Option<Ticks> {
        let ends = clips.iter().filter_map(|clip| {
            let record = self.sound().get(*clip)?;
            let time = |field| record.get(field).and_then(Value::time).map(|t| t.0);
            let (long, into) = (time("loop")?, time("from").unwrap_or(0));
            // How much is left of a loop, once this much of the clip has been played.
            let left = |played: i64| match (into + played).rem_euclid(long) {
                0 if played > 0 => 0,
                done => long - done,
            };
            match self.on_tracks.of(record.owner()?) {
                OnTrack::Clip {
                    clip: launched,
                    since,
                    ..
                } if launched == clip => {
                    let played = now.running.0 - since.0;
                    return (played >= 0).then(|| (long, Ticks(now.running.0 + left(played))));
                }
                // The timeline runs on silently underneath.
                OnTrack::Clip { .. } | OnTrack::Nothing { .. } => return None,
                OnTrack::Timeline => {}
            }
            let played = now.song.0 - time("at")?;
            let rest = time("for")? - played;
            if played < 0 || rest <= 0 {
                return None;
            }
            // Going round starts it again, so that's an end too.
            let end = Ticks(now.running.0 + left(played).min(rest));
            let round = clock.next_round(now.running);
            Some((long, round.map_or(end, |round| round.min(end))))
        });
        ends.max_by_key(|(long, _)| *long).map(|(_, end)| end)
    }

    /// Gives everything that's waiting its moment again, after the song's course has changed at this running tick.
    pub(crate) fn work_out_again(&mut self, before: &Clock, running: Ticks) {
        // Once the loop is off, or the song is in it, there's nowhere to take the song.
        if !self.clock.is_outside() {
            self.queue.retain(|_, item| !item.own);
        }
        let mut moved = vec![];
        for (number, item) in self.queue.iter().filter(|(_, item)| !item.due) {
            let (moment, missed) = self.moment_again(item, before, &self.clock, running);
            let from = item.moment.map(|at| before.place(at));
            let to = moment.map(|at| self.clock.place(at));
            let went_by = missed && !item.missed;
            if from != to || went_by {
                let what = match item.asked {
                    When::AtBar(bar) if went_by => Told::WentBy { bar, to },
                    _ => Told::Moved { from, to },
                };
                moved.push((*number, (moment, missed), what));
            }
        }
        for (number, new, what) in moved {
            let item = self.queue.get_mut(&number).expect("it's in the queue");
            (item.moment, item.missed) = new;
            let who = item.who.clone();
            self.tell(&who, number, what);
        }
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
                let end = self.end_of_loop(clock, &item.clips, clock.place(running));
                end.unwrap_or_else(|| after(bars_to_go()))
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
/// tempo the end of a loop is looked up in the clip as it sounds then.
pub(crate) fn moves_moments(id: Id) -> bool {
    matches!(id.kind(), Kind::Tempo | Kind::Signature)
}

/// Whether that can give something that asked for this another moment. A new tempo leaves the bars where they are.
pub(crate) fn can_move(asked: When, by: Id) -> bool {
    by.kind() == Kind::Signature || asked == When::Loop && moves_moments(by)
}

/// How many bar lines there are from one running tick to another, with both counted.
fn bar_lines(clock: &Clock, from: Ticks, to: Ticks) -> usize {
    let first = clock.next_line(Line::Bar, from);
    let next = |at: &Ticks| Some(clock.next_line(Line::Bar, Ticks(at.0 + 1)));
    let lines = std::iter::successors(Some(first), next);
    lines.take(MOST_BARS).take_while(|at| *at <= to).count()
}
