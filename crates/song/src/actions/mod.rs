//! Putting an edit together: plain steps, and actions that work out several of them, each on the song as the ones before
//! left it. What comes out is a list of plain steps for one ordinary change, so it's undone as one, and landing and saving
//! know nothing of actions.
//!
//! An action only knows ids. Its names come from whoever calls it, and [`SongDraft::free_name`] finds ones.
mod joining;
mod outcome;

pub use joining::{AddNode, Added, Place};
pub use outcome::Outcome;

use crate::records::Draft;
use crate::{Fact, Id, Kind, Part, Records, Refusal, Song, Step, Value, Why, lookup};

/// An edit that's being put together. The song is as it would be after the steps so far, and is put back when this ends, so
/// nothing has changed until the steps are given to [`Song::edit`]. Ids that were given out are used up.
///
/// Whether the song is valid is only looked at then, once for all of it. On the way it may not be.
pub struct SongDraft<'a> {
    song: &'a mut Song,
    steps: Vec<Step>,
    facts: Vec<Fact>,
    /// Each box that was put round a node, and that node.
    boxes: Vec<(Id, Id)>,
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

impl Song {
    pub fn draft(&mut self) -> SongDraft<'_> {
        SongDraft {
            song: self,
            steps: vec![],
            facts: vec![],
            boxes: vec![],
        }
    }
}

