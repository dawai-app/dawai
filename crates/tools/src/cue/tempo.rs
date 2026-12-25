//! What `cue` does to the tempo: `ramp`, `stop` for a ramp, and `back`. It's `song.tempo` there, as in an edit, but it's only moved
//! for now.
use super::Action;
use super::settings::{does, long};
use crate::places::Bars;
use crate::tempo::{BACK, on_a_ramp, written};
use crate::{Call, Refusal};
use serde_json::{Map, Value as Json};
use stage::{Act, Asked, Long, TEMPOS, TempoBy, Told};
use time::Ticks;

const RAMP: &str = r#"Use {"ramp": "song.tempo", "to": 96, "over": "8 bars"}"#;

/// From the tempo of now to another one. It's the only ramp that can leave `over` out: then it's there at once.
pub fn ramp(one: &Map<String, Json>, bars: &Bars) -> Result<Action, Refusal> {
    let wrong = || Refusal::new("For the tempo, `ramp` takes `to` and `over`", RAMP);
    let known = ["ramp", "to", "over"];
    if !one.keys().all(|key| known.contains(&&**key)) {
        return Err(wrong());
    }
    let to = match one.get("to") {
        Some(Json::Number(to)) => to.to_string(),
        Some(Json::String(to)) => to.trim().to_lowercase(),
        _ => return Err(wrong()),
    };
    let number = to.strip_suffix("bpm").unwrap_or(&to).trim().parse::<f64>();
    let number = number.ok().filter(|to| (TEMPOS.0..=TEMPOS.1).contains(to));
    let Some(to) = number else {
        return Err(Refusal::new(
            format!("The tempo can't be \"{to}\""),
            format!("It goes from {} to {} beats a minute", TEMPOS.0, TEMPOS.1),
        ));
    };
    let (over, words) = match one.get("over") {
        None => (Long::Ticks(Ticks(0)), String::new()),
        Some(Json::String(over)) => {
            let (over, words) = long(over, bars)?;
            (over, format!(" over {words}"))
        }
        Some(_) => return Err(wrong()),
    };
    let title = format!("take the tempo to {}{words}", written(to));
    Ok(does(Act::RampTempo { to, over }, title))
}

pub fn stop() -> Action {
    does(Act::EndTempoRamp, "stop the ramp on the tempo".into())
}

pub fn back() -> Action {
    does(
        Act::GiveTempoBack,
        "give the song its own tempo again".into(),
    )
}

pub fn no_automation() -> Refusal {
    Refusal::new(
        "The tempo has no automation to turn on",
        format!("To hear the song's own tempo again, use {BACK}"),
    )
}

fn is_the_tempos(act: &Act) -> bool {
    matches!(
        act,
        Act::RampTempo { .. } | Act::EndTempoRamp | Act::GiveTempoBack
    )
}

/// What had the tempo before a cue, for saying what that changes.
#[derive(Default)]
pub struct Before {
    /// What it leaves as it is: how that is now, and how it was before the rest of the call.
    same: Vec<[&'static str; 2]>,
    says: Vec<String>,
    /// It gives every track or setting back, and the tempo isn't one of them.
    stays: bool,
}

impl Before {
    /// Refused while someone else has a hand on it.
    pub fn new(call: &Call, acts: &[Act]) -> Result<Before, Refusal> {
        let stage = call.dawai.stage();
        let taken = stage.tempo_taken();
        let waiting = stage.waiting();
        let mut before = Before::default();
        if !acts.iter().any(is_the_tempos) {
            let gives_all = |act: &Act| {
                matches!(
                    act,
                    Act::Back { track: None } | Act::AutomationOn { track: None }
                )
            };
            before.stays = taken.is_some() && acts.iter().any(gives_all);
            return Ok(before);
        }
        let others = taken.filter(|taken| taken.who != *call.by);
        if let Some(hand) = others
            && let TempoBy::Hand { on: true, .. } = hand.by
        {
            return Err(Refusal::new(
                format!(
                    "{} has a hand on the tempo right now",
                    call.name_of(&hand.who)
                ),
                "Ask again once they've let go",
            ));
        }
        // Something that waits can still change it, and then it isn't sure.
        let is_sure = !{ waiting.iter() }.any(|one| one.acts.iter().any(is_the_tempos));
        let is_moving = on_a_ramp(stage).is_some();
        for act in acts {
            match act {
                Act::RampTempo { .. } => {
                    if let Some(others) = others {
                        let who = call.name_of(&others.who);
                        before.says.extend(match others.by {
                            TempoBy::Hand { .. } => {
                                Some(format!("{who} had moved the tempo by hand before that."))
                            }
                            _ if is_moving => Some(format!("That ends {who}'s ramp on the tempo.")),
                            _ => None,
                        });
                    }
                    before.says.push(format!(
                        "It isn't saved in the song. To go back to the song's own tempo: {BACK}."
                    ));
                }
                Act::EndTempoRamp if !is_moving => {
                    let ramps = |act: &Act| matches!(act, Act::RampTempo { .. });
                    let mut mine = waiting.iter().filter(|one| one.who == *call.by);
                    if let Some(one) = mine.find(|one| one.acts.iter().any(ramps)) {
                        return Err(Refusal::new(
                            "The ramp on the tempo hasn't begun yet",
                            format!("Take it back: {{\"cancel\": {}}}", one.number),
                        ));
                    }
                    if is_sure {
                        before.same.push([
                            "No ramp is moving the tempo",
                            "No ramp was moving the tempo",
                        ]);
                    }
                }
                Act::GiveTempoBack if is_sure && taken.is_none() => {
                    before.same.push([
                        "The tempo is the song's own already",
                        "The tempo was the song's own already",
                    ]);
                }
                _ => {}
            }
        }
        Ok(before)
    }

