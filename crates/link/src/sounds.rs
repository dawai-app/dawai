//! The sounds a track can be given and the effects that can be put on one, and what each one is made of. A window only gets the list, and asks for one by its id:
//! what it comes to is worked out here. Each of these is one node with a level. The sounds that are made of several are files,
//! which [`Stage`](stage::Stage) has, and come after these in the same list.
//!
//! And what a window adds by hand: any one node, to a track or a box.
use song::saving::Sound as Ready;
use song::{
    AddNode, AddTrack, Hold, Id, Kind, NodeInfo, Place, Refusal, SongDraft, Step, Swap, Value, Why,
};
use stage::{About, Added, Found, Sort as NodeSort, levels};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Instrument,
    /// Its Notes box plays each hit to the end, on a note that has its name.
    Drum,
    /// Goes last on a track, whatever's on it already.
    Effect,
}

/// One of the list.
pub struct Sound {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub sort: Sort,
    /// The node that makes it.
    source: &'static str,
    /// Of that node, in dB, so that the first press isn't loud and all are about as loud. An effect has none.
    level: f64,
    /// The Notes box's settings that aren't as they come.
    of_the_box: &'static [(&'static str, Setting)],
    /// The note a drum is played on.
    note: Option<i64>,
}

#[derive(Clone, Copy)]
enum Setting {
    Number(f64),
    Word(&'static str),
}

impl From<Setting> for Value {
    fn from(setting: Setting) -> Value {
        match setting {
            Setting::Number(number) => number.into(),
            Setting::Word(word) => word.into(),
        }
    }
}

const TO_THE_END: (&str, Setting) = ("until", Setting::Word("The end"));
const AT_ONCE: (&str, Setting) = ("attack", Setting::Number(0.1));
/// Noise never ends by itself, so its box makes it fall.
const A_HISS_HIT: &[(&str, Setting)] = &[
    AT_ONCE,
    ("decay", Setting::Number(150.0)),
    ("sustain", Setting::Number(0.0)),
    ("release", Setting::Number(150.0)),
];

const fn instrument(
    id: &'static str,
    name: &'static str,
    about: &'static str,
    level: f64,
) -> Sound {
    Sound {
        id,
        name,
        about,
        sort: Sort::Instrument,
        source: id,
        level,
        of_the_box: &[],
        note: None,
    }
}

const fn drum(
    id: &'static str,
    name: &'static str,
    about: &'static str,
    level: f64,
    note: i64,
) -> Sound {
    Sound {
        sort: Sort::Drum,
        of_the_box: &[TO_THE_END],
        note: Some(note),
        ..instrument(id, name, about, level)
    }
}

/// Every setting is where its node starts.
const fn effect(id: &'static str, name: &'static str, about: &'static str) -> Sound {
    Sound {
        sort: Sort::Effect,
        ..instrument(id, name, about, 0.0)
    }
}

/// In the order a window lists them.
pub const SOUNDS: [Sound; 19] = [
    instrument("saw", "Saw", "Bright and buzzing", levels::SAW),
    instrument("tone", "Tone", "Plain and smooth", levels::TONE),
    instrument("fm", "FM pair", "Bells to metal", levels::FM),
    instrument("pluck", "Pluck", "A plucked string", levels::PLUCK),
    drum("kick", "Kick", "Drum", levels::KICK, 36),
    drum(
        "metal_noise",
        "Metal noise",
        "Hi-hat",
        levels::METAL_NOISE,
        42,
    ),
    Sound {
        of_the_box: A_HISS_HIT,
        ..drum("noise", "Noise", "Hiss hit", levels::NOISE, 38)
    },
    effect("filter", "Filter", "Darker or thinner"),
    effect("echo", "Echo", "Repeats in time"),
    effect("room", "Room", "Reverb, small to huge"),
    effect("drive", "Drive", "Warm to broken"),
    effect("compressor", "Compressor", "Evens loudness"),
    effect("chorus", "Chorus", "Thicker and wider"),
    effect("phaser", "Phaser", "Sweeping swirl"),
    effect("eq", "EQ", "Bass and treble"),
    effect("width", "Width", "Narrower or wider"),
    effect("gate", "Gate", "Cuts what’s quiet"),
    effect("stutter", "Stutter", "Repeats while on"),
    effect("limiter", "Limiter", "Holds a ceiling"),
];

/// What a node needs of its own when a window adds it by hand, besides what [`SOUNDS`] says: the words on its row, for
/// one that isn't in that list, and the settings that don't begin where they would, so that it isn't much louder than what's
/// there. A node in neither list is told by what it says of itself.
struct ByHand {
    id: &'static str,
    words: Option<&'static str>,
    begins: &'static [(&'static str, f64)],
}

