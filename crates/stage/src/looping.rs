//! Some bars of the song that go round while people and agents work on them. There's one loop for everybody. It's kept beside
//! the song, also while it's off, and is never saved in it, undone or exported. "Looping some bars" in plan/core.md has the
//! rules.
//!
//! While it's on, the song's place is always inside it. That's seen to here, in the clock, so that whatever moves the song
//! keeps to it. `loops_in_line` has what becomes of a loop that's still waiting.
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
    /// Who last turned it on or off. Nobody, if it went off because the song went to a place outside it.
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

    /// The bars that go round, while the loop is on.
    pub fn band(&self) -> Option<(Ticks, Ticks)> {
        let kept = self.kept.as_ref().filter(|kept| kept.is_on)?;
        Some(self.whole(kept))
    }

    /// The loop's bars have moved away from the song, and it still has to go there.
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
                let band = Some(self.whole(&kept));
                if self.band() == band && self.round() == band {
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
                let is_there = self.round() == self.band();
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

    /// The song stays where it is and plays on. Right where it would go back, it doesn't any more.
    pub fn goes_off(&mut self, by: Option<&Who>) -> Went {
        let Some(kept) = self.kept.as_mut().filter(|kept| kept.is_on) else {
            return Went::No;
        };
        (kept.is_on, kept.switched_by) = (false, by.cloned());
        self.go_round(None);
        Went::Round
    }

    /// Goes round the loop's bars from now on. If the song isn't in them it goes to the first.
    fn takes_the_band(&mut self) -> Went {
        let Some(band) = self.band() else {
            return Went::No;
        };
        let went = if self.stays_in(band) {
            self.go_round(Some(band));
            Went::Round
        } else {
            self.jump(band.0, Some(band));
            Went::Elsewhere
        };
        self.is_long_enough();
        went
    }

    /// The song goes to its start, whatever went round before.
    pub fn goes_there(&mut self) -> bool {
        self.takes_the_band() == Went::Elsewhere
    }

    /// What's too short never goes round, so the song would leave it. Then it goes off.
    pub fn is_long_enough(&mut self) -> bool {
        let is = self.course().goes_round().is_some();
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
        let goes_back = self.is_going_back();
        let went = if self.round() == Some(band) {
            return match self.is_long_enough() {
                true => Went::No,
                false => Went::Round,
            };
        } else if goes_back && self.round().is_some_and(|(_, to)| to != band.1) {
            // It still goes back here, and not on to where the last bar ends now.
            self.jump(band.0, Some(band));
            Went::Elsewhere
        } else if goes_back || self.to_come() < band.1 {
            // It can be a little before the first of them. Then it's there within a bar, as long as the bars were.
            self.go_round(Some(band));
            Went::Round
        } else {
            return Went::Outside;
        };
        self.is_long_enough();
        went
    }

    /// What goes round if the song goes to this place. Outside the loop, nothing does.
    pub fn round_from(&self, at: Ticks) -> Option<(Ticks, Ticks)> {
        self.band().filter(|band| has(*band, at))
    }

    /// Goes to another place in the song. If that's outside the loop, the loop goes off.
    pub fn goes_to(&mut self, to: Ticks) {
        let round = self.round_from(to);
        if round.is_none() {
            self.goes_off(None);
        }
        self.jump(to, round);
    }

    /// The same place, or the loop's start if it's outside.
    pub fn inside(&self, at: Ticks) -> Ticks {
        match self.band() {
            Some(band) if !has(band, at) => band.0,
            _ => at,
        }
    }
}
