//! `solo` and `unsolo`: how they're read, and what's said about who's soloed, here and in `look`.
use super::{Action, does};
use crate::about::{plain_spaces, shortened, shown_name};
use crate::hear::silence::is_muted;
use crate::names::Names;
use crate::performed::{MOST_NAMES, together};
use crate::places::plain;
use crate::undo::whose;
use crate::{Call, Refusal};
use song::{Id, Kind, Records, Who};
use stage::{Act, Asked};
use std::collections::BTreeMap;

pub(super) fn solo(name: &str, records: &Records, names: &Names) -> Result<Action, Refusal> {
    let track = track_for("solo", name, records, names)?;
    let title = format!("solo {}", names.name(track));
    does(vec![Act::Solo { track }], title)
}

pub(super) fn unsolo(name: &str, records: &Records, names: &Names) -> Result<Action, Refusal> {
    let track = track_for("unsolo", name, records, names)?;
    let title = format!("unsolo {}", names.name(track));
    does(vec![Act::Unsolo { track: Some(track) }], title)
}

pub(super) fn unsolo_all() -> Result<Action, Refusal> {
    let title = "unsolo every track".into();
    does(vec![Act::Unsolo { track: None }], title)
}

/// For something that isn't a name.
pub(super) fn takes(word: &str) -> Refusal {
    match word {
        "solo" => Refusal::new("`solo` takes a track", r#"Use {"solo": "bass"}"#),
        _ => Refusal::new(
            "`unsolo` takes a track or true",
            r#"Use {"unsolo": "bass"} or {"unsolo": true}"#,
        ),
    }
}

/// Master too: the stage says why it can't be soloed.
fn track_for(word: &str, name: &str, records: &Records, names: &Names) -> Result<Id, Refusal> {
    let thing = names.find_one_of(name, &[Kind::Track])?;
    let id = thing.id;
    match id.kind() {
        Kind::Track if thing.part.is_none() => Ok(id),
        Kind::Clip if thing.part.is_none() => {
            let track = records.get(id).and_then(|clip| clip.owner());
            let track = track.map_or("bass".into(), |track| plain(&shown_name(records, track)));
            Err(Refusal::new(
                format!(
                    "{} is a clip, and only tracks can be soloed",
                    names.name(id)
                ),
                format!("Use {{\"{word}\": {}}}", serde_json::json!(track)),
            ))
        }
        _ => Err(takes(word)),
    }
}

/// `Bass by Juniper (you), and Drums by Robin`, or a few and how many more there are.
pub(crate) fn listed(
    soloed: &[(Id, Who)],
    track: impl Fn(Id) -> String,
    by: impl Fn(&Who) -> String,
) -> String {
    let each = soloed.iter();
    let each: Vec<String> = each
        .map(|(id, who)| format!("{} by {}", track(*id), by(who)))
        .collect();
    match &each[..] {
        many if many.len() > MOST_NAMES => together(many),
        [first @ .., last] if !first.is_empty() => format!("{}, and {last}", first.join(", ")),
        _ => each.concat(),
    }
}

/// If there are too many to name them all, a person's come first, to be left on, and then the reader's own, to take off.
pub(crate) fn in_order(mut soloed: Vec<(Id, Who)>, me: &Who) -> Vec<(Id, Who)> {
    if soloed.len() > MOST_NAMES {
        soloed.sort_by_key(|(_, who)| (!who.is_person(), who != me));
    }
    soloed
}

/// What's heard while this many tracks are soloed.
pub(crate) fn only(tracks: usize) -> &'static str {
    match tracks {
        1 => "Only it is heard, with what it sends to and what's sent to it.",
        _ => "Only they are heard, with what they send to and what's sent to them.",
    }
}

/// The most characters of a muted track's name, so that `look` has room for the sentence.
const LONGEST_NAME: usize = 40;