const fn words(id: &'static str, words: &'static str) -> ByHand {
    ByHand {
        id,
        words: Some(words),
        begins: &[],
    }
}

/// One of [`SOUNDS`] that begins lower, added beside another source, than on a track by itself.
const fn lower(id: &'static str, begins: &'static [(&'static str, f64)]) -> ByHand {
    ByHand {
        id,
        words: None,
        begins,
    }
}

const BY_HAND: [ByHand; 14] = [
    words("notes", "An empty one, for a layer"),
    words("multiply", "One sound times another"),
    // At its own 50 % a note it's in tune with comes out twice as high, which is 6 dB.
    ByHand {
        begins: &[("feedback", 40.0)],
        ..words("delay", "Only the later sound")
    },
    words("level", "Louder or quieter"),
    words("envelope", "Rises and falls with each note"),
    words("lfo", "Back and forth, in time"),
    words("free_lfo", "Back and forth, in Hz"),
    words("touch", "How hard a note is played"),
    words("follow", "How loud another sound is"),
    words("random", "A new value each time"),
    // As loud as the first, a second saw on the same note is a hair over 6 dB more.
    lower("saw", &[("level", -15.0)]),
    lower("kick", &[("level", -15.0)]),
    lower("metal_noise", &[("level", -5.5)]),
    lower("noise", &[("level", -19.0)]),
];

/// The words on a node's row, if a window can add it by hand. Not one that only comes with its track, the song or a send,
/// and not one that's silent without a recording, which a window can't give it yet.
pub(crate) fn add_words(node: &NodeInfo, about: &About) -> Option<&'static str> {
    let values = node.lists.iter().flat_map(|list| &list.values);
    let mut settings = node.settings.iter().chain(values);
    let needs_a_recording = settings.any(|setting| matches!(setting.holds, Hold::Recording));
    if about.added != Added::ByAnyone || needs_a_recording {
        return None;
    }
    let sound = SOUNDS.iter().find(|sound| sound.id == about.id);
    let words = BY_HAND.iter().find(|one| one.id == about.id);
    let words = words.and_then(|one| one.words);
    Some(
        sound
            .map(|sound| sound.about)
            .or(words)
            .unwrap_or(about.about),
    )
}

/// One node, added by hand. A source that's put on a track, not in a box, gets a box round it, also one that plays no
/// notes, which would otherwise never stop. It begins as loud as it does in [`SOUNDS`], because the song may be playing, and
/// a few lower than that, as in [`BY_HAND`].
/// Gives the node.
pub fn add_node(draft: &mut SongDraft, is: &str, place: Place) -> Result<Id, NotAdded> {
    let (on, holder) = match place {
        Place::In(holder) => (holder, Some(holder)),
        Place::After(node) => (
            node,
            draft.records().get(node).and_then(|node| node.owner()),
        ),
    };
    let all = Found::every_node();
    let about = all.iter().find(|node| node.id == is);
    if about.is_some_and(|node| node.added != Added::ByAnyone) {
        return Err(not_by_hand(draft.records(), on));
    }
    let is_source = about.is_some_and(|node| node.sort == NodeSort::Source && !node.holds_nodes);
    let called = about.map_or(is, |node| node.name);
    let add = |draft: &mut SongDraft, place, is: &str, name: &str, set| {
        let name = draft.records().free_name(on, name);
        let add = AddNode {
            place,
            is: is.into(),
            name,
            box_name: String::new(),
            set,
        };
        draft.add_node(add).map(|added| added.node)
    };
    let mut place = place;
    if is_source
        && holder.is_some_and(|holder| holder.kind() == Kind::Track)
        && let Some(around) = all.iter().find(|node| node.holds_nodes)
    {
        place = Place::In(add(draft, place, around.id, "Notes", vec![])?);
    }
    let sound = SOUNDS.iter().find(|sound| sound.source == is);
    let level = sound.filter(|sound| sound.sort != Sort::Effect);
    let level = level.map(|sound| ("level", sound.level));
    let own = BY_HAND.iter().find(|one| one.id == is);
    let begins = own.map_or(&[][..], |one| one.begins);
    // What's said last counts.
    let set = level.into_iter().chain(begins.iter().copied());
    let set: BTreeMap<&str, f64> = set.collect();
    let set = set
        .into_iter()
        .map(|(name, to)| (name.to_string(), Value::from(to)));
    Ok(add(draft, place, is, called, set.collect())?)
}

/// Puts another node in a node's place, as the song's [`SongDraft::swap`] does, with two things of its own. A name that
/// dawai gave, such as "Filter 2", becomes the new one's. And a source is about as loud as the one that was there: each
/// begins at a level of its own, so keeping the number could make it much louder.
pub fn swap_node(draft: &mut SongDraft, node: Id, is: &str) -> Result<(), NotAdded> {
    let all = Found::every_node();
    let about = |id: &str| all.iter().find(|about| about.id == id);
    let records = draft.records();
    let record = records.get(node);
    let was = record.and_then(|record| record.get("is")?.text());
    let was = was.map(String::from);
    let holder = record.and_then(|record| record.owner());
    let new = about(is);
    if new.is_some_and(|about| about.added != Added::ByAnyone) {
        return Err(not_by_hand(records, node));
    }
    // What's refused, such as a node that isn't there, is refused by the song.
    let (name, box_name) = match (holder, was.as_deref().and_then(about), new) {
        (Some(holder), Some(old), Some(new)) => {
            let is_dawais = records
                .name(node)
                .is_some_and(|name| old.id != new.id && is_named_for(name, old.name));
            (
                is_dawais.then(|| records.free_name(holder, new.name)),
                records.free_name(holder, "Notes"),
            )
        }
        _ => (None, String::new()),
    };
    let level = was
        .as_deref()
        .and_then(|was| Level::of(records, node, was, is));
    draft.swap(Swap {
        node,
        is: is.into(),
        name,
        box_name,
        set: vec![],
    })?;
    // What it begins with when it's added by hand, such as a Delay's feedback, unless something stayed that was set.
    let own = BY_HAND.iter().find(|one| one.id == is);
    for (setting, to) in own.map_or(&[][..], |one| one.begins) {
        let field = format!("set.{setting}");
        if *setting != "level" && draft.records().value(node, &field).is_none() {
            draft.step(Step::set(node, field, *to))?;
        }
    }
    if let Some(level) = level {
        level.put(draft, node)?;
    }
    Ok(())
}

/// `Filter` or `Filter 2` for a filter, and `Saw source` for the saw in a box that's called Saw.
fn is_named_for(name: &str, kind: &str) -> bool {
    let plain = |name: &str| name.replace('\u{a0}', " ").trim().to_lowercase();
    let (name, kind) = (plain(name), plain(kind));
    let numbered = name.strip_prefix(&kind).is_some_and(|rest| {
        let number = rest.strip_prefix(' ').and_then(|n| n.parse::<u32>().ok());
        rest.is_empty() || number.is_some()
    });
    numbered || name == format!("{kind} source")
}

/// The level of the one of [`SOUNDS`] that this node makes, if it's one.
fn in_the_list(is: &str) -> Option<f64> {
    let sound = SOUNDS.iter().find(|sound| sound.source == is);
    sound
        .filter(|sound| sound.sort != Sort::Effect)
        .map(|sound| sound.level)
}

/// How loud each of [`SOUNDS`] that's a source is, in LUFS, less its level in dB: one note, measured. The levels in the
/// list keep the peaks low, so a Pluck and Metal noise, which are mostly peak, are 11 dB quieter than the others there.
/// Noise is as it is in a box that doesn't make it fall.
const HOW_LOUD: [(&str, f64); 7] = [
    ("saw", -3.5),
    ("tone", -2.0),
    ("fm", -1.0),
    ("pluck", -25.1),
    ("kick", -13.2),
    ("metal_noise", -28.1),
    ("noise", 0.4),
];

/// What a source's `level` becomes when it's another, and by how much that's up from what was there.
struct Level {
    by: f64,
    to: f64,
    low: f64,
    high: f64,
    /// Between two of [`SOUNDS`], their own levels there: the old one's and the new one's.
    own: Option<(f64, f64)>,
}

impl Level {
    /// When `is` comes in the place of `was`. Nothing for what isn't a source with a level.
    fn of(records: &song::Records, node: Id, was: &str, is: &str) -> Option<Level> {
        let level_of = |is: &str| {
            let info = records.nodes().get(is)?;
            let level = info.settings.iter().find(|setting| setting.id == "level")?;
            let Hold::Number { low, high } = level.holds else {
                return None;
            };
            let start = level.start.as_ref().and_then(Value::number)?;
            (info.gives_sound && !info.takes_sound()).then_some((start, low, high))
        };
        let (start, low, high) = level_of(is)?;
        let set = records.value(node, "set.level");
        let set = set.and_then(|level| level.number());
        let there = set.or_else(|| level_of(was).map(|(start, ..)| start))?;
        // Where it begins when it's added by hand.
        let added = |is: &str| {
            let own = BY_HAND.iter().find(|one| one.id == is);
            let by_hand = own.and_then(|one| {
                let level = one.begins.iter().find(|(setting, _)| *setting == "level");
                level.map(|(_, level)| *level)
            });
            by_hand.or_else(|| in_the_list(is))
        };
        let how_loud = |is: &str| {
            HOW_LOUD
                .iter()
                .find(|(id, _)| *id == is)
                .map(|(_, over)| *over)
        };
        let own = in_the_list(was).zip(in_the_list(is));
        let to = match (own, how_loud(was).zip(how_loud(is))) {
            // As loud as the old one was. But never above its own level, or one that's mostly peak would clip. That limit
            // doesn't move with the old one's level, so changing back and forth doesn't end quieter each time.
            (Some((_, limit)), Some((old, new))) => (there + (old - new)).min(limit),
            // Nobody has measured one of the two, so it's never louder than the number that was there.
            _ => there.min(added(is).unwrap_or(start)),
        };
        // The curves move by what was worked out, before the number stops at the bottom of its range: a level stored as off,
        // with a curve that raises it, would otherwise leave the curve as loud as the old one's numbers.
        let by = to - there;
        let to = to.clamp(low, high);
        Some(Level {
            by,
            to,
            low,
            high,
            own,
        })
    }

    /// Sets it, and moves the points of the level's curves by as much, or they'd be as far off as the number.
    fn put(&self, draft: &mut SongDraft, node: Id) -> Result<(), Refusal> {
        let records = draft.records();
        let curves = records.naming_of(node, Kind::Curve);
        let of_level = curves.filter(|curve| {
            let setting = records.value(*curve, "setting");
            setting.as_ref().and_then(Value::text) == Some("level")
        });
        let points: Vec<(Id, f64)> = of_level
            .flat_map(|curve| records.naming_of(curve, Kind::Point))
            .filter_map(|point| Some((point, records.value(point, "value")?.number()?)))
            .collect();
        for (point, was) in points {
            let mut value = (was + self.by).clamp(self.low, self.high);
            // Nor does a curve end above the new one's own level, unless it was past the old one's.
            if let Some((old, new)) = self.own
                && was <= old
            {
                value = value.min(new);
            }
            if value != was {
                draft.step(Step::set(point, "value", value))?;
            }
        }
        draft.step(Step::set(node, "set.level", self.to))
    }
}

fn not_by_hand(records: &song::Records, on: Id) -> NotAdded {
    NotAdded::Here(Not {
        why: Why::NotAllowed,
        id: Some(on),
        name: records.name(on).map(String::from),
        wrong: "that isn't added by hand".into(),
        fix: "Choose another from the list",
    })
}

/// A recording shorter than this many seconds is a hit, which plays to its end.
const A_HIT: f64 = 2.0;

/// What a track is given.
#[derive(Clone, Copy)]
pub enum Of<'a> {
    /// The id of one of [`SOUNDS`], or of a sound that has a file.
    Sound(&'a str),
    /// A recording that's in the song.
    Recording(Id),
}

/// Why nothing was added, where the song has no words of its own for it.
pub struct Not {
    pub why: Why,
    pub id: Option<Id>,
    /// What a person calls that.
    pub name: Option<String>,
    pub wrong: String,
    pub fix: &'static str,
}

pub enum NotAdded {
    Song(Refusal),
    Here(Not),
}

impl From<Refusal> for NotAdded {
    fn from(refusal: Refusal) -> NotAdded {
        NotAdded::Song(refusal)
    }
}

/// Gives a track that has none a sound: the track `to`, or without it a new one at the end. Gives that track. An effect
/// goes last on the track `to`, before its level, and it's the new node that's given. It's only put together in the draft, so
/// whoever refuses, nothing is added. `ready` is the sounds that have files.
pub fn add_sound(
    draft: &mut SongDraft,
    ready: &[Ready],
    of: Of,
    to: Option<Id>,
) -> Result<Id, NotAdded> {
    if let Some(sound) = with_a_file(ready, of) {
        let track = track_for(draft, &sound.name, to)?;
        draft.put_sound(sound, track)?;
        return Ok(track);
    }
    let what = What::of(draft, of)?;
    if what.is_effect {
        return add_effect(draft, &what, to);
    }
    let track = track_for(draft, &what.name, to)?;
    put(draft, &what, track, false)?;
    Ok(track)
}

/// Gives a track a sound in place of the one it has. It goes into whatever that went into, so the clips and the effects stay.
/// What went only with the old sound is what [`SongDraft::replace_sound`] says.
///
/// A drum plays its own note alone here, as those with files always do: a kick on every note of a hi-hat's clip is suddenly
/// much louder than what was there. And one that's a single node begins lower than on a new track, by [`levels::instead`].
pub fn use_sound(
    draft: &mut SongDraft,
    ready: &[Ready],
    of: Of,
    track: Id,
) -> Result<Id, NotAdded> {
    if track == Id::MAIN {
        return Err(not_on_master(draft));
    }
    if let Some(sound) = with_a_file(ready, of) {
        draft.replace_sound(track, |draft| draft.put_sound(sound, track))?;
        return Ok(track);
    }
    let what = What::of(draft, of)?;
    if what.is_effect {
        return Err(NotAdded::Here(Not {
            why: Why::NotAllowed,
            id: Some(track),
            name: draft.records().name(track).map(String::from),
            wrong: "an effect makes no sound by itself".into(),
            fix: "Add it after the sound that's there",
        }));
    }
    draft.replace_sound(track, |draft| put(draft, &what, track, true))?;
    Ok(track)
}

/// The one of `ready` it is, if it isn't one of [`SOUNDS`].
fn with_a_file<'a>(ready: &'a [Ready], of: Of) -> Option<&'a Ready> {
    let Of::Sound(wanted) = of else { return None };
    let mut ready = ready.iter().filter(|sound| sound.id == wanted);
    let is_plain = SOUNDS.iter().any(|sound| sound.id == wanted);
    ready.next().filter(|_| !is_plain)
}

