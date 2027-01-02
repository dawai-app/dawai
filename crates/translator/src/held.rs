//! What a track has sounding at one moment: the notes that are held, and what plays them. Two of these say whether the one would
//! go on as the other, for when the whole song becomes another state of itself.
use crate::performed::Performed;
use crate::translate::{Translator, definition};
use crate::values::number;
use engine::Clock;
use kit::describe::{Gives, Input};
use song::{Id, Kind, Record, Records, Value};
use std::collections::BTreeSet;
use time::Ticks;

/// See [`held`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    /// Each that began before this moment and goes on past it: its key, where it's written to begin and how hard it's played.
    notes: BTreeSet<(u8, Ticks, u8)>,
    played_by: Vec<Patch>,
}

/// One of the boxes that play them. The engine lets its voices go on only while it's made of the same.
#[derive(Clone, Debug, PartialEq)]
struct Patch {
    /// The box itself, and the nodes in it.
    nodes: Vec<Part>,
    /// From a node in it: to what and into what, if it stays in the box or is its sound.
    cables: BTreeSet<(Id, Option<(Id, Option<String>)>)>,
    /// The settings in it that something outside moves at every sample.
    fast: BTreeSet<(Id, Option<String>)>,
    /// So many notes at once, or the most there could be if something moves that.
    voices: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Part {
    id: Id,
    is: Option<Value>,
    on: bool,
    /// Its recordings and those of its list, each with the field or entry that has it.
    samples: Vec<(Id, String, Id)>,
    entries: Vec<Id>,
}

impl Held {
    /// Whether this has to begin afresh to sound like `next`: a note that's held here is gone there or another, or one is held
    /// there that this doesn't have sounding. A longer note isn't another one, and it plays on.
    pub fn is_other_than(&self, next: &Held) -> bool {
        // There's room only for as many voices as it was made with, and for what moved a setting at every sample.
        let can_be = |was: &Patch, now: &Patch| {
            (&was.nodes, &was.cables) == (&now.nodes, &now.cables)
                && now.fast.is_subset(&was.fast)
                && now.voices <= was.voices
        };
        let goes_on = |now: &Patch| self.played_by.iter().any(|was| can_be(was, now));
        self.notes != next.notes || !next.played_by.iter().all(goes_on)
    }
}

/// What this track has sounding at a moment: `at` in the song, where the running clock says `running`.
pub fn held(
    records: &Records,
    performed: &Performed,
    track: Id,
    (at, running): (Ticks, Ticks),
) -> Held {
    let patterns = Translator::default().patterns_at(records, performed, track, (at, running));
    let mut notes = BTreeSet::new();
    for pattern in patterns.unwrap_or_default() {
        let now = if pattern.counts == Clock::Song {
            at
        } else {
            running
        };
        let into = (now.0 - pattern.from.0 + pattern.into.0).rem_euclid(pattern.round.0);
        for note in pattern.notes.iter().take_while(|note| note.at.0 < into) {
            let ends = (note.at.0 + note.long.0).min(pattern.round.0);
            if ends > into {
                let written = Ticks(now.0 - into + note.at.0);
                notes.insert((note.key, written, note.velocity));
            }
        }
    }
    if notes.is_empty() {
        return Held::default();
    }
    let nodes = records.naming_of(track, Kind::Node);
    let boxes = nodes.filter(|node| {
        let is = definition(records, *node);
        is.is_ok_and(|is| is.holds_nodes || is.takes(Input::Notes))
    });
    Held {
        notes,
        played_by: boxes.map(|id| patch(records, id)).collect(),
    }
}

/// By the engine's own rule for which boxes go on: see `Patches` in crates/engine/src/known.rs.
fn patch(records: &Records, id: Id) -> Patch {
    let inside: Vec<Id> = records.naming_of(id, Kind::Node).collect();
    let all = || [id].into_iter().chain(inside.iter().copied());
    let (mut cables, mut fast) = (BTreeSet::new(), BTreeSet::new());
    let mut voices_move = false;
    let named = all().flat_map(|node| records.naming_of(node, Kind::Cable));
    for cable in named.collect::<BTreeSet<Id>>() {
        let end = |field| records.value(cable, field).and_then(|end| end.id());
        let (Some(from), Some(to)) = (end("from"), end("to")) else {
            continue;
        };
        let into = records.value(cable, "into");
        let into = into.and_then(|into| into.text().map(String::from));
        let (leaves, comes) = (inside.contains(&from), inside.contains(&to));
        let setting = || definition(records, to).ok()?.setting(into.as_deref()?);
        voices_move |= to == id && setting().is_some_and(|setting| setting.id == "voices");
        if leaves {
            // Outside, only that something follows it counts.
            let stays = comes || to == id && setting().is_none();
            let goes = stays.then_some((to, into));
            cables.insert((from, goes));
        } else if comes && setting().is_some_and(|setting| setting.fast) {
            // A whole track gives its sound.
            let gives = definition(records, from).map_or(Gives::Sound, |is| is.gives);
            if gives != Gives::Control {
                fast.insert((to, into));
            }
        }
    }
    let mut curves = records.naming_of(id, Kind::Curve);
    voices_move |= curves.any(|curve| records.value(curve, "setting") == Some("voices".into()));
    let voices = definition(records, id).ok().and_then(|is| {
        let setting = is.setting("voices")?;
        if voices_move {
            return Some(setting.highest);
        }
        let stored = records.get(id)?.get("set.voices");
        stored.map_or(Some(setting.start), |value| number(setting, value))
    });
    Patch {
        nodes: all().map(|id| part(records, id)).collect(),
        cables,
        fast,
        voices: voices.unwrap_or(0.0),
    }
}

fn part(records: &Records, id: Id) -> Part {
    let entries: Vec<Id> = records.naming_of(id, Kind::Entry).collect();
    let samples = |id: Id| {
        let fields = records.get(id).into_iter().flat_map(Record::fields);
        fields.filter_map(move |(field, value)| {
            let sample = value.id().filter(|id| id.kind() == Kind::Sample)?;
            Some((id, field.to_string(), sample))
        })
    };
    Part {
        id,
        is: records.value(id, "is"),
        on: song::is_on(records, id),
        samples: std::iter::once(id)
            .chain(entries.iter().copied())
            .flat_map(samples)
            .collect(),
        entries,
    }
}
