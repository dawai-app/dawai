//! What things are called in every tool: `bass`, `bass/filter`, `bass@17`, `bass/filter.cutoff` or `n12`. From a name
//! to the thing, and back to a name that finds it again.
use crate::Refusal;
use crate::about::{
    counted, few, in_order, info, listed, no_such_setting, shown_name, slices, time_in, timeline,
    track_of,
};
use crate::places::{Bars, plain};
use crate::volume;
use song::{Id, Kind, NoteNames, Part, Record, Records};
use stage::Stage;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use time::Ticks;

#[cfg(test)]
mod tests;

/// A reply calls these by the bar they start at, such as `section@33`. A section can be named by its name too.
const BY_BAR: [Kind; 3] = [Kind::Section, Kind::Tempo, Kind::Signature];

/// What has things inside it: nodes and clips on a track, slices in a sample.
const BEFORE_A_SLASH: [Kind; 2] = [Kind::Track, Kind::Sample];

/// These mean something of their own in one tool or another, so an agent can't call anything by them that goes by its name
/// alone. What's on a track is always written with its track, so there it's only [`ON_EVERY_TRACK`].
const DAWAIS_WORDS: [(&str, &str); 15] = [
    ("song", "the whole song"),
    ("main", "the final mix"),
    ("in", "where sound comes into a track"),
    ("out", "where a track's sound leaves"),
    ("set", "changing a setting"),
    ("macros", "all the song's macros"),
    ("samples", "all the song's samples"),
    ("players", "all the song's players"),
    ("waiting", "what's waiting to land"),
    ("now", "what's going on in the song"),
    ("log", "the list of changes"),
    ("section", "a section of the song"),
    ("tempo", "the song's tempo"),
    ("signature", "the song's time signature"),
    ("none", "an empty setting"),
];

/// Every track has nodes of its own that are called this, and `after` takes these for them.
const ON_EVERY_TRACK: [&str; 2] = ["in", "out"];

/// The words `at` takes besides names. Something in the song that's called one of these goes by its id.
const WORDS: [&str; 6] = ["macros", "samples", "players", "waiting", "now", "log"];

/// Something in the song, and which part of it if the name said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thing {
    pub id: Id,
    pub part: Option<Of>,
}

/// One part of a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// A field of its own, such as `name`.
    Field(&'static str),
    /// A setting of a node.
    Setting(&'static str),
    /// A setting that's a list, such as a box's rows.
    List(&'static str),
    /// `top` and `bottom` together.
    Signature,
}

/// The clip in the grid that this is, or belongs to. It's only heard once it's launched. `record` is what there is of each.
pub fn grid_clip<'a>(record: impl Fn(Id) -> Option<&'a Record>, id: Id) -> Option<Id> {
    let mut at = id;
    while at.kind() != Kind::Clip {
        at = record(at)?.owner()?;
    }
    let in_grid = record(at)?.get("row").is_some();
    Some(at).filter(|_| in_grid)
}

/// By the track something is on, or nothing if it goes by its name alone, and the name in small letters.
type ByName = HashMap<(Option<Id>, String), Vec<Id>>;

/// What takes long to work out about a song's names, once something asks for it. An edit hands it on from each of its steps to
/// the next, for as long as they change none of it.
#[derive(Clone, Default)]
pub struct Known {
    bars: Rc<OnceCell<Bars>>,
    all: Rc<OnceCell<ByName>>,
    /// Kept when the rest has to be worked out again.
    numbers: Rc<RefCell<Vec<Numbered>>>,
}

/// A slice that an agent named by its number, such as `break/3`, and which one that was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbered {
    pub sample: Id,
    pub number: usize,
    pub slice: Id,
}

impl Known {
    /// For a song whose names or bars are different now.
    pub fn renewed(&self) -> Known {
        Known {
            numbers: self.numbers.clone(),
            ..Known::default()
        }
    }

    /// Every slice that was named by its number since this was last asked.
    pub fn take_numbers(&self) -> Vec<Numbered> {
        self.numbers.take()
    }
}

/// Every name in a song, to look things up in.
pub struct Names<'a> {
    pub records: &'a Records,
    /// How the song's key spells a note.
    pub notes: NoteNames,
    known: Known,
    /// What sounds now. Something in it can be gone from the song already, while its removal waits.
    heard: Option<Box<Names<'a>>>,
}

