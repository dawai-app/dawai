//! What `cue` does to settings: `ramp`, `stop` for a ramp, `automation_on`, and `back` for one that was moved and has no automation. How they're read, and what a reply says besides when it lands.
use super::{Action, Does, looping};
use crate::about::{info, listed, shown_name};
use crate::names::{Names, Of};
use crate::performed::{on_the_way, together};
use crate::places::{Bars, plain};
use crate::{Call, Refusal};
use serde_json::{Map, Value as Json, json};
use song::{Hold, Id, Kind, Records, Scale, Value};
use stage::{Act, Asked, Long, SettingTaken, Taker, Told};
use std::collections::BTreeSet;

/// A node, and which of its settings.
type Which = (Id, String);

/// The setting a name stands for, with a macro's one knob for the macro. Nothing for anything else in the song.
pub fn setting_called(name: &str, names: &Names) -> Result<Option<Which>, Refusal> {
    // A track has no setting of its own, but the cues that ask this take one too.
    let thing = names.find_one_of(name, &[Kind::Node, Kind::Track])?;
    let is_node = thing.id.kind() == Kind::Node;
    Ok(match thing.part {
        Some(Of::Setting(id)) if is_node => Some((thing.id, id.to_string())),
        None if is_node => names.knob(thing.id).map(|id| (thing.id, id.to_string())),
        _ => None,
    })
}

/// The settings that a player names, each as an agent names it, or what's wrong with that name. The stage asks for these.
pub fn settings_called(records: &Records, all: &[&str]) -> Vec<Result<Which, String>> {
    settings_in(&Names::new(records), all)
}

/// The same for whoever has the names already. Working them out takes longest.
pub(crate) fn settings_in(names: &Names, all: &[&str]) -> Vec<Result<Which, String>> {
    let find = |name: &&str| match setting_called(name, names) {
        Ok(Some(which)) => Ok(which),
        Ok(None) => Err(format!(
            "\"{name}\" in set isn't a setting. Say which, such as \"Bass/Filter.cutoff\"."
        )),
        Err(no) => Err(no.to_string()),
    };
    all.iter().map(find).collect()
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

pub(super) fn does(act: Act, title: String) -> Action {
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
        let title = format!("re-enable the automation of {name}");
        return Ok(does(Act::GiveBack { node, setting }, title));
    }
    let thing = names.find_one_of(name, &[Kind::Track])?;
    if thing.id.kind() == Kind::Track && thing.part.is_none() {
        let title = format!("re-enable the automation on {}", names.name(thing.id));
        let track = Some(thing.id);
        return Ok(does(Act::AutomationOn { track }, title));
    }
    Err(Refusal::new(
        "`automation_on` takes a setting, a track or true",
        r#"Use {"automation_on": "bass/filter.cutoff"}"#,
    ))
}

const RAMP: &str = r#"Use {"ramp": "energy", "to": "90 %", "over": "16 bars"}"#;

/// From where a setting is to another value, over so many bars or beats.
pub fn ramp(
    one: &Map<String, Json>,
    records: &Records,
    names: &Names,
    bars: &Bars,
) -> Result<Action, Refusal> {
    let known = ["ramp", "to", "over"];
    let text = |field| match one.get(field) {
        Some(Json::String(text)) => Some(text.clone()),
        Some(Json::Number(x)) if field == "to" => Some(x.to_string()),
        _ => None,
    };
    let (Some(called), Some(to), Some(over), true) = (
        text("ramp"),
        text("to"),
        text("over"),
        one.keys().all(|key| known.contains(&&**key)),
    ) else {
        return Err(Refusal::new(
            "`ramp` takes a setting, `to` and `over`",
            RAMP,
        ));
    };
    let Some((node, setting)) = setting_called(&called, names)? else {
        return Err(Refusal::new(
            format!("{} isn't a setting", names.name(names.find(&called)?.id)),
            r#"Name one of its settings, such as "bass.level" or "bass/filter.cutoff""#,
        ));
    };
    let name = names.setting(node, &setting);
    let of = info(records, node).and_then(|info| info.setting(&setting));
    let moves = of.filter(|of| {
        of.scale != Scale::Never && matches!(of.holds, Hold::Number { .. } | Hold::Whole { .. })
    });
    let Some(of) = moves else {
        return Err(Refusal::new(
            format!("{name} can't be moved slowly"),
            "Set it all at once, with `set` in `edit`",
        ));
    };
    let to = of
        .read(&to)
        .map_err(|may_be| Refusal::new(format!("{name} can't be \"{to}\""), may_be))?;
    let to = to
        .number()
        .or(to.whole().map(|n| n as f64))
        .unwrap_or_default();
    let (long, over) = long(&over, bars)?;
    let to_in_words = of.write(to, names.notes);
    let title = format!("fade {name} to {to_in_words} over {over}");
    let over = long;
    Ok(does(
        Act::Ramp {
            node,
            setting,
            to,
            over,
        },
        title,
    ))
}