impl Drop for SongDraft<'_> {
    fn drop(&mut self) {
        self.song
            .records_mut()
            .put_back(std::mem::take(&mut self.facts));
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

    /// The steps so far, with those that actions made.
    pub fn steps(&self) -> &[Step] {
        &self.steps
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
    fn whole<T>(
        &mut self,
        act: impl FnOnce(&mut Self) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let (steps, facts, boxes) = (self.steps.len(), self.facts.len(), self.boxes.len());
        act(self).inspect_err(|_| {
            let undone = self.facts.split_off(facts);
            self.song.records_mut().put_back(undone);
            self.steps.truncate(steps);
            self.boxes.truncate(boxes);
        })
    }

    /// The steps for [`Song::edit`], and what they do to the song, all together.
    pub fn done(mut self) -> (Vec<Step>, Outcome) {
        let facts = std::mem::take(&mut self.facts);
        let facts = self.song.records_mut().end_draft(facts);
        let after = outcome::See::new(self.records());
        self.song.records_mut().put_back(facts.clone());
        let before = outcome::See::new(self.records());
        let outcome = Outcome::between(&before, &after, &facts, std::mem::take(&mut self.boxes));
        (std::mem::take(&mut self.steps), outcome)
    }

    /// This name, or with the next free number if something in there has it already. `holder` is a track, whose nodes'
    /// boxes count too, or the song for the tracks.
    pub fn free_name(&self, holder: Id, name: &str) -> String {
        let records = self.records();
        let mut taken = vec![];
        if holder == Id::SONG {
            taken.extend(
                records
                    .of(Kind::Track)
                    .filter_map(|(id, _)| records.name(id)),
            );
        }
        // In a draft, boxes can be in each other, so each is only looked in once.
        let mut all: Vec<Id> = vec![records.track_of(holder).unwrap_or(holder)];
        let mut looked_in = 0;
        while let Some(&at) = all.get(looked_in) {
            looked_in += 1;
            let nodes = records.naming_of(at, Kind::Node);
            for node in nodes.filter(|id| records.get(*id).and_then(|r| r.owner()) == Some(at)) {
                if !all.contains(&node) {
                    taken.extend(records.name(node));
                    all.push(node);
                }
            }
        }
        let is_taken = |name: &str| {
            taken
                .iter()
                .any(|one| one.to_lowercase() == name.to_lowercase())
        };
        let numbered = (2..).map(|n| format!("{name} {n}"));
        let mut names = [name.to_string()].into_iter().chain(numbered);
        names
            .find(|name| !is_taken(name))
            .expect("numbers never run out")
    }

    /// A track with its own nodes, going to the final mix.
    pub fn add_track(&mut self, add: AddTrack) -> Result<Id, Refusal> {
        self.whole(|draft| {
            let records = draft.records();
            let colours = 1..=12;
            let used: Vec<i64> = records
                .of(Kind::Track)
                .filter_map(|(id, track)| track.get("colour")?.whole().filter(|_| id != Id::MAIN))
                .collect();
            let free = colours.clone().find(|colour| !used.contains(colour));
            // Once all are used, it goes round again.
            let colour = add.colour.or(free);
            let colour = colour.unwrap_or(used.len() as i64 % colours.end() + 1);
            let order = draft.order_after(add.after)?;
            let (track, steps) = draft.song.new_track(&add.name, colour, order);
            for step in steps {
                draft.step(step)?;
            }
            Ok(track)
        })
    }

    /// A place in the order of the tracks: right after this one, or last.
    fn order_after(&mut self, after: Option<Id>) -> Result<f64, Refusal> {
        let records = self.records();
        let order = |id| {
            records
                .value(id, "order")
                .and_then(|x| x.number())
                .unwrap_or(0.0)
        };
        let tracks = records.of(Kind::Track).map(|(id, _)| id);
        let mut tracks: Vec<Id> = tracks.filter(|id| *id != Id::MAIN).collect();
        tracks.sort_by(|a, b| order(*a).total_cmp(&order(*b)).then(a.cmp(b)));
        let place = match after {
            None => tracks.len(),
            Some(Id::MAIN) => 0,
            Some(after) => match tracks.iter().position(|id| *id == after) {
                Some(at) => at + 1,
                None => {
                    let wrong = format!("there's no track {after}");
                    return refuse(wrong, "Name a track that's there", Why::NotThere, after);
                }
            },
        };
        let before = place.checked_sub(1).map(|n| order(tracks[n]));
        let next = tracks.get(place).map(|id| order(*id));
        let between = match (before, next) {
            (None, None) => 1.0,
            (Some(before), None) => before.floor() + 1.0,
            (before, Some(next)) => {
                let before = before.unwrap_or(next - 2.0);
                let middle = before + (next - before) / 2.0;
                if before < middle && middle < next {
                    middle
                } else {
                    // There's no number left in between, so they all get new ones.
                    for (n, id) in tracks.iter().enumerate() {
                        let order = n as f64 + if n < place { 1.0 } else { 2.0 };
                        self.step(Step::set(*id, "order", order))?;
                    }
                    place as f64 + 1.0
                }
            }
        };
        Ok(between)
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
                "there's no node that sends sound on",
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

    /// Has a control move a setting by this much, or changes how much if it does already.
    pub fn control(&mut self, from: Id, to: Id, setting: &str, amount: f64) -> Result<Id, Refusal> {
        let records = self.records();
        let mut there = records.cables_from(from).filter(|(_, cable)| {
            let into = cable.get("into").and_then(Value::text);
            cable.get("to").and_then(Value::id) == Some(to) && into == Some(setting)
        });
        let there = there.next().map(|(id, _)| id);
        if let Some(cable) = there {
            self.step(Step::set(cable, "amount", amount))?;
            return Ok(cable);
        }
        let cable = self.new_id(Kind::Cable);
        let ends = [
            ("from", Value::Id(from)),
            ("to", to.into()),
            ("into", setting.into()),
            ("amount", amount.into()),
        ];
        self.step(Step::make(cable, ends))?;
        Ok(cable)
    }

    fn own(&self, track: Id, part: Part) -> Option<Id> {
        self.records().own_node(track, part)
    }
}

impl Draft<'_> {
    fn step(&mut self, step: Step) -> Result<(), Refusal> {
        match step {
            Step::Make { id, fields } => self.make(id, fields),
            Step::Set { id, field, to } => self.set(id, &field, to),
            Step::Remove(id) => self.remove(id),
        }
    }
}
