//! What things, places and values are called, before a change and after it.
use super::name_of_setting;
use crate::pitch::NoteNames;
use crate::value::Field;
use crate::{Fact, Hold, Id, Kind, NodeInfo, Record, Records, Setting, Value, lookup};
use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::HashMap;
use time::{SignatureChange, TempoChange, Ticks, TimeMap};

/// Keeps a number and its unit on one line.
const JOINED: char = '\u{a0}';
/// Longer names are cut, so that a title with several still says what happened.
const LONGEST_NAME: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Before,
    After,
}
use Side::{After, Before};

/// The song before some facts and after them.
pub(crate) struct Sides<'a> {
    after: &'a Records,
    /// Only what the facts touch: how it was, or nothing if it wasn't there.
    before: HashMap<Id, Option<Cow<'a, Record>>>,
    /// For facts from longer ago: what they set, as they left it. Others can have set it again since, or removed what was made.
    then: HashMap<Id, Record>,
    bars: [OnceCell<Option<TimeMap>>; 2],
    /// By the key after them. A change of key spells what it says itself in the new one.
    notes: NoteNames,
}

impl<'a> Sides<'a> {
    pub fn new(after: &'a Records, facts: &'a [Fact]) -> Sides<'a> {
        let mut before: HashMap<Id, Option<Cow<Record>>> = HashMap::new();
        for fact in facts.iter().rev() {
            let id = fact.id();
            match fact {
                Fact::Made(..) => drop(before.insert(id, None)),
                Fact::Gone(_, record) => drop(before.insert(id, Some(Cow::Borrowed(record)))),
                Fact::Set { field, was, .. } => {
                    let now = || after.get(id).map(Cow::Borrowed);
                    if let Some(record) = before.entry(id).or_insert_with(now) {
                        record.to_mut().put(*field, was.clone());
                    }
                }
            }
        }
        Sides {
            after,
            before,
            then: HashMap::new(),
            bars: Default::default(),
            notes: after.note_names(),
        }
    }

    /// For facts from longer ago, in the song as it is now. What they set is as they left it, and what they made is there, also
    /// if it's gone since. The rest is as it is.
    pub fn as_they_left_it(now: &'a Records, facts: &'a [Fact]) -> Sides<'a> {
        let mut sides = Sides::new(now, facts);
        for fact in facts {
            let id = fact.id();
            let is_there = now.get(id);
            match fact {
                Fact::Set {
                    field, now: value, ..
                } => {
                    if let Some(then) = sides.then.get_mut(&id) {
                        then.put(*field, value.clone());
                    } else if let Some(record) = is_there {
                        let mut then = record.clone();
                        then.put(*field, value.clone());
                        sides.then.insert(id, then);
                    }
                }
                Fact::Made(_, record) if is_there.is_none() => {
                    sides.then.insert(id, record.clone());
                }
                Fact::Gone(..) if is_there.is_none() => drop(sides.then.remove(&id)),
                Fact::Made(..) | Fact::Gone(..) => {}
            }
        }
        sides
    }

    /// Everything that the facts are about.
    pub fn touched(&self) -> impl Iterator<Item = Id> {
        self.before.keys().copied()
    }

    pub fn touches(&self, id: Id) -> bool {
        self.before.contains_key(&id)
    }

    pub fn now(&self) -> &'a Records {
        self.after
    }

    pub fn get(&self, side: Side, id: Id) -> Option<&Record> {
        match self.before.get(&id) {
            Some(record) if side == Before => record.as_deref(),
            _ => self.then.get(&id).or_else(|| self.after.get(id)),
        }
    }

    /// Where to look for something: how it is now, unless it's gone.
    pub fn there(&self, id: Id) -> Side {
        if self.get(After, id).is_some() {
            After
        } else {
            Before
        }
    }

    pub fn owner(&self, side: Side, id: Id) -> Option<Id> {
        self.get(side, id)?.owner()
    }

    /// The record another one names in this field.
    pub fn named(&self, side: Side, id: Id, field: &str) -> Option<Id> {
        self.get(side, id)?.get(field)?.id()
    }

    pub fn node(&self, side: Side, id: Id) -> Option<&'a NodeInfo> {
        let is = self.get(side, id)?.get("is")?.text()?;
        self.after.nodes().get(is)
    }

    /// A setting of a node, or of a line in a list.
    pub fn setting(&self, side: Side, id: Id, name: &str) -> Option<&'a Setting> {
        lookup::setting(self.after, id.kind(), self.get(side, id)?, name)
    }

    /// The track something is on, however many boxes it's in.
    pub fn track(&self, side: Side, id: Id) -> Option<Id> {
        let mut at = id;
        while at.kind() != Kind::Track {
            at = self.owner(side, at)?;
        }
        Some(at)
    }

    /// The track that this node mutes, if it's the one every track has for that.
    pub fn muted_by(&self, side: Side, id: Id) -> Option<Id> {
        let node = self
            .get(side, id)
            .filter(|node| node.get("own").is_some())?;
        let part = self.after.nodes().part(node.get("is")?.text()?);
        self.owner(side, id)
            .filter(|_| part == Some(crate::Part::Mute))
    }

    /// Whether a track's sound reached another track before.
    pub fn went_somewhere(&self, track: Id) -> bool {
        let still = self.after.of(Kind::Cable).map(|(id, _)| id);
        let mut cables = still.chain(self.before.keys().copied());
        cables.any(|cable| {
            let to = self.named(Before, cable, "to");
            let away = to.is_some_and(|to| to.kind() == Kind::Track && to != track);
            let from = self.named(Before, cable, "from").filter(|_| away);
            from.and_then(|from| self.track(Before, from)) == Some(track)
        })
    }

    /// Just its own name. A kind without one, or an empty name, is "Untitled", as a new song is.
    pub fn name(&self, side: Side, id: Id) -> String {
        let name = self.get(side, id).and_then(|r| r.get("name")?.text());
        match name.map(short) {
            Some(name) if !name.trim().is_empty() => name,
            _ => "Untitled".into(),
        }
    }

    /// `Bass Filter`: a node after the track it's on.
    fn node_name(&self, side: Side, id: Id) -> String {
        let name = self.name(side, id);
        match self.track(side, id) {
            Some(track) => format!("{} {name}", self.name(side, track)),
            None => name,
        }
    }

    /// `Bass Cutoff`, or `Bass Filter Cutoff` if another node on the track has a setting like it. A
    /// node's only setting goes by the node's name, and a node named like the setting is said once.
    pub fn setting_name(&self, side: Side, node: Id, setting: &str) -> String {
        if self.node(side, node).is_some_and(|n| n.settings.len() == 1) {
            return self.node_name(side, node);
        }
        let info = self.node(side, node).and_then(|n| n.setting(setting));
        let setting_words = info.map_or_else(|| capital(&in_words(setting)), name_of_setting);
        let of = match self.track(side, node) {
            Some(track) if !self.another_has(track, node, &setting_words) => self.name(side, track),
            _ if capital(&self.name(side, node)) == setting_words => {
                return self.node_name(side, node);
            }
            _ => self.node_name(side, node),
        };
        format!("{of} {setting_words}")
    }

    /// Whether another node there has a setting that's shown with this name, whatever its id.
    fn another_has(&self, holder: Id, node: Id, shown: &str) -> bool {
        self.after.naming_of(holder, Kind::Node).any(|other| {
            let info = lookup::node(self.after, other);
            // One with a single setting goes by its own name, so there's nothing to confuse.
            let is = |one: &Setting| match one.shown {
                Some(its) => its == shown,
                None => one.id.len() == shown.len() && name_of_setting(one) == shown,
            };
            let has = info.is_some_and(|n| n.settings.len() > 1 && n.settings.iter().any(is));
            let has = has && other != node;
            let inside = info.is_some_and(|n| n.holds_nodes) && other != holder;
            has || (inside && self.another_has(other, node, shown))
        })
    }

    /// As part of a sentence: `Bass`, `Bass Filter`, `"Answer" on Bass`, `the section Verse`.
    pub fn subject(&self, side: Side, id: Id) -> String {
        let name = || self.name(side, id);
        match id.kind() {
            Kind::Song => "the song".into(),
            Kind::Track => name(),
            Kind::Node => self.node_name(side, id),
            Kind::Clip => match self.owner(side, id) {
                Some(track) => format!("\"{}\" on {}", name(), self.name(side, track)),
                None => format!("\"{}\"", name()),
            },
            Kind::Tempo | Kind::Signature => match self.time(side, id, "at") {
                Some(at) if at.0 > 0 => format!("the {} at {}", id.kind(), self.bar(side, at)),
                _ => format!("the {}", id.kind()),
            },
            Kind::Cable => {
                let [from, to] = self.ends(side, id);
                format!("the connection from {from} to {to}")
            }
            Kind::Curve => format!("the automation of {}", self.curve_name(side, id)),
            Kind::Row => match self.scene(side, id) {
                scene if scene.starts_with("scene ") => format!("the {scene}"),
                scene => scene,
            },
            kind => format!("the {} {}", kind.called(), name()),
        }
    }

    /// `scene Verse`. One that still has the name it was given, `Scene 2` or an older `Row 2`, is `Scene 2`, as in the window.
    pub fn scene(&self, side: Side, row: Id) -> String {
        let name = self.name(side, row);
        let given = name.strip_prefix("Scene ").or(name.strip_prefix("Row "));
        let is_number = |n: &&str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
        match given.filter(is_number) {
            Some(number) => format!("Scene {number}"),
            None => format!("scene {name}"),
        }
    }

    /// At the start of a line, where a clip is `Bass/Answer`.
    pub fn label(&self, side: Side, id: Id) -> String {
        match self.owner(side, id).filter(|_| id.kind() == Kind::Clip) {
            Some(track) => format!("{}/{}", self.name(side, track), self.name(side, id)),
            None => match id.kind() {
                Kind::Curve => {
                    let clip = self.owner(side, id).map(|clip| self.label(side, clip));
                    let clip = clip.map_or(String::new(), |clip| format!(" in {clip}"));
                    format!("{} automation{clip}", self.curve_name(side, id))
                }
                _ => {
                    let subject = self.subject(side, id);
                    capital(subject.strip_prefix("the ").unwrap_or(&subject))
                }
            },
        }
    }

    /// The setting a curve moves.
    pub fn curve_name(&self, side: Side, curve: Id) -> String {
        let setting = self.get(side, curve).and_then(|r| r.get("setting")?.text());
        match (self.named(side, curve, "node"), setting) {
            (Some(node), Some(setting)) => self.setting_name(side, node, setting),
            _ => "Untitled".into(),
        }
    }

    /// Where a cable comes from and what it goes into.
    pub fn ends(&self, side: Side, cable: Id) -> [String; 2] {
        let end = |field| {
            let id = self.named(side, cable, field);
            id.map_or("Untitled".into(), |id| self.subject(side, id))
        };
        let to = || {
            let node = self.named(side, cable, "to")?;
            let info = self.node(side, node)?;
            let into = self.get(side, cable)?.get("into")?.text()?;
            if info.setting(into).is_some() {
                return Some(self.setting_name(side, node, into));
            }
            // With only one way in, there's nothing to tell apart.
            let several = info.inputs.len() > 1;
            several.then(|| format!("{} {}", end("to"), capital(&in_words(into))))
        };
        [end("from"), to().unwrap_or_else(|| end("to"))]
    }

    /// The setting a cable moves, if it moves one.
    pub fn moved_by(&self, side: Side, cable: Id) -> Option<&'a Setting> {
        let node = self.node(side, self.named(side, cable, "to")?)?;
        node.setting(self.get(side, cable)?.get("into")?.text()?)
    }

    pub fn time(&self, side: Side, id: Id, field: &str) -> Option<Ticks> {
        self.get(side, id)?.get(field)?.time()
    }

    fn map(&self, side: Side) -> Option<&TimeMap> {
        let make = || {
            let there = self.after.of(Kind::Signature).map(|(id, _)| id);
            let touched = self.before.keys().copied();
            let touched = touched.filter(|id| id.kind() == Kind::Signature);
            let mut ids: Vec<Id> = there.chain(touched).collect();
            ids.sort();
            ids.dedup();
            let signatures = ids.into_iter().filter_map(|id| {
                let (top, bottom) = self.beats(side, id)?;
                Some(SignatureChange {
                    at: self.time(side, id, "at")?,
                    top: top as u32,
                    bottom: bottom as u32,
                })
            });
            // Bars don't depend on the tempo.
            let tempo = TempoChange {
                at: Ticks(0),
                bpm: 120.0,
                glides: false,
            };
            TimeMap::new(&signatures.collect::<Vec<_>>(), &[tempo]).ok()
        };
        self.bars[side as usize].get_or_init(make).as_ref()
    }

    /// `top` and `bottom` of a signature, or of a clip that has its own.
    pub fn beats(&self, side: Side, id: Id) -> Option<(i64, i64)> {
        let record = self.get(side, id)?;
        Some((record.get("top")?.whole()?, record.get("bottom")?.whole()?))
    }

    /// The number of the bar a tick is in, on the timeline or in a clip.
    pub fn bar_number(&self, side: Side, clip: Option<Id>, tick: i64) -> i64 {
        match clip {
            Some(clip) => self.bar_in_clip(side, clip, Ticks(tick)),
            None => self
                .map(side)
                .map_or(1, |map| map.bar_beat(Ticks(tick)).bar),
        }
    }

    /// A time on the timeline: `bar 5`, or `bar 5, beat 3.5`.
    pub fn bar(&self, side: Side, at: Ticks) -> String {
        let place = self.map(side).map(|map| map.bar_beat(at));
        place.map_or_else(String::new, |p| bar_beat(p.bar, p.beat))
    }

    /// `bars 5–8`, or `bar 5, beat 3 to bar 7`, where it ends, if it isn't whole bars.
    pub fn stretch(&self, side: Side, from: Ticks, until: Ticks) -> String {
        self.bars(side, from, until).0
    }

    /// The same, and whether it's whole bars.
    pub fn bars(&self, side: Side, from: Ticks, until: Ticks) -> (String, bool) {
        let whole = |at| {
            let place = self.map(side)?.bar_beat(at);
            (thousandths(place.beat) == 1.0).then_some(place.bar)
        };
        match (whole(from), whole(until)) {
            (Some(first), Some(end)) if end == first + 1 => (format!("bar {first}"), true),
            (Some(first), Some(end)) => (format!("bars {first}–{}", end - 1), true),
            _ => {
                let [from, until] = [from, until].map(|at| self.bar(side, at));
                (format!("{from} to {until}"), false)
            }
        }
    }

    /// How long that is, in the signature that the song has there: `2 bars`.
    pub fn length(&self, side: Side, from: Ticks, until: Ticks) -> String {
        length_in(self.beats_at(side, from), Ticks(until.0 - from.0))
    }

    /// The signature a clip counts in: its own, or the song's where it starts.
    fn clip_beats(&self, side: Side, clip: Id) -> (i64, i64) {
        self.beats(side, clip).unwrap_or_else(|| {
            let at = self.time(side, clip, "at").unwrap_or(Ticks(0));
            self.beats_at(side, at)
        })
    }

    fn beats_at(&self, side: Side, at: Ticks) -> (i64, i64) {
        let all = self.after.of(Kind::Signature).map(|(id, _)| id);
        let started = all.filter_map(|id| Some((self.time(side, id, "at")?, id)));
        let last = started.filter(|(start, _)| *start <= at).max();
        last.and_then(|(_, id)| self.beats(side, id))
            .unwrap_or((4, 4))
    }

    /// `C2`.
    pub fn note(&self, pitch: i64) -> String {
        self.notes.write(pitch)
    }

    fn bar_in_clip(&self, side: Side, clip: Id, at: Ticks) -> i64 {
        let (top, bottom) = self.clip_beats(side, clip);
        at.0 / (top * beat(bottom)) + 1
    }

    /// Where a note or a point is. In a clip, bars count from the clip's start.
    fn place_in(&self, side: Side, clip: Option<Id>, at: Ticks) -> String {
        let Some(clip) = clip else {
            return self.bar(side, at);
        };
        let (top, bottom) = self.clip_beats(side, clip);
        let into_bar = at.0 % (top * beat(bottom));
        let beats = 1.0 + into_bar as f64 / beat(bottom) as f64;
        bar_beat(self.bar_in_clip(side, clip, at), beats)
    }

    /// `C2 at bar 1, beat 3` for a note, and only the place for a point.
    pub fn small_thing(&self, side: Side, id: Id) -> String {
        let at = self.time(side, id, "at").unwrap_or(Ticks(0));
        let clip = self.clip_of(side, id);
        let place = self.place_in(side, clip, at);
        let pitch = self.get(side, id).and_then(|r| r.get("pitch")?.whole());
        match pitch {
            Some(pitch) => format!("{} at {place}", self.notes.write(pitch)),
            None => place,
        }
    }

    fn clip_of(&self, side: Side, id: Id) -> Option<Id> {
        let mut owner = self.owner(side, id);
        while let Some(at) = owner.filter(|o| o.kind() != Kind::Clip) {
            owner = self.owner(side, at);
        }
        owner
    }

    /// What a field holds, in words. A setting nobody has set shows where it starts.
    pub fn value(&self, side: Side, id: Id, field: Field) -> Option<String> {
        let record = self.get(side, id)?;
        let value = record.at(field);
        if field.setting {
            let setting = lookup::setting(self.after, id.kind(), record, field.name);
            let value = value.or_else(|| setting?.start.as_ref())?;
            return Some(self.in_setting(side, setting, value));
        }
        let value = value?;
        let setting = |curve| {
            let node = self.node(side, self.named(side, curve, "node")?)?;
            node.setting(self.get(side, curve)?.get("setting")?.text()?)
        };
        Some(match (id.kind(), field.name, value) {
            (Kind::Point, "value", value) => {
                let setting = record.owner().and_then(setting);
                self.in_setting(side, setting, value)
            }
            (Kind::Cable, "amount", Value::Number(x)) => match self.moved_by(side, id) {
                Some(setting) => joined(&setting.amount_written.write(*x)),
                None => x.to_string(),
            },
            (Kind::Point | Kind::Note, "at", Value::Time(at)) => {
                self.place_in(side, self.clip_of(side, id), *at)
            }
            (_, "at", Value::Time(at)) | (Kind::Song, "end", Value::Time(at)) => {
                self.bar(side, *at)
            }
            (kind, _, Value::Time(length)) => {
                let clip = if kind == Kind::Clip {
                    Some(id)
                } else {
                    record.owner()
                };
                let beats = clip.map_or((4, 4), |clip| self.clip_beats(side, clip));
                length_in(beats, *length)
            }
            (_, "pitch", Value::Whole(pitch)) => self.notes.write(*pitch),
            (_, "bpm", value) => joined(&format!("{value} bpm")),
            (Kind::Node, "tempo", Value::Number(x)) => joined(&format!("{x:+} bpm")),
            (_, "aim", value) => joined(&format!("{value} LUFS")),
            (_, "rate", value) => joined(&format!("{value} Hz")),
            (_, _, value) => self.plain(side, value),
        })
    }

    pub fn is_switch(&self, side: Side, id: Id, field: Field) -> bool {
        let Some(record) = self.get(side, id) else {
            return false;
        };
        if field.setting {
            let setting = lookup::setting(self.after, id.kind(), record, field.name);
            return setting.is_some_and(|s| s.holds == Hold::Switch);
        }
        record.at(field).is_some_and(|v| v.switch().is_some())
    }

    fn in_setting(&self, side: Side, setting: Option<&Setting>, value: &Value) -> String {
        let write = |x| setting.map(|s| joined(&s.write(x, self.notes)));
        let written = match (value, setting.map(|s| s.holds)) {
            (Value::Number(x), _) => write(*x),
            (Value::Whole(n), _) => write(*n as f64),
            // Free text is quoted, and a choice isn't.
            (Value::Text(text), Some(Hold::Text { .. })) => Some(format!("\"{}\"", short(text))),
            _ => None,
        };
        written.unwrap_or_else(|| self.plain(side, value))
    }

    fn plain(&self, side: Side, value: &Value) -> String {
        match value {
            Value::Text(text) if text.trim().is_empty() => "nothing".into(),
            Value::Text(text) => short(text),
            Value::Id(id) if id.kind() == Kind::Entry => {
                let of = self.owner(side, *id).map(|of| self.name(side, of));
                format!("a slice of {}", of.unwrap_or("Untitled".into()))
            }
            Value::Id(id) if id.kind() == Kind::Sample => self.name(side, *id),
            Value::Id(id) => self.subject(side, *id),
            value => value.to_string(),
        }
    }

    /// What a new clip was copied from: one on the same track with the same name and notes.
    pub fn copied_from(&self, clip: Id) -> Option<Id> {
        let new = self.after.get(clip)?;
        // In the order they were made, so the first difference is enough to stop at. A copy made in
        // another order is told as a new clip, which it is.
        let notes = |clip| {
            let notes = self.after.naming_of(clip, Kind::Note);
            let fields = ["at", "pitch", "len", "vel"];
            notes.map(move |note| fields.map(|field| self.after.get(note)?.get(field)))
        };
        let curves = |clip| self.after.naming_of(clip, Kind::Curve).count();
        let same = |field| move |old: &Record| old.get(field) == new.get(field);
        let mut others = self.after.naming_of(new.owner()?, Kind::Clip);
        others.find(|other| {
            let Some(old) = self.get(Before, *other).filter(|_| *other != clip) else {
                return false;
            };
            let alike = same("name")(old) && same("loop")(old) && same("from")(old);
            let some = notes(clip).next().is_some();
            alike && some && curves(*other) == curves(clip) && notes(*other).eq(notes(clip))
        })
    }
}