    /// How many of its acts change nothing.
    pub fn unchanged(&self) -> usize {
        self.same.len()
    }

    pub fn like_that(&self) -> impl Iterator<Item = String> + '_ {
        self.same.iter().map(|[is, _]| is.to_string())
    }

    /// What it leaves as it was, though it sounds as if it wouldn't.
    pub fn says_whats_left(&self) -> Option<String> {
        self.stays
            .then(|| format!("The tempo stays moved. To give it back: {BACK}."))
    }

    /// What's worth knowing about it, each as a sentence.
    pub fn says(&self, call: &Call, acts: &[Act], asked: &Asked) -> Vec<String> {
        let mut says = self.says.clone();
        says.extend(still_to_come(call, acts, asked));
        says.extend(self.says_whats_left());
        says.extend(self.same.iter().map(|[_, was]| format!("{was}.")));
        says
    }
}

/// The ramps that move the tempo again after this gives it back, such as one that waits for Play.
fn still_to_come(call: &Call, acts: &[Act], asked: &Asked) -> Vec<String> {
    let ramps = |acts: &[Act]| acts.iter().any(|act| matches!(act, Act::RampTempo { .. }));
    if !acts.contains(&Act::GiveTempoBack) || ramps(acts) {
        return vec![];
    }
    // Nothing if it's done already.
    let lands = asked.waiting.as_ref().and_then(|waiting| waiting.lands);
    let mut waiting = call.dawai.stage().waiting();
    waiting.retain(|one| one.number != asked.number && ramps(&one.acts));
    // At the same moment the last one asked for counts, and that's this.
    waiting.retain(|one| match (lands, one.lands) {
        (Some(this), Some(its)) => its.running > this.running,
        _ => true,
    });
    let all = waiting.iter().map(|one| match one.who == *call.by {
        true => format!(
            "Your ramp on the tempo (#{0}) still comes after that. To take it back: {{\"cancel\": {0}}}.",
            one.number
        ),
        false => format!(
            "{}'s ramp on the tempo (#{}) still comes after that.",
            call.name_of(&one.who),
            one.number
        ),
    });
    all.collect()
}

/// What an agent is told of a cue of its own, if someone took hold of the tempo that it was moving or going to move.
pub fn told(call: &Call, number: u64, what: &Told) -> Option<String> {
    match what {
        Told::TempoTaken { by } => Some(format!(
            "#{number} won't do anything to the tempo: {} took hold of it while that waited. If you still want it, ask them first.",
            call.name_of(by)
        )),
        Told::TempoRampTaken { by, here, there } => Some(format!(
            "Your ramp on the tempo (#{number}) has ended at {}, on its way to {}: {} took hold of it. Leave it to them, unless they ask.",
            written(*here),
            written(*there),
            call.name_of(by)
        )),
        _ => None,
    }
}