/// How long a ramp takes, and that in words.
pub(super) fn long(over: &str, bars: &Bars) -> Result<(Long, String), Refusal> {
    let ticks = bars.read_length(over)?;
    let words = plain(over);
    let count = words.strip_suffix("bars").or(words.strip_suffix("bar"));
    Ok(
        match count.and_then(|count| count.trim().parse::<u32>().ok()) {
            Some(1) => (Long::Bars(1), "1 bar".into()),
            Some(count) => (Long::Bars(count), format!("{count} bars")),
            None => (Long::Ticks(ticks), bars.length(ticks)),
        },
    )
}

/// Ends the ramp on a setting.
pub fn stop((node, setting): Which, names: &Names) -> Action {
    let title = format!("stop the fade on {}", names.setting(node, &setting));
    does(Act::EndRamp { node, setting }, title)
}

/// Of the ramps it stopped, those that weren't there, each as a sentence. Before that it wasn't sure, because something waits
/// that can still change them. One whose node is swapped for one with another unit isn't there either.
pub fn had_no_ramp(call: &Call, before: &Before, acts: &[Act], asked: &Asked) -> Vec<String> {
    let Some(landed) = asked.landed.as_ref().filter(|_| before.same.is_empty()) else {
        return vec![];
    };
    let names = Names::and_heard(call.dawai.stage());
    let none = acts.iter().filter_map(|act| match act {
        Act::EndRamp { node, setting } => {
            let one = (*node, setting.clone());
            let is_over = landed.settings.contains(&one);
            (!is_over).then(|| format!("No ramp was moving {}.", names.setting(*node, setting)))
        }
        _ => None,
    });
    none.collect()
}

/// Where ramps arrive, if that's sure: on which bar, when all of them take as many.
pub fn arrives(call: &Call, acts: &[Act], asked: &Asked) -> Option<String> {
    let over = acts.iter().filter_map(|act| match act {
        Act::Ramp { over, .. } | Act::RampTempo { over, .. } => Some(*over),
        _ => None,
    });
    let over: Vec<Long> = over.collect();
    let Long::Bars(bars) = *over.first()? else {
        return None;
    };
    let stage = call.dawai.stage();
    // A song that goes round, or elsewhere, is on another bar then.
    let goes_on = stage.course().goes_round().is_none()
        && !looping::turns(acts)
        && !stage.waiting().iter().any(|one| looping::turns(&one.acts))
        && over.iter().all(|one| *one == over[0]);
    let begins = match (&asked.waiting, &asked.landed) {
        (Some(waiting), _) => waiting.lands?.song,
        (None, Some(landed)) => landed.at.song,
        _ => return None,
    };
    let map = Bars::of_song(stage.sound());
    let bar = map.bar(begins);
    let is_on_a_line = map.start_of(bar) == Some(begins);
    let they = if over.len() == 1 {
        "It gets there"
    } else {
        "They get there"
    };
    (goes_on && is_on_a_line).then(|| format!("{they} at bar {}.", bar + i64::from(bars)))
}

pub fn all_automation_on() -> Action {
    let title = "re-enable all automation".into();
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
    /// What else to say of a ramp.
    ramps: Vec<String>,
}