fn beat(bottom: i64) -> i64 {
    4 * time::TICKS_PER_QUARTER / bottom
}

fn bar_beat(bar: i64, beat: f64) -> String {
    match thousandths(beat) {
        1.0 => format!("bar {bar}"),
        beat => format!("bar {bar}, beat {beat}"),
    }
}

/// `4 bars` if it comes out whole, and otherwise beats.
fn length_in((top, bottom): (i64, i64), length: Ticks) -> String {
    let (beat, bar) = (beat(bottom), top * beat(bottom));
    let (count, unit) = if length.0 > 0 && length.0 % bar == 0 {
        ((length.0 / bar) as f64, "bar")
    } else {
        (thousandths(length.0 as f64 / beat as f64), "beat")
    };
    let many = if count == 1.0 { "" } else { "s" };
    format!("{count}{JOINED}{unit}{many}")
}

fn thousandths(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

fn joined(written: &str) -> String {
    written.replace(' ', &JOINED.to_string())
}

/// `turned_down` as `turned down`.
pub(crate) fn in_words(id: &str) -> String {
    id.replace(['_', '-'], " ")
}

pub(crate) fn capital(text: &str) -> String {
    let mut rest = text.chars();
    match rest.next() {
        Some(first) => first.to_uppercase().chain(rest).collect(),
        None => String::new(),
    }
}

/// On one line, and not too long.
pub(crate) fn short(text: &str) -> String {
    cut_at(text, LONGEST_NAME)
}

pub(crate) fn cut_at(text: &str, longest: usize) -> String {
    let mut line: String = text
        .chars()
        .take(longest + 1)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if let Some((end, _)) = line.char_indices().nth(longest) {
        let last = line[..end].char_indices().next_back();
        line.truncate(last.map_or(0, |(n, _)| n));
        line.push('…');
    }
    line
}
