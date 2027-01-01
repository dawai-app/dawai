//! Which tracks get a line of their own. Everything is played and measured the same either way: only the lines differ.
use super::silence::Silence;
use crate::about::{counted, few, info};
use serde_json::json;
use song::{Id, Kind, Record, Records, Step, Value};
use std::collections::{BTreeMap, HashSet};

/// With more tracks than this, the call for "before" doesn't write their names out.
const MOST_WRITTEN: usize = 6;

/// Which tracks get a line. One that isn't among them gets one all the same if something is wrong with it.
#[derive(Clone, Debug, PartialEq)]
pub enum Listed {
    All,
    /// Those that were named beside `main` in `what`.
    Named(Vec<Id>),
    /// Those that the steps of a try touch. `bars` is what was asked for beside them.
    Touched {
        tracks: HashSet<Id>,
        bars: Option<String>,
    },
}

/// One track that was measured, as far as its line goes.
pub(super) struct One<'a> {
    pub id: Id,
    pub name: &'a str,
    /// Nothing is heard of it, or almost nothing.
    pub is_silent: bool,
    pub why: Option<Silence>,
    pub goes_nowhere: bool,
}

impl Listed {
    /// Whether this track gets a line. A silent one does, unless it simply has no clip there.
    pub(super) fn shows(&self, one: &One) -> bool {
        let is_wrong = one.goes_nowhere || one.is_silent && one.why != Some(Silence::NoClip);
        is_wrong || self.asks_for(one.id)
    }

    pub(super) fn asks_for(&self, track: Id) -> bool {
        match self {
            Listed::All => true,
            Listed::Named(tracks) => tracks.contains(&track),
            Listed::Touched {
                tracks: touched, ..
            } => touched.contains(&track),
        }
    }

    /// The line about the tracks that have none, or nothing. `compare` is from [`Listed::compare`].
    pub(super) fn rest(&self, hidden: &[One], compare: &str) -> String {
        if hidden.is_empty() {
            return String::new();
        }
        let many = hidden.len();
        let (isnt, it) = match many {
            1 => ("isn't", "it"),
            _ => ("aren't", "them"),
        };
        let mut line = format!("\n{} {isnt} listed", counted(many, "other track"));
        match self {
            Listed::Touched { .. } => line += &format!(": the steps don't touch {it}."),
            _ => line += ".",
        }
        let empty = hidden.iter().filter(|one| one.is_silent);
        let empty: Vec<String> = empty.map(|one| one.name.to_string()).collect();
        if !empty.is_empty() {
            let has = if empty.len() == 1 { "has" } else { "have" };
            line += &format!(" {} {has} no clip in these bars.", few(&empty));
        }
        line + compare
    }