impl Before {
    /// Refused if it names a knob that someone else has a hand on.
    pub fn new(call: &Call, acts: &[Act]) -> Result<Before, Refusal> {
        let stage = call.dawai.stage();
        let names = Names::and_heard(stage);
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
            track.is_none() || names.records_with(one.node).track_of(one.node) == track
        };
        let mut before = Before::default();
        let mut given_back = BTreeSet::new();
        for act in acts {
            let many: Vec<Which> = match act {
                Act::GiveBack { node, setting }
                | Act::Ramp { node, setting, .. }
                | Act::EndRamp { node, setting } => {
                    let one = (*node, setting.clone());
                    let records = names.records_with(*node);
                    let name = names.setting(*node, setting);
                    if let Some(hand) = hand(&one) {
                        return Err(Refusal::new(
                            format!("{hand} has a hand on {name} right now"),
                            "Ask again once they've let go",
                        ));
                    }
                    let line = taken.iter().find(|line| which(line) == one);
                    if let Act::Ramp { .. } = act {
                        let had = line.and_then(|line| whose_it_was(call, line, &name));
                        before.ramps.extend(had);
                        if is_automated(records, &one) {
                            let on = such("automation_on", &name);
                            before
                                .ramps
                                .push(format!("Its automation is off from then on, until {on}."));
                        }
                        continue;
                    }
                    if let Act::EndRamp { .. } = act {
                        let is_moving = |line: &SettingTaken| {
                            line.is_moving && matches!(line.line.by, Taker::Ramp { .. })
                        };
                        if line.is_some_and(is_moving) {
                            continue;
                        }
                        if let Some(number) = waiting_ramp(call, &one) {
                            return Err(Refusal::new(
                                format!("The ramp on {name} hasn't begun yet"),
                                format!("Take it back: {{\"cancel\": {number}}}"),
                            ));
                        }
                        if is_sure {
                            let like = |is| format!("No ramp {is} moving {name}");
                            before.same.push(["is", "was"].map(like));
                        }
                        continue;
                    }
                    if is_sure && line.is_none() {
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
                        let on = track.map(|track| format!(" on {}", names.name(track)));
                        let on = on.unwrap_or_default();
                        let like = |is| format!("All automation{on} {is} on already");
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
    pub fn says_whats_left(&self, names: &Names) -> Option<String> {
        let all = named(names, &self.without);
        let back = such("back", all.first()?);
        Some(match &all[..] {
            [one] => format!(
                "{one} was moved, but has no automation, so it stays where it is. To give it back: {back}."
            ),
            _ => format!(
                "These were moved, but have no automation, so they stay where they are: {}. Give each back by itself: {back}.",
                listed(&all)
            ),
        })
    }

    /// What's worth knowing about it, each as a sentence.
    pub fn says(&self, names: &Names) -> Vec<String> {
        let mut says = vec![];
        if !self.turns_on.is_empty() {
            let these = listed(&named(names, &self.turns_on));
            says.push(format!("That turns automation back on for {these}."));
        }
        for ((node, setting), hand) in &self.held {
            let name = names.setting(*node, setting);
            says.push(format!(
                "{hand} has a hand on {name} right now, so that one stays with them."
            ));
        }
        says.extend(self.says_whats_left(names));
        let off = named(names, &self.still_off);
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
        says.extend(self.ramps.iter().cloned());
        says.extend(self.same.iter().map(|[_, was]| format!("{was}.")));
        says
    }
}

/// Who had moved a setting before this ramp, if that wasn't whoever asks.
fn whose_it_was(call: &Call, line: &SettingTaken, name: &str) -> Option<String> {
    if line.line.who == *call.by {
        return None;
    }
    let who = call.name_of(&line.line.who);
    Some(match &line.line.by {
        Taker::Hand { .. } => format!("{who} had moved {name} by hand before that."),
        Taker::Ramp { .. } if line.is_moving => format!("That ends {who}'s ramp on {name}."),
        _ => return None,
    })
}

/// A ramp of whoever asks that still waits, on this setting.
fn waiting_ramp(call: &Call, (node, setting): &Which) -> Option<u64> {
    let is_it = |act: &Act| match act {
        Act::Ramp {
            node: of,
            setting: its,
            ..
        } => of == node && its == setting,
        _ => false,
    };
    let mut all = call.dawai.stage().waiting().into_iter();
    let one = all.find(|one| one.who == *call.by && one.acts.iter().any(is_it));
    one.map(|one| one.number)
}

fn named(names: &Names, all: &BTreeSet<Which>) -> Vec<String> {
    let each = all.iter();
    each.map(|(node, id)| names.setting(*node, id)).collect()
}

/// What an agent is told of a cue of its own, if someone took hold of a knob that it was moving or going to do something to.
pub fn told(call: &Call, number: u64, what: &Told) -> Option<String> {
    let names = Names::and_heard(call.dawai.stage());
    let name = |node: Id, setting: &str| match names.records_with(node).get(node) {
        Some(_) => names.setting(node, setting),
        None => shown_name(names.records, node),
    };
    match what {
        Told::PersonsTrack {
            track,
            by,
            does,
            waited,
            rest,
        } => {
            let track = shown_name(names.records_with(*track), *track);
            let (on, by) = (track, call.name_of(by));
            let did = match does {
                Act::Launch { clip } => {
                    format!(
                        "launched {on}/{}",
                        shown_name(names.records_with(*clip), *clip)
                    )
                }
                Act::Silence { .. } => "stopped that track".to_string(),
                _ => "gave that track back to Song".to_string(),
            };
            let rest = match rest {
                true => format!(" The rest of #{number} happened."),
                false => String::new(),
            };
            let when = match waited {
                true => format!("while #{number} was still waiting"),
                false => "for the same moment".to_string(),
            };
            Some(format!(
                "#{number} did nothing on {on}: {by} {did} {when}, and a person goes first.{rest}"
            ))
        }
        Told::GaveWay { sent, effect, with } => {
            let song = call.dawai.stage().song();
            let is_undo = |change: &song::Change| !change.undoes.is_empty();
            let is_undo = song.change(number).is_some_and(is_undo);
            let called = |id: Id| shown_name(names.records_with(id), id);
            let (sent, device) = (called(*sent), called(*effect));
            let on = names.records_with(*effect).track_of(*effect);
            let on = on.map_or(String::new(), called);
            let (what, then) = match is_undo {
                true => ("undo", format!("Look at {on} before you undo it again.")),
                false => (
                    "swap",
                    format!(
                        "If you still want it, send that edit again: what {sent} goes through then stays."
                    ),
                ),
            };
            let with: Vec<String> = with.iter().map(|one| format!("#{one}")).collect();
            let with = match with.len() {
                0 => String::new(),
                1 => format!(" {} needed it, so it won't happen either.", with[0]),
                _ => format!(
                    " {} needed it, so they won't happen either.",
                    together(&with)
                ),
            };
            Some(format!(
                "Your {what} on {on} (#{number}) won't happen: {sent} now goes through {on}/{device}, which it would have taken away, so {sent} could have been suddenly louder.{with} {then}"
            ))
        }
        Told::KnobTaken { node, setting, by } => {
            let (name, by) = (name(*node, setting), call.name_of(by));
            Some(format!(
                "#{number} won't do anything to {name}: {by} took hold of it while that waited. If you still want it, ask them first."
            ))
        }
        Told::RampDoesntFit { node, setting } => {
            let name = name(*node, setting);
            Some(format!(
                "#{number}'s ramp on {name} didn't begin: that node was changed for another while it waited, and the value doesn't fit it. Look at it before you ask for a new ramp."
            ))
        }
        Told::RampTaken {
            node,
            setting,
            by,
            here,
            there,
        } => {
            let (name, by) = (name(*node, setting), call.name_of(by));
            let of = info(names.records_with(*node), *node).and_then(|info| info.setting(setting));
            let [here, there] = [on_the_way(*here), *there]
                .map(|x| of.map_or(x.to_string(), |of| of.write(x, names.notes)));
            Some(format!(
                "Your ramp on {name} (#{number}) has ended at {here}, on its way to {there}: {by} took hold of it. Leave it to them, unless they ask."
            ))
        }
        _ => None,
    }
}