/// Which soloed tracks are muted all the same, as one sentence.
pub(crate) fn muted(names: &Names, soloed: &[(Id, Who)]) -> Option<String> {
    let each = soloed.iter().filter(|(track, _)| is_muted(names, *track));
    let each: Vec<String> = each
        .map(|(track, _)| shortened(&plain_spaces(&names.name(*track)), LONGEST_NAME))
        .collect();
    match &each[..] {
        [] => None,
        [one] => Some(format!("{one} is muted, so solo doesn't make it heard.")),
        many => Some(format!(
            "{} are muted, so solo doesn't make them heard.",
            together(many)
        )),
    }
}

/// The solos of others that a cue ends, a sentence for each of the first few, and a count of the rest.
fn ends(call: &Call, names: &Names, mut ended: Vec<(Id, Who)>) -> Vec<String> {
    ended.retain(|(_, who)| who != call.by);
    ended.sort_by_key(|(_, who)| !who.is_person());
    let each = ended.iter().take(MOST_NAMES);
    let mut says: Vec<String> = each
        .map(|(track, who)| {
            let whose = whose(call, who);
            format!("{whose} solo of {} ends with it.", names.name(*track))
        })
        .collect();
    match ended.len().saturating_sub(MOST_NAMES) {
        0 => {}
        1 => says.push("1 more solo of others ends with it.".into()),
        more => says.push(format!("{more} more solos of others end with it.")),
    }
    says
}

/// Who was soloed before a cue.
pub struct Before(Vec<(Id, Who)>);

impl Before {
    pub fn new(call: &Call) -> Before {
        Before(call.dawai.stage().soloed())
    }

    /// Who's soloed once it has landed, and whose solos it ends. Nothing if it has no `solo` or `unsolo`. What waits to
    /// land before it, or with it, counts.
    pub fn says(&self, call: &Call, acts: &[Act], asked: &Asked) -> Vec<String> {
        let waits = asked.waiting.is_some();
        let mut after: BTreeMap<Id, Who> = self.0.iter().cloned().collect();
        if let Some(lands) = asked.waiting.as_ref().and_then(|own| own.lands) {
            let mut first = call.dawai.stage().waiting();
            first.retain(|one| {
                let is_first = |at: stage::Place| at.running <= lands.running;
                one.number != asked.number && one.lands.is_some_and(is_first)
            });
            first.sort_by_key(|one| (one.lands.map(|at| at.running), one.number));
            for one in first {
                for act in &one.acts {
                    apply(&mut after, act, &one.who);
                }
            }
        }
        let mut ended: Vec<(Id, Who)> = vec![];
        let mut any = false;
        for act in acts {
            if matches!(act, Act::Solo { .. } | Act::Unsolo { .. }) {
                any = true;
                ended.extend(apply(&mut after, act, call.by));
            }
        }
        if !any {
            return vec![];
        }
        let names = Names::and_heard(call.dawai.stage());
        let after = in_order(after.into_iter().collect(), call.by);
        let mut says = ends(call, &names, ended);
        if after.is_empty() {
            says.push(match waits {
                true => "Nothing will be soloed then.".into(),
                false => "Nothing is soloed now, so every track is heard.".into(),
            });
            return says;
        }
        let when = if waits {
            "Soloed once it lands"
        } else {
            "Soloed now"
        };
        let list = listed(&after, |id| names.name(id), |who| call.name_of(who));
        says.push(format!("{when}: {list}. {}", only(after.len())));
        says.extend(muted(&names, &after));
        says
    }
}

/// What an act does to who's soloed. Returns the solos it ends.
fn apply(soloed: &mut BTreeMap<Id, Who>, act: &Act, by: &Who) -> Vec<(Id, Who)> {
    match act {
        Act::Solo { track } => {
            soloed.entry(*track).or_insert_with(|| by.clone());
            vec![]
        }
        Act::Unsolo { track: Some(track) } => {
            let ended = soloed.remove(track);
            ended.map(|who| (*track, who)).into_iter().collect()
        }
        Act::Unsolo { track: None } => std::mem::take(soloed).into_iter().collect(),
        _ => vec![],
    }
}
