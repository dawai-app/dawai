//! Change: another keep instead of one that's just been made, from the same bars that were heard.
use super::{CantKeep, Keep, ToKeep, WhichBars};
use crate::Stage;
use song::{Id, Refusal, Step, Who};
use time::Ticks;

/// So many keeps can still be changed. The window only ever offers it for the newest.
const MOST: usize = 20;

type StepsAndCuts = (Vec<Step>, Vec<(Id, Id)>);

/// What becomes of the keep that another is made instead of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum First {
    /// It's undone, in the same go.
    Goes(u64),
    /// Someone has changed it since, so both are there. One undo then only takes back the second.
    Stays(Stays),
}

/// A keep that can't be undone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stays {
    pub number: u64,
    /// Who has changed it since.
    pub who: Option<Who>,
    /// Where it is in the song.
    pub at: Ticks,
    pub until: Ticks,
}

impl Stage {
    /// Remembers what was kept with this change, for [`Stage::would_change`].
    pub fn has_kept(&mut self, number: u64, keep: &Keep) {
        self.keeps.push_back((number, keep.clone()));
        if self.keeps.len() > MOST {
            self.keeps.pop_front();
        }
    }

    /// The keep that was made with this change, if it can be swapped for another: it's still in the song, and its bars are still
    /// known.
    pub fn can_change(&self, number: u64) -> Option<&Keep> {
        let kept = self.keeps.iter().find(|(one, _)| *one == number);
        let (_, keep) = kept.filter(|_| self.song.undone_by(number).is_none())?;
        (keep.heard.0 >= self.loops_go_back_to()).then_some(keep)
    }

    /// The keeps that can still be changed, as [`Stage::can_change`] says: each change's number, how many bars it kept, and
    /// whether they were asked for as the newest. In the order they were made, and only the last few.
    pub fn changeable(&self) -> impl Iterator<Item = (u64, usize, bool)> + '_ {
        let numbers = self.keeps.iter().map(|(number, _)| *number);
        numbers.filter_map(|number| {
            let keep = self.can_change(number)?;
            Some((number, keep.bars, keep.is_newest))
        })
    }

    /// What it would do to keep other bars instead, or somewhere else, from the same press. Nothing changes.
    pub fn would_change(
        &mut self,
        number: u64,
        bars: WhichBars,
        at: Option<Ticks>,
    ) -> Result<Keep, CantKeep> {
        let first = self.can_change(number).ok_or(CantKeep::CantChange)?.clone();
        let wish = ToKeep {
            bars,
            moment: first.moment,
            at,
        };
        match self.song.without(number, |song| song.records().clone()) {
            Ok(song) => {
                let mut keep = self.would_keep_in(&song, &wish)?;
                if (keep.heard, keep.at) == (first.heard, first.at) {
                    let (most, left_out) = (keep.most, keep.left_out);
                    return Err(CantKeep::NothingNew { most, left_out });
                }
                keep.first = Some(First::Goes(number));
                Ok(keep)
            }
            Err(no) => {
                let mut keep = self.would_keep(&wish)?;
                let stays = Stays {
                    number,
                    who: no.causes.into_iter().find_map(|cause| cause.who),
                    at: first.at,
                    until: first.until,
                };
                if keep.touches(&first) {
                    return Err(CantKeep::InTheWay(stays));
                }
                keep.first = Some(First::Stays(stays));
                Ok(keep)
            }
        }
    }

    /// The steps of one edit that does it, once the first keep is undone if that one goes. Those are
    /// tried, so that undoing the first is never left without the second. With each clip it cuts in two and the new part of it that
    /// has to wait for what waits on that clip, for [`Ask::cutting`](crate::Ask::cutting).
    pub fn steps_to_keep(
        &mut self,
        keep: &Keep,
        is_a_persons: bool,
    ) -> Result<StepsAndCuts, Refusal> {
        let make = |song: &mut song::Song| {
            let mut draft = song.draft();
            keep.put(&mut draft, is_a_persons)?;
            let (steps, outcome) = draft.done();
            Ok((steps, outcome.cut))
        };
        self.make_steps(|song| match keep.first {
            Some(First::Goes(first)) => song.without(first, |song| {
                let (steps, cuts) = make(song)?;
                song.as_if(steps.clone())?;
                Ok((steps, cuts))
            })?,
            _ => make(song),
        })
    }
}

impl Keep {
    /// Whether it writes where another did.
    fn touches(&self, other: &Keep) -> bool {
        let on_a_track = self.over.iter().any(|(track, ranges)| {
            let others = other.writes_on(*track);
            let touch = |(a, b): &(Ticks, Ticks)| others.iter().any(|(x, y)| a < y && x < b);
            ranges.iter().any(touch)
        });
        on_a_track
            || self.moves.iter().any(|one| {
                other.moves.iter().any(|other| {
                    let is_same = (one.node, &one.setting) == (other.node, &other.setting);
                    is_same && one.from < other.until && other.from < one.until
                })
            })
    }
}