/// On a track that has no sound. `instead`: it had one until now, so a drum plays no note but its own, and it begins lower.
fn put(draft: &mut SongDraft, what: &What, track: Id, instead: bool) -> Result<(), Refusal> {
    let add = |draft: &mut SongDraft, holder, is: &str, name: &str, set| {
        // Everything on a track shares its names, so the box and the node in it can't have the same one.
        let name = draft.records().free_name(track, name);
        let add = AddNode {
            place: Place::In(holder),
            is: is.into(),
            name,
            box_name: String::new(),
            set,
        };
        draft.add_node(add).map(|added| added.node)
    };
    let set = what.of_the_box.iter();
    let set = set.map(|(name, to)| ((*name).into(), (*to).into()));
    let note = what.note.filter(|_| instead);
    let range = note.map(|note| ["lowest", "highest"].map(|end| (end.into(), note.into())));
    let set: Vec<(String, Value)> = set.chain(range.into_iter().flatten()).collect();
    let around = add(draft, track, "notes", &what.name, set)?;
    if let Some(note) = what.note {
        let row = [("name", what.name.as_str().into()), ("note", note.into())];
        line(draft, around, "rows", row)?;
    }
    // Where the box has the node's own name, such as Saw, the node is the "Saw source".
    let kind = kit::describe::find(what.source).map_or(what.source, |def| def.name);
    let kind = match kind.eq_ignore_ascii_case(&what.name) {
        true => format!("{kind} source"),
        false => kind.into(),
    };
    let level = match instead {
        true => levels::instead(what.source),
        false => what.level,
    };
    let set = vec![("level".into(), level.into())];
    let source = add(draft, around, what.source, &kind, set)?;
    if let Some(sample) = what.sample {
        line(draft, source, "samples", [("sample", sample.into())])?;
    }
    Ok(())
}