/// From a name to the thing.
impl<'a> Names<'a> {
    pub fn new(records: &'a Records) -> Names<'a> {
        Names::knowing(records, &Known::default())
    }

    /// With what's known of the same song already, or of one that has the same names, tempos and signatures.
    pub fn knowing(records: &'a Records, known: &Known) -> Names<'a> {
        let known = known.clone();
        let notes = records.note_names();
        Names {
            records,
            notes,
            known,
            heard: None,
        }
    }

    /// Every name in the song as it will be. From an id to a name it also knows what's only still heard, but not the other way.
    pub fn and_heard(stage: &'a Stage) -> Names<'a> {
        let heard = Some(Box::new(Names::new(stage.sound())));
        let records = stage.song().records();
        Names {
            heard,
            ..Names::new(records)
        }
    }

    /// The names of what sounds, if this is only in that.
    fn only_heard(&self, id: Id) -> Option<&Names<'a>> {
        let heard = self.heard.as_deref()?;
        let is_only = self.records.get(id).is_none() && heard.records.get(id).is_some();
        is_only.then_some(heard)
    }

    /// What has this in it: the song as it will be, or else what sounds.
    pub fn records_with(&self, id: Id) -> &'a Records {
        self.only_heard(id)
            .map_or(self.records, |heard| heard.records)
    }

    /// Whether what's known is what working it out again gives.
    #[cfg(test)]
    pub fn are_right(&self) -> bool {
        let new = Names::new(self.records);
        let bars = self.known.bars.get();
        let all = self.known.all.get();
        bars.is_none_or(|bars| bars == new.bars()) && all.is_none_or(|all| all == new.all())
    }

    /// The timeline's.
    pub fn bars(&self) -> &Bars {
        self.known.bars.get_or_init(|| Bars::of_song(self.records))
    }

    fn all(&self) -> &ByName {
        self.known.all.get_or_init(|| {
            let mut all = ByName::new();
            // In the order a refusal lists them.
            let alone = [
                Kind::Track,
                Kind::Section,
                Kind::Row,
                Kind::Sample,
                Kind::Player,
            ];
            for kind in alone
                .into_iter()
                .chain([Kind::Node, Kind::Clip, Kind::Rack])
            {
                for (id, _) in self.records.of(kind) {
                    let on = track_of(self.records, id).filter(|_| !alone.contains(&kind));
                    let name = plain(self.records.name(id).unwrap_or_default());
                    all.entry((on, name)).or_default().push(id);
                }
            }
            all
        })
    }

    fn called(&self, on: Option<Id>, name: &str) -> &[Id] {
        let found = self.all().get(&(on, plain(name)));
        found.map_or(&[], |ids| ids)
    }

    /// What a name means. If it could be two things it's refused, and both are listed.
    pub fn find(&self, text: &str) -> Result<Thing, Refusal> {
        let text = text.trim();
        // The part comes after the last dot that a letter follows. Any other is in a place, such as `bass@17|3.5`.
        let mut dots = text.match_indices('.').map(|(n, _)| n).rev();
        let part = dots.find(|n| text[n + 1..].starts_with(char::is_alphabetic));
        let found = match part {
            None => Ok(Thing {
                id: self.whole(text)?,
                part: None,
            }),
            Some(dot) => {
                let (whole, part) = (&text[..dot], text[dot + 1..].trim());
                // Of several with one name, what has that part counts: only a track has a level, so `drums.level` is the
                // track also when a row is called Drums, and only a node has a cutoff, also when a clip has its name.
                let has = |id| self.has_part(id, part);
                let id = match whole.split_once('/') {
                    _ if whole.contains('@') => self.whole(whole)?,
                    Some((holder, name)) => {
                        let holder = self.holder(holder, &BEFORE_A_SLASH)?;
                        self.inside(holder, name.trim(), has)?
                    }
                    None => self.alone(whole, has)?,
                };
                self.part(id, part)
            }
        }?;
        // By its own id it always means that one.
        if text.contains('/') && self.records.is_slice(found.id) {
            self.was_numbered(found.id);
        }
        Ok(found)
    }

    fn was_numbered(&self, slice: Id) {
        let Some(sample) = self.records.get(slice).and_then(Record::owner) else {
            return;
        };
        let at = slices(self.records, sample)
            .iter()
            .position(|id| *id == slice);
        if let Some(at) = at {
            let number = at + 1;
            let numbered = Numbered {
                sample,
                number,
                slice,
            };
            self.known.numbers.borrow_mut().push(numbered);
        }
    }

    /// The same where only things of these kinds make sense. Others with the same name don't make it unclear.
    pub fn find_one_of(&self, text: &str, kinds: &[Kind]) -> Result<Thing, Refusal> {
        let text = text.trim();
        let is_one = |id: Id| kinds.contains(&id.kind());
        let id = plain(text).parse::<Id>().ok();
        let id = id.filter(|id| self.records.get(*id).is_some());
        let one = match id {
            Some(Id::MAIN) => Some(self.the_final_mix(text, is_one)?),
            None if !text.contains(['@', '.']) => match text.split_once('/') {
                Some((holder, name)) => self.one_on_a_track(holder, name, is_one),
                None => {
                    let mut all = self.called(None, text).iter().filter(|id| is_one(**id));
                    all.next().filter(|_| all.next().is_none()).copied()
                }
            },
            _ => None,
        };
        match one {
            Some(id) => Ok(Thing { id, part: None }),
            // It says what's wrong.
            None => self.find(text),
        }
    }

    /// `track/name`, where only what `counts` can stand. Nothing if that doesn't leave one.
    fn one_on_a_track(&self, holder: &str, name: &str, counts: impl Fn(Id) -> bool) -> Option<Id> {
        let track = self.holder(holder, &BEFORE_A_SLASH).ok()?;
        if track.kind() != Kind::Track {
            return None;
        }
        let name = last_part(name);
        // An id always means its own thing, which `find` sees to.
        let id = plain(name).parse::<Id>().ok();
        if id.is_some_and(|id| id != Id::MAIN && track_of(self.records, id) == Some(track)) {
            return None;
        }
        let all = self.called(Some(track), name).iter().copied();
        let fit: Vec<Id> = all.filter(|id| counts(*id)).collect();
        self.the_one(&fit)
    }

    /// The track that a name alone means while sections have it too, and those sections. Not for an id.
    pub fn track_and_sections(&self, name: &str) -> Option<(Id, Vec<Id>)> {
        let id = plain(name).parse::<Id>().ok();
        if id.is_some_and(|id| self.records.get(id).is_some()) {
            return None;
        }
        let all = self.called(None, name);
        let track = the_track(all)?;
        let sections: Vec<Id> = all.iter().copied().filter(|id| *id != track).collect();
        Some((track, sections)).filter(|(_, sections)| !sections.is_empty())
    }

    /// Every track whose name a section has too, with those sections.
    pub fn shared(&self) -> Vec<(Id, Vec<Id>)> {
        let sections = self.records.of(Kind::Section);
        let names = sections.filter_map(|(id, _)| self.records.name(id));
        let mut all: Vec<(Id, Vec<Id>)> = names
            .filter_map(|name| self.track_and_sections(name))
            .collect();
        all.sort();
        all.dedup();
        all
    }

    /// `There's a section Guitar too: section@9`.
    pub fn too(&self, sections: &[Id]) -> String {
        let name = sections.first().map(|id| shown_name(self.records, *id));
        let all: Vec<String> = sections.iter().map(|id| self.name(*id)).collect();
        let are = match sections {
            [_] => "There's a section",
            _ => "There are sections",
        };
        format!("{are} {} too: {}", name.unwrap_or_default(), listed(&all))
    }

    /// Something whole, with no part of it named.
    fn whole(&self, text: &str) -> Result<Id, Refusal> {
        if let Some((of, place)) = text.split_once('@') {
            return self.at_place(of.trim(), place.trim());
        }
        match text.split_once('/') {
            Some((holder, name)) => {
                let holder = self.holder(holder, &BEFORE_A_SLASH)?;
                self.inside(holder, name.trim(), |_| true)
            }
            None => match self.track_and_sections(text) {
                Some((track, _)) => Ok(track),
                None => self.alone(text, |_| true),
            },
        }
    }

    /// What comes before a `/` or an `@`: something of these kinds.
    fn holder(&self, name: &str, kinds: &[Kind]) -> Result<Id, Refusal> {
        self.alone(name, |id| kinds.contains(&id.kind()))
    }

    /// An id, or something that goes by its name alone. Only what `counts` can make a name unclear.
    fn alone(&self, name: &str, counts: impl Fn(Id) -> bool) -> Result<Id, Refusal> {
        let name = name.trim();
        let id = plain(name).parse::<Id>().ok();
        // dawai's own words and ids come before any name that a person gave.
        if let Some(id) = id.filter(|id| self.records.get(*id).is_some()) {
            return match id {
                Id::MAIN => self.the_final_mix(name, counts),
                _ => Ok(id),
            };
        }
        let all = self.called(None, name);
        let fit: Vec<Id> = all.iter().copied().filter(|id| counts(*id)).collect();
        // If nothing of that name can stand here, what has it says why.
        match if fit.is_empty() { all } else { &fit } {
            [one] => Ok(*one),
            [] => {
                let tracks = self.records.of(Kind::Track);
                let on = tracks.flat_map(|(track, _)| self.called(Some(track), name));
                let on: Vec<String> = on.map(|id| self.name(*id)).collect();
                if on.is_empty() && volume::is_meant(name) {
                    return Err(volume::cant());
                }
                let fix = match &on[..] {
                    [] => self.the_tracks(),
                    some => format!("On a track there's {}", few(some)),
                };
                let wrong = match id {
                    Some(id) => format!("There's no {id} in the song"),
                    None => format!("There's nothing called \"{name}\""),
                };
                Err(Refusal::new(wrong, fix))
            }
            several => Err(self.several(name, several)),
        }
    }

    /// `main` is the one id that's a word too, and people call things that. Then it's refused, like any name that fits
    /// two things. Only what `counts` is one of those. But the final mix has to have one way to be named: if its own name
    /// doesn't do, this does.
    fn the_final_mix(&self, name: &str, counts: impl Fn(Id) -> bool) -> Result<Id, Refusal> {
        let Some(own) = self.name_of(Id::MAIN) else {
            return Ok(Id::MAIN);
        };
        let main = plain(name);
        let is_too = |id: &Id| {
            let kind = id.kind();
            // What's on a track is never called by its name alone.
            let alone = kind != Kind::Song && track_of(self.records, *id).is_none();
            (kind == Kind::Track || alone)
                && *id != Id::MAIN
                && self.records.name(*id).is_some_and(|n| plain(n) == main)
                && counts(*id)
        };
        let others: Vec<Id> = self
            .records
            .iter()
            .map(|(id, _)| id)
            .filter(is_too)
            .collect();
        if others.is_empty() {
            return Ok(Id::MAIN);
        }
        let all: Vec<String> = others.iter().map(|id| self.described(*id)).collect();
        let fix = format!(
            "Use the id of one: {}; for the final mix, write {own}",
            listed(&all)
        );
        Err(Refusal::new(could_be(name, others.len() + 1), fix))
    }

    /// Where anyone who asked for something that isn't there can go on from.
    pub fn the_tracks(&self) -> String {
        let tracks = in_order(self.records, Kind::Track).into_iter();
        let tracks: Vec<String> = tracks.map(|id| self.name(id)).collect();
        match tracks.len() {
            1 => format!("The only track is {}", few(&tracks)),
            _ => format!("The tracks are {}", few(&tracks)),
        }
    }

    /// Says that a name could be any of these.
    pub fn several(&self, name: &str, ids: &[Id]) -> Refusal {
        let all: Vec<String> = ids.iter().map(|id| self.described(*id)).collect();
        let fix = format!("Use the id of one: {}", listed(&all));
        Refusal::new(could_be(name, ids.len()), fix)
    }

    /// `the clip Answer (c31) at 17|1`: enough to tell it from another with the same name.
    fn described(&self, id: Id) -> String {
        let kind = match info(self.records, id) {
            Some(info) => info.id,
            None => id.kind().info().name,
        };
        let place = match id.kind() {
            Kind::Clip | Kind::Section => format!(" {}", self.clip_place(id)),
            Kind::Node => match self.records.get(id).and_then(Record::owner) {
                Some(of) if of.kind() == Kind::Node => {
                    format!(" in {}", shown_name(self.records, of))
                }
                _ => String::new(),
            },
            _ => String::new(),
        };
        format!("the {kind} {} ({id}){place}", shown_name(self.records, id))
    }

    /// `at 17|1`, or `in Row 1`. A section's is like a timeline clip's.
    pub fn clip_place(&self, clip: Id) -> String {
        if let Some(at) = time_in(self.records, clip, "at") {
            return format!("at {}", self.bars().place(at));
        }
        let row = self
            .records
            .get(clip)
            .and_then(|clip| clip.get("row")?.id());
        row.map_or(String::new(), |row| {
            format!("in {}", shown_name(self.records, row))
        })
    }

    /// `bass/filter`, `bass/Answer` or `break/3`. Of several with one name, only what `counts` can make it unclear, if
    /// any of them does.
    fn inside(&self, holder: Id, name: &str, counts: impl Fn(Id) -> bool) -> Result<Id, Refusal> {
        let of = shown_name(self.records, holder);
        if holder.kind() == Kind::Sample {
            return self.slice(holder, &of, name);
        }
        if holder.kind() != Kind::Track {
            let wrong = format!("{of} isn't a track, so nothing is named inside it");
            return Err(Refusal::new(wrong, "Use the name of a track before the /"));
        }
        let name = last_part(name);
        let id = plain(name).parse::<Id>().ok();
        // Inside something, `main` can only be a name.
        let id = id.filter(|id| *id != Id::MAIN);
        if let Some(id) = id.filter(|id| track_of(self.records, *id) == Some(holder)) {
            return Ok(id);
        }
        match self.called(Some(holder), name) {
            [] => {
                let on = |kind| {
                    let all = self.records.of(kind).map(|(id, _)| id);
                    all.filter(|id| track_of(self.records, *id) == Some(holder))
                };
                let all = on(Kind::Node).chain(on(Kind::Clip)).chain(on(Kind::Rack));
                let all: Vec<String> = all.map(|id| self.name(id)).collect();
                let wrong = format!("There's no \"{name}\" on {of}");
                Err(Refusal::new(wrong, format!("It has {}", listed(&all))))
            }
            several => {
                let fit: Vec<Id> = several.iter().copied().filter(|id| counts(*id)).collect();
                let all = if fit.is_empty() { several } else { &fit };
                let one = self.the_one(all);
                one.ok_or_else(|| self.several(&format!("{of}/{name}"), all))
            }
        }
    }

    /// Of several with one name. A track comes before sections, and among clips it's the one in the grid.
    fn the_one(&self, ids: &[Id]) -> Option<Id> {
        if let [one] = ids {
            return Some(*one);
        }
        if let Some(track) = the_track(ids) {
            return Some(track);
        }
        let in_grid = |id: &&Id| {
            let clip = self.records.get(**id);
            clip.is_some_and(|clip| clip.get("row").is_some())
        };
        let mut grid = ids.iter().filter(in_grid);
        let one = grid.next().filter(|_| grid.next().is_none());
        let clips = ids.iter().all(|id| id.kind() == Kind::Clip);
        one.copied().filter(|_| clips)
    }

    /// `break/3`: the third slice.
    fn slice(&self, sample: Id, of: &str, number: &str) -> Result<Id, Refusal> {
        let slices = slices(self.records, sample);
        let place = number.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        let slice = place.and_then(|n| slices.get(n));
        slice.copied().ok_or_else(|| {
            let fix = match slices.len() {
                0 => "It isn't cut into slices, so use its name alone".into(),
                n => format!("It has {}: {of}/1 to {of}/{n}", counted(n, "slice")),
            };
            Refusal::new(format!("There's no slice \"{number}\" of {of}"), fix)
        })
    }

    /// `bass@17`, `bass@17|3` or `section@33`.
    fn at_place(&self, of: &str, place: &str) -> Result<Id, Refusal> {
        let at = self.bars().read_place(place)?;
        let kind = BY_BAR.into_iter().find(|k| k.info().name == plain(of));
        let (name, all) = match kind {
            Some(kind) => {
                let mut all: Vec<Id> = self.records.of(kind).map(|(id, _)| id).collect();
                all.sort_by_key(|id| time_in(self.records, *id, "at"));
                (format!("the {kind}s"), all)
            }
            None => {
                let track = self.holder(of, &[Kind::Track])?;
                let name = shown_name(self.records, track);
                if track.kind() != Kind::Track {
                    let wrong = format!("{name} isn't a track, so it has no clips");
                    return Err(Refusal::new(wrong, "Use the name of a track before the @"));
                }
                (name, timeline(self.records, track))
            }
        };
        let start = |id: &Id| time_in(self.records, *id, "at");
        let starts = |id: &&Id| match (start(id), place.contains('|')) {
            (Some(start), false) => self.bars().bar(start) == self.bars().bar(at),
            (start, _) => start == Some(at),
        };
        let mut here: Vec<Id> = all.iter().filter(starts).copied().collect();
        if here.is_empty() && kind.is_none() {
            // Or else the clip that's playing there.
            let end = |id: &Id| Some(start(id)?.0 + time_in(self.records, *id, "for")?.0);
            let plays = |id: &&Id| start(id) <= Some(at) && end(id) > Some(at.0);
            here = all.iter().filter(plays).copied().collect();
        }
        match here[..] {
            [one] => Ok(one),
            [] => {
                let all: Vec<String> = all.iter().map(|id| self.name(*id)).collect();
                let wrong = match kind {
                    Some(kind) => format!("No {kind} starts at {place}"),
                    None => format!("{name} has no clip on the timeline at {place}"),
                };
                Err(Refusal::new(wrong, format!("There's {}", listed(&all))))
            }
            ref several => Err(self.several(&format!("{of}@{place}"), several)),
        }
    }

    /// What can come after something's dot, for a refusal. What a node is never changes, so it's not worth offering.
    pub fn all_of(&self, id: Id) -> Vec<&'static str> {
        let names = self.parts(id).into_iter().map(|(name, _)| name);
        names.filter(|name| *name != "is").collect()
    }

