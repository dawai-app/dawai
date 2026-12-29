//! Some bars of the song that go round while people and agents work on them. There's one loop for everybody. It's kept beside
//! the song, also while it's off, and is never saved in it, undone or exported. "Looping some bars" in plan/core.md has the
//! rules.
//!
//! **It stays on until somebody turns it off,** also with the song outside it. From before it the song plays into it and goes round,
//! and from after it on to the end. So whether it's on is one question, and whether the song goes round now is another:
//! [`Clock::goes_round_now`]. `loops_in_line` has what becomes of a loop that's still waiting.
use crate::clock::Clock;
use song::Who;
use time::{BarBeat, Line, Ticks, TimeMap};

/// What can be done about the loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loops {
    /// What's from here to there goes round, out to whole bars.
    These {
        from: Ticks,
        to: Ticks,
    },
    /// The one that's off goes round again.
    On,
    /// The song plays on through its end. It's kept, to be turned on again.
    Off,
    Remove,
}

impl Loops {
    /// Whether something goes round after this.
    pub fn starts(&self) -> bool {
        matches!(self, Loops::These { .. } | Loops::On)
    }
}

/// The loop there is, on or off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looping {
    /// Whole bars, by the signatures that are sounding: the start of the first, and the end of the last.
    pub from: Ticks,
    pub to: Ticks,
    pub is_on: bool,
    /// Who chose these bars.
    pub by: Who,
    /// Who last turned it on or off. Nobody, if it went off because a new tempo made it too short.
    pub switched_by: Option<Who>,
}

/// The loop as the clock keeps it.
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    /// The place that was chosen. The whole bars are worked out from it each time, so another signature and back gives the same.
    pub chosen: (Ticks, Ticks),
    pub is_on: bool,
    pub by: Who,
    pub person: bool,
    pub switched_by: Option<Who>,
}

/// What came of it for the song's course.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Went {
    /// Nothing did.
    No,
    /// The song stays where it is, and what goes round is another.
    Round,
    /// The song goes elsewhere.
    Elsewhere,
    /// The loop's bars have moved away from under the song. What went round still does, until it can go there.
    Outside,
}

pub(crate) fn has((from, to): (Ticks, Ticks), at: Ticks) -> bool {
    (from..to).contains(&at)
}

/// The bars that any of this is in.
pub(crate) fn whole_bars(map: &TimeMap, (from, to): (Ticks, Ticks)) -> (Ticks, Ticks) {
    let bar = map.bar_beat(from).bar;
    let start = map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
    (start.unwrap_or(from), map.next(Line::Bar, to))
}

/// `bars 17-20`, or `bar 17`.
pub fn bars_in_words(map: &TimeMap, (from, to): (Ticks, Ticks)) -> String {
    let first = map.bar_beat(from).bar;
    let last = map.bar_beat(Ticks(to.0 - 1).max(from)).bar;
    match first == last {
        true => format!("bar {first}"),
        false => format!("bars {first}-{last}"),
    }
}

impl Clock {
    pub fn whole(&self, kept: &Kept) -> (Ticks, Ticks) {
        whole_bars(self.map(), kept.chosen)
    }

    /// The loop's bars, while it's on. The song can be outside them.
    pub fn band(&self) -> Option<(Ticks, Ticks)> {
        let kept = self.kept.as_ref().filter(|kept| kept.is_on)?;
        Some(self.whole(kept))
    }

    /// The bars that go round with the song in them now. Not if it only plays towards them.
    pub fn goes_round_now(&self) -> Option<(Ticks, Ticks)> {
        let round = self.course().goes_round();
        round.filter(|(from, _)| *from <= self.to_come())
    }

    /// The loop's bars have moved away from under the song, and it still has to go there. What went round goes on until then.
    pub fn is_outside(&self) -> bool {
        let band = self.band();
        band.is_some() && self.round() != band
    }

    /// The first tick that's still to come. Right where the song goes back, that's the end it goes back from.
    pub fn to_come(&self) -> Ticks {
        self.course().next(self.played(), self.map()).tick
    }

    /// It goes back right here.
    pub fn is_going_back(&self) -> bool {
        let goes = self.course().goes_round();
        goes.is_some_and(|(_, to)| to == self.to_come())
    }

    /// Whether these bars can go round without the song going elsewhere.
    pub fn stays_in(&self, band: (Ticks, Ticks)) -> bool {
        let at = self.to_come();
        has(band, at) || at == band.1 && self.is_going_back()
    }

