//! An agent's own players, for a `look` that waits: it's over too when one of them stops running.
use crate::Call;
use crate::about::{listed, shown_name};
use crate::players::in_short;
use song::{Id, Who};
use stage::{Act, PlayerIs, Stage};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) type Players = BTreeSet<Id>;

/// Those that run now.
pub(crate) fn running(stage: &Stage, me: &Who) -> impl Iterator<Item = Id> {
    let all = stage.players().into_iter();
    all.filter_map(|(player, is)| match is {
        PlayerIs::Running { by, .. } | PlayerIs::Starting { by } if by == *me => Some(player),
        _ => None,
    })
}

/// Those, and those that are still to start.
pub(crate) fn under_way(stage: &Stage, me: &Who) -> Players {
    let waiting = stage.waiting().into_iter().filter(|one| one.who == *me);
    let to_start = waiting.flat_map(|one| {
        one.acts.into_iter().filter_map(|act| match act {
            Act::StartPlayer { player } => Some(player),
            _ => None,
        })
    });
    running(stage, me).chain(to_start).collect()
}

/// What became of these, if one of them doesn't run any more: `your player Gaps failed`. And those that are under way now. Why
/// is in what the agent is told with the same reply.
pub(crate) fn ended(call: &Call, before: &Players) -> (Option<String>, Players) {
    let stage = call.dawai.stage();
    let now = under_way(stage, call.by);
    let records = stage.song().records();
    let mut by_how: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for player in before.difference(&now) {
        let how = match stage.player(*player) {
            _ if records.get(*player).is_none() => "went out of the song",
            PlayerIs::Ended { .. } => in_short(stage, *player),
            // Someone else has started it again, or its start was taken back.
            _ => continue,
        };
        let name = shown_name(records, *player);
        by_how.entry(how).or_default().push(name);
    }
    let said = by_how.into_iter().map(|(how, names)| match &names[..] {
        [one] => format!("your player {one} {how}"),
        all => format!("your players {} {how}", listed(all)),
    });
    let said = Vec::from_iter(said);
    ((!said.is_empty()).then(|| said.join(" and ")), now)
}
