//! Which notes end others. Every box on a track hears of every note, so it can work out for itself which of its own voices
//! another box's note chokes. So it doesn't matter which box runs first.
use super::Own;
use crate::out::Out;
use crate::place::{Place, Times};
use crate::plan::{EntryValue, Node};
use crate::settings::Moving;
use kit::SampleRate;
use time::Ticks;

/// The choke group of every key. 0 is none.
pub(crate) type Groups = [u8; 128];

/// What the others on its track need to know of a box with choke groups.
pub(crate) struct Chokes {
    /// Which of the nodes the box is, in the order they run.
    pub of: usize,
    pub track: usize,
    pub groups: Groups,
    /// Which notes it plays, now.
    pub lowest: Moving,
    pub highest: Moving,
    /// Which of the places it runs in.
    pub place: usize,
}

impl Chokes {
    /// Before every block, for all of them. What moves the range is as it was in the last block.
    pub fn next(&mut self, places: &[Place], time: &Times, rate: SampleRate, outs: &[Out]) {
        self.lowest.next(places, time, rate.0 as f64, outs);
        self.highest.next(places, time, rate.0 as f64, outs);
    }

    pub fn begin_afresh(&mut self) {
        self.lowest.begin_afresh();
        self.highest.begin_afresh();
    }

    /// The song gets to what's ahead at another time than before.
    pub fn look_again(&mut self) {
        self.lowest.look_again();
        self.highest.look_again();
    }

    /// Someone turns a knob of the box.
    pub fn hold(&mut self, setting: &str, x: f32, played: i64) {
        let own = [&mut self.lowest, &mut self.highest].into_iter();
        let own = own.filter(|moving| moving.of.id == setting);
        own.for_each(|moving| moving.hold(x, played));
    }

    /// Which group a note of this key chokes, as a bit. A note that this box doesn't play chokes nothing.
    pub fn by(&self, key: u8) -> u32 {
        let plays = (self.lowest.end()..=self.highest.end()).contains(&(key as f32));
        match self.groups[key as usize & 127] {
            group if plays && group > 0 => 1 << group,
            _ => 0,
        }
    }
}

/// Adds what a note chokes to its tick's. The notes come in order. Once there's no room, later ticks aren't added.
pub(crate) fn add(ticks: &mut Vec<(Ticks, u32)>, tick: Ticks, groups: u32) {
    let room = ticks.len() < ticks.capacity();
    match ticks.last_mut() {
        _ if groups == 0 => {}
        Some((last, all)) if *last == tick => *all |= groups,
        _ if room => ticks.push((tick, groups)),
        _ => {}
    }
}

/// From a box's rows. The first row with a key counts.
pub(crate) fn groups(node: &Node) -> Result<Groups, String> {
    let mut groups = [0; 128];
    let mut found = [false; 128];
    let each = node.is.list.as_ref().map_or(&[][..], |list| list.each);
    let at = |id: &str| {
        let at = each.iter().position(|s| s.id == id);
        at.ok_or_else(|| format!("{}'s rows have no \"{id}\"", node.is.name))
    };
    let (note, choke) = (at("note")?, at("choke")?);
    for row in &node.list {
        if let (EntryValue::Number(key), EntryValue::Number(group)) =
            (&row.values[note], &row.values[choke])
        {
            let key = key.round() as usize & 127;
            if !std::mem::replace(&mut found[key], true) {
                groups[key] = group.round() as u8;
            }
        }
    }
    Ok(groups)
}

/// The two settings that say which notes a box plays, out of all of them.
pub(crate) fn range(own: &Own, settings: Vec<Moving>) -> Option<(Moving, Moving)> {
    let (mut lowest, mut highest) = (None, None);
    for (i, setting) in settings.into_iter().enumerate() {
        if i == own.lowest {
            lowest = Some(setting);
        } else if i == own.highest {
            highest = Some(setting);
        }
    }
    lowest.zip(highest)
}
