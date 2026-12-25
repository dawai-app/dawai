//! What `cue` does to players: `start` and `stop`. How they're read, and what a reply says besides when it lands.
use super::{Action, does};
use crate::about::shown_name;
use crate::names::Names;
use crate::performed::together;
use crate::places::{Bars, plain};
use crate::players::{On, clip_of, on, on_called, other_on_the_same, plays_at};
use crate::{Call, Refusal};
use serde_json::json;
use song::{Id, Kind, Records};
use stage::{Act, Asked, Place, PlayerIs, Stage, Taker, Waiting, is_too_short};
use std::collections::BTreeSet;

pub fn start(name: &str, records: &Records, names: &Names) -> Result<Action, Refusal> {
    let thing = names.find(name)?;
    let (id, called) = (thing.id, names.name(thing.id));
    if thing.part.is_none() && id.kind() == Kind::Player {
        return does(
            vec![Act::StartPlayer { player: id }],
            format!("start {called}"),
        );
    }
    let is_in_the_grid = records.value(id, "row").is_some();
    let (what, fix) = match id.kind() {
        Kind::Clip if thing.part.is_none() && is_in_the_grid => (
            "a clip".to_string(),
            format!("Use {{\"launch\": {}}}", json!(plain(&called))),
        ),
        kind => {
            let what = match thing.part {
                Some(_) => "a part of something".into(),
                None => format!("a {kind}"),
            };
            (what, "`look` with \"at\": [\"players\"] lists them".into())
        }
    };
    let wrong = format!("{called} is {what}, and `start` takes a player");
    Err(Refusal::new(wrong, fix))
}

/// Nothing if this name is something else's.
pub fn stop(name: &str, names: &Names) -> Result<Option<Action>, Refusal> {
    // What else it can be called is for whoever reads it next, and so is saying that it's nothing.
    let Ok(thing) = names.find(name) else {
        return Ok(None);
    };
    if thing.part.is_some() || thing.id.kind() != Kind::Player {
        return Ok(None);
    }
    let act = Act::EndPlayer { player: thing.id };
    does(vec![act], format!("stop {}", names.name(thing.id))).map(Some)
}

/// How players were before a cue.
pub struct Before {
    /// Those that a `stop` leaves as they are, because they don't run.
    same: Vec<Id>,
    /// Those that a `start` starts again.
    again: BTreeSet<Id>,
    /// Those that stop because another starts: that one first.
    over: Vec<(Id, Id)>,
}

impl Before {
    /// `at_once` is whether the acts are done before anything that waits.
    pub fn new(stage: &Stage, acts: &[Act], at_once: bool) -> Before {
        let runs = |player: Id| {
            let is = stage.player(player);
            matches!(is, PlayerIs::Running { .. } | PlayerIs::Starting { .. })
        };
        // What waits can still start one before that, and then it isn't sure.
        let waiting = stage.waiting();
        let is_sure = |player: Id| {
            let start = Act::StartPlayer { player };
            at_once || !waiting.iter().any(|line| line.acts.contains(&start))
        };
        let mut before = Before {
            same: vec![],
            again: BTreeSet::new(),
            over: vec![],
        };
        let mut started = BTreeSet::new();
        for act in acts {
            match act {
                Act::StartPlayer { player } => {
                    started.insert(*player);
                    if runs(*player) {
                        before.again.insert(*player);
                    }
                    let other = other_on_the_same(stage, *player);
                    before.over.extend(other.map(|other| (*player, other)));
                }
                Act::EndPlayer { player }
                    if is_sure(*player) && !runs(*player) && !started.contains(player) =>
                {
                    before.same.push(*player);
                }
                _ => {}
            }
        }
        before
    }

    /// How many of its acts change nothing.
    pub fn unchanged(&self) -> usize {
        self.same.len()
    }

    /// `gaps isn't running`, for all of them.
    pub fn like_that(&self, names: &Names) -> Option<String> {
        let names: Vec<String> = self
            .same
            .iter()
            .map(|id| shown_name(names.records_with(*id), *id))
            .collect();
        let are = if names.len() == 1 { "isn't" } else { "aren't" };
        (!names.is_empty()).then(|| format!("{} {are} running", together(&names)))
    }