/// No clip can be on it, so no note would ever play what it was given.
fn not_on_master(draft: &SongDraft) -> NotAdded {
    NotAdded::Here(Not {
        why: Why::NotAllowed,
        id: Some(Id::MAIN),
        name: draft.records().name(Id::MAIN).map(String::from),
        wrong: "the final mix plays what the tracks send to it".into(),
        fix: "Add a new track instead",
    })
}

/// The track `to` if it has no sound yet, or without it a new one at the end.
fn track_for(draft: &mut SongDraft, name: &str, to: Option<Id>) -> Result<Id, NotAdded> {
    match to {
        Some(Id::MAIN) => Err(not_on_master(draft)),
        Some(track) => {
            has_none(draft, track)?;
            Ok(track)
        }
        None => Ok(draft.add_track(AddTrack {
            name: draft.records().free_name(Id::SONG, name),
            ..AddTrack::default()
        })?),
    }
}

fn add_effect(draft: &mut SongDraft, what: &What, to: Option<Id>) -> Result<Id, NotAdded> {
    let Some(track) = to else {
        return Err(NotAdded::Here(Not {
            why: Why::NotAllowed,
            id: None,
            name: None,
            wrong: "An effect needs a track".into(),
            fix: "Select one first",
        }));
    };
    let add = AddNode {
        place: Place::In(track),
        is: what.source.into(),
        name: draft.records().free_name(track, &what.name),
        box_name: String::new(),
        set: vec![],
    };
    Ok(draft.add_node(add)?.node)
}