    /// Whether an agent can call something this: a name that would be unclear is refused, though a person can give it.
    /// `is` is the thing if it's there already, and `on` the track it's on.
    pub fn can_call(&self, is: Option<Id>, on: Option<Id>, name: &str) -> Result<(), Refusal> {
        self.is_free_for(is.map(Id::kind), is, on, name)
    }

    /// The same for a track, a row or a section that isn't there yet. A section can have the name of a track, a row or
    /// another section.
    pub fn can_call_a_new(&self, kind: Kind, name: &str) -> Result<(), Refusal> {
        self.is_free_for(Some(kind), None, None, name)
    }

    /// The same for a clip, a node or a rack that isn't there yet. On a track, a clip can have the name of a node or a
    /// rack.
    pub fn can_call_on(&self, kind: Kind, on: Option<Id>, name: &str) -> Result<(), Refusal> {
        self.is_free_for(Some(kind), None, on, name)
    }

    fn is_free_for(
        &self,
        kind: Option<Kind>,
        is: Option<Id>,
        on: Option<Id>,
        name: &str,
    ) -> Result<(), Refusal> {
        let said = plain(name);
        if said.is_empty() {
            return Err(Refusal::new("A name can't be empty", "Use a word or two"));
        }
        if name.contains(['/', '.', '@', '|']) || name.contains(char::is_control) {
            let wrong = "A name can't have / . @ or | in it";
            return Err(Refusal::new(wrong, "Use letters, numbers and spaces"));
        }
        // Something new that needs no name gets one.
        let fix = match (is, on) {
            (None, Some(_)) => "Use another name, or leave it out and dawai picks one",
            _ => "Use another name",
        };
        let word = DAWAIS_WORDS.iter().find(|(word, _)| *word == said);
        let is_fine = on.is_some() && !ON_EVERY_TRACK.contains(&said.as_str());
        if let Some((_, means)) = word.filter(|_| !is_fine) {
            let wrong = format!("\"{name}\" already means {means} in dawai");
            return Err(Refusal::new(wrong, fix));
        }
        if word.is_none() && said.parse::<Id>().is_ok() {
            let wrong =
                format!("\"{name}\" looks like one of dawai's own ids, a letter and a number");
            return Err(Refusal::new(wrong, fix));
        }
        // A song has two verses, and a row and a section called Chorus belong together.
        // So do a clip and what it plays, on its track.
        let can_share = |other: Kind| {
            matches!(
                (kind, other),
                (Some(Kind::Section), Kind::Section | Kind::Row | Kind::Track)
                    | (Some(Kind::Row | Kind::Track), Kind::Section)
            ) || on.is_some()
                && matches!(
                    (kind, other),
                    (Some(Kind::Clip), Kind::Node | Kind::Rack)
                        | (Some(Kind::Node | Kind::Rack), Kind::Clip)
                )
        };
        let mut others = self.called(on, name).iter();
        let taken = others.find(|id| Some(**id) != is && !can_share(id.kind()));
        let Some(taken) = taken.copied() else {
            return Ok(());
        };
        let kind = match info(self.records, taken) {
            // The only nodes that go by their name alone.
            Some(_) if on.is_none() => "macro",
            Some(_) => "node",
            None => taken.kind().info().name,
        };
        let place = match taken.kind() {
            Kind::Section => format!(" {}", self.clip_place(taken)),
            _ => String::new(),
        };
        let known = format!(
            "a {kind} called {} ({taken}){place}",
            shown_name(self.records, taken)
        );
        let wrong = match on {
            Some(track) => format!("{} already has {known}", shown_name(self.records, track)),
            None => format!("There's already {known}"),
        };
        Err(Refusal::new(wrong, fix))
    }

