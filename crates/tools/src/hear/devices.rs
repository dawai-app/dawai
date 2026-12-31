//! What devices say about themselves while they play, such as how far a compressor turns the sound down. It's whatever a node has
//! in `shows`, by one rule for every number, so a new device needs nothing here.
use super::listed::Listed;
use crate::about::{info, inside, shown_name};
use crate::look::outline::first_in;
use crate::look::values::Reading;
use measure::Ranged;
use song::{Hold, Id, Kind, NoteNames, Records, Scale, Setting, is_on, setting_in_a_sentence};

/// How many lines there are at most.
const MOST: usize = 12;

/// Goes under the numbers.
const MEANS: &str =
    "Usually is the middle value: half of the time it was more, and half of the time less.";

/// What one number that a node shows did, up to now.
#[derive(Clone, Debug, PartialEq)]
pub struct Showed {
    pub node: Id,
    /// Its id among the node's [`shows`](song::NodeInfo::shows).
    pub number: &'static str,
    /// Nothing if no sound went through the node.
    pub did: Option<Ranged>,
}

/// Whose devices are told.
pub(super) struct Whose<'a, 'b> {
    pub reading: &'a Reading<'b>,
    /// The song without what's only tried.
    pub current: &'a Records,
    /// Every track that's listened to, in order, and what it's called.
    pub tracks: &'a [Id],
    pub called: &'a [String],
    pub listed: &'a Listed,
    /// Those tracks were asked for by name, or by their clips or their player.
    pub is_named: bool,
    /// What Master is called, if the whole mix is heard.
    pub master: Option<&'a str>,
}

/// The lines about devices, before anything is measured.
#[derive(Default)]
pub(super) struct Devices {
    lines: Vec<Line>,
    /// How many more there would be, and whether fewer tracks can be named.
    left: usize,
    has_several: bool,
    /// Another track has some too, and nobody said which tracks to tell of.
    others_have: bool,
}

struct Line {
    node: Id,
    name: String,
    /// The number, or nothing for a device that's off.
    number: Option<Setting>,
}

impl Devices {
    pub fn of(whose: &Whose) -> Devices {
        let song = whose.reading.song;
        let (mut told, mut others) = (vec![], vec![]);
        for (&track, name) in whose.tracks.iter().zip(whose.called) {
            let is_told = match whose.listed {
                Listed::All => whose.is_named,
                some => some.asks_for(track),
            };
            match is_told {
                true => told.push((track, &name[..])),
                false => others.push(track),
            }
        }
        told.extend(whose.master.map(|name| (Id::MAIN, name)));
        // First those outside a box, of all the tracks, and then those in one.
        let (mut outside, mut in_boxes) = (vec![], vec![]);
        for &(track, called) in &told {
            let name = |node: Id| match whose.current.get(node) {
                Some(_) => whose.reading.names.name(node),
                // There's nothing with that id afterwards, so it's never said by it.
                None => format!("{called}/{}", shown_name(song, node)),
            };
            let line = |node: Id, is_off: bool| -> Vec<Line> {
                let is_off = is_off || !is_on(song, node);
                let shows = info(song, node).map_or(&[][..], |info| &info.shows[..]);
                let shows = match is_off {
                    true => vec![None],
                    false => shows.iter().cloned().map(Some).collect(),
                };
                let each = shows.into_iter().map(|number| Line {
                    node,
                    name: name(node),
                    number,
                });
                each.collect()
            };
            let on_track = devices(whose.reading, track, shows);
            outside.extend(on_track.into_iter().flat_map(|node| line(node, false)));
            for holder in devices(whose.reading, track, holds_nodes) {
                let is_off = !is_on(song, holder);
                let held = devices(whose.reading, holder, shows).into_iter();
                in_boxes.extend(held.flat_map(|node| line(node, is_off)));
            }
        }
        outside.extend(in_boxes);
        let left = outside.len().saturating_sub(MOST);
        outside.truncate(MOST);
        let is_open = !whose.is_named && !matches!(whose.listed, Listed::Named(_));
        Devices {
            lines: outside,
            left,
            has_several: told.len() > 1,
            others_have: is_open && others.into_iter().any(|track| has_some(song, track)),
        }
    }

