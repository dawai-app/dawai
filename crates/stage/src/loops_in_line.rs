//! Asking for a loop: whether it can be, when it starts, and what becomes of others that are waiting. And the next bars as
//! they'll be heard, with everything that's waiting to take the song elsewhere.
use crate::looping::{Went, bars_in_words, has, whole_bars};
use crate::stage::{Cue, Item};
use crate::{Act, Landed, Looping, Loops, Place, Refused, Stage, Told, When, time_map};
use song::{LONGEST, Who};
use std::collections::{BTreeMap, BTreeSet};
use time::{Line, SHORTEST_ROUND, Ticks};

/// What to do about a loop that's too short to go round.
pub const MORE_BARS: &str = "Use more bars";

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

fn loops_in(acts: &[Act]) -> Option<Loops> {
    acts.iter().find_map(|act| match act {
        Act::Loop(loops) => Some(*loops),
        _ => None,
    })
}

impl Item {
    /// What it does about the loop. A cue has one of those at most.
    pub fn loops(&self) -> Option<Loops> {
        self.cue.as_ref().and_then(|cue| loops_in(&cue.acts))
    }
}

impl Stage {
    /// The loop there is, on or off. One that's still waiting is only in [`Stage::waiting`].
    pub fn looping(&self) -> Option<Looping> {
        let kept = self.clock.kept.as_ref()?;
        let (from, to) = self.clock.whole(kept);
        Some(Looping {
            from,
            to,
            is_on: kept.is_on,
            by: kept.by.clone(),
            switched_by: kept.switched_by.clone(),
        })
    }

    /// The whole bars that would go round by this, as things are now.
    pub fn band_of(&self, loops: Loops) -> Option<(Ticks, Ticks)> {
        match loops {
            Loops::These { from, to } => Some(whole_bars(self.time_map(), (from, to))),
            Loops::On => self.looping().map(|now| (now.from, now.to)),
            Loops::Off | Loops::Remove => None,
        }
    }

    /// What a cue that does this is called, by the bars of the song with every edit in it.
    pub fn title_of(&self, loops: Loops) -> String {
        let map = time_map(self.song.records());
        let kept = self.clock.kept.as_ref().map(|kept| kept.chosen);
        let bars = |of| bars_in_words(&map, whole_bars(&map, of));
        match (loops, kept) {
            (Loops::These { from, to }, _) => format!("loop {}", bars((from, to))),
            (Loops::On, Some(kept)) => format!("loop {}", bars(kept)),
            (Loops::Off, Some(kept)) => format!("stop looping {}", bars(kept)),
            (Loops::On, None) => "loop".into(),
            (Loops::Off, None) => "stop looping".into(),
            (Loops::Remove, _) => "remove the loop".into(),
        }
    }

    /// The bars that go round with the song in them now. A loop can be on without that: the song plays towards it, or is past it.
    /// The song's [`course`](Stage::course) says whether it comes there.
    pub fn goes_round_now(&self) -> Option<(Ticks, Ticks)> {
        self.clock.goes_round_now()
    }

    /// Whether the song stays where it is if these bars go round from this running tick on. It's by how things are now, so
    /// without what's still waiting.
    pub fn stays_in(&self, band: (Ticks, Ticks), running: Ticks) -> bool {
        let mut clock = self.clock.clone();
        clock.played_to(clock.place(running).sample);
        clock.stays_in(band)
    }

    /// When the song next goes back after a running tick, and to where, if nothing that's waiting takes it elsewhere before.
    pub fn goes_back(&self, running: Ticks) -> Option<(Ticks, Ticks)> {
        let at = self.clock.next_round(running)?;
        Some((at, self.clock.place(at).song))
    }

    /// Where the song goes on if it was heard up to here: right there, or at the loop's start if it goes back right there.
    pub fn goes_on_from(&self, at: Ticks) -> Ticks {
        self.clock.goes_on_from(at)
    }