    /// `Clip`, or the next that's free on a track: `Clip 2`. The same as [`Records::free_name`].
    pub fn free(&self, on: Id, name: &str) -> String {
        let is_free = |name: &String| self.called(Some(on), name).is_empty();
        let free = song::numbered(name).find(is_free);
        free.expect("the numbers never run out")
    }

    /// The same for what goes by its name alone, such as a sample. A name that means something in dawai gets a number too. It
    /// can't have marks in it.
    pub fn free_alone(&self, name: &str) -> String {
        let is_free = |name: &String| self.can_call(None, None, name).is_ok();
        // There's room for a number after it: a name has 200 characters at most.
        let short: String = name.chars().take(190).collect();
        let more = (2..).map(|n| format!("{} {n}", short.trim_end()));
        let mut all = std::iter::once(name.to_string()).chain(more);
        all.find(is_free).expect("the numbers never run out")
    }

    fn has_part(&self, id: Id, name: &str) -> bool {
        self.part_called(id, name).is_some()
    }

    fn part_called(&self, id: Id, name: &str) -> Option<Thing> {
        let wanted = plain(name).replace([' ', '-'], "_");
        let parts = self.parts(id).into_iter();
        let mut parts = parts.filter(|(name, _)| *name == wanted);
        parts.next().map(|(_, thing)| thing)
    }