    /// Does it now.
    pub fn loops(&mut self, what: Loops, by: &Who, person: bool) -> Went {
        match what {
            Loops::These { from, to } => {
                let kept = Kept {
                    chosen: (from, to),
                    is_on: true,
                    by: by.clone(),
                    person,
                    switched_by: Some(by.clone()),
                };
                let band = self.whole(&kept);
                if self.band() == Some(band) && self.is_there(band) {
                    // The same bars now, but not always by another signature, and the newest is what was meant.
                    self.kept
                        .iter_mut()
                        .for_each(|was| was.chosen = kept.chosen);
                    return Went::No;
                }
                self.kept = Some(kept);
                self.moved_loops.another_is_chosen();
                self.takes_the_band()
            }
            Loops::On => {
                let is_there = self.band().is_some_and(|band| self.is_there(band));
                let Some(kept) = &mut self.kept else {
                    return Went::No;
                };
                if !kept.is_on {
                    (kept.is_on, kept.switched_by) = (true, Some(by.clone()));
                } else if is_there {
                    return Went::No;
                }
                self.takes_the_band()
            }
            Loops::Off => self.goes_off(Some(by)),
            Loops::Remove => {
                let went = self.goes_off(Some(by));
                self.kept = None;
                self.moved_loops.another_is_chosen();
                went
            }
        }
    }

    /// Nothing is left to do for these bars to go round: the song is in them, or stands still.
    fn is_there(&self, band: (Ticks, Ticks)) -> bool {
        self.round() == Some(band) && (!self.playing || self.stays_in(band))
    }

    /// The song stays where it is and plays on. Right where it would go back, it doesn't any more.
    fn goes_off(&mut self, by: Option<&Who>) -> Went {
        let Some(kept) = self.kept.as_mut().filter(|kept| kept.is_on) else {
            return Went::No;
        };
        (kept.is_on, kept.switched_by) = (false, by.cloned());
        self.go_round(None);
        Went::Round
    }

    /// Goes round the loop's bars from now on. If the song plays elsewhere it goes to the first. If it stands still it stays
    /// where it is.
    fn takes_the_band(&mut self) -> Went {
        let Some(band) = self.band() else {
            return Went::No;
        };
        if !self.is_long_enough() {
            return Went::Round;
        }
        if self.playing && !self.stays_in(band) {
            self.jump(band.0, Some(band));
            return Went::Elsewhere;
        }
        self.go_round(Some(band));
        Went::Round
    }

    /// The loop's bars go round once the song comes there, and it stays where it is. After them it never does.
    pub fn stays_here(&mut self) -> Went {
        let was = self.round();
        self.is_long_enough();
        let band = self.band();
        if self.round() != band {
            self.go_round(band);
        }
        match self.round() == was {
            true => Went::No,
            false => Went::Round,
        }
    }

    /// What's too short never goes round, so the song would leave it. Then it goes off.
    pub fn is_long_enough(&mut self) -> bool {
        let band = self.band();
        let is = band.is_none_or(|band| self.course().is_long_enough(band, self.map()));
        if !is {
            self.goes_off(None);
        }
        is
    }

    /// The signatures or tempos have changed, so its bars can be other ones.
    pub fn keeps_the_band(&mut self) -> Went {
        let Some(band) = self.band() else {
            return Went::No;
        };
        if !self.is_long_enough() {
            return Went::Round;
        }
        let goes_back = self.is_going_back();
        if self.round() == Some(band) {
            Went::No
        } else if self.goes_round_now().is_none() {
            // Nothing went round here, so nothing takes the song elsewhere.
            self.stays_here()
        } else if goes_back && self.round().is_some_and(|(_, to)| to != band.1) {
            // It still goes back here, and not on to where the last bar ends now.
            self.jump(band.0, Some(band));
            Went::Elsewhere
        } else if goes_back || self.to_come() < band.1 {
            // It can be a little before the first of them. Then it's there within a bar, as long as the bars were.
            self.stays_here()
        } else {
            Went::Outside
        }
    }

    /// Goes to another place in the song. The loop stays as it is: from before it the song plays into it, and from after it on to
    /// the end.
    pub fn goes_to(&mut self, to: Ticks) {
        self.jump(to, self.band());
    }

    /// Where the song goes on if it was heard up to here. Right where it goes back, that's the loop's start. That's also so if the
    /// loop's bars have moved away from under it.
    pub fn goes_on_from(&self, at: Ticks) -> Ticks {
        let goes = self.course().goes_round();
        match self.band() {
            Some(band) if self.is_outside() && !has(band, at) => band.0,
            Some(band) if goes == Some(band) && at == band.1 => band.0,
            _ => at,
        }
    }
}