/// The first line of a node's list.
fn line<const N: usize>(
    draft: &mut SongDraft,
    node: Id,
    list: &str,
    values: [(&str, Value); N],
) -> Result<(), Refusal> {
    let id = draft.new_id(Kind::Entry);
    let place: [(String, Value); 3] = [
        ("in".into(), node.into()),
        ("list".into(), list.into()),
        ("order".into(), 1.0.into()),
    ];
    let values = values.into_iter();
    let values = values.map(|(name, to)| (format!("set.{name}"), to));
    draft.step(Step::make(id, place.into_iter().chain(values)))
}

/// A sound or a recording, as what's to be made of it.
struct What {
    name: String,
    source: &'static str,
    level: f64,
    of_the_box: &'static [(&'static str, Setting)],
    note: Option<i64>,
    sample: Option<Id>,
    is_effect: bool,
}

impl What {
    fn of(draft: &SongDraft, of: Of) -> Result<What, NotAdded> {
        let not_there = |id, wrong| {
            NotAdded::Here(Not {
                why: Why::NotThere,
                id,
                name: None,
                wrong,
                fix: "Choose one from the list",
            })
        };
        match of {
            Of::Sound(wanted) => {
                let Some(sound) = SOUNDS.iter().find(|sound| sound.id == wanted) else {
                    let wrong = format!("there's no sound called \"{wanted}\"");
                    return Err(not_there(None, wrong));
                };
                Ok(What {
                    name: sound.name.into(),
                    source: sound.source,
                    level: sound.level,
                    of_the_box: sound.of_the_box,
                    note: sound.note,
                    sample: None,
                    is_effect: sound.sort == Sort::Effect,
                })
            }
            Of::Recording(id) => {
                let records = draft.records();
                let name = records.name(id).filter(|_| id.kind() == Kind::Sample);
                let Some(name) = name else {
                    let wrong = "that recording isn't in the song".into();
                    return Err(not_there(Some(id), wrong));
                };
                let whole = |field| records.value(id, field).and_then(|value| value.whole());
                let long = whole("frames").zip(whole("rate"));
                let is_hit =
                    long.is_some_and(|(frames, rate)| (frames as f64) < A_HIT * rate as f64);
                Ok(What {
                    name: name.into(),
                    source: "sampler",
                    level: levels::RECORDING,
                    // Without it a recording that begins on its hit loses its edge.
                    of_the_box: match is_hit {
                        true => &[AT_ONCE, TO_THE_END],
                        false => &[AT_ONCE],
                    },
                    note: None,
                    sample: Some(id),
                    is_effect: false,
                })
            }
        }
    }
}