    /// Whether a cue can do what it does about the loop, together with everything else in it.
    pub(crate) fn can_loop(&self, acts: &[Act]) -> Result<(), Refused> {
        let all = acts.iter().filter(|act| matches!(act, Act::Loop(_)));
        if all.count() > 1 {
            let wrong = "Only one part of the song can loop at a time";
            return Err(Refused::stage(wrong, "Leave one of them out"));
        }
        let Some(loops) = loops_in(acts).filter(Loops::starts) else {
            return Ok(());
        };
        if let Loops::These { from, to } = loops
            && !(Ticks(0) <= from && from < to && to <= Ticks(LONGEST))
        {
            let fix = "Name the first bar and then the last";
            return Err(Refused::stage("Those bars can't go round", fix));
        }
        let Some(band) = self.band_of(loops) else {
            return Err(Refused::stage(
                "There's no loop to turn on",
                "Say which bars",
            ));
        };
        let map = self.time_map();
        let words = bars_in_words(map, band);
        if map.seconds(band.1).0 - map.seconds(band.0).0 < SHORTEST_ROUND.0 {
            let is = if words.starts_with("bars") {
                "are"
            } else {
                "is"
            };
            let words = words.replacen('b', "B", 1);
            let wrong = format!("{words} {is} too short to loop at this tempo");
            return Err(Refused::stage(wrong, MORE_BARS));
        }
        let mut after = acts.iter().filter_map(|act| match act {
            Act::Play { from } => from.filter(|at| *at >= band.1),
            _ => None,
        });
        let Some(at) = after.next() else {
            return Ok(());
        };
        let bar = map.bar_beat(at).bar;
        let wrong = format!("Bar {bar} is after {words}, so the song would never come to them");
        Err(Refused::stage(wrong, "Leave one of them out"))
    }

    /// The same acts, so that a loop and a Play in one cue go together: the bars go round first, and then the song goes to its place,
    /// also if that's before them. If it stood still and no place was asked for, it begins at the first of them.
    pub(crate) fn loops_before_it_plays(&self, acts: &[Act]) -> Vec<Act> {
        let band = loops_in(acts).and_then(|loops| self.band_of(loops));
        let Some((first, _)) = band else {
            return acts.to_vec();
        };
        let (mut all, others): (Vec<Act>, Vec<Act>) =
            (acts.iter().cloned()).partition(|act| matches!(act, Act::Loop(_)));
        all.extend(others.into_iter().map(|act| match act {
            Act::Play { from: None } if !self.is_playing() => Act::Play { from: Some(first) },
            act => act,
        }));
        all
    }

    /// A person's loop starts at once if the song is in it, and otherwise on the next bar. For anything else it's as for an
    /// edit.
    pub(crate) fn usual_for_a_person(&self, acts: &[Act]) -> When {
        let band = loops_in(acts).and_then(|loops| self.band_of(loops));
        match band {
            Some(band) if !has(band, self.now().song) => When::Bar,
            _ => When::Now,
        }
    }

    /// One loop at most is waiting to start, and the newest is the one. Turning it off leaves one that starts before that, and so
    /// does any newer one with the stage's own, which only takes the song to where the loop's bars are now. Those that go are taken
    /// out as a whole, and whoever asked is told. But for the same moment a person's stays, and an agent's is refused.
    pub(crate) fn takes_the_place(
        &mut self,
        acts: &[Act],
        (who, person): (&Who, bool),
        moment: Option<Ticks>,
    ) -> Result<(), Refused> {
        let Some(loops) = loops_in(acts) else {
            return Ok(());
        };
        let goes = |item: &Item| {
            let is_later = |new| item.moment.is_none_or(|at| at >= new);
            loops.starts() && !item.own || moment.is_some_and(is_later)
        };
        let mut out: Vec<(u64, Who)> = vec![];
        for (number, item) in &self.queue {
            if item.loops().is_none() || !goes(item) {
                continue;
            }
            if item.person && !person && moment.is_some() && item.moment == moment {
                let by = item.who.clone();
                return Err(Refused::PersonsLoop {
                    number: *number,
                    by,
                });
            }
            out.push((*number, item.who.clone()));
        }
        let bars = self.band_of(loops);
        let bars = bars.map(|bars| bars_in_words(self.time_map(), bars));
        for (number, to) in out {
            self.queue.remove(&number);
            if to != *who {
                let (by, bars) = (who.clone(), bars.clone());
                self.tell(&to, number, Told::OtherLoop { by, bars });
            }
        }
        Ok(())
    }