    /// Whether something that goes by its name alone has this one: a track, a macro, a row, a sample or a player. A
    /// section doesn't count: a row can have its name.
    pub fn is_called(&self, name: &str) -> bool {
        let mut all = self.called(None, name).iter();
        all.any(|id| id.kind() != Kind::Section)
    }

    /// The row with this name, where only a row makes sense. Then it doesn't matter what else has it, such as a section.
    pub fn row_called(&self, name: &str) -> Option<Id> {
        let id = plain(name).parse::<Id>().ok();
        if id.is_some_and(|id| id != Id::MAIN && self.records.get(id).is_some()) {
            return None;
        }
        let all = self.called(None, name).iter();
        let mut rows = all.filter(|id| id.kind() == Kind::Row);
        let one = rows.next().filter(|_| rows.next().is_none());
        one.copied()
    }

    /// What to call a row where only a row makes sense. Two with the same name go by their ids.
    pub fn row(&self, row: Id) -> String {
        let name = self.records.name(row).map(str::to_string);
        let name = name.filter(|name| self.row_called(name) == Some(row));
        name.unwrap_or_else(|| self.name(row))
    }

    /// `Scene 1`, or the first number that's free. Older songs call their scenes `Row 1`, which takes the number too.
    pub fn free_row(&self) -> String {
        let free = (1..).find(|n| {
            let taken = |word| self.is_called(&format!("{word} {n}"));
            !taken("Scene") && !taken("Row")
        });
        format!("Scene {}", free.expect("the numbers never run out"))
    }

