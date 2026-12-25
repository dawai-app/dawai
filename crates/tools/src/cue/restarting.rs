//! What `cue` does with a node that failed: `restart`. How it's read, and how it's said to have gone.
use super::{Action, Does, does};
use crate::names::Names;
use crate::places::{Bars, plain};
use crate::{Call, Failed, GoesOn, Refusal, Tried};
use serde_json::json;
use song::{Id, Kind, Records};
use stage::{Act, Stage};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long a reply waits to say how it went.
const WAITS: Duration = Duration::from_secs(1);
/// How often it looks whether somebody is still there for it.
const LOOKS: Duration = Duration::from_millis(100);

const NEXT_REPLY: &str = "It isn't known yet whether that runs. A later reply says it.";

/// The nodes that a restart of this one starts: itself, or what has failed on it if it's a track.
fn meant(failed: &[Failed], node: Id, records: &Records) -> Vec<Id> {
    let is_on = |one: Id| node.kind() == Kind::Track && records.track_of(one) == Some(node);
    let all = failed.iter().map(|failed| failed.node);
    all.filter(|one| *one == node || is_on(*one)).collect()
}

pub fn restart(
    name: &str,
    failed: &[Failed],
    records: &Records,
    names: &Names,
) -> Result<Action, Refusal> {
    let thing = names.find_one_of(name, &[Kind::Track, Kind::Node])?;
    let (id, called) = (thing.id, names.name(thing.id));
    let is_track = id.kind() == Kind::Track;
    if thing.part.is_some() || !is_track && id.kind() != Kind::Node {
        return Err(Refusal::new(
            "`restart` takes a node that has failed, or a track",
            r#"Use {"restart": "bass/phaser"}"#,
        ));
    }
    if meant(failed, id, records).is_empty() {
        let wrong = match is_track {
            true => format!("Nothing on {called} has failed, so there's nothing to start again"),
            false => format!("{called} hasn't failed, so there's nothing to start again"),
        };
        let fix = "Leave it as it is. `look` says which nodes have failed";
        return Err(Refusal::new(wrong, fix));
    }
    let title = match is_track {
        true => format!("start what failed on {called} again"),
        false => format!("start {called} again"),
    };
    does(vec![Act::Restart { node: id }], title)
}

/// How `look` says to do it.
pub fn how(name: &str) -> String {
    format!(
        "To try one again: {{\"restart\": {}}} in cue.",
        json!(plain(name))
    )
}

/// What a call starts again.
pub struct Before {
    /// How many restarts there are in it.
    count: usize,
    /// Every node that it's about, by its name.
    names: Vec<String>,
}

impl Before {
    pub fn new(does: &[Does], failed: &[Failed], names: &Names) -> Before {
        let acts = does.iter().flat_map(|one| &one.acts);
        let nodes = acts.filter_map(|act| match act {
            Act::Restart { node } => Some(*node),
            _ => None,
        });
        let nodes: Vec<Id> = nodes.collect();
        let mut all: Vec<String> = vec![];
        for node in &nodes {
            for one in meant(failed, *node, names.records_with(*node)) {
                let name = names.name(one);
                if !all.contains(&name) {
                    all.push(name);
                }
            }
        }
        Before {
            count: nodes.len(),
            names: all,
        }
    }

    pub fn is_none(&self) -> bool {
        self.count == 0
    }

    /// While nothing plays there's nothing to do.
    pub fn with_play(&self) -> String {
        let get = if self.names.len() == 1 { "gets" } else { "get" };
        let all = crate::about::few(&self.names);
        format!("{all} {get} another try with the next play.")
    }

    /// Waits for how it goes, for a cue that has just landed.
    pub fn waits(&self, call: &mut Call, number: u64) -> Waits {
        let told = call.dawai.waits_for_try(number);
        let stage = call.dawai.stage();
        let names = Names::and_heard(stage);
        let known = [Kind::Node, Kind::Track].into_iter();
        // The song's own names come last, so they count.
        let known = known.flat_map(|kind| stage.sound().of(kind).chain(names.records.of(kind)));
        Waits {
            told,
            count: self.count,
            names: known.map(|(id, _)| (id, names.name(id))).collect(),
        }
    }
}

/// A reply that isn't whole yet. It has all it needs, because the song isn't there any more by then.
pub struct Waits {
    told: Option<Receiver<Tried>>,
    count: usize,
    names: Vec<(Id, String)>,
}