    /// What there's to say of each player that it starts, and of those that weren't there to stop.
    pub fn says(&self, call: &Call, acts: &[Act], asked: &Asked) -> Vec<String> {
        let stage = call.dawai.stage();
        let records = stage.song().records();
        let name = |id: Id| shown_name(records, id);
        let (bars, names) = (Bars::of_song(records), Names::new(records));
        let lands = match (&asked.waiting, &asked.landed) {
            (Some(waiting), _) => waiting.lands,
            // The same cue can have gone elsewhere in the song.
            (None, Some(_)) => Some(stage.now()),
            _ => None,
        };
        let mut says = vec![];
        let starts = acts.iter().filter_map(|act| match act {
            Act::StartPlayer { player } => Some(*player),
            _ => None,
        });
        for player in starts {
            let clip = on_called(records, &names, player);
            // While nothing plays it's said already that it waits for that.
            if let Some(at) = lands.filter(|_| stage.is_playing()) {
                let its = clip_of(records, player);
                let plays = its.is_none_or(|clip| plays_at(stage, clip, at.song, acts));
                let too_short = its.is_some_and(|clip| is_too_short(records, clip));
                says.push(match plays {
                    true if too_short => format!(
                        "The loop of {clip} is shorter than a sixteenth of a beat, so what's written plays, and {} waits until the loop is longer.",
                        name(player)
                    ),
                    true => format!(
                        "{} plays on {clip} from {}.",
                        name(player),
                        bars.place(at.song)
                    ),
                    false => format!(
                        "{clip} isn't playing {}, so {} begins when it does.",
                        if asked.waiting.is_some() {
                            "then"
                        } else {
                            "now"
                        },
                        name(player)
                    ),
                });
            }
            says.extend(held(call, &names, acts, player));
            if self.again.contains(&player) {
                says.push("It was running, so it starts again, with n from 1.".into());
            }
            if let Some((_, other)) = self.over.iter().find(|(one, _)| *one == player) {
                says.push(format!(
                    "It takes over from {}, which stops then.",
                    name(*other)
                ));
            }
        }
        says.extend(
            self.like_that(&Names::and_heard(stage))
                .map(|like| like + "."),
        );
        says.extend(still_starts(call, acts, Some(asked)));
        says
    }
}

/// Who moved the setting that this player is on. A start doesn't take it from them, and once it's given back the player has to be
/// started again. Nothing if these acts give it back before they start the player.
fn held(call: &Call, names: &Names, acts: &[Act], player: Id) -> Option<String> {
    let stage = call.dawai.stage();
    let Some(On::Setting(node, setting)) = on(stage.song().records(), player) else {
        return None;
    };
    let mut taken = stage.settings().into_iter();
    let line = taken.find(|line| line.node == node && line.setting == setting)?;
    if !matches!(line.line.by, Taker::Hand { .. } | Taker::Ramp { .. }) {
        return None;
    }
    let gives_back = |act: &Act| match act {
        Act::GiveBack {
            node: of,
            setting: one,
        } => *of == node && *one == setting,
        Act::AutomationOn { track } => {
            line.has_curve && (track.is_none() || names.records.track_of(node) == *track)
        }
        _ => false,
    };
    let start = Act::StartPlayer { player };
    if acts
        .iter()
        .rev()
        .skip_while(|act| **act != start)
        .any(gives_back)
    {
        return None;
    }
    let (its, name) = (
        names.setting(node, &setting),
        shown_name(names.records, player),
    );
    let word = if line.has_curve {
        "automation_on"
    } else {
        "back"
    };
    let (who, then) = match line.line.who == *call.by {
        true => ("you".into(), "Give"),
        false => (call.name_of(&line.line.who), "If they agree, give"),
    };
    Some(format!(
        "But {who} moved {its} live, so {name} isn't heard on it. {then} it back with {{\"{word}\": {}}}, and start {name} after that.",
        json!(plain(&its))
    ))
}

/// The cues that start a player after these acts stop it. A stop takes none of them back: they can be someone else's, and do more.
/// `asked` is nothing if the stop had nothing to do.
pub fn still_starts(call: &Call, acts: &[Act], asked: Option<&Asked>) -> Vec<String> {
    let stage = call.dawai.stage();
    let stop = asked.and_then(|asked| asked.waiting.as_ref());
    // At one moment the start comes first, and then the stop ends it.
    let is_later = |lands: Option<Place>| match stop {
        None => true,
        Some(stop) => {
            let both = lands.zip(stop.lands);
            both.is_some_and(|(start, stop)| start.running > stop.running)
        }
    };
    let waiting = stage.waiting().into_iter();
    let waiting: Vec<Waiting> = waiting
        .filter(|one| Some(one.number) != asked.map(|asked| asked.number) && is_later(one.lands))
        .collect();
    let names = Names::and_heard(stage);
    let mut says = vec![];
    for act in acts {
        let Act::EndPlayer { player } = act else {
            continue;
        };
        let name = shown_name(names.records_with(*player), *player);
        let starts = |one: &&Waiting| one.acts.contains(&Act::StartPlayer { player: *player });
        for one in waiting.iter().filter(starts) {
            let number = one.number;
            says.push(match one.who == *call.by {
                true => format!(
                    "But #{number} still waits, and will start {name} when it lands. {{\"cancel\": {number}}} takes back all of #{number}."
                ),
                false => format!(
                    "But #{number} by {} still waits, and will start {name} when it lands. If it shouldn't, ask them to take it back.",
                    call.name_of(&one.who)
                ),
            });
        }
    }
    says
}
