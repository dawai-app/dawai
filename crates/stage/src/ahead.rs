//! What's to come, as things are now: the song goes on through every loop, jump and stop that's waiting, up to where it stops. The
//! next bars and the list of what waits both go by it, so they always say the same.
//!
//! **The song's end is as it will be by then.** An edit that waits can move it, and a launch can keep the song going past it, each
//! from its own moment on. `ends` has the rules for that. A new tempo or signature that waits doesn't count yet.
use crate::clock::Clock;
use crate::ends::{EndToCome, Going, MOVES_IT, moves_the_end, stops_by};
use crate::looping::{Went, whole_bars};
use crate::stage::Item;
use crate::{Act, Stage};
use std::collections::BTreeSet;
use time::{Line, Ticks};

/// One of the next bars, as they'll be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextBar {
    pub bar: i64,
    /// How long the whole bar is. Less of it is heard if the song goes elsewhere before its end.
    pub long: Ticks,
    /// The running tick it starts on.
    pub running: Ticks,
    /// It doesn't follow the bar before it: the song goes back right here, or elsewhere.
    pub goes: bool,
    /// And only does so because of something that's still waiting.
    pub waits: bool,
}

/// How the song goes on.
struct Ahead {
    bars: Vec<NextBar>,
    too_late: Option<TooLate>,
}

/// The song stops by itself before these get their turn.
#[derive(Clone, Debug)]
pub(crate) struct TooLate {
    pub numbers: BTreeSet<u64>,
    /// Where in the song it stops.
    pub ends: Ticks,
}

impl TooLate {
    fn new(waiting: &[(u64, Item)], ends: Ticks) -> TooLate {
        // One without a moment is for a bar that a loop keeps the song from.
        let left = waiting.iter().filter(|(_, item)| item.moment.is_some());
        TooLate {
            numbers: left.map(|(number, _)| *number).collect(),
            ends,
        }
    }
}

impl Stage {
    /// The next so many bars as they'll be heard, as things are now: with the loop, and with every loop, jump and stop that's
    /// waiting. The one that plays now isn't in it, unless it begins right here. It ends where the song stops, also by itself.
    pub fn next_bars(&self, count: usize) -> Vec<NextBar> {
        let counts = |number: &u64, item: &Item| {
            item.turns() || item.acts().any(Going::is_changed_by) || self.moves_the_end(*number)
        };
        self.goes_on(counts, Some(count)).bars
    }

    /// What's waiting that the song stops before, by itself, and where in the song that is. It's only for saying so: what waits
    /// keeps its moment, and lands on it if the end moves on by then.
    ///
    /// While nothing plays it's as Play would go. If it isn't sure, there's nothing: a time that turns out wrong does less harm than
    /// someone giving up on what would have come.
    pub(crate) fn too_late(&self) -> Option<TooLate> {
        let moves_it = |number: &u64, item: &Item| {
            item.acts().any(Going::is_changed_by) || self.moves_the_end(*number)
        };
        // Most of the time a look is enough.
        let last = self.queue.values().filter(|item| !item.due);
        let last = last.filter_map(|item| item.moment).max()?;
        let is_before = |stop: Option<Ticks>| stop.is_none_or(|stop| last <= stop);
        let turns = |(number, item): (&u64, &Item)| item.turns() || moves_it(number, item);
        if self.is_playing() && is_before(self.stops_on()) && !self.queue.iter().any(turns) {
            return None;
        }
        // Nobody knows when these land.
        let files = self.landing.files_to_come();
        let mut open = self.queue.iter().filter(|(number, item)| {
            item.due || files.get(*number).is_some_and(|files| !files.is_empty())
        });
        if open.any(|(number, item)| moves_it(number, item)) {
            return None;
        }
        self.goes_on(|_, _| true, None).too_late
    }

    fn moves_the_end(&self, number: u64) -> bool {
        self.landing
            .still_to_do_to(MOVES_IT, number)
            .any(moves_the_end)
    }