/// Refuses a track that has a sound: something on it that makes one, a Notes box even if it's empty, or another track
/// that's sent to it.
fn has_none(draft: &SongDraft, track: Id) -> Result<(), NotAdded> {
    let records = draft.records();
    let makes_one = |id: Id| {
        let node = records.get(id);
        let on_it = node.filter(|node| node.owner() == Some(track) && node.get("own").is_none());
        let is = on_it.and_then(|node| node.get("is")?.text());
        let info = is.and_then(|is| records.nodes().get(is));
        info.is_some_and(|info| info.holds_nodes || info.gives_sound && !info.takes_sound())
    };
    let is_sent_to = records.naming_of(track, Kind::Cable).any(|cable| {
        let cable = records.get(cable);
        let to = cable.and_then(|cable| cable.get("to")?.id());
        let from = cable.and_then(|cable| cable.get("from")?.id());
        to == Some(track) && from.and_then(|from| records.track_of(from)) != Some(track)
    });
    if !is_sent_to && !records.naming_of(track, Kind::Node).any(makes_one) {
        return Ok(());
    }
    let name = records.name(track).map(String::from);
    let called = name.clone().unwrap_or_else(|| track.to_string());
    Err(NotAdded::Here(Not {
        why: Why::InTheWay,
        id: Some(track),
        name,
        wrong: format!("{called} has a sound already"),
        fix: "Add a new track instead",
    }))
}