    /// The part of something that comes after the dot.
    fn part(&self, id: Id, name: &str) -> Result<Thing, Refusal> {
        self.part_called(id, name).ok_or_else(|| {
            let wrong = format!("{} has no \"{name}\"", self.name(id));
            let has = format!("It has {}", self.all_of(id).join(", "));
            let kind = info(self.records, id).map_or("", |info| info.id);
            Refusal::new(wrong, no_such_setting(kind, name, has))
        })
    }

    /// Everything that can come after something's dot. If two have the same name, it's the first.
    fn parts(&self, id: Id) -> Vec<(&'static str, Thing)> {
        let mut all = vec![];
        let mut add = |name, id, part| {
            let part = Some(part);
            all.push((name, Thing { id, part }));
        };
        // A track's level and mute are on nodes of its own.
        let own = [Part::Level, Part::Mute].map(|part| self.records.own_node(id, part));
        let nodes = own.into_iter().flatten().chain([id]);
        for node in nodes {
            let Some(info) = info(self.records, node) else {
                continue;
            };
            for setting in &info.settings {
                add(setting.id, node, Of::Setting(setting.id));
            }
            for list in &info.lists {
                add(list.id, node, Of::List(list.id));
            }
        }
        match id.kind() {
            // Records of their own. What the song has is the ones at its start.
            Kind::Song => {
                for (kind, part) in [
                    (Kind::Tempo, Of::Field("bpm")),
                    (Kind::Signature, Of::Signature),
                ] {
                    let all = self.records.of(kind).map(|(id, _)| id);
                    let first = all.min_by_key(|id| time_in(self.records, *id, "at"));
                    add(kind.info().name, first.unwrap_or(id), part);
                }
            }
            Kind::Clip | Kind::Signature => add("signature", id, Of::Signature),
            Kind::Sample => add("slices", id, Of::List("slices")),
            _ => {}
        }
        for field in id.kind().info().fields {
            // What it belongs to isn't one, and a signature is written whole. How far a macro moves the tempo is a connection.
            // Which rack something is in is said with `group`, `move` and their like. Only a rack's macro can be pinned.
            let is_pinnable = || {
                let in_a_rack = self.records.value(id, "rack").is_some();
                in_a_rack && crate::edit::is_macro(self.records, id)
            };
            let is_a_macros = id.kind() == Kind::Node
                && (["tempo", "rack"].contains(&field.name)
                    || field.name == "pinned" && !is_pinnable());
            if !is_a_macros && !["in", "set", "own", "top", "bottom"].contains(&field.name) {
                add(field.name, id, Of::Field(field.name));
            }
        }
        all
    }
}

