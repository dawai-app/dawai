//! Drawing a setting over time, by writing its points down. Like a note, a point at the same time is the same point, so it
//! keeps its id, and whoever changed another one isn't in the way.
//!
//! With `bars` only those are written, by the song's own action: see "Replacing a stretch of a curve" in
//! plan/song-format.md.
use super::act::Act;
use super::rack::{is_macro, members};
use super::step::{Fields, clip_called, maybe, needed, only};
use crate::Refusal;
use crate::about::{counted, few, info, time_in, track_of};
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::places::{Bars, plain};
use song::{
    CurveOf, Ends, Hold, Id, Kind, Record, Records, ReplaceStretch, Setting, SongDraft, Step,
    Timed, Value,
};
use std::collections::BTreeMap;
use time::Ticks;

const CURVE: &str =
    "Use {\"curve\": \"bass/filter.cutoff\", \"are\": \"1|1 400 Hz\\n9|1 2000 Hz\"}";
/// How points are written, for a refusal.
const HOW: &str = "Write one point a line, such as 17|1 400 Hz, and \"hold\" after it if it stays there until the next";

/// What a setting is from one point to the next.
type Point = (Value, &'static str);
type ByTime = BTreeMap<Ticks, Point>;

/// What has to change for a setting's line to be as it was written.
pub struct Diff {
    node: Id,
    setting: &'static str,
    /// The clip it's in, or nothing for the song itself.
    clip: Option<Id>,
    /// If there's a line already.
    curve: Option<Id>,
    had: usize,
    points: usize,
    gone: Vec<Id>,
    /// At the same time, but with another value or another way on: only what's different.
    changed: Vec<(Id, Option<Value>, Option<&'static str>)>,
    new: Vec<(Ticks, Point)>,
}

/// New points for some bars, and nothing changed outside them.
pub struct Stretch {
    node: Id,
    setting: &'static str,
    clip: Option<Id>,
    /// From the start of the first bar to the start of the one after the last.
    from: Ticks,
    until: Ticks,
    written: ByTime,
    /// What follows is as the step found it. How many points were in those bars.
    had: usize,
    had_curve: bool,
    /// What it came to right where those bars end.
    was: Option<Value>,
    is_nothing: bool,
}

/// The step as it was written, against the song as it is.
pub fn read(reading: &Reading, fields: &Fields) -> Result<Act, Refusal> {
    only(fields, "curve", &["curve", "in", "bars", "are"])?;
    let name = needed(fields, "curve", CURVE)?;
    let (node, setting) = setting_called(reading, name)?;
    let clip = maybe(fields, "in")?;
    let clip = clip.map(|clip| clip_called(reading, clip)).transpose()?;
    if let Some(clip) = clip {
        on_its_track(reading, node, setting, clip)?;
    }
    let Some(text) = maybe(fields, "are")? else {
        let wrong = "This doesn't say which points";
        let fix = format!("{CURVE}. With \"are\" empty, nothing draws it any more");
        return Err(Refusal::new(wrong, fix));
    };
    let of_clip = clip.map(|clip| Bars::of_clip(reading.song, clip));
    let bars = of_clip.as_ref().unwrap_or(reading.names.bars());
    let name = reading.names.setting(node, setting.id);
    let stretch = maybe(fields, "bars")?;
    let stretch = stretch.map(|text| bars.read_stretch(text)).transpose()?;
    let written = points(text, setting, &name, bars, stretch.map(|in_| (in_, clip)))?;
    Ok(match stretch {
        None => Act::Curve(compare(reading, node, setting.id, clip, written)),
        Some((from, until)) => Act::Stretch(Stretch {
            node,
            setting: setting.id,
            clip,
            from,
            until,
            written,
            had: 0,
            had_curve: false,
            was: None,
            is_nothing: true,
        }),
    })
}

/// The node and the setting that's drawn. A macro's name alone is its knob.
fn setting_called<'a>(reading: &Reading<'a>, name: &str) -> Result<(Id, &'a Setting), Refusal> {
    let thing = reading.names.find(name)?;
    let Thing { id, part } = thing;
    let part = part.or_else(|| reading.names.knob(id).map(Of::Setting));
    if part == Some(Of::Field("on")) && is_switched(reading, id) {
        return Err(no_curve_for_the_switch(reading, thing));
    }
    let node = info(reading.song, id);
    let setting = match part {
        Some(Of::Setting(setting)) => node.and_then(|node| node.setting(setting)),
        _ => None,
    };
    if let Some(setting) = setting.filter(|setting| setting.can_be_automated()) {
        return Ok((id, setting));
    }
    let wrong = format!("{} can't have a curve", super::values::name(reading, thing));
    let settings = node.into_iter().flat_map(|node| &node.settings);
    let can = settings.filter(|setting| setting.can_be_automated());
    let can: Vec<String> = can
        .map(|setting| reading.names.setting(id, setting.id))
        .collect();
    let fix = match can.is_empty() {
        true => "Only a setting of a node, the level or pan of a track, and a macro can".into(),
        false => format!("These can: {}", few(&can)),
    };
    Err(Refusal::new(wrong, fix))
}

/// A device or a rack, which have a switch. A macro is only its knob.
fn is_switched(reading: &Reading, id: Id) -> bool {
    matches!(id.kind(), Kind::Node | Kind::Rack) && !is_macro(reading.song, id)
}

/// On and off has no curve yet (#1953). What comes closest is a mix, at 0 %.
fn no_curve_for_the_switch(reading: &Reading, thing: Thing) -> Refusal {
    let names = &reading.names;
    let name = names.name(thing.id);
    let wrong = format!(
        "The switch {} can't have a curve",
        super::values::name(reading, thing)
    );
    let is_rack = thing.id.kind() == Kind::Rack;
    let devices = match is_rack {
        true => members(reading.song, thing.id),
        false => vec![thing.id],
    };
    let (mut mixes, mut levels, mut without) = (vec![], vec![], vec![]);
    for id in devices
        .into_iter()
        .filter(|id| !is_macro(reading.song, *id))
    {
        let node = info(reading.song, id);
        if node.is_some_and(|node| node.setting("mix").is_some()) {
            mixes.push(names.setting(id, "mix"));
            // A level of its own still counts at a mix of 0 %.
            if node.is_some_and(|node| node.setting("level").is_some()) {
                levels.push(names.setting(id, "level"));
            }
        } else {
            without.push(names.name(id));
        }
    }
    if mixes.is_empty() {
        let can = info(reading.song, thing.id).into_iter();
        let can = can.flat_map(|node| &node.settings);
        let can: Vec<String> = can
            .filter(|setting| setting.can_be_automated())
            .map(|setting| names.setting(thing.id, setting.id))
            .collect();
        let instead = match (is_rack, can.is_empty()) {
            (true, _) => format!(
                "Nothing in {name} has a mix, so only its devices' other settings can have a curve"
            ),
            (false, true) => format!("{name} has no mix either"),
            (false, false) => format!("{name} has no mix. These can have a curve: {}", few(&can)),
        };
        let fix = format!("{instead}. `set` switches it off or on for the whole song");
        return Refusal::new(wrong, fix);
    }
    let mut fix = format!(
        "Draw {} instead: at 0 % you hear the sound as it came",
        few(&mixes)
    );
    if !levels.is_empty() {
        let levels = few(&levels);
        fix.push_str(&format!(
            ", but still through {levels}, so draw that to 0 dB there too"
        ));
    }
    if mixes.len() > 1 {
        fix.push_str(". To draw them as one, connect a macro of the rack to them and draw that");
    }
    if is_rack && !without.is_empty() {
        let has = if without.len() == 1 { "has" } else { "have" };
        fix.push_str(&format!(
            ". {} {has} no mix and can't be left out this way",
            few(&without)
        ));
    }
    Refusal::new(wrong, fix)
}

/// The song has this rule too, but not in the words an agent knows.
fn on_its_track(reading: &Reading, node: Id, setting: &Setting, clip: Id) -> Result<(), Refusal> {
    let on = reading.song.get(clip).and_then(Record::owner);
    if on == track_of(reading.song, node) {
        return Ok(());
    }
    let name = reading.names.setting(node, setting.id);
    let on = on.map_or(String::new(), |on| reading.names.name(on));
    let wrong = format!(
        "{} is on {on}, and a clip's curve only moves what's on its own track, so not {name}",
        reading.names.name(clip)
    );
    let fix = "Leave \"in\" out to draw it in the song itself";
    Err(Refusal::new(wrong, fix))
}

/// Nothing is partway between on and off.
pub(crate) fn can_be_a_line(setting: &Setting) -> bool {
    matches!(setting.holds, Hold::Number { .. } | Hold::Whole { .. })
}

/// `17-24` of the bars, and the clip if they're its own.
type Only = ((Ticks, Ticks), Option<Id>);

/// `bar 17` or `bars 17-24`.
fn called(bars: &Bars, from: Ticks, until: Ticks) -> String {
    let (first, last) = (bars.bar(from), bars.bar(Ticks(until.0 - 1)));
    match first == last {
        true => format!("bar {first}"),
        false => format!("bars {first}-{last}"),
    }
}

/// `17|1 400 Hz line`: one on each line, no two at one time, and none outside `only`. Where that ends is still in it.
fn points(
    text: &str,
    setting: &Setting,
    name: &str,
    bars: &Bars,
    only: Option<Only>,
) -> Result<ByTime, Refusal> {
    let mut all = ByTime::new();
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    for line in lines {
        let shown: String = line.chars().take(40).collect();
        let Some((at, rest)) = line.split_once(char::is_whitespace) else {
            return Err(Refusal::new(format!("\"{shown}\" has no value"), HOW));
        };
        let at = bars.read_place(at)?;
        if let Some(((from, until), clip)) = only
            && !(from..=until).contains(&at)
        {
            let wrong = format!("\"{shown}\" isn't in {}", called(bars, from, until));
            let counts = clip.map_or("", |_| "Bars count from the clip's start. ");
            let fix = format!("{counts}Change \"bars\", or leave it out to write the whole curve");
            return Err(Refusal::new(wrong, fix));
        }
        let rest = rest.trim();
        let (before, last) = rest.rsplit_once(char::is_whitespace).unwrap_or(("", rest));
        let (value, then) = match plain(last).as_str() {
            "line" => (before, Some("line")),
            "hold" => (before, Some("hold")),
            _ => (rest, None),
        };
        if value.trim().is_empty() {
            return Err(Refusal::new(format!("\"{shown}\" has no value"), HOW));
        }
        let is_line = can_be_a_line(setting);
        if then == Some("line") && !is_line {
            let wrong =
                format!("\"{shown}\": {name} has nothing in between, so it can't be a line");
            return Err(Refusal::new(wrong, "Use \"hold\", or neither word"));
        }
        let value = setting.read(value.trim()).map_err(|fix| {
            let value: String = value.trim().chars().take(40).collect();
            Refusal::new(format!("\"{value}\" can't be {name}"), fix)
        })?;
        let then = then.unwrap_or(if is_line { "line" } else { "hold" });
        if all.insert(at, (value, then)).is_some() {
            let wrong = format!("\"{shown}\": there's already a point there");
            let fix = "Write one point for each time. For a jump, put a \"hold\" point before it, and the new value where it jumps";
            return Err(Refusal::new(wrong, fix));
        }
    }
    Ok(all)
}

fn compare(
    reading: &Reading,
    node: Id,
    setting: &'static str,
    clip: Option<Id>,
    mut written: ByTime,
) -> Diff {
    let song = reading.song;
    let place = |curve: &Id| song.get(*curve).and_then(Record::owner);
    let curve = reading
        .curves(node, setting)
        .find(|curve| place(curve) == clip);
    let mut diff = Diff {
        node,
        setting,
        clip,
        curve,
        had: 0,
        points: written.len(),
        gone: vec![],
        changed: vec![],
        new: vec![],
    };
    let there = curve
        .into_iter()
        .flat_map(|id| song.naming_of(id, Kind::Point));
    for point in there {
        diff.had += 1;
        let at = time_in(song, point, "at");
        let Some((value, then)) = at.and_then(|at| written.remove(&at)) else {
            diff.gone.push(point);
            continue;
        };
        let other = Some(value).filter(|value| song.value(point, "value").as_ref() != Some(value));
        let was = song.value(point, "then");
        let then = Some(then).filter(|then| was.as_ref().and_then(Value::text) != Some(*then));
        if other.is_some() || then.is_some() {
            diff.changed.push((point, other, then));
        }
    }
    diff.new = written.into_iter().collect();
    diff
}

impl Diff {
    fn is_nothing(&self) -> bool {
        let is_left_empty = self.points == 0 && self.curve.is_some();
        self.gone.is_empty() && self.changed.is_empty() && self.new.is_empty() && !is_left_empty
    }

    pub fn put(&self, draft: &mut SongDraft) -> Result<(), song::Refusal> {
        if self.points == 0 {
            // Its points go with it.
            return self.curve.map_or(Ok(()), |id| draft.step(Step::Remove(id)));
        }
        let curve = match self.curve {
            Some(id) => id,
            None => {
                let id = draft.new_id(Kind::Curve);
                let mut fields: Vec<(&str, Value)> =
                    vec![("node", self.node.into()), ("setting", self.setting.into())];
                fields.extend(self.clip.map(|clip| ("in", clip.into())));
                draft.step(Step::make(id, fields))?;
                id
            }
        };
        for id in &self.gone {
            draft.step(Step::Remove(*id))?;
        }
        // Only what's different: someone else may have changed the rest.
        for (id, value, then) in &self.changed {
            if let Some(value) = value {
                draft.step(Step::set(*id, "value", value.clone()))?;
            }
            if let Some(then) = then {
                draft.step(Step::set(*id, "then", *then))?;
            }
        }
        for (at, (value, then)) in &self.new {
            let fields: [(&str, Value); 4] = [
                ("in", curve.into()),
                ("at", (*at).into()),
                ("value", value.clone()),
                ("then", (*then).into()),
            ];
            let id = draft.new_id(Kind::Point);
            draft.step(Step::make(id, fields))?;
        }
        Ok(())
    }

    /// `Bass/Filter.cutoff in the song: 0 points → 3, with 3 added. It's 400 Hz until 17|1, and 2000 Hz from 25|1 on`, in the
    /// song as it is after the whole edit. Nothing if the setting or the clip is gone by then.
    pub fn line(&self, reading: &Reading) -> Option<String> {
        let song = reading.song;
        let setting = info(song, self.node).and_then(|info| info.setting(self.setting))?;
        if self.clip.is_some_and(|clip| song.get(clip).is_none()) {
            return None;
        }
        let name = reading.names.setting(self.node, self.setting);
        let place = |clip: Option<Id>| clip.map_or("the song".into(), |id| reading.names.name(id));
        let here = place(self.clip);
        let curve = curve_in(reading, self.node, self.setting, self.clip);
        let Some(curve) = curve else {
            let had = self.curve.is_some();
            return Some(without(reading, self.node, setting, self.clip, had));
        };
        let mut line = match self.is_nothing() {
            true => format!("{name} had just those points in {here} already"),
            false => format!("{name} in {here}: {}", self.written()),
        };
        let bars = self.clip.map(|clip| Bars::of_clip(song, clip));
        let bars = bars.as_ref().unwrap_or(reading.names.bars());
        let points = song.naming_of(curve, Kind::Point);
        let points =
            points.filter_map(|id| Some((time_in(song, id, "at")?, song.value(id, "value"))));
        let points: BTreeMap<Ticks, Option<Value>> = points.collect();
        let shown = |value: &Option<Value>| reading.value(Some(setting), value.as_ref());
        // Nobody would see from the points what it is outside them.
        if let Some(((first, from), (last, to))) =
            points.first_key_value().zip(points.last_key_value())
        {
            let after = format!("{} from {} on", shown(to), bars.place(*last));
            line.push_str(&match first {
                _ if first == last => format!(". It's {} all the way", shown(to)),
                Ticks(0) => format!(". It stays at {after}"),
                _ => format!(
                    ". It's {} until {}, and {after}",
                    shown(from),
                    bars.place(*first)
                ),
            });
        }
        if let Some(clip) = self.clip {
            let at = points.keys().copied();
            in_a_clip(&mut line, reading, (self.node, self.setting), clip, at);
        }
        Some(line)
    }

    /// The clip it's in, if anything changed there.
    pub fn changed_clip(&self) -> Option<Id> {
        self.clip.filter(|_| !self.is_nothing())
    }

    /// `2 points → 3, with 1 added`
    fn written(&self) -> String {
        let parts = [
            (self.new.len(), "added"),
            (self.gone.len(), "taken out"),
            (self.changed.len(), "changed"),
        ];
        let parts = parts.iter().filter(|(n, _)| *n > 0);
        let parts: Vec<String> = parts.map(|(n, what)| format!("{n} {what}")).collect();
        let had = counted(self.had, "point");
        format!("{had} → {}, with {}", self.points, few(&parts))
    }
}

fn curve_in(reading: &Reading, node: Id, setting: &str, clip: Option<Id>) -> Option<Id> {
    let owner = |curve: &Id| reading.song.get(*curve).and_then(Record::owner);
    reading
        .curves(node, setting)
        .find(|curve| owner(curve) == clip)
}

/// What's said when there's no curve there after the edit. `had` is whether there was one.
fn without(reading: &Reading, node: Id, setting: &Setting, clip: Option<Id>, had: bool) -> String {
    let name = reading.names.setting(node, setting.id);
    let here = clip.map_or("the song".into(), |id| reading.names.name(id));
    let did = match had {
        false => format!("{name} had no curve in {here} already"),
        true => format!("{name} has no curve in {here} any more"),
    };
    let now = match clip.is_some() && curve_in(reading, node, setting.id, None).is_some() {
        true => "While that plays, it follows its curve in the song".into(),
        false => format!("It's {}", reading.before(node, setting)),
    };
    format!("{did}. {now}")
}

/// What's worth knowing of a clip's curve. `written` is where the points are that it says something about.
fn in_a_clip(
    line: &mut String,
    reading: &Reading,
    (node, setting): (Id, &str),
    clip: Id,
    written: impl Iterator<Item = Ticks>,
) {
    let end = time_in(reading.song, clip, "loop");
    let late = written.filter(|at| Some(*at) >= end).count();
    if late > 0 {
        let are = if late == 1 { "is" } else { "are" };
        line.push_str(&format!(". {late} of them {are} after its loop ends"));
    }
    if curve_in(reading, node, setting, None).is_some() {
        let here = reading.names.name(clip);
        line.push_str(&format!(
            ". While {here} plays, this is heard instead of the curve in the song"
        ));
    }
}

/// A curve's points in order: where, what, and whether it goes in a line to the next.
fn drawn(records: &Records, curve: Option<Id>) -> Vec<(Ticks, Value, bool)> {
    let points = curve
        .into_iter()
        .flat_map(|curve| records.naming_of(curve, Kind::Point));
    let points = points.filter_map(|id| {
        let value = records.value(id, "value")?;
        let then = records.value(id, "then")?;
        Some((time_in(records, id, "at")?, value, then.text()? == "line"))
    });
    let mut all: Vec<_> = points.collect();
    all.sort_by_key(|(at, ..)| *at);
    all
}

/// What those points come to at a time, or what's set if there are none.
fn value_at(
    records: &Records,
    node: Id,
    setting: &Setting,
    points: &[(Ticks, Value, bool)],
    at: Ticks,
) -> Option<Value> {
    let next = points.partition_point(|(point, ..)| *point <= at);
    let Some((from, value, line)) = next.checked_sub(1).map(|n| &points[n]) else {
        let first = points.first().map(|(_, value, _)| value.clone());
        return first.or_else(|| records.value(node, &format!("set.{}", setting.id)));
    };
    Some(match points.get(next).filter(|_| *line) {
        Some((to, other, _)) => {
            let part = (at.0 - from.0) as f64 / (to.0 - from.0) as f64;
            setting.between(value, other, part)
        }
        None => value.clone(),
    })
}

impl Stretch {
    /// Does it to the song that's being put together, and keeps what the reply needs from before.
    pub fn put(mut self, draft: &mut SongDraft) -> Result<Stretch, song::Refusal> {
        let of = CurveOf {
            node: self.node,
            setting: self.setting.into(),
            clip: self.clip,
        };
        let curve = |records: &Records| {
            let mut all = records.naming_of(of.node, Kind::Curve);
            all.find(|id| {
                let curve = records.get(*id);
                curve.and_then(Record::owner) == of.clip
                    && curve.and_then(|c| c.get("setting")?.text()) == Some(&of.setting)
            })
        };
        let records = draft.records();
        let had_curve = curve(records);
        let old = drawn(records, had_curve);
        let is_in = |at: &Ticks| (self.from..self.until).contains(at);
        self.had = old.iter().filter(|(at, ..)| is_in(at)).count();
        self.had_curve = had_curve.is_some();
        let setting = info(records, self.node).and_then(|info| info.setting(self.setting));
        self.was =
            setting.and_then(|setting| value_at(records, self.node, setting, &old, self.until));
        let points = self.written.iter().map(|(at, (value, then))| Timed {
            at: *at,
            value: value.clone(),
            line: *then == "line",
        });
        draft.replace_stretch(ReplaceStretch {
            of: of.clone(),
            from: self.from,
            until: self.until,
            points: points.collect(),
            within: None,
            ends: Ends::AsBefore,
        })?;
        let records = draft.records();
        self.is_nothing = drawn(records, curve(records)) == old;
        Ok(self)
    }

    /// `Bass/Filter.cutoff in the song, bars 17-24: 0 points → 2. Just before, it's 900 Hz, and at 25|1 it goes on from
    /// 900 Hz, as before`. Nothing if the setting or the clip is gone after the whole edit.
    pub fn line(&self, reading: &Reading) -> Option<String> {
        let song = reading.song;
        let setting = info(song, self.node).and_then(|info| info.setting(self.setting))?;
        if self.clip.is_some_and(|clip| song.get(clip).is_none()) {
            return None;
        }
        let curve = curve_in(reading, self.node, self.setting, self.clip);
        let Some(curve) = curve else {
            return Some(without(
                reading,
                self.node,
                setting,
                self.clip,
                self.had_curve,
            ));
        };
        let name = reading.names.setting(self.node, self.setting);
        let bars = self.clip.map(|clip| Bars::of_clip(song, clip));
        let bars = bars.as_ref().unwrap_or(reading.names.bars());
        let stretch = called(bars, self.from, self.until);
        let here = self.clip.map(|clip| reading.names.name(clip));
        let mut line = if self.is_nothing {
            let of = here.map_or(String::new(), |clip| format!(" of {clip}"));
            format!("{name} had just those points in {stretch}{of} already")
        } else {
            let here = here.unwrap_or_else(|| "the song".into());
            let points = drawn(song, Some(curve));
            let at = |at| value_at(song, self.node, setting, &points, at);
            let shown = |value: &Option<Value>| reading.value(Some(setting), value.as_ref());
            let had = counted(self.had, "point");
            let mut line = format!(
                "{name} in {here}, {stretch}: {had} → {}. ",
                self.written.len()
            );
            let end = bars.place(self.until);
            let (then, after) = (at(self.until), shown(&at(self.until)));
            line.push_str(&match self.from {
                Ticks(0) => format!("At {end} it goes on from {after}"),
                from => {
                    let before = shown(&at(Ticks(from.0 - 1)));
                    format!("Just before, it's {before}, and at {end} it goes on from {after}")
                }
            });
            // A later step of the edit may have drawn there too.
            if then == self.was {
                line.push_str(", as before");
            }
            let knob = value_at(song, self.node, setting, &[], self.until);
            if !self.had_curve && then == knob {
                line.push_str(&format!(
                    ". It had no curve before, so wherever you drew nothing the curve now keeps it at {}, whatever you set",
                    shown(&knob)
                ));
            }
            line
        };
        if let Some(clip) = self.clip {
            // The one where the bars end is put just before that, so it isn't after the loop.
            let at = self.written.keys().copied().filter(|at| *at < self.until);
            in_a_clip(&mut line, reading, (self.node, self.setting), clip, at);
        }
        Some(line)
    }

    /// The clip it's in, if anything changed there.
    pub fn changed_clip(&self) -> Option<Id> {
        self.clip.filter(|_| !self.is_nothing)
    }
}
