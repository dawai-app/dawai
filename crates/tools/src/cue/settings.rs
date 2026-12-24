//! What `cue` does to settings that a hand, a ramp or a player has moved: `automation_on`, and `back` for one that has no
//! automation. How they're read, and what a reply says besides when it lands.
use super::{Action, Does};
use crate::about::{listed, shown_name};
use crate::names::{Names, Of};
use crate::places::plain;
use crate::{Call, Refusal};
use serde_json::json;
use song::{Id, Kind, Records, Value};
use stage::{Act, SettingTaken};
use std::collections::BTreeSet;

/// A node, and which of its settings.
type Which = (Id, String);

/// The setting a name stands for, with a macro's one knob for the macro. Nothing for anything else in the song.
pub fn setting_called(name: &str, names: &Names) -> Result<Option<Which>, Refusal> {
    let thing = names.find(name)?;
    let is_node = thing.id.kind() == Kind::Node;
    Ok(match thing.part {
        Some(Of::Setting(id)) if is_node => Some((thing.id, id.to_string())),
        None if is_node => names.knob(thing.id).map(|id| (thing.id, id.to_string())),
        _ => None,
    })
}

/// Whether anything in the song moves it. One without points is no curve.
fn is_automated(records: &Records, (node, setting): &Which) -> bool {
    let mut curves = records.naming_of(*node, Kind::Curve);
    curves.any(|curve| {
        let of = records.get(curve).and_then(|curve| curve.get("setting"));
        let has_points = || records.naming_of(curve, Kind::Point).next().is_some();
        of.and_then(Value::text) == Some(setting) && has_points()
    })
}

fn such(word: &str, name: &str) -> String {
    format!("{{\"{word}\": {}}}", json!(plain(name)))
}

fn does(act: Act, title: String) -> Action {
    let (acts, row) = (vec![act], None);
    Action::Does(Does { acts, title, row })
}

/// `back` for a setting that no automation moves.
pub fn back(which: Which, records: &Records, names: &Names) -> Result<Action, Refusal> {
    let name = names.setting(which.0, &which.1);
    if is_automated(records, &which) {
        return Err(Refusal::new(
            format!("{name} has automation, and `back` is for settings that have none"),
            format!("Turn it back on with {}", such("automation_on", &name)),
        ));
    }
    let (node, setting) = which;
    let title = format!("give {name} back to the song");
    Ok(does(Act::GiveBack { node, setting }, title))
}

/// One setting that automation moves, or all of a track's.
pub fn automation_on(name: &str, records: &Records, names: &Names) -> Result<Action, Refusal> {
    if let Some(which) = setting_called(name, names)? {
        let name = names.setting(which.0, &which.1);
        if !is_automated(records, &which) {
            let back = such("back", &name);
            return Err(Refusal::new(
                format!("{name} has no automation"),
                format!("To give it back its value in the song, use {back}"),
            ));
        }
        let (node, setting) = which;
        let title = format!("turn the automation of {name} back on");
        return Ok(does(Act::GiveBack { node, setting }, title));
    }
    let thing = names.find(name)?;
    if thing.id.kind() == Kind::Track && thing.part.is_none() {
        let title = format!("turn the automation on {} back on", names.name(thing.id));
        let track = Some(thing.id);
        return Ok(does(Act::AutomationOn { track }, title));
    }
    Err(Refusal::new(
        "`automation_on` takes a setting, a track or true",
        r#"Use {"automation_on": "bass/filter.cutoff"}"#,
    ))
}

pub fn all_automation_on() -> Action {
    let title = "turn all automation back on".into();
    does(Act::AutomationOn { track: None }, title)
}

/// What had been moved before a cue, for saying what it changes and what it doesn't.
#[derive(Default)]
pub struct Before {
    /// What it leaves as it is: how that is now, and how it was before the rest of the call.
    same: Vec<[String; 2]>,
    /// The settings that a launch or `automation_on` for more than one turns on.
    turns_on: BTreeSet<Which>,
    /// Those it would, if nobody had a hand on them. With whose.
    held: Vec<(Which, String)>,
    /// What `automation_on` for more than one can't give back.
    without: BTreeSet<Which>,
    /// Those that a `back` for tracks leaves off.
    still_off: BTreeSet<Which>,
}