    /// The call that gives the same lines for the song without the steps, or nothing if this isn't about steps. `current`
    /// is the song as it is, without them. `measured` are the tracks that are, and `then` and `called` the song with the steps
    /// and what each of them is called there.
    pub(super) fn compare(
        &self,
        current: &Records,
        then: &Records,
        (measured, called): (&[Id], &[String]),
    ) -> String {
        let Listed::Touched { tracks, bars } = self else {
            return String::new();
        };
        // One that's only tried isn't in the song.
        let there = measured
            .iter()
            .zip(called)
            .filter(|(id, _)| tracks.contains(id) && current.get(**id).is_some());
        let there: Vec<(Id, &String)> = there.map(|(&id, name)| (id, name)).collect();
        let bars = bars.as_ref();
        let bars = bars.map(|bars| format!(r#""bars": {}"#, json!(bars)));
        let start = "\nTo compare, hear the song without the steps";
        if there.len() > MOST_WRITTEN {
            let bars = bars.map_or_else(String::new, |bars| format!(", and {bars}"));
            return format!(r#"{start}, with "main" and these tracks' names in `what`{bars}."#);
        }
        // Working out every name of a big song takes long, so only one that the steps rename is looked up.
        let names = there.into_iter().map(|(id, called)| {
            let is_renamed = current.name(id) != then.name(id);
            let before = current.name(id).filter(|_| is_renamed);
            before.map_or_else(|| called.clone(), str::to_string)
        });
        let what: Vec<String> = ["main".to_string()]
            .into_iter()
            .chain(names)
            .map(|name| json!(name).to_string())
            .collect();
        let bars = bars.map_or_else(String::new, |bars| format!(", {bars}"));
        format!(r#"{start}: "what": [{}]{bars}"#, what.join(", "))
    }
}

/// The line about the tracks that weren't measured, because `main` was named, or nothing.
pub(super) fn unmeasured(many: usize) -> String {
    let (others, werent, them, their) = match many {
        0 => return String::new(),
        1 => ("other track", "wasn't", "it", "its"),
        _ => ("other tracks", "weren't", "them", "their"),
    };
    format!(
        "\n{many} {others} {werent} measured by themselves, so nothing is said of {them} or of {their} clashes."
    )
}

/// The tracks that have something of their own that `steps` change, and those that such a track's sound goes into or
/// triggers. `was` is the song without them and `then` with them. Nothing if it isn't plain which tracks a step is about:
/// then all are listed.
///
/// It goes by the steps and not through the songs, which takes long for a big one.
pub(super) fn touched(was: &Records, then: &Records, steps: &[Step]) -> Option<HashSet<Id>> {
    let mut changed = HashSet::new();
    for step in steps {
        match step {
            Step::Make { id, .. } | Step::Set { id, .. } => {
                changed.insert(*id);
            }
            // What's in it and what names it goes too.
            Step::Remove(id) => {
                let mut next = vec![*id];
                while let Some(id) = next.pop() {
                    changed.insert(id);
                    next.extend(was.naming(id).filter(|by| !changed.contains(by)));
                }
            }
        }
    }
    let mut found = Touched::default();
    for id in changed {
        for song in [was, then] {
            if let Some(record) = song.get(id) {
                found.changed(song, id, record)?;
            }
        }
    }
    // What their sound goes into or triggers, as it was and as it is then.
    let songs = [was, then].map(|song| (song, cables_from(song)));
    let mut next: Vec<Id> = found.tracks.iter().copied().collect();
    let mut followed = HashSet::new();
    while let Some(track) = next.pop() {
        // Master is followed too: something on it can move or trigger a track.
        if !followed.insert(track) {
            continue;
        }
        for (song, cables) in &songs {
            for &to in cables.get(&track).into_iter().flatten() {
                let mut reached = Touched::default();
                reached.moves(song, to)?;
                next.extend(reached.tracks.iter().copied());
                found.tracks.extend(reached.tracks);
            }
        }
    }
    found.tracks.remove(&Id::MAIN);
    Some(found.tracks)
}

/// Where the cables from each track's things go.
fn cables_from(song: &Records) -> BTreeMap<Id, Vec<Id>> {
    let mut from: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for (_, cable) in song.of(Kind::Cable) {
        let end = |field| cable.get(field).and_then(Value::id);
        if let (Some(start), Some(to)) = (end("from"), end("to"))
            && let Some(track) = song.track_of(start)
        {
            from.entry(track).or_default().push(to);
        }
    }
    from
}

#[derive(Default)]
struct Touched {
    tracks: HashSet<Id>,
    /// Macros of the song that have been followed.
    macros: HashSet<Id>,
}

impl Touched {
    /// This record is different, as `song` has it. Nothing if it isn't plain which tracks that's about.
    fn changed(&mut self, song: &Records, id: Id, record: &Record) -> Option<()> {
        let named = |field| record.get(field).and_then(Value::id);
        match id.kind() {
            Kind::Cable => {
                for end in [named("from"), named("to")] {
                    self.moves(song, end?)?;
                }
            }
            Kind::Curve => {
                // One in a clip is that track's own, also when it moves a macro.
                if let Some(clip) = record.owner() {
                    self.tracks.insert(song.track_of(clip)?);
                }
                self.moves(song, named("node")?)?;
            }
            Kind::Point => {
                let curve = song.get(record.owner()?)?;
                self.moves(song, curve.get("node").and_then(Value::id)?)?;
            }
            Kind::Track | Kind::Clip | Kind::Note | Kind::Node | Kind::Rack | Kind::Entry => {
                self.moves(song, id)?;
            }
            // The tempo, a signature, the song itself, and whatever else.
            _ => return None,
        }
        Some(())
    }

    /// Something is different about this thing, or about what goes into it. A macro of the song is on no track, so it's about
    /// whatever it moves. Nothing if that can't be told, or it moves the tempo.
    fn moves(&mut self, song: &Records, thing: Id) -> Option<()> {
        if let Some(track) = song.track_of(thing) {
            self.tracks.insert(track);
            return Some(());
        }
        let is_macro = info(song, thing).is_some_and(|info| info.knob.is_some());
        if !is_macro || song.get(thing)?.get("tempo").is_some() {
            return None;
        }
        if self.macros.insert(thing) {
            for cable in song.naming_of(thing, Kind::Cable) {
                let cable = song.get(cable)?;
                if cable.get("from").and_then(Value::id) == Some(thing) {
                    self.moves(song, cable.get("to").and_then(Value::id)?)?;
                }
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;
