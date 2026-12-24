//! `solo` and `unsolo`: how they're read, and what's said about who's soloed, here and in `look`.
use super::{Action, does};
use crate::about::{plain_spaces, shown_name};
use crate::hear::silence::is_muted;
use crate::names::Names;
use crate::places::plain;
use crate::undo::whose;
use crate::{Call, Refusal};
use song::{Id, Kind, Records, Who};
use stage::Act;
use std::collections::BTreeMap;

pub fn solo(name: &str, records: &Records, names: &Names) -> Result<Action, Refusal> {
    let track = track_for("solo", name, records, names)?;
    let title = format!("solo {}", names.name(track));
    does(vec![Act::Solo { track }], title)
}

pub fn unsolo(name: &str, records: &Records, names: &Names) -> Result<Action, Refusal> {
    let track = track_for("unsolo", name, records, names)?;
    let title = format!("unsolo {}", names.name(track));
    does(vec![Act::Unsolo { track: Some(track) }], title)
}

pub fn unsolo_all() -> Result<Action, Refusal> {
    let title = "unsolo every track".into();
    does(vec![Act::Unsolo { track: None }], title)
}

/// For something that isn't a name.
pub fn takes(word: &str) -> Refusal {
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

/// `Bass by Juniper (you), and Drums by Robin`.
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
        [first @ .., last] if !first.is_empty() => format!("{}, and {last}", first.join(", ")),
        _ => each.concat(),
    }
}

/// What's heard while this many tracks are soloed.
pub(crate) fn only(tracks: usize) -> &'static str {
    match tracks {
        1 => "Only it is heard, with what it sends to and what's sent to it.",
        _ => "Only they are heard, with what they send to and what's sent to them.",
    }
}

/// A sentence for each soloed track that's muted all the same.
pub(crate) fn muted(names: &Names, soloed: &[(Id, Who)]) -> Vec<String> {
    let each = soloed.iter().filter(|(track, _)| is_muted(names, *track));
    each.map(|(track, _)| {
        let name = plain_spaces(&names.name(*track));
        format!("{name} is muted, so solo doesn't make it heard.")
    })
    .collect()
}

/// Who was soloed before a cue.
pub struct Before(Vec<(Id, Who)>);

impl Before {
    pub fn new(call: &Call) -> Before {
        Before(call.dawai.stage().soloed())
    }

    /// Who's soloed once it has landed, and whose solos it ends. Nothing if it has no `solo` or `unsolo`. What others have
    /// waiting isn't counted.
    pub fn says(&self, call: &Call, acts: &[Act], waits: bool) -> Vec<String> {
        let mut after: BTreeMap<Id, Who> = self.0.iter().cloned().collect();
        let mut ended: Vec<(Id, Who)> = vec![];
        let mut any = false;
        for act in acts {
            match act {
                Act::Solo { track } => {
                    after.entry(*track).or_insert_with(|| call.by.clone());
                }
                Act::Unsolo { track: Some(track) } => {
                    ended.extend(after.remove(track).map(|who| (*track, who)));
                }
                Act::Unsolo { track: None } => ended.extend(std::mem::take(&mut after)),
                _ => continue,
            }
            any = true;
        }
        if !any {
            return vec![];
        }
        let records = call.dawai.stage().song().records();
        let names = Names::new(records);
        let after: Vec<(Id, Who)> = after.into_iter().collect();
        let mut says: Vec<String> = ended
            .iter()
            .filter(|(_, who)| who != call.by)
            .map(|(track, who)| {
                let whose = whose(call, who);
                format!("{whose} solo of {} ends with it.", names.name(*track))
            })
            .collect();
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
