//! Putting an edit together: plain steps, and actions that work out several of them, each on the song as the ones before
//! left it. What comes out is a list of plain steps for one ordinary change, so it's undone as one, and landing and saving
//! know nothing of actions.
//!
//! An action only knows ids. Its names come from whoever calls it, and [`Records::free_name`] finds ones.
mod along;
mod bars;
mod clips;
mod copy;
mod curves;
mod deed;
mod double;
mod held;
mod joining;
mod marks;
mod notes;
mod outcome;
mod racks;
mod rounds;
mod saved_rack;
mod sound;
mod swap;
mod whole_racks;

pub use along::Along;
pub use bars::MovedBars;
pub(crate) use bars::{all_back, without_what_comes_back};
pub use clips::{ClipAt, CopyBars, NewClip, NewCurve, Put, RowAt, SecondStays};
pub use copy::{CopyNode, CopyTrack};
pub use curves::{
    Automated, CurveOf, Ends, MovePoint, PutPoints, ReplaceStretch, Stretched, Unautomated,
};
pub use deed::Deed;
pub use double::PastEnd;
pub(crate) use held::is_held;
pub use held::{Held, HoldSwitch, Switched};
pub use joining::{AddNode, Added, Place, goes_through_in_its_box, heard_sources};
pub use notes::{MoveNote, MoveRow, NewNote, ReplaceNotes};
pub use outcome::Outcome;
pub use saved_rack::{RackSort, StayedBehind, StaysBehind};
pub use swap::{Cleared, HearsAll, Swap, SwapInstrument, Swapped, Went, effect_a_swap_takes};
pub use whole_racks::CopyRack;

use crate::{
    Fact, Id, Kind, Part, Recording, Records, Refusal, Song, Step, Value, Who, Why, lookup,
};

/// An edit that's being put together. The song is as it would be after the steps so far, and is put back when this ends, so
/// nothing has changed until the steps are given to [`Song::edit`]. Ids that were given out are used up.
///
/// Whether the song is valid is only looked at then, once for all of it. On the way it may not be.
pub struct SongDraft<'a> {
    song: &'a mut Song,
    /// What was taken back before it began. That isn't part of the edit, and is put back too.
    back: Vec<Fact>,
    steps: Vec<Step>,
    facts: Vec<Fact>,
    /// Each box that was put round a node, and that node.
    boxes: Vec<(Id, Id)>,
    cleared: Vec<Cleared>,
    hears_all: Vec<HearsAll>,
    /// Each thing that was copied, and its copy.
    copied: Vec<(Id, Id)>,
    /// Each clip that was cut in two, and the new clip that's its second part.
    cut: Vec<(Id, Id)>,
    left_out: Vec<Id>,
    /// What made way when a clip's loop was doubled.
    past_end: Vec<PastEnd>,
    /// Each time bars were put in or taken out, in order.
    moved_bars: Vec<MovedBars>,
    /// The first larger action, if it came before anything else, and how many steps there were after it.
    deed: Option<(Deed, usize)>,
}

/// A new track. It's silent until something on it makes a sound.
#[derive(Clone, Debug, Default)]
pub struct AddTrack {
    pub name: String,
    /// Without one it gets the first that no other track has.
    pub colour: Option<i64>,
    /// Right after this track, or last.
    pub after: Option<Id>,
}

/// A new sample. Nothing plays it yet.
#[derive(Clone, Debug)]
pub struct AddSample {
    pub name: String,
    pub of: Recording,
    /// The note that plays it at its own speed. Without one that's C4.
    pub root: Option<f64>,
    /// How many beats long it is, if that's known.
    pub beats: Option<f64>,
    /// The frames it goes round between.
    pub loops: Option<(i64, i64)>,
}

/// Sends a track's sound to another track.
#[derive(Clone, Debug)]
pub struct AddSend {
    pub from: Id,
    pub to: Id,
    /// Of the `feed`. Without one it's where that starts, or as it was if the send is there already.
    pub level: Option<f64>,
    /// Where it leaves the track: `after` or `before` its level. Without one it's `after`, or as it was.
    pub tap: Option<&'static str>,
    /// What the `feed` is called, if it has to be made.
    pub name: String,
}

