//! An agent's own ramps, for a `look` that waits: it's over too when one of them ends.
use crate::about::{listed, shown_name};
use crate::names::Names;
use crate::{Call, tempo};
use song::{Id, Who};
use stage::{Act, Stage, Taker, TempoBy};
use std::collections::BTreeSet;

/// One ramp: the cue it's from, and what it moves.
type Ramp = (u64, What);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum What {
    Setting(Id, String),
    Tempo,
}
pub(crate) type Ramps = BTreeSet<Ramp>;

/// Those that run now.
pub(crate) fn running(stage: &Stage, me: &Who) -> impl Iterator<Item = Ramp> {
    let settings = stage.settings().into_iter().filter_map(|line| {
        let is_mine = line.is_moving && line.line.who == *me;
        match line.line.by {
            Taker::Ramp { cue, .. } if is_mine => {
                Some((cue, What::Setting(line.node, line.setting)))
            }
            _ => None,
        }
    });
    let tempo = stage.tempo_taken().filter(|taken| taken.who == *me);
    let tempo = tempo.and(tempo::on_a_ramp(stage)).flatten();
    settings.chain(tempo.map(|cue| (cue, What::Tempo)))
}

/// Those, and those that are still to begin.
pub(crate) fn under_way(stage: &Stage, me: &Who) -> Ramps {
    let waiting = stage.waiting().into_iter().filter(|one| one.who == *me);
    let to_begin = waiting.flat_map(|one| {
        let number = one.number;
        one.acts.into_iter().filter_map(move |act| match act {
            Act::Ramp { node, setting, .. } => Some((number, What::Setting(node, setting))),
            Act::RampTempo { .. } => Some((number, What::Tempo)),
            _ => None,
        })
    });
    running(stage, me).chain(to_begin).collect()
}

/// What became of the first of these to end: `your ramp on Bass/Filter.cutoff arrived`. Nothing while all of them go on. And
/// those that are under way now. One that the agent put in the place of another, before that arrived, goes on for this.
pub(crate) fn ended(call: &Call, before: &Ramps) -> (Option<String>, Ramps) {
    let stage = call.dawai.stage();
    let now = under_way(stage, call.by);
    let settings = stage.settings();
    // One that was ended on its way has no length any more, and one that never began or was taken isn't there.
    let arrived = |(cue, what): &Ramp| {
        let What::Setting(node, setting) = what else {
            return stage.tempo_taken().is_some_and(|taken| {
                matches!(taken.by, TempoBy::Ramp { cue: of, from, to } if of == Some(*cue) && from.0 < to.0)
            });
        };
        settings.iter().any(|line| {
            let has_length = match &line.line.by {
                Taker::Ramp { cue: of, from, to } => of == cue && from.0 < to.0,
                _ => false,
            };
            has_length && (line.node, &line.setting) == (*node, setting)
        })
    };
    // Another on the same setting can have taken its place, or still be waiting for when this one has arrived.
    let has_another = |ramp: &Ramp| now.iter().any(|one| one.1 == ramp.1);
    let over = before.difference(&now);
    let over = over.filter(|ramp| arrived(ramp) || !has_another(ramp));
    let (there, on_the_way): (Vec<&Ramp>, Vec<&Ramp>) = over.partition(|ramp| arrived(ramp));
    let (which, how) = match on_the_way.is_empty() {
        true => (there, "arrived"),
        false => (on_the_way, "ended on the way"),
    };
    let records = stage.song().records();
    let names = Names::new(records);
    let name = |(_, what): &&Ramp| match what {
        What::Tempo => "the tempo".into(),
        What::Setting(node, setting) if records.get(*node).is_some() => {
            names.setting(*node, setting)
        }
        // It's gone from the song, and its place with it.
        What::Setting(node, _) => shown_name(records, *node),
    };
    // Two of them can have been for the same setting.
    let which: BTreeSet<String> = which.iter().map(name).collect();
    let which = Vec::from_iter(which);
    let said = match &which[..] {
        [] => None,
        [one] => Some(format!("your ramp on {one} {how}")),
        [one, other] => Some(format!("your ramps on {one} and {other} {how}")),
        all => Some(format!("your ramps on {} {how}", listed(all))),
    };
    (said, now)
}
