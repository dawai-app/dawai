//! Drawing a setting over time, by writing its points down. Like a note, a point at the same time is the same point, so it
//! keeps its id, and whoever changed another one isn't in the way.
use super::act::Act;
use super::step::{Fields, clip_called, maybe, needed, only};
use crate::Refusal;
use crate::about::{counted, few, info, time_in, track_of};
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::places::{Bars, plain};
use song::{Hold, Id, Kind, Record, Setting, SongDraft, Step, Value};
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

/// The step as it was written, against the song as it is.
pub fn read(reading: &Reading, fields: &Fields) -> Result<Act, Refusal> {
    if fields.get("bars").is_some_and(|bars| !bars.is_null()) {
        let wrong = "dawai can't replace only some bars of a curve yet";
        let fix = "Leave \"bars\" out, and write all its points. `look` at the setting shows those it has";
        return Err(Refusal::new(wrong, fix));
    }
    only(fields, "curve", &["curve", "in", "are"])?;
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
    let written = points(text, setting, &name, bars)?;
    Ok(Act::Curve(compare(
        reading, node, setting.id, clip, written,
    )))
}

/// The node and the setting that's drawn. A macro's name alone is its knob.
fn setting_called<'a>(reading: &Reading<'a>, name: &str) -> Result<(Id, &'a Setting), Refusal> {
    let thing = reading.names.find(name)?;
    let Thing { id, part } = thing;
    let part = part.or_else(|| reading.names.knob(id).map(Of::Setting));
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
fn can_be_a_line(setting: &Setting) -> bool {
    matches!(setting.holds, Hold::Number { .. } | Hold::Whole { .. })
}

/// `17|1 400 Hz line`: one on each line, no two at one time.
fn points(text: &str, setting: &Setting, name: &str, bars: &Bars) -> Result<ByTime, Refusal> {
    let mut all = ByTime::new();
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    for line in lines {
        let shown: String = line.chars().take(40).collect();
        let Some((at, rest)) = line.split_once(char::is_whitespace) else {
            return Err(Refusal::new(format!("\"{shown}\" has no value"), HOW));
        };
        let at = bars.read_place(at)?;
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
        let clip_of = |curve: Id| song.get(curve).and_then(Record::owner);
        let curves: Vec<Id> = reading.curves(self.node, self.setting).collect();
        let is_in_the_song = curves.iter().any(|curve| clip_of(*curve).is_none());
        let curve = curves
            .into_iter()
            .find(|curve| clip_of(*curve) == self.clip);
        let Some(curve) = curve else {
            let did = match self.curve {
                None => format!("{name} had no curve in {here} already"),
                Some(_) => format!("{name} has no curve in {here} any more"),
            };
            let now = match self.clip.is_some() && is_in_the_song {
                true => "While that plays, it follows its curve in the song".into(),
                false => format!("It's {}", reading.before(self.node, setting)),
            };
            return Some(format!("{did}. {now}"));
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
            let end = time_in(song, clip, "loop");
            let late = points.keys().filter(|at| Some(**at) >= end).count();
            if late > 0 {
                let are = if late == 1 { "is" } else { "are" };
                line.push_str(&format!(". {late} of them {are} after its loop ends"));
            }
            if is_in_the_song {
                line.push_str(&format!(
                    ". While {here} plays, this is heard instead of the curve in the song"
                ));
            }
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
