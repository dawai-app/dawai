//! Whether the song has changed since an edit of a try, in a way that its steps would undo or leave behind.
//!
//! An edit that puts bars in or takes them out keeps where it left each thing. On a timeline that's different now, it would put
//! back what somebody has moved since, and leave behind what they've added. And when an edit cuts a clip in two, the second
//! part is a copy, with the notes that the clip had then.
use crate::{Fact, Id, Kind, Record, Song};
use std::collections::HashMap;

/// What an edit of a try was made for.
#[derive(Clone, Copy, Debug)]
pub struct MadeFor<'a> {
    /// The newest change there was then.
    pub change: u64,
    /// Whether it puts bars in or takes them out.
    pub moves_bars: bool,
    /// Each clip it cut in two, with the new one. See [`Outcome::cut`](crate::Outcome::cut).
    pub cut: &'a [(Id, Id)],
}

const TIMELINE: &str = "what's on the timeline has changed since";
const CUT: &str = "a clip that it cuts in two has changed since";

impl Song {
    /// The newest change since then that's in the way, and why it is. It doesn't matter who did it, or whether it was undone.
    pub(super) fn changed_since_made(&self, made_for: MadeFor) -> Option<(u64, &'static str)> {
        if !made_for.moves_bars && made_for.cut.is_empty() {
            return None;
        }
        let since = || self.since(made_for.change);
        // What's gone by now is only in the changes.
        let facts = since().flat_map(|change| &change.facts);
        let owners = facts.filter_map(|fact| match fact {
            Fact::Made(id, record) | Fact::Gone(id, record) => Some((*id, record.owner()?)),
            Fact::Set { .. } => None,
        });
        let owners: HashMap<Id, Id> = owners.collect();
        let owner = |id: Id| {
            let there = self.records().get(id).and_then(Record::owner);
            there.or_else(|| owners.get(&id).copied())
        };
        let is_cut = |clip: Id| made_for.cut.iter().any(|(first, _)| *first == clip);
        let is_in_a_cut_clip = |fact: &Fact| {
            let id = fact.id();
            match (id.kind(), fact) {
                (Kind::Clip, Fact::Set { field, .. }) => is_cut(id) && !field.is("name"),
                (Kind::Clip, _) => is_cut(id),
                (Kind::Note | Kind::Curve, _) => owner(id).is_some_and(is_cut),
                (Kind::Point, _) => owner(id).and_then(owner).is_some_and(is_cut),
                _ => false,
            }
        };
        let is_on_the_timeline = |fact: &Fact| {
            let id = fact.id();
            match (id.kind(), fact) {
                (Kind::Tempo | Kind::Signature, _) => true,
                (Kind::Section, Fact::Set { field, .. }) => field.is("at"),
                (Kind::Section, _) => true,
                (Kind::Song, Fact::Set { field, .. }) => field.is("end"),
                (Kind::Clip, Fact::Set { field, .. }) => field.is("at") || field.is("for"),
                // One in the grid has no place.
                (Kind::Clip, Fact::Made(_, clip) | Fact::Gone(_, clip)) => clip.get("at").is_some(),
                // A curve in no clip is the song's own automation.
                (Kind::Point, _) => owner(id).and_then(owner).is_none(),
                _ => false,
            }
        };
        since().rev().find_map(|change| {
            let any = |is: &dyn Fn(&Fact) -> bool| change.facts.iter().any(is);
            if made_for.moves_bars && any(&is_on_the_timeline) {
                Some((change.number, TIMELINE))
            } else {
                any(&is_in_a_cut_clip).then_some((change.number, CUT))
            }
        })
    }
}
