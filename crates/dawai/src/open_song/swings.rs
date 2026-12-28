//! Where cables have the settings of the nodes that the windows show. While the song plays, only the engine says. While it stands
//! still, there may be no player, or one that hasn't heard of the newest edits. So what only macros move is worked out here then, by the
//! engine's own sums, and for the rest the engine's last number stays.
use super::OpenSong;
use engine::Number;
use kit::Wide;
use kit::describe::{Setting, find};
use link::{Reading, Readings};
use song::{Id, Kind, Records};
use std::collections::{BTreeMap, BTreeSet};
use translator::{MACRO, song_id};

type Which = (Id, &'static str);
/// The cables into a setting: from which node, and how far each moves it along the setting's scale.
type Cables = BTreeMap<Which, (&'static Setting, Vec<(Id, f32)>)>;

impl OpenSong {
    /// What the watched nodes have shown since this was last asked, and where cables have their settings. While the song stands still,
    /// that second part is always all that's known.
    pub(super) fn read_the_watched(&mut self) -> Readings {
        let mut all = Readings::default();
        let taken = self.heard.as_mut().map(|heard| heard.remote.readings());
        for (node, which, span) in taken.into_iter().flatten() {
            let Some(node) = song_id(node) else { continue };
            match which {
                Number::Shown(id) => all.shown.push((node, id, span)),
                Number::Moved(id) => all.swings.push((node, id, span)),
            }
        }
        if self.stage.is_playing() {
            // With none, nothing new may have been played.
            if !all.swings.is_empty() {
                self.swung = all.swings.iter().map(as_entry).collect();
            }
            return all;
        }
        self.swung.extend(all.swings.iter().map(as_entry));
        let by_macros = self.by_macros();
        // What nobody watches, is gone or has no cable any more isn't in there.
        self.swung.retain(|which, _| by_macros.contains_key(which));
        for (which, is) in by_macros {
            if let Some(is) = is {
                self.swung.insert(which, [is; 2]);
            }
        }
        let known = self.swung.iter();
        all.swings = known
            .map(|((node, id), span)| (*node, *id, *span))
            .collect();
        all
    }

    /// Every setting of the watched nodes that are on and that a cable goes into, and where it is if only macros move it. As with
    /// [`are_at`](stage::Stage::are_at), that's where it's heard: with a hand that's still on it, and without an edit that waits.
    fn by_macros(&self) -> BTreeMap<Which, Option<f32>> {
        let records = self.stage.sound();
        let mut cables = Cables::new();
        let nodes = self.watched.iter().copied().filter_map(song_id);
        let mut nodes: Vec<Id> = nodes.filter(|node| runs(records, *node)).collect();
        let watched: BTreeSet<Id> = nodes.iter().copied().collect();
        let mut seen = BTreeSet::new();
        while let Some(node) = nodes.pop() {
            if seen.insert(node) {
                nodes.extend(add_cables(records, node, &mut cables));
            }
        }
        if cables.is_empty() {
            return BTreeMap::new();
        }
        let all: Vec<_> = (cables.keys().map(|(node, id)| (*node, id.to_string()))).collect();
        let sets = cables.keys().copied().zip(self.stage.are_at(&all));
        let sets = sets
            .filter_map(|(which, set)| Some((which, set?)))
            .collect();
        let moved = cables.iter().filter(|((node, _), (_, from))| {
            watched.contains(node) && !from.is_empty() // a macro is there also for what it moves
        });
        moved
            .map(|(which, _)| (*which, is_at(records, *which, &cables, &sets)))
            .collect()
    }
}

/// Whether it's on, and the box that it's in too. Of any other the engine says nothing either.
fn runs(records: &Records, node: Id) -> bool {
    let holder = records.get(node).and_then(|one| one.get("in")?.id());
    song::is_on(records, node) && holder.is_none_or(|holder| song::is_on(records, holder))
}

/// Adds the cables into this node's settings. Gives the macros that they come from.
fn add_cables(records: &Records, node: Id, all: &mut Cables) -> Vec<Id> {
    let is = |node| records.get(node)?.get("is")?.text();
    let Some(def) = is(node).and_then(find) else {
        return vec![];
    };
    let mut macros = vec![];
    if def.id == MACRO {
        let knob = &def.settings[0];
        all.entry((node, knob.id)).or_insert((knob, vec![]));
    }
    for cable in records.naming_of(node, Kind::Cable) {
        let into = || {
            let cable = records.get(cable)?;
            let setting = def.setting(cable.get("into")?.text()?)?;
            let is_here = cable.get("to")?.id() == Some(node);
            let amount = setting.amount(cable.get("amount")?.number()? as f32)?;
            is_here.then_some((setting, cable.get("from")?.id()?, amount))
        };
        let Some((setting, from, amount)) = into() else {
            continue;
        };
        let its = all.entry((node, setting.id)).or_insert((setting, vec![]));
        its.1.push((from, amount));
        if is(from) == Some(MACRO) {
            macros.push(from);
        }
    }
    macros
}

/// Where a setting is, by the same sum as in the engine. Nothing if more than macros move it. Controls never go round in a circle.
fn is_at(
    records: &Records,
    which: Which,
    cables: &Cables,
    sets: &BTreeMap<Which, f32>,
) -> Option<f32> {
    let (setting, from) = cables.get(&which)?;
    let mut by = 0.0;
    for (node, amount) in from {
        let is = records.get(*node)?.get("is")?.text()?;
        let knob = find(is).filter(|def| def.id == MACRO)?.settings[0].id;
        if song::is_on(records, *node) {
            by += amount * is_at(records, (*node, knob), cables, sets)? / 100.0;
        }
    }
    Some(setting.moved(*sets.get(&which)?, Wide([by])).0[0])
}

fn as_entry((node, id, span): &Reading) -> (Which, [f32; 2]) {
    ((*node, *id), *span)
}
