//! Each time automation was turned back on, for a track or for everything, with what that ended. It's no edit, so the song keeps no
//! line of it. This is that line, for What's happened, for as long as the song is open.
use crate::{Stage, Taker};
use song::{Id, Who};
use std::collections::{BTreeSet, VecDeque};

/// How many of them stay. The oldest go first.
const MOST: usize = 50;

type Which = (Id, String);

/// One time that somebody turned automation back on, and it did something or a hand was in its way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnedOn {
    /// One higher each time.
    pub id: u64,
    pub who: Who,
    /// The newest change of the song by then, so it has its place between those.
    pub after: u64,
    /// Nothing if it was for everything that was off.
    pub track: Option<Id>,
    pub ended: Vec<EndedByIt>,
    /// What it left alone because of a hand, and whose that was.
    pub left: Vec<(Which, Who)>,
}

/// A ramp that was still on its way, or a setting's own player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndedByIt {
    pub node: Id,
    pub setting: String,
    pub who: Who,
    pub is_player: bool,
}

/// What giving some settings back did.
#[derive(Debug, Default)]
pub(crate) struct Returned {
    /// Those that something had, or whose own player stopped by it.
    pub settings: Vec<Which>,
    pub ended: Vec<EndedByIt>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AllTurnedOn {
    all: VecDeque<TurnedOn>,
    last: u64,
}

impl Stage {
    /// Every time that automation was turned back on, the oldest first.
    pub fn turned_on(&self) -> impl Iterator<Item = &TurnedOn> {
        self.turned_on.all.iter()
    }

    /// Of these, those that were left alone because of a hand, and whose that was.
    pub(crate) fn left_to_hands(
        &self,
        settings: &[Which],
        spares: &BTreeSet<Which>,
    ) -> Vec<(Which, Who)> {
        let spared = settings.iter().filter(|which| spares.contains(which));
        let of_hands = spared.filter_map(|which| {
            let line = self.taken.0.get(which)?;
            matches!(line.by, Taker::Hand { .. }).then(|| (which.clone(), line.who.clone()))
        });
        of_hands.collect()
    }

    /// A line for each time, once it's done. What's only worked out ahead gets none.
    pub(crate) fn notes_turned_on(
        &mut self,
        who: &Who,
        track: Option<Id>,
        ended: Vec<EndedByIt>,
        left: Vec<(Which, Who)>,
    ) {
        if self.log.is_looking {
            return;
        }
        let after = self
            .song
            .since(0)
            .next_back()
            .map_or(0, |change| change.number);
        let AllTurnedOn { all, last } = &mut self.turned_on;
        *last += 1;
        all.push_back(TurnedOn {
            id: *last,
            who: who.clone(),
            after,
            track,
            ended,
            left,
        });
        if all.len() > MOST {
            all.pop_front();
        }
    }
}