/// From a thing to its name.
impl Names<'_> {
    /// The shortest name that finds just this, such as `Bass/Filter`, or its id if there's none.
    pub fn name(&self, id: Id) -> String {
        if let Some(heard) = self.only_heard(id) {
            let name = heard.name(id);
            // Something new can have its name.
            return match self.find(&name) {
                Ok(_) => id.to_string(),
                Err(_) => name,
            };
        }
        self.name_of(id).unwrap_or_else(|| id.to_string())
    }

    fn name_of(&self, id: Id) -> Option<String> {
        let track = track_of(self.records, id).filter(|track| *track != id);
        // Only if it finds this and nothing else.
        let own = self.records.name(id).filter(|name| match track {
            Some(_) => can_be_said_on_a_track(name),
            None => can_be_said(name),
        });
        let own = own.filter(|name| self.the_one(self.called(track, name)) == Some(id));
        let at = || time_in(self.records, id, "at");
        match id.kind() {
            Kind::Song => Some("song".into()),
            Kind::Track | Kind::Row | Kind::Sample | Kind::Player => own.map(str::to_string),
            Kind::Node | Kind::Clip | Kind::Rack => match (track, own) {
                (None, own) => own.map(str::to_string),
                (Some(track), Some(own)) => Some(self.on_track(track, own)),
                (Some(track), None) => {
                    let before = self.before(track, &[Kind::Track]);
                    self.name_at(id, &before, at()?)
                }
            },
            kind if BY_BAR.contains(&kind) => self.name_at(id, kind.info().name, at()?),
            _ => None,
        }
    }

    /// `Bass/Answer`: something on a track that's called `own`.
    pub fn on_track(&self, track: Id, own: &str) -> String {
        format!("{}/{own}", self.before(track, &BEFORE_A_SLASH))
    }

    /// What to write for a track before a `/` or an `@`: its name, also when something that can't stand there has it too.
    fn before(&self, track: Id, kinds: &[Kind]) -> String {
        let name = self.records.name(track).filter(|name| can_be_said(name));
        let name = name.filter(|name| self.holder(name, kinds) == Ok(track));
        name.map_or_else(|| track.to_string(), str::to_string)
    }

    /// `Bass@17`, or `Bass@17|3` if that's what it takes.
    fn name_at(&self, id: Id, of: &str, at: Ticks) -> Option<String> {
        let place = self.bars().place(at);
        let bar = place.split('|').next()?;
        let mut names = [bar, place.as_str()]
            .into_iter()
            .map(|at| format!("{of}@{at}"));
        names.find(|name| self.whole(name) == Ok(id))
    }

    /// `Bass/Filter (n12)`, or only the id if that's its name.
    pub fn with_id(&self, id: Id) -> String {
        match self.name_of(id) {
            Some(name) => format!("{name} ({id})"),
            None => format!("{} ({id})", shown_name(self.records, id)),
        }
    }

    /// What to call one part of something: `Bass/Filter.cutoff`, `Bass/Answer.for` or `song.tempo`.
    pub fn part_of(&self, id: Id, part: Of) -> String {
        let at_start = time_in(self.records, id, "at") == Some(Ticks(0));
        match (id.kind(), part) {
            (Kind::Tempo, Of::Field("bpm")) if at_start => "song.tempo".into(),
            (Kind::Signature, Of::Signature) if at_start => "song.signature".into(),
            (_, Of::Setting(name)) => self.setting(id, name),
            (_, Of::Field(name) | Of::List(name)) => format!("{}.{name}", self.name(id)),
            (_, Of::Signature) => format!("{}.signature", self.name(id)),
        }
    }

    /// What to call a setting: `Bass/Filter.cutoff`, `Bass.level`, or `Energy` for a macro's knob.
    pub fn setting(&self, node: Id, setting: &str) -> String {
        if let Some(heard) = self.only_heard(node) {
            let name = heard.setting(node, setting);
            return match self.find(&name) {
                Ok(_) => format!("{node}.{setting}"),
                Err(_) => name,
            };
        }
        let own = self
            .records
            .get(node)
            .is_some_and(|n| n.get("own").is_some());
        match track_of(self.records, node) {
            Some(track) if own => format!("{}.{setting}", self.name(track)),
            _ if self.knob(node) == Some(setting) => self.name(node),
            _ => format!("{}.{setting}", self.name(node)),
        }
    }

    /// The setting that a macro's name alone stands for.
    pub fn knob(&self, node: Id) -> Option<&'static str> {
        let in_song = self.records.get(node)?.owner() == Some(Id::SONG);
        let info = info(self.records, node)?;
        match &info.settings[..] {
            // A macro of a rack is on a track.
            [one] if in_song || info.knob.is_some() => Some(one.id),
            _ => None,
        }
    }
}