    /// Goes on for so many bars, or else until nothing is left to land or the song stops. `counts`: what's looked at of all that waits.
    fn goes_on(&self, counts: impl Fn(&u64, &Item) -> bool, bars_to_go: Option<usize>) -> Ahead {
        let mut clock = self.clock.clone();
        let waiting = self.queue.iter().filter(|(_, item)| !item.due);
        let waiting = waiting.filter(|(number, item)| counts(number, item));
        let mut waiting: Vec<(u64, Item)> = waiting.map(|(n, item)| (*n, item.clone())).collect();
        if !clock.playing {
            // It's what Play would give.
            let before = clock.clone();
            clock.goes_to(self.play_begins_at());
            clock.playing = true;
            let at = clock.now().running;
            for (_, item) in &mut waiting {
                (item.moment, item.missed) = self.moment_again(item, &before, &clock, at);
            }
        }
        let edits = waiting.iter().filter(|(_, item)| item.cue.is_none());
        let mut end = EndToCome::new(self, edits.map(|(number, _)| *number));
        let mut going = Going::now(self);
        let mut bars: Vec<NextBar> = vec![];
        let mut from = clock.now().running;
        // What goes round only does so by a cue that's still waiting.
        let mut by_a_cue = false;
        let mut went = false;
        while bars_to_go.is_none_or(|count| bars.len() < count) {
            let line = bars_to_go.map(|_| clock.next_line(Line::Bar, from));
            let next = waiting.iter().filter_map(|(_, item)| item.moment).min();
            let next = next.filter(|next| line.is_none_or(|line| *next <= line));
            let Some(at) = next.or(line).map(|at| at.max(from)) else {
                break;
            };
            let stops = |clock: &Clock, end: &EndToCome, going: &Going| {
                stops_by(clock, end.is_at().filter(|_| !going.keeps_it()))
            };
            // What's due right at the end lands first. A bar that would begin there isn't heard.
            let stop = stops(&clock, &end, &going);
            let is_over = stop.filter(|stop| *stop < at || *stop == at && next.is_none());
            if let Some(stop) = is_over {
                let too_late = Some(TooLate::new(&waiting, clock.place(stop).song));
                return Ahead { bars, too_late };
            }
            if next.is_some() {
                let before = clock.clone();
                clock.played_to(clock.place(at).sample);
                let is_now =
                    |(_, item): &(u64, Item)| item.moment.is_some_and(|moment| moment <= at);
                let (now, later): (Vec<_>, Vec<_>) = waiting.into_iter().partition(is_now);
                waiting = later;
                // As the stage lands them: the edits first.
                for (number, _) in now.iter().filter(|(_, item)| item.cue.is_none()) {
                    end.lands(self, *number);
                }
                for (_, item) in &now {
                    if item.own && !clock.is_outside() {
                        continue;
                    }
                    for act in item.acts() {
                        going.does(self, act);
                        match act {
                            Act::Stop => {
                                let too_late = None;
                                return Ahead { bars, too_late };
                            }
                            Act::Play { from: Some(to) } => {
                                clock.goes_to(*to);
                                went = true;
                            }
                            Act::Loop(loops) => {
                                let does = clock.loops(*loops, &item.who, item.person);
                                went |= does == Went::Elsewhere;
                                by_a_cue |= does != Went::No;
                            }
                            _ => {}
                        }
                    }
                }
                if now.iter().any(|(_, item)| item.turns()) {
                    for (_, item) in &mut waiting {
                        (item.moment, item.missed) = self.moment_again(item, &before, &clock, at);
                    }
                }
                // As in the stage, it's over right here if the song has gone past its end, before what else is due there.
                if stops(&clock, &end, &going).is_some_and(|stop| stop <= at) {
                    let too_late = Some(TooLate::new(&waiting, clock.place(at).song));
                    return Ahead { bars, too_late };
                }
                // Where it has gone to, something else can be due at once.
                if (waiting.iter()).any(|(_, item)| item.moment.is_some_and(|m| m <= at)) {
                    from = at;
                    continue;
                }
                if bars_to_go.is_none() || !went && clock.next_line(Line::Bar, at) != at {
                    from = at;
                    continue;
                }
            }
            let song = clock.place(at).song;
            let goes_back = clock.next_round(Ticks(at.0 - 1)) == Some(at);
            let (start, end) = whole_bars(clock.map(), (song, Ticks(song.0 + 1)));
            bars.push(NextBar {
                bar: clock.map().bar_beat(song).bar,
                long: Ticks(end.0 - start.0),
                running: at,
                goes: went || goes_back,
                waits: went || goes_back && by_a_cue,
            });
            from = Ticks(at.0 + 1);
            went = false;
        }
        let too_late = None;
        Ahead { bars, too_late }
    }
}