/// A place among the tracks or the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    First,
    Last,
    /// Right after this one.
    After(Id),
}

fn order_of(records: &Records, id: Id) -> f64 {
    let order = records.value(id, "order");
    order.and_then(|x| x.number()).unwrap_or(0.0)
}

impl Song {
    pub fn draft(&mut self) -> SongDraft<'_> {
        self.draft_after(vec![])
    }

    /// The same for [`edit_again`](Song::edit_again): it begins from the song without anything this person's group has done, and
    /// what the edit does is told against that. Refused if that can't be taken back.
    pub fn draft_again(&mut self, who: &Who, group: &str) -> Result<SongDraft<'_>, Refusal> {
        let (back, _) = self.take_back(who, group)?;
        Ok(self.draft_after(back))
    }

    fn draft_after(&mut self, back: Vec<Fact>) -> SongDraft<'_> {
        SongDraft {
            song: self,
            back,
            steps: vec![],
            facts: vec![],
            boxes: vec![],
            cleared: vec![],
            hears_all: vec![],
            copied: vec![],
            cut: vec![],
            left_out: vec![],
            past_end: vec![],
            moved_bars: vec![],
            deed: None,
        }
    }
}

impl Drop for SongDraft<'_> {
    fn drop(&mut self) {
        self.song
            .records_mut()
            .put_back(std::mem::take(&mut self.facts));
        let back = std::mem::take(&mut self.back);
        self.song.records_mut().put_back(back);
    }
}

fn refuse<T>(
    wrong: impl Into<String>,
    fix: impl Into<String>,
    why: Why,
    on: Id,
) -> Result<T, Refusal> {
    Err(Refusal::new(wrong, fix).why(why).on(on))
}