impl Before {
    /// Refused if it names a knob that someone else has a hand on.
    pub fn new(call: &Call, acts: &[Act]) -> Result<Before, Refusal> {
        let stage = call.dawai.stage();
        let records = stage.song().records();
        let names = Names::new(records);
        let taken = stage.settings();
        // Something that waits can still change them, and then it isn't sure.
        let is_sure = !stage.waiting().iter().any(|line| line.is_cue);
        let which = |one: &SettingTaken| (one.node, one.setting.clone());
        let hand = |(node, setting): &Which| {
            let hand = stage.hand_on(*node, setting);
            let hand = hand.filter(|hand| *hand != call.by);
            hand.map(|hand| call.name_of(hand))
        };
        let on_track = |one: &SettingTaken, track: Option<Id>| {
            track.is_none() || records.track_of(one.node) == track
        };
        let mut before = Before::default();
        let mut given_back = BTreeSet::new();
        for act in acts {
            let many: Vec<Which> = match act {
                Act::GiveBack { node, setting } => {
                    let one = (*node, setting.clone());
                    let name = names.setting(*node, setting);
                    if let Some(hand) = hand(&one) {
                        return Err(Refusal::new(
                            format!("{hand} has a hand on {name} right now"),
                            "Ask again once they've let go",
                        ));
                    }
                    if is_sure && !taken.iter().any(|line| which(line) == one) {
                        before.same.push(match is_automated(records, &one) {
                            true => ["follows", "followed"]
                                .map(|does| format!("{name} {does} its automation already")),
                            false => ["is", "was"]
                                .map(|is| format!("{name} {is} as the song has it already")),
                        });
                    }
                    given_back.insert(one);
                    continue;
                }
                Act::AutomationOn { track } => {
                    let here = taken.iter().filter(|line| on_track(line, *track));
                    let (off, none): (Vec<_>, Vec<_>) = here.partition(|line| line.has_curve);
                    before.without.extend(none.into_iter().map(which));
                    if is_sure && off.is_empty() {
                        let on = track.map_or("the song".into(), |track| names.name(track));
                        let like = |is| format!("No automation {is} off in {on}");
                        before.same.push(["is", "was"].map(like));
                    }
                    off.into_iter().map(which).collect()
                }
                Act::Launch { clip } => {
                    let mut own = stage.moved_by(*clip);
                    own.retain(|one| taken.iter().any(|line| which(line) == *one));
                    own
                }
                _ => continue,
            };
            for one in many {
                match hand(&one) {
                    Some(hand) => before.held.push((one, hand)),
                    None => drop(before.turns_on.insert(one)),
                }
            }
        }
        for act in acts {
            if let Act::Back { track } = act {
                let off = taken.iter().filter(|line| line.has_curve);
                let off = off.filter(|line| on_track(line, *track));
                before.still_off.extend(off.map(which));
            }
        }
        let on = &before.turns_on;
        let is_off = |one: &Which| !on.contains(one) && !given_back.contains(one);
        before.still_off.retain(is_off);
        before.without.retain(|one| !given_back.contains(one));
        Ok(before)
    }

    /// How many of its acts change nothing.
    pub fn unchanged(&self) -> usize {
        self.same.len()
    }

    /// `Bass/Filter.cutoff follows its automation already`, for each of them.
    pub fn like_that(&self) -> Vec<String> {
        self.same.iter().map(|[is, _]| is.clone()).collect()
    }

    /// What `automation_on` for more than one leaves where it is.
    pub fn says_whats_left(&self, records: &Records) -> Option<String> {
        let all = named(records, &self.without);
        let back = such("back", all.first()?);
        Some(match &all[..] {
            [one] => format!(
                "{one} was moved too, but has no automation, so it stays where it is. To give it back: {back}."
            ),
            _ => format!(
                "These were moved too, but have no automation, so they stay where they are: {}. Give each back by itself: {back}.",
                listed(&all)
            ),
        })
    }

    /// What's worth knowing about it, each as a sentence.
    pub fn says(&self, records: &Records) -> Vec<String> {
        let names = Names::new(records);
        let mut says = vec![];
        if !self.turns_on.is_empty() {
            let these = listed(&named(records, &self.turns_on));
            says.push(format!("That turns automation back on for {these}."));
        }
        for ((node, setting), hand) in &self.held {
            let name = names.setting(*node, setting);
            says.push(format!(
                "{hand} has a hand on {name} right now, so that one stays with them."
            ));
        }
        says.extend(self.says_whats_left(records));
        let off = named(records, &self.still_off);
        if !off.is_empty() {
            let on = match &off[..] {
                [one] => such("automation_on", one),
                _ => r#"{"automation_on": true}"#.into(),
            };
            let these = listed(&off);
            says.push(format!(
                "Automation is still off for {these}. To turn it back on: {on}."
            ));
        }
        says.extend(self.same.iter().map(|[_, was]| format!("{was}.")));
        says
    }
}

fn named(records: &Records, all: &BTreeSet<Which>) -> Vec<String> {
    let names = Names::new(records);
    let each = all.iter();
    each.map(|(node, id)| names.setting(*node, id)).collect()
}

/// What an agent is told before anything else, if someone took hold of a knob that a cue of its own was going to do something to.
pub fn knobs_taken(call: &mut Call) -> String {
    let taken = call.dawai.knobs_taken(call.by);
    let records = call.dawai.stage().song().records();
    let names = Names::new(records);
    let lines = taken.iter().map(|one| {
        let name = match records.get(one.node) {
            Some(_) => names.setting(one.node, &one.setting),
            None => shown_name(records, one.node),
        };
        let (number, by) = (one.number, call.name_of(&one.by));
        format!(
            "#{number} won't do anything to {name}: {by} took hold of it while that waited. If you still want it, ask them first.\n\n"
        )
    });
    lines.collect()
}