impl Waits {
    /// The rest of the reply, once it's known, and after a second at the latest.
    pub fn ends(self, goes_on: GoesOn) -> Result<String, Refusal> {
        let until = Instant::now() + WAITS;
        let mut went = vec![];
        while let Some(told) = self.told.as_ref().filter(|_| went.len() < self.count) {
            let left = until.saturating_duration_since(Instant::now());
            match told.recv_timeout(left.min(LOOKS)) {
                Ok(tried) => went.push(tried),
                Err(RecvTimeoutError::Timeout) if !left.is_zero() => goes_on()?,
                Err(_) => break,
            }
        }
        Ok(self.says(&went))
    }

    /// What there is to say right now.
    pub fn now(self) -> String {
        let went: Vec<Tried> = self.told.iter().flat_map(Receiver::try_iter).collect();
        self.says(&went)
    }

    fn says(&self, went: &[Tried]) -> String {
        let name = |id: Id| {
            let known = self.names.iter().find(|(one, _)| *one == id);
            known.map_or(id.to_string(), |(_, name)| name.clone())
        };
        let is_alone = self.count == 1;
        let mut says = vec![];
        let mut any = false;
        for tried in went {
            if tried.went.is_empty() {
                // It begins a sentence here.
                let what = nothing_to_do(tried.node, &name(tried.node));
                says.push(what.replacen("what had", "What had", 1));
            }
            for (node, why) in &tried.went {
                let name = name(*node);
                let once_more = tried.once_more.contains(node);
                any |= why.is_some() && !once_more;
                says.push(match why {
                    None if is_alone && *node == tried.node => {
                        "It runs, and hasn't failed again so far.".into()
                    }
                    None => format!("{name} runs, and hasn't failed again so far."),
                    Some(why) if is_alone && *node == tried.node => {
                        format!("It failed again at once: {}.", why.says())
                    }
                    Some(why) => format!("{name} failed again at once: {}.", why.says()),
                });
                if once_more {
                    says.push(ONCE_MORE.into());
                }
            }
        }
        if any {
            let off = if is_alone && went.iter().all(|one| one.went.len() == 1) {
                "It's"
            } else {
                "What failed is"
            };
            says.push(format!("{off} switched off. {DONT}"));
        }
        if went.len() < self.count {
            says.push(NEXT_REPLY.into());
        }
        says.join(" ")
    }
}

/// A restart found nothing that was off. A track itself never fails, only what's on it.
fn nothing_to_do(asked: Id, name: &str) -> String {
    match asked.kind() {
        Kind::Track => format!("what had failed on {name} was running again already."),
        _ => format!("{name} was running again already."),
    }
}

/// For whoever has read that something failed again.
const DONT: &str = "Don't start it again as it is: change its settings, or swap it for another.";

/// Whoever did that may be somebody else, so it has no number.
const ONCE_MORE: &str = "It was started once more after that: `look` says how it is now.";

/// What an agent is told of an earlier restart, a line for each node.
pub fn told(stage: &Stage, tried: &Tried) -> Vec<String> {
    let names = Names::and_heard(stage);
    let number = tried.number;
    if tried.went.is_empty() {
        let what = nothing_to_do(tried.node, &names.name(tried.node));
        return vec![format!("#{number} did nothing: {what}")];
    }
    let at = names.bars().place(tried.at);
    let each = tried.went.iter().map(|(node, why)| {
        let name = names.name(*node);
        let how = match why {
            None => "it runs.".into(),
            Some(why) if tried.once_more.contains(node) => {
                format!("failed again: {}. {ONCE_MORE}", why.says())
            }
            Some(why) => format!("failed again: {}. It's switched off. {DONT}", why.says()),
        };
        let and = if why.is_none() { ", and " } else { " and " };
        format!("#{number}: {name} was started again at {at}{and}{how}")
    });
    each.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WhyFailed;

    #[test]
    fn it_never_says_that_something_runs_before_it_is_known() {
        let node = Id::new(Kind::Node, 1);
        let waits = |told| Waits {
            told,
            count: 1,
            names: vec![(node, "Bass/Phaser".into())],
        };
        assert_eq!(waits(None).ends(&|| Ok(())).unwrap(), NEXT_REPLY);
        let (tell, told) = std::sync::mpsc::channel();
        let tried = |why| Tried {
            number: 31,
            node,
            at: time::Ticks(0),
            went: vec![(node, why)],
            once_more: vec![],
        };
        tell.send(tried(Some(WhyFailed::Stopped))).unwrap();
        let says = waits(Some(told)).ends(&|| Ok(())).unwrap();
        let failed = "It failed again at once: its code stopped with a mistake. It's switched off. Don't start it again as it is";
        assert!(says.starts_with(failed), "{says}");
        // Nobody says anything.
        let (_tell, told) = std::sync::mpsc::channel();
        let began = Instant::now();
        assert_eq!(waits(Some(told)).ends(&|| Ok(())).unwrap(), NEXT_REPLY);
        assert!(began.elapsed() >= WAITS);
    }
}
