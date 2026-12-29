//! The way sound goes through a track or a Notes box, as text.
use super::values::Reading;
use crate::about::{info, inside, shown_name};
use crate::edit::rack_of;
use song::{Id, Kind, Part, Record, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The cables that take sound back to where it has been already, followed from where it's made.
fn back(cables: &[(Id, Id)]) -> HashSet<(Id, Id)> {
    let mut next: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for (from, to) in cables {
        next.entry(*from).or_default().push(*to);
    }
    let made = |id: &Id| cables.iter().all(|(_, to)| to != id);
    let (first, rest): (Vec<Id>, Vec<Id>) = next.keys().copied().partition(made);
    let (mut back, mut done) = (HashSet::new(), HashSet::new());
    for start in first.into_iter().chain(rest) {
        if done.contains(&start) {
            continue;
        }
        // The way here, with how many of each one's cables have been followed.
        let mut way = vec![(start, 0)];
        while let Some((at, followed)) = way.last_mut() {
            let at = *at;
            let Some(to) = next.get(&at).and_then(|all| all.get(*followed)).copied() else {
                done.insert(at);
                way.pop();
                continue;
            };
            *followed += 1;
            if way.iter().any(|(on_it, _)| *on_it == to) {
                back.insert((at, to));
            } else if !done.contains(&to) {
                way.push((to, 0));
            }
        }
    }
    back
}

/// What a track sends to another one.
pub struct Send {
    pub node: Id,
    pub to: Id,
    /// `before`, if it leaves the track there and not after its level.
    pub tap: Option<&'static str>,
}

impl Reading<'_> {
    /// `Voices (n8) → Filter (n12) → level`. Sources that stand side by side are one line each, up to where they meet.
    pub fn flow(&self, holder: Id) -> Vec<String> {
        self.flow_with(holder, true)
    }

    /// The same without ids, for a refusal: `The sound goes Voices → Filter → level`.
    pub fn sound_goes(&self, holder: Id) -> String {
        match &self.flow_with(holder, false)[..] {
            [] => "No sound goes through it yet".into(),
            lines => format!("The sound goes {}", lines.join(", and ")),
        }
    }

    fn flow_with(&self, holder: Id, ids: bool) -> Vec<String> {
        let nodes: HashSet<Id> = inside(self.song, holder, Kind::Node).collect();
        let own = |part| self.song.own_node(holder, part);
        let arrives = self.arrives(holder);
        let mut left = vec![];
        // Only those of its own nodes: going through all of the song's for each track takes long in a large song. In order.
        let cables = nodes.iter();
        let cables = cables.flat_map(|node| self.song.naming_of(*node, Kind::Cable));
        let cables: BTreeSet<Id> = cables.collect();
        for cable in cables.into_iter().filter_map(|id| self.song.get(id)) {
            let id = |field| cable.get(field).and_then(Value::id);
            let (Some(from), Some(to)) = (id("from"), id("to")) else {
                continue;
            };
            let into = cable.get("into").and_then(Value::text).unwrap_or_default();
            let sound = self.carries_sound(to, into);
            // Every track has a way in. It's only worth a line if something comes in there.
            if own(Part::In) == Some(from) && !arrives {
                continue;
            }
            let here = nodes.contains(&from) && (nodes.contains(&to) || to == holder);
            // A send branches off, and has a line of its own.
            if here && sound && !self.is_send(to) {
                left.push((from, to));
            }
        }
        // Sound can go round through a Delay. A cable that goes back to where it has been ends its line there.
        let back = back(&left);
        let mut chains = vec![];
        // Without those nothing goes round, so there's always one that nothing left goes into.
        while let Some((start, _)) = left
            .iter()
            .find(|(from, _)| {
                left.iter()
                    .all(|cable| cable.1 != *from || back.contains(cable))
            })
            .copied()
        {
            let mut chain = vec![start];
            let mut goes_back = None;
            while let Some(next) = left.iter().position(|(from, _)| Some(from) == chain.last()) {
                let cable = left.remove(next);
                if back.contains(&cable) {
                    goes_back = Some(shown_name(self.song, cable.1));
                    break;
                }
                chain.push(cable.1);
            }
            // Nothing comes into it.
            if own(Part::Mute) == Some(start) {
                continue;
            }
            // Where it meets another line in the mute, the level is what comes next.
            let meets = chain.last().copied() == own(Part::Mute);
            let meets = meets.then(|| "level".to_string());
            let shown = chain.into_iter().filter_map(|id| {
                if id == holder {
                    return Some((None, "out".into()));
                }
                if [Part::Mute, Part::Out].map(own).contains(&Some(id)) {
                    return None;
                }
                if own(Part::In) == Some(id) {
                    return Some((None, "in".into()));
                }
                if own(Part::Level) == Some(id) {
                    return Some((None, "level".into()));
                }
                let shown = match ids {
                    true => self.node_in_flow(id),
                    false => shown_name(self.song, id),
                };
                Some((rack_of(self.song, id), shown))
            });
            let back = goes_back.map(|to| format!("back to {to}"));
            let after = meets.into_iter().chain(back).map(|text| (None, text));
            let shown: Vec<(Option<Id>, String)> = shown.chain(after).collect();
            chains.push(self.in_racks(&shown, ids));
        }
        chains
    }

    /// What's next to each other in one rack stands inside it: `rack Growl (k1) [Filter (n5) → Drive (n6)]`.
    fn in_racks(&self, chain: &[(Option<Id>, String)], ids: bool) -> String {
        let runs = chain.chunk_by(|a, b| a.0.is_some() && a.0 == b.0);
        let runs = runs.map(|run| {
            let all: Vec<&str> = run.iter().map(|(_, text)| text.as_str()).collect();
            let all = all.join(" → ");
            match run.first().and_then(|(rack, _)| *rack) {
                Some(rack) => format!("rack {} [{all}]", self.rack_in_flow(rack, ids)),
                None => all,
            }
        });
        runs.collect::<Vec<_>>().join(" → ")
    }

    pub fn rack_in_flow(&self, rack: Id, ids: bool) -> String {
        let name = shown_name(self.song, rack);
        let off = self.song.value(rack, "on") == Some(Value::Switch(false));
        let off = if off { ", switched off" } else { "" };
        match ids {
            true => format!("{name} ({rack}{off})"),
            false => name,
        }
    }

    fn node_in_flow(&self, id: Id) -> String {
        let off = self.song.value(id, "on") == Some(Value::Switch(false));
        let off = if off { ", switched off" } else { "" };
        format!("{} ({id}{off})", shown_name(self.song, id))
    }

    /// Whether a cable carries sound, and doesn't move a setting or trigger something.
    pub fn is_sound(&self, cable: Id) -> bool {
        let cable = self.song.get(cable);
        let ends = cable.and_then(|cable| Some((cable.get("to")?.id()?, cable.get("into"))));
        ends.is_some_and(|(to, into)| {
            self.carries_sound(to, into.and_then(Value::text).unwrap_or_default())
        })
    }

    fn carries_sound(&self, to: Id, into: &str) -> bool {
        into != "trigger" && !self.is_setting(to, into)
    }

    /// Every cable that takes sound on from a track or from something on it, in its boxes too.
    pub fn sound_from(&self, track: Id) -> Vec<Id> {
        let mut cables = vec![];
        let mut holders = vec![track];
        while let Some(from) = holders.pop() {
            let from_here = self.song.naming_of(from, Kind::Cable).filter(|cable| {
                let is = self
                    .song
                    .get(*cable)
                    .and_then(|cable| cable.get("from")?.id());
                is == Some(from) && self.is_sound(*cable)
            });
            cables.extend(from_here);
            holders.extend(inside(self.song, from, Kind::Node));
        }
        cables
    }

    fn is_setting(&self, node: Id, into: &str) -> bool {
        info(self.song, node).is_some_and(|info| info.setting(into).is_some())
    }

    fn is_send(&self, node: Id) -> bool {
        info(self.song, node).is_some_and(|info| info.only_sends_on)
    }

    /// Whether another track's sound comes into this one.
    pub fn arrives(&self, track: Id) -> bool {
        let mut cables = self.song.naming_of(track, Kind::Cable);
        track.kind() == Kind::Track
            && cables.any(|cable| {
                let cable = self.song.get(cable);
                cable.and_then(|cable| cable.get("to")?.id()) == Some(track)
            })
    }

    /// Where a node's own sound goes on to on its track. Not what it moves or triggers.
    pub fn next(&self, from: Id) -> Vec<Id> {
        let cables = self.song.naming_of(from, Kind::Cable);
        let next = cables.filter_map(|id| {
            let cable = self.song.get(id)?;
            let to = cable.get("to")?.id()?;
            let into = cable.get("into")?.text()?;
            let is_from = cable.get("from")?.id()? == from;
            (is_from && into != "trigger" && !self.is_setting(to, into)).then_some(to)
        });
        next.collect()
    }

    /// Whether anything on a track or in a box makes a sound that gets to the end of it. An empty box makes none.
    pub fn has_sound(&self, holder: Id) -> bool {
        let end = self.song.own_node(holder, Part::Mute).unwrap_or(holder);
        let sources = inside(self.song, holder, Kind::Node).filter(|id| {
            let info = info(self.song, *id);
            info.is_some_and(|info| {
                let is_source = info.gives_sound && !info.takes_sound();
                is_source && (!info.holds_nodes || self.has_sound(*id))
            })
        });
        let mut all: Vec<Id> = sources.collect();
        let mut next = 0;
        while let Some(at) = all.get(next).copied() {
            next += 1;
            for to in self.next(at) {
                if to == end {
                    return true;
                }
                if !all.contains(&to) {
                    all.push(to);
                }
            }
        }
        self.arrives(holder)
    }

    /// Whether a track is silent only until something is sent to it: nothing goes into it, it has no source, and sound
    /// that came in would get through an effect to its `out`. Such as a shared room that's made first.
    pub fn waits_for_sound(&self, track: Id) -> bool {
        let own = |part| self.song.own_node(track, part);
        let (Some(from), Some(out)) = (own(Part::In), own(Part::Out)) else {
            return false;
        };
        // Master is where every track goes by itself, so it's no track that waits to be sent to.
        if track == Id::MAIN || self.arrives(track) {
            return false;
        }
        let mut effects = vec![];
        for id in inside(self.song, track, Kind::Node) {
            if self
                .song
                .get(id)
                .is_some_and(|node| node.get("own").is_some())
            {
                continue;
            }
            match info(self.song, id) {
                Some(info) if info.gives_sound && !info.takes_sound() => return false,
                Some(info) if info.gives_sound && !info.only_sends_on => effects.push(id),
                _ => {}
            }
        }
        let comes_in = self.reached(from);
        effects
            .iter()
            .any(|id| comes_in.contains(id) && self.reached(*id).contains(&out))
    }

    /// Everywhere that sound gets to from a node.
    fn reached(&self, from: Id) -> HashSet<Id> {
        let (mut seen, mut left) = (HashSet::new(), vec![from]);
        while let Some(at) = left.pop() {
            left.extend(self.next(at).into_iter().filter(|to| seen.insert(*to)));
        }
        seen
    }

    /// The tracks that this one's whole sound goes to.
    pub fn goes_to(&self, track: Id) -> Vec<Id> {
        let cables = self.song.naming_of(track, Kind::Cable);
        let cables = cables.filter_map(|cable| self.song.get(cable));
        let to = cables.filter_map(|cable| {
            let from = cable.get("from")?.id()?;
            let to = cable.get("to")?.id()?;
            (from == track && to.kind() == Kind::Track).then_some(to)
        });
        to.collect()
    }

    pub fn sends(&self, track: Id) -> Vec<Send> {
        let nodes = inside(self.song, track, Kind::Node).filter(|id| self.is_send(*id));
        let mut sends = vec![];
        for node in nodes {
            let cables = self.song.naming_of(node, Kind::Cable);
            let cables: Vec<&Record> = cables.filter_map(|id| self.song.get(id)).collect();
            let id = |cable: &Record, field| cable.get(field).and_then(Value::id);
            let taps = cables.iter().filter(|cable| id(cable, "to") == Some(node));
            let mut taps = taps.filter_map(|cable| cable.get("tap")?.text());
            let tap = taps.any(|tap| tap == "before").then_some("before");
            for cable in cables
                .iter()
                .filter(|cable| id(cable, "from") == Some(node))
            {
                if let Some(to) = id(cable, "to") {
                    sends.push(Send { node, to, tap });
                }
            }
        }
        sends
    }

    /// Sound that goes nowhere, and controls that move nothing.
    pub fn unused(&self, holder: Id) -> Vec<Id> {
        let nodes = inside(self.song, holder, Kind::Node);
        let unused = nodes.filter(|id| {
            let mut cables = self.song.naming_of(*id, Kind::Cable);
            let own = self.song.get(*id).is_some_and(|n| n.get("own").is_some());
            let goes_on = cables.any(|cable| {
                let cable = self.song.get(cable);
                cable.and_then(|cable| cable.get("from")?.id()) == Some(*id)
            });
            !own && !goes_on
        });
        unused.collect()
    }
}