impl SongDraft<'_> {
    /// The song as it is with the steps so far.
    pub fn records(&self) -> &Records {
        self.song.records()
    }

    /// Reads the song as it was before the first step.
    pub fn before<T>(&mut self, read: impl FnOnce(&Records) -> T) -> T {
        self.song.records_mut().put_back(self.facts.clone());
        let read = read(self.song.records());
        self.song.records_mut().put_again(&self.facts);
        read
    }

    /// The steps so far, with those that actions made.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// What the actions so far took away because it had no place any more: see [`Outcome::cleared`].
    pub fn cleared(&self) -> &[Cleared] {
        &self.cleared
    }

    pub fn new_id(&mut self, kind: Kind) -> Id {
        self.song.new_id(kind)
    }

    /// One ordinary step. If it's refused, the draft is as it was before it.
    pub fn step(&mut self, step: Step) -> Result<(), Refusal> {
        let done = self
            .song
            .records_mut()
            .in_a_draft(|draft| draft.step(step.clone()))?;
        self.facts.extend(done);
        self.steps.push(step);
        Ok(())
    }

    /// Does all of it or none, however far it got.
    pub(crate) fn whole<T>(
        &mut self,
        act: impl FnOnce(&mut Self) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        self.whole_or(act)
    }

    /// The same for whoever has more reasons than the song to refuse.
    fn whole_or<T, E>(&mut self, act: impl FnOnce(&mut Self) -> Result<T, E>) -> Result<T, E> {
        let (steps, facts) = (self.steps.len(), self.facts.len());
        let (boxes, cleared) = (self.boxes.len(), self.cleared.len());
        let (copied, left_out) = (self.copied.len(), self.left_out.len());
        let (cut, moved_bars) = (self.cut.len(), self.moved_bars.len());
        let (past_end, hears_all) = (self.past_end.len(), self.hears_all.len());
        act(self).inspect_err(|_| {
            let undone = self.facts.split_off(facts);
            self.song.records_mut().put_back(undone);
            self.steps.truncate(steps);
            self.boxes.truncate(boxes);
            self.cleared.truncate(cleared);
            self.copied.truncate(copied);
            self.cut.truncate(cut);
            self.moved_bars.truncate(moved_bars);
            self.left_out.truncate(left_out);
            self.past_end.truncate(past_end);
            self.hears_all.truncate(hears_all);
        })
    }

    /// The steps for [`Song::edit`], and what they do to the song, all together.
    pub fn done(mut self) -> (Vec<Step>, Outcome) {
        let facts = std::mem::take(&mut self.facts);
        let facts = self.song.records_mut().end_draft(facts);
        let touched = outcome::Touched::by(&facts, self.records());
        // Something later in the edit can have taken either away again, or the node out of its box.
        let mut boxes = std::mem::take(&mut self.boxes);
        boxes.retain(|(around, node)| {
            let there = self.records().get(*node);
            there.is_some_and(|node| node.owner() == Some(*around))
        });
        // A later step can have set it again after all, or it was only there in this edit.
        let mut cleared = std::mem::take(&mut self.cleared);
        cleared.sort();
        cleared.dedup();
        cleared.retain(|c| !c.is_in(self.records()));
        let mut hears_all = std::mem::take(&mut self.hears_all);
        hears_all.retain(|one| {
            [one.node, one.track]
                .iter()
                .all(|id| self.records().get(*id).is_some())
        });
        let mut copied = std::mem::take(&mut self.copied);
        copied.retain(|(_, copy)| self.records().get(*copy).is_some());
        let mut cut = std::mem::take(&mut self.cut);
        cut.retain(|(_, part)| self.records().get(*part).is_some());
        let mut left_out = std::mem::take(&mut self.left_out);
        left_out.sort();
        left_out.dedup();
        let after = outcome::Has::new(self.records(), &touched);
        let mut outcome = Outcome::after(self.records(), &facts, &touched, boxes);
        self.song.records_mut().put_back(facts);
        cleared.retain(|c| c.is_in(self.records()));
        outcome.lost(&outcome::Has::new(self.records(), &touched), &after);
        (outcome.cleared, outcome.copied, outcome.left_out) = (cleared, copied, left_out);
        outcome.cut = cut;
        outcome.hears_all = hears_all;
        outcome.past_end = std::mem::take(&mut self.past_end);
        outcome.moved_bars = std::mem::take(&mut self.moved_bars);
        outcome.deed = self.only_deed();
        (std::mem::take(&mut self.steps), outcome)
    }

    /// A track with its own nodes, going to the final mix.
    pub fn add_track(&mut self, add: AddTrack) -> Result<Id, Refusal> {
        self.whole(|draft| {
            let colour = add.colour.unwrap_or_else(|| draft.next_colour());
            let order = draft.order_after(add.after)?;
            let (track, steps) = draft.song.new_track(&add.name, colour, order);
            for step in steps {
                draft.step(step)?;
            }
            Ok(track)
        })
    }

    /// A sample of a recording that's in the song's folder already.
    pub fn add_sample(&mut self, add: AddSample) -> Result<Id, Refusal> {
        let AddSample {
            name,
            of,
            root,
            beats,
            loops,
        } = add;
        let mut fields: Vec<(&str, Value)> = vec![
            ("name", name.into()),
            ("file", of.file.into()),
            ("rate", of.rate.into()),
            ("frames", of.frames.into()),
            ("channels", of.channels.into()),
        ];
        fields.extend(of.source.map(|source| ("source", source.into())));
        fields.extend(root.map(|root| ("root", root.into())));
        fields.extend(beats.map(|beats| ("beats", beats.into())));
        if let Some((from, to)) = loops {
            fields.extend([("loop_from", from.into()), ("loop_to", to.into())]);
        }
        let id = self.new_id(Kind::Sample);
        self.step(Step::make(id, fields))?;
        Ok(id)
    }

    /// A row of the Clips grid, after the last one.
    pub fn add_row(&mut self, name: &str) -> Result<Id, Refusal> {
        self.whole(|draft| {
            let order = draft.order_at(Kind::Row, Order::Last, None)?;
            let row = draft.new_id(Kind::Row);
            let fields = [("name", name.into()), ("order", order.into())];
            draft.step(Step::make(row, fields))?;
            Ok(row)
        })
    }

    /// The first colour that no other track has. Once all are used, it goes round again.
    fn next_colour(&self) -> i64 {
        let colours = 1..=12;
        let tracks = self.records().of(Kind::Track);
        let used = tracks
            .filter_map(|(id, track)| track.get("colour")?.whole().filter(|_| id != Id::MAIN));
        let used: Vec<i64> = used.collect();
        let free = colours.clone().find(|colour| !used.contains(colour));
        free.unwrap_or(used.len() as i64 % colours.end() + 1)
    }

    /// A place in the order of the tracks: right after this one, or last.
    fn order_after(&mut self, after: Option<Id>) -> Result<f64, Refusal> {
        let place = match after {
            None => Order::Last,
            Some(Id::MAIN) => Order::First,
            Some(after) => Order::After(after),
        };
        self.order_at(Kind::Track, place, None)
    }

    /// The tracks or rows as they're shown, without the final mix.
    fn in_order(&self, kind: Kind) -> Vec<Id> {
        let records = self.records();
        let all = records.of(kind).map(|(id, _)| id);
        let mut all: Vec<Id> = all.filter(|id| *id != Id::MAIN).collect();
        all.sort_by(|a, b| {
            let order = |id| order_of(records, id);
            order(*a).total_cmp(&order(*b)).then(a.cmp(b))
        });
        all
    }

    /// The number for a place among the tracks or rows. The one that's `moving` doesn't count.
    fn order_at(&mut self, kind: Kind, place: Order, moving: Option<Id>) -> Result<f64, Refusal> {
        let mut all = self.in_order(kind);
        all.retain(|id| Some(*id) != moving);
        let place = match place {
            Order::First => 0,
            Order::Last => all.len(),
            Order::After(after) => match all.iter().position(|id| *id == after) {
                Some(at) => at + 1,
                None => {
                    let wrong = format!("there's no {} {after}", kind.called());
                    let fix = format!("Name a {} that's there", kind.called());
                    return refuse(wrong, fix, Why::NotThere, after);
                }
            },
        };
        let order = |id: &Id| order_of(self.records(), *id);
        let before = place.checked_sub(1).map(|n| order(&all[n]));
        let next = all.get(place).map(order);
        Ok(match (before, next) {
            (None, None) => 1.0,
            (Some(before), None) => before.floor() + 1.0,
            (before, Some(next)) => {
                let before = before.unwrap_or(next - 2.0);
                let middle = before + (next - before) / 2.0;
                if before < middle && middle < next {
                    middle
                } else {
                    // There's no number left in between, so they all get new ones.
                    for (n, id) in all.iter().enumerate() {
                        let order = n as f64 + if n < place { 1.0 } else { 2.0 };
                        self.step(Step::set(*id, "order", order))?;
                    }
                    place as f64 + 1.0
                }
            }
        })
    }

    /// Moves a track or a row among the others. If it's there already, nothing changes.
    pub fn reorder(&mut self, id: Id, place: Order) -> Result<(), Refusal> {
        self.whole(|draft| {
            let kind = id.kind();
            let can_move = [Kind::Track, Kind::Row].contains(&kind) && id != Id::MAIN;
            if !can_move || draft.records().get(id).is_none() {
                return refuse(
                    format!("{id} isn't a track or a scene that can be moved"),
                    "Name a track or a scene that's there. The final mix is always last",
                    Why::NotAllowed,
                    id,
                );
            }
            let all = draft.in_order(kind);
            let at = all.iter().position(|other| *other == id);
            let before = at.and_then(|at| at.checked_sub(1)).map(|n| all[n]);
            let is_there = match place {
                Order::First => at == Some(0),
                Order::Last => all.last() == Some(&id),
                Order::After(after) => after == id || before == Some(after),
            };
            if is_there {
                return Ok(());
            }
            let order = draft.order_at(kind, place, Some(id))?;
            draft.step(Step::set(id, "order", order))
        })
    }

    /// Sends a track to another, or changes the send that's there. To the final mix without a level, it's the plain cable a new
    /// track has. Gives the `feed`, if there is one.
    pub fn send(&mut self, send: AddSend) -> Result<Option<Id>, Refusal> {
        self.whole(|draft| draft.send_in(send))
    }

    fn send_in(&mut self, send: AddSend) -> Result<Option<Id>, Refusal> {
        let AddSend { from, to, .. } = send;
        for track in [from, to] {
            if track.kind() != Kind::Track || self.records().get(track).is_none() {
                let wrong = format!("there's no track {track}");
                return refuse(
                    wrong,
                    "Name two tracks that are there",
                    Why::NotThere,
                    track,
                );
            }
        }
        let is_plain = |cable: &crate::Record| cable.get("to").and_then(Value::id) == Some(to);
        let records = self.records();
        let plain = records.cables_from(from).find(|(_, cable)| is_plain(cable));
        let plain = plain.map(|(id, _)| id);
        let nodes = records.naming_of(from, Kind::Node);
        let mut feeds = nodes.filter(|node| {
            let owner = records.get(*node).and_then(|node| node.owner());
            owner == Some(from)
                && lookup::node(records, *node).is_some_and(|n| n.only_sends_on)
                && records.cables_from(*node).any(|(_, cable)| is_plain(cable))
        });
        let feed = feeds.next();
        drop(feeds);
        if let Some(plain) = plain {
            if send.level.is_none() {
                if let Some(tap) = send.tap {
                    self.step(Step::set(plain, "tap", tap))?;
                }
                return Ok(None);
            }
            let refusal = Refusal::new(
                "that track goes there already, by a plain cable",
                "A send beside it would only make it louder. Remove the cable first, or change the track's level",
            );
            return Err(refusal.on(plain).why(Why::InTheWay));
        }
        let tap = send.tap.unwrap_or("after");
        if feed.is_none() && to == Id::MAIN && send.level.is_none() {
            let cable = self.new_id(Kind::Cable);
            let ends = [
                ("from", from.into()),
                ("tap", tap.into()),
                ("to", Value::Id(to)),
            ];
            self.step(Step::make(cable, ends))?;
            return Ok(None);
        }
        let types = self.records().nodes().all();
        let Some(sends) = types.iter().find(|node| node.only_sends_on) else {
            return refuse(
                "there's no device that sends sound on",
                "Use a plain cable",
                Why::NotThere,
                from,
            );
        };
        let (is, level) = (sends.id, sends.settings.first().map(|level| level.id));
        let input = *sends.inputs.first().expect("sound goes into it");
        let feed = match feed {
            Some(feed) => {
                let into: Vec<Id> = self.records().naming_of(feed, Kind::Cable).collect();
                for cable in into {
                    let ends_here = self.records().value(cable, "to") == Some(feed.into());
                    if let (Some(tap), true) = (send.tap, ends_here) {
                        self.step(Step::set(cable, "tap", tap))?;
                    }
                }
                feed
            }
            None => {
                let ids = [Kind::Node, Kind::Cable, Kind::Cable].map(|kind| self.new_id(kind));
                let [feed, arrives, leaves] = ids;
                self.make_node(feed, from, is, &send.name)?;
                let ends = [
                    ("from", Value::Id(from)),
                    ("tap", tap.into()),
                    ("to", feed.into()),
                    ("into", input.into()),
                ];
                self.step(Step::make(arrives, ends))?;
                self.step(Step::make(
                    leaves,
                    [("from", Value::Id(feed)), ("to", to.into())],
                ))?;
                feed
            }
        };
        if let (Some(level), Some(to)) = (level, send.level) {
            self.step(Step::set(feed, format!("set.{level}"), to))?;
        }
        Ok(Some(feed))
    }

    fn make_node(&mut self, id: Id, holder: Id, is: &str, name: &str) -> Result<(), Refusal> {
        let fields = [
            ("in", holder.into()),
            ("is", is.into()),
            ("name", name.into()),
            ("on", Value::Switch(true)),
        ];
        self.step(Step::make(id, fields))
    }

    fn own(&self, track: Id, part: Part) -> Option<Id> {
        self.records().own_node(track, part)
    }
}