/// `bass/voice/saw` is the same as `bass/saw`: a node is on its track, wherever it is in the patch.
fn last_part(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name).trim()
}

/// The names that clips share with a node or a rack on their track, for the reply to say when an edit makes one shared.
pub(crate) struct Shared {
    /// By track and name, where there are both: the clips, then the nodes and racks.
    names: BTreeMap<(Id, String), (Vec<Id>, Vec<Id>)>,
    /// Every clip, node and rack that was on a track.
    there: HashSet<Id>,
}

impl Shared {
    pub fn of(records: &Records) -> Shared {
        let mut all: BTreeMap<(Id, String), (Vec<Id>, Vec<Id>)> = BTreeMap::new();
        let mut there = HashSet::new();
        // The clips first, for the others to find.
        for kind in [Kind::Clip, Kind::Node, Kind::Rack] {
            for (id, _) in records.of(kind) {
                let Some(track) = track_of(records, id) else {
                    continue;
                };
                there.insert(id);
                let name = plain(records.name(id).unwrap_or_default());
                if name.is_empty() {
                    continue;
                }
                if kind == Kind::Clip {
                    all.entry((track, name)).or_default().0.push(id);
                } else if let Some((_, others)) = all.get_mut(&(track, name)) {
                    others.push(id);
                }
            }
        }
        all.retain(|_, (_, others)| !others.is_empty());
        Shared { names: all, there }
    }

    /// `Pads has a node Panes too. Where it could be either, say c12 for the clip and n5 for the node.` A line for each
    /// track and name that's shared in `records` and wasn't here. Copies of a clip add none.
    pub fn new_in(&self, records: &Records) -> Vec<String> {
        let now = Shared::of(records);
        let new = now.names.iter();
        let new = new.filter(|(key, _)| !self.names.contains_key(*key));
        let lines = new.filter_map(|(&(track, _), (clips, others))| {
            let (&clip, &other) = clips.first().zip(others.first())?;
            let what = match other.kind() {
                Kind::Rack => "rack",
                _ => "node",
            };
            // The one that was there already is what the track "has".
            let was = |ids: &[Id]| ids.iter().copied().find(|id| self.there.contains(id));
            let (has, id) = match (was(clips), was(others)) {
                (Some(clip), None) => ("clip", clip),
                _ => (what, other),
            };
            let say = match clips.len() {
                1 => format!("{clip} for the clip and {other} for the {what}"),
                _ => format!("{other} for the {what}, and a clip by its bar or id"),
            };
            let track = shown_name(records, track);
            let name = shown_name(records, id);
            Some(format!(
                "{track} has a {has} {name} too. Where it could be either, say {say}."
            ))
        });
        lines.collect()
    }
}

/// The track, where these are one track and any number of sections.
fn the_track(ids: &[Id]) -> Option<Id> {
    let mut tracks = ids.iter().filter(|id| id.kind() == Kind::Track);
    let one = tracks.next().filter(|_| tracks.next().is_none());
    let others = |id: &Id| matches!(id.kind(), Kind::Track | Kind::Section);
    one.copied().filter(|_| ids.iter().all(others))
}

fn could_be(name: &str, things: usize) -> String {
    let count = match things {
        2 => "two".into(),
        n => n.to_string(),
    };
    format!("\"{name}\" could be {count} things")
}

/// Whether a name can be written before a `/`, a `.` or an `@` and mean what has it.
fn can_be_said(name: &str) -> bool {
    let word = plain(name);
    let is_word = BY_BAR.iter().any(|kind| kind.info().name == word);
    let is_word = is_word || WORDS.contains(&word.as_str());
    !is_word && word.parse::<Id>().is_err() && has_no_marks(name)
}

/// The same for what comes after a track and a `/`. There a word is only a name.
fn can_be_said_on_a_track(name: &str) -> bool {
    let word = plain(name);
    let is_word = DAWAIS_WORDS.iter().any(|(one, _)| *one == word);
    (is_word || word.parse::<Id>().is_err()) && has_no_marks(name)
}

fn has_no_marks(name: &str) -> bool {
    let marks = name.contains(['/', '.', '@', '|']) || name.contains(char::is_control);
    !marks && !plain(name).is_empty()
}