    /// If the song is outside the bars that should go round, because they have moved, it goes there on the next bar line, by a cue
    /// like any other. Unless something else starts a loop by then, or turns it off. What waits for later doesn't count.
    ///
    /// Whatever can change the answer is followed by this, also in a pause: the cue then waits until the song plays on.
    pub(crate) fn goes_there_soon(&mut self) {
        if !self.clock.is_outside() {
            return;
        }
        let line = self.clock.next_line(Line::Bar, self.now().running);
        let by_then =
            |item: &Item| item.loops().is_some() && item.moment.is_some_and(|at| at <= line);
        if self.queue.values().any(|item| !item.own && by_then(item)) {
            self.queue.retain(|_, item| !item.own);
            return;
        }
        if self.queue.values().any(|item| item.own) {
            return;
        }
        let Some(kept) = self.clock.kept.clone() else {
            return;
        };
        let title = self.title_of(Loops::On);
        let acts = vec![Act::Loop(Loops::On)];
        let item = Item {
            person: kept.person,
            own: true,
            asked: When::Bar,
            cue: Some(Cue {
                title,
                acts,
                spares: BTreeSet::new(),
                units: BTreeMap::new(),
            }),
            moment: Some(line),
            ..Item::new(kept.by)
        };
        let number = self.song.new_number();
        self.queue.insert(number, item);
    }

    /// If the cue for that was taken back, the song plays on from where it is. The loop stays on, for when the song comes there.
    pub(crate) fn stays_outside(&mut self) -> Option<Landed> {
        if !self.clock.is_outside() {
            return None;
        }
        let before = self.clock.clone();
        self.clock.stays_here();
        let at = self.now();
        self.work_out_again(&before, at.running);
        Some(Landed {
            goes_round: true,
            ..Landed::nothing(at)
        })
    }

    /// Where the song will be at a running tick. If it would go back right there, but the loop is turned off at that moment, it's
    /// at the end of the loop.
    pub(crate) fn will_be_at(&self, running: Ticks) -> Place {
        let mut place = self.clock.place(running);
        let goes_off = |item: &Item| {
            let off = matches!(item.loops(), Some(Loops::Off | Loops::Remove));
            off && !item.due && item.moment == Some(running)
        };
        if self.clock.next_round(Ticks(running.0 - 1)) == Some(running)
            && self.queue.values().any(goes_off)
            // Its bars can have moved away, and then the old ones still go round.
            && let Some((_, end)) = self.clock.round()
        {
            place.song = end;
        }
        place
    }

    /// The next so many bars as they'll be heard, as things are now: with the loop, and with every loop, jump and stop that's
    /// waiting. The one that plays now isn't in it, unless it begins right here. It ends where the song stops.
    pub fn next_bars(&self, count: usize) -> Vec<NextBar> {
        let mut clock = self.clock.clone();
        // In a pause it's what Play would give.
        clock.playing = true;
        let waiting = self.queue.values().filter(|item| !item.due && item.turns());
        let mut cues: Vec<Item> = waiting.cloned().collect();
        let mut bars: Vec<NextBar> = vec![];
        let mut from = clock.now().running;
        // What goes round only does so by a cue that's still waiting.
        let mut by_a_cue = false;
        let mut went = false;
        while bars.len() < count {
            let line = clock.next_line(Line::Bar, from);
            let next = cues.iter().filter_map(|item| item.moment).min();
            let next = next.filter(|next| *next <= line);
            let at = next.unwrap_or(line).max(from);
            if next.is_some() {
                let before = clock.clone();
                clock.played_to(clock.place(at).sample);
                let is_now = |item: &Item| item.moment.is_some_and(|moment| moment <= at);
                let (now, later): (Vec<Item>, Vec<Item>) = cues.into_iter().partition(is_now);
                cues = later;
                for item in &now {
                    if item.own && !clock.is_outside() {
                        continue;
                    }
                    for act in item.acts() {
                        match act {
                            Act::Stop => return bars,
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
                for item in &mut cues {
                    (item.moment, item.missed) = self.moment_again(item, &before, &clock, at);
                }
                // Where the song has gone to, something else can be due at once.
                let more = cues.iter().any(|item| item.moment.is_some_and(|m| m <= at));
                if more || !went && clock.next_line(Line::Bar, at) != at {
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
        bars
    }
}
