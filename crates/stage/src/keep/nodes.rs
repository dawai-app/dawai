//! What each node was while the kept bars were heard. Another one can have come in its place since, where the same setting is in
//! another unit: 10 % would be written as 10 dB, which is suddenly loud.
use super::Which;
use crate::taken::{Means, setting};
use song::{Fact, Id, Kind, Records, Setting};
use std::collections::BTreeMap;

/// What nodes were in what was heard.
#[derive(Default)]
pub(super) struct Nodes {
    /// For a node that became another one, or came or went: until when it was what, in order.
    until: BTreeMap<Id, Vec<(i64, Option<String>)>>,
    /// The song as it sounded at the end.
    end: Option<Records>,
}

fn is(records: &Records, node: Id) -> Option<String> {
    Some(records.get(node)?.get("is")?.text()?.to_string())
}

impl Nodes {
    /// What the nodes are that these facts say something about.
    pub fn before(sound: &Records, facts: &[Fact]) -> Vec<(Id, Option<String>)> {
        let nodes = facts.iter().map(Fact::id);
        let mut nodes: Vec<Id> = nodes.filter(|id| id.kind() == Kind::Node).collect();
        nodes.sort_unstable();
        nodes.dedup();
        nodes.into_iter().map(|id| (id, is(sound, id))).collect()
    }

    /// Those facts landed here, and this is what sounds now.
    pub fn become_others(&mut self, at: i64, before: Vec<(Id, Option<String>)>, sound: &Records) {
        for (node, was) in before {
            if is(sound, node) != was {
                self.until.entry(node).or_default().push((at, was));
            }
        }
    }

    /// Nobody heard what was played from here on, but what landed there stays.
    pub fn goes_back(&mut self, at: i64) {
        for (until, _) in self.until.values_mut().flatten() {
            *until = at.min(*until);
        }
    }

    pub fn ends(&mut self, end: Records) {
        self.end = Some(end);
    }

    /// Whether this setting of the song was something else at any time between these running ticks. A node that wasn't there, or
    /// that didn't have it, has nothing of it that could be written.
    pub fn had_another(&self, song: &Records, (node, id): &Which, (from, to): (i64, i64)) -> bool {
        let Some(now) = setting(song, *node, id).map(Means::of) else {
            return false;
        };
        let is_other = |then: &Setting| !Means::of(then).is_like(now);
        let mut since = i64::MIN;
        for (until, was) in self.until.get(node).into_iter().flatten() {
            let info = was.as_ref().and_then(|is| song.nodes().get(is));
            let was_heard = since.max(from) < to.min(*until);
            if was_heard && info.and_then(|info| info.setting(id)).is_some_and(is_other) {
                return true;
            }
            since = *until;
        }
        let end = self.end.as_ref().filter(|_| since < to);
        end.and_then(|end| setting(end, *node, id))
            .is_some_and(is_other)
    }
}