    /// The nodes whose numbers are needed.
    pub fn reads(&self) -> Vec<Id> {
        let read = self.lines.iter().filter(|line| line.number.is_some());
        let mut nodes: Vec<Id> = read.map(|line| line.node).collect();
        nodes.dedup();
        nodes
    }

    /// `What devices did, while sound went through them:` and a line for each number, or nothing.
    pub fn says(&self, shown: &[Showed], spelled: NoteNames) -> String {
        let mut text = String::new();
        if !self.lines.is_empty() {
            text += "\n\nWhat devices did, while sound went through them:";
        }
        let mut says_usually = false;
        for Line { node, name, number } in &self.lines {
            let Some(number) = number else {
                text += &format!("\n{name}: it's off");
                continue;
            };
            let mut its = shown.iter();
            let its = its.find(|one| one.node == *node && one.number == number.id);
            let what = setting_in_a_sentence(number);
            let did = match its.and_then(|one| one.did) {
                Some(did) => in_words(number, did, spelled),
                None => "no sound came to it".into(),
            };
            says_usually |= did.starts_with(USUALLY);
            text += &format!("\n{name}, {what}: {did}");
        }
        if self.left > 0 {
            text += &format!("\n{} more don't fit here.", self.left);
            if self.has_several {
                text += " Name fewer tracks in `what` to see them.";
            }
        }
        if says_usually {
            text += &format!("\n{MEANS}");
        }
        if self.others_have {
            let start = if text.is_empty() { "\n\n" } else { "\n" };
            text += &format!("{start}Name a track in `what` to see what its devices did.");
        }
        text
    }
}

const USUALLY: &str = "usually ";

/// `usually 3.2 dB, from 0 to 7.1 dB`, or `3 dB throughout` for one that hardly moved.
fn in_words(number: &Setting, did: Ranged, spelled: NoteNames) -> String {
    let wide = match number.holds {
        Hold::Number { low, high } => high - low,
        Hold::Whole { low, high } => (high - low) as f64,
        _ => 0.0,
    };
    // As fine as a hundredth of the range asks for: a tenth of a dB, or a whole percent.
    let fine = 10f64.powf((wide / 100.0).log10().floor());
    let write = |x: f32| {
        let x = f64::from(x);
        let is_even = number.scale == Scale::Evenly && fine > 0.0 && fine.is_finite();
        // Dividing by a whole number keeps 0.1 exact, and adding 0 turns -0 into 0.
        let x = match is_even {
            true if fine < 1.0 => (x / fine).round() / (1.0 / fine).round() + 0.0,
            true => (x / fine).round() * fine + 0.0,
            false => x,
        };
        number.write(x, spelled)
    };
    let [usual, least, most] = [did.usual, did.least, did.most].map(write);
    if least == most || f64::from(did.most - did.least) <= wide / 100.0 {
        return format!("{usual} throughout");
    }
    // `from 0 to 7.1 dB`: the unit once, if it's the same.
    let unit = |text: &str| text.rsplit_once(' ').map(|(_, unit)| unit.to_string());
    let least = match least.rsplit_once(' ') {
        Some((number, its)) if Some(its) == unit(&most).as_deref() => number.to_string(),
        _ => least,
    };
    format!("{USUALLY}{usual}, from {least} to {most}")
}

fn shows(song: &Records, node: Id) -> bool {
    info(song, node).is_some_and(|info| !info.shows.is_empty())
}

fn holds_nodes(song: &Records, node: Id) -> bool {
    info(song, node).is_some_and(|info| info.holds_nodes)
}

/// The nodes right in this track or box that are such ones, in the order of the sound.
fn devices(reading: &Reading, holder: Id, is: fn(&Records, Id) -> bool) -> Vec<Id> {
    let all = inside(reading.song, holder, Kind::Node);
    let mut all: Vec<Id> = all.filter(|node| is(reading.song, *node)).collect();
    if all.len() > 1 {
        let sound = reading.flow(holder);
        all.sort_by_key(|node| (first_in(&sound, *node), *node));
    }
    all
}

/// Whether anything on this track shows something.
fn has_some(song: &Records, track: Id) -> bool {
    let mut on_it = inside(song, track, Kind::Node);
    on_it.any(|node| {
        shows(song, node) || {
            let mut held = inside(song, node, Kind::Node);
            held.any(|node| shows(song, node))
        }
    })
}

#[cfg(test)]
mod tests;
