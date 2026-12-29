//! Where the last bars begin: at the top of what goes round, so that what's kept can be looped. "Keep" in plan/tools.md has the
//! rule.
use super::bars::Bars;
use super::place;
use crate::{OnTrack, Stage};
use song::{Fact, Id, Kind, Value};
use std::cmp::Reverse;
use std::collections::HashMap;
use time::{Ticks, TimeMap};

/// What goes round, as for [`When::Loop`](crate::When::Loop).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoesRound {
    /// These bars of the song.
    Bars { from: Ticks, until: Ticks },
    /// A launched clip.
    Clip(Id),
}

/// What the last bars begin at the top of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Top {
    pub of: GoesRound,
    /// So many newer bars were left out for that.
    pub newer: usize,
    /// If some were: the newest as many bars, by their place in the song. Only if they can be asked for by that.
    pub newest: Option<(Ticks, Ticks)>,
}

struct Round {
    of: GoesRound,
    long: i64,
    /// For a clip: the running tick it was launched on, one on which it would have begun, and since when it goes round like this.
    launched: i64,
    zero: i64,
    since: i64,
}

impl Round {
    /// Whether it really began or came round on this running tick, and has gone on like that.
    fn is_top(&self, bars: &Bars, at: i64) -> bool {
        match self.of {
            GoesRound::Bars { from, until } => bars.goes_round_since(at, from.0, until.0),
            GoesRound::Clip(_) => {
                at >= self.since
                    && (at == self.launched || (at - self.zero).rem_euclid(self.long) == 0)
            }
        }
    }
}

/// Whether it can change when a clip comes round.
fn is_of_a_round(fact: &Fact) -> bool {
    let of_that = |field: String| matches!(field.as_str(), "in" | "loop" | "from");
    fact.id().kind() == Kind::Clip
        && match fact {
            Fact::Set { field, .. } => of_that(field.to_string()),
            _ => true,
        }
}

/// The running tick on which the round of any of these clips was last changed, until a moment and not before another.
fn changed(stage: &Stage, clips: &[Id], from: i64, moment: i64) -> HashMap<Id, i64> {
    // Reading all that landed takes long after a few large edits, and it's seldom needed: if the newest change of every clip's round
    // is older than all that landed, there's none. That one needn't have landed itself: an older one can have, while it still waits.
    let of_each = clips.iter().flat_map(|clip| {
        let fields = ["in", "loop", "from"].map(|field| stage.song.last_changed(*clip, field));
        fields.into_iter().chain([stage.song.made_by(*clip)])
    });
    let newest = of_each.flatten().map(|change| change.number).max();
    let near = || {
        let noted = stage.log_from_the_newest();
        noted.take_while(|noted| noted.at.running.0 > from)
    };
    let landed = near().flat_map(|noted| &noted.landed);
    let oldest = landed.flat_map(|one| &one.edits).min();
    // Of a clip that's gone from the song nothing is known any more.
    let are_there = clips
        .iter()
        .all(|clip| stage.song.records().get(*clip).is_some());
    if are_there && oldest.is_none_or(|oldest| newest < Some(*oldest)) {
        return HashMap::new();
    }
    let mut all = HashMap::new();
    for noted in near() {
        let at = noted.at.running.0;
        if at <= moment {
            for fact in noted.facts_that(stage, is_of_a_round).unwrap_or_default() {
                let last = all.entry(fact.id()).or_insert(at);
                *last = at.max(*last);
            }
        }
    }
    all
}

/// Where these many last bars begin, if there's anything they can begin at the top of. The longest thing that goes round at that
/// moment and fits in them counts, and then the next one. It never goes back by a whole round, nor to bars that have no place in
/// the song if the newest have one.
pub(super) fn top(
    stage: &Stage,
    bars: &Bars,
    moment: Ticks,
    count: usize,
    map: &TimeMap,
) -> Option<Top> {
    let whole = &bars.whole;
    let (last, first) = (whole.first()?.1, whole.last()?.0);
    if count == 0 || count > whole.len() {
        return None;
    }
    let moment = moment.min(stage.now().running);
    let then = stage.then().back_to(stage, moment)?;
    let launched = then.tracks.values().filter_map(OnTrack::clip);
    let changed = changed(stage, &launched.collect::<Vec<_>>(), first, moment.0);
    let clips = then.tracks.iter().filter_map(|(track, plays)| {
        let OnTrack::Clip { clip, since, .. } = plays else {
            return None;
        };
        let record = then.sound.get(*clip)?;
        let record = Some(record).filter(|record| record.owner() == Some(*track))?;
        let time = |field| record.get(field).and_then(Value::time).map(|at| at.0);
        Some(Round {
            of: GoesRound::Clip(*clip),
            long: time("loop").filter(|long| *long > 0)?,
            launched: since.0,
            zero: since.0 - time("from").unwrap_or(0),
            since: changed.get(clip).map_or(since.0, |at| since.0.max(*at)),
        })
    });
    let song = then.course.round.map(|(from, until)| Round {
        of: GoesRound::Bars { from, until },
        long: until.0 - from.0,
        launched: i64::MIN,
        zero: from.0,
        since: i64::MIN,
    });
    let mut rounds: Vec<Round> = song.into_iter().chain(clips).collect();
    rounds.sort_by_key(|round| match round.of {
        GoesRound::Bars { .. } => (Reverse(round.long), round.launched, None),
        GoesRound::Clip(clip) => (Reverse(round.long), round.launched, Some(clip)),
    });
    let place = |newer: usize| place(bars, map, whole[newer + count - 1].0, whole[newer].1);
    let newest = place(0);
    let from_this_top = |round: &Round| {
        let windows = whole.windows(count).enumerate();
        let near = windows.take_while(|(_, bars)| last - bars[0].1 < round.long);
        let mut fits = near.filter(|(_, bars)| bars[0].1 - bars[count - 1].0 >= round.long);
        let (newer, _) = fits.find(|(newer, window)| {
            let can_go = newest.is_none() || place(*newer).is_some();
            can_go && round.is_top(bars, window[count - 1].0)
        })?;
        Some((newer, round.of))
    };
    let (newer, of) = rounds.iter().find_map(from_this_top)?;
    // While bars go round, the same ones can have been heard again by the time they're asked for.
    let goes_round = then
        .course
        .round
        .is_some_and(|(from, _)| from <= then.song());
    let is_still = newer > 0 && !goes_round;
    let newest = newest.filter(|_| is_still);
    Some(Top { of, newer, newest })
}
