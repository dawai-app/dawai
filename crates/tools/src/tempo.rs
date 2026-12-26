//! The tempo that someone moved while the song plays, in words. It's beside the song, so it's no setting of anything in it, but an
//! agent names it `song.tempo` all the same. `cue::tempo` is what moves it.
use crate::places::plain;
use song::{Kind, Who};
use stage::{Act, Stage, TempoBy};
use time::Ticks;

/// What an agent sends to give the song its own tempos again.
pub(crate) const BACK: &str = r#"{"back": "song.tempo"}"#;

/// What an agent calls it.
pub(crate) const NAME: &str = "song.tempo";

/// `-20 bpm`: how far a macro moves it when it's all the way up.
pub(crate) fn adds(bpm: f64) -> String {
    format!("{bpm:+} bpm")
}

/// One decimal says enough of a tempo on its way.
pub(crate) fn written(bpm: f64) -> String {
    ((bpm * 10.0).round() / 10.0).to_string()
}

/// Whether a ramp is taking it somewhere now, and which cue's that is.
pub(crate) fn on_a_ramp(stage: &Stage) -> Option<Option<u64>> {
    match stage.tempo_taken()?.by {
        TempoBy::Ramp { cue, to, .. } if stage.now().running < to.0 => Some(cue),
        _ => None,
    }
}

/// `The tempo is moved: 110 now, a ramp by Juniper is taking it to 96, since bar 21. The song's own is 126.` Nothing while it's
/// the song's.
pub(crate) fn moved(stage: &Stage, name_of: &dyn Fn(&Who) -> String) -> Option<String> {
    let taken = stage.tempo_taken()?;
    let (is, who) = (written(stage.tempo()), name_of(&taken.who));
    let how = match taken.by {
        TempoBy::Ramp { to, .. } if on_a_ramp(stage).is_some() => {
            let bar = stage.time_map().bar_beat(taken.told_at).bar;
            let to = written(to.1);
            format!("{is} now, a ramp by {who} is taking it to {to}, since bar {bar}")
        }
        TempoBy::Ramp { .. } => match who.ends_with(" (you)") {
            true => format!("left at {is} by your ramp"),
            false => format!("left at {is} by {who}'s ramp"),
        },
        TempoBy::Hand { on: true, .. } => format!("{is} now, {who} has a hand on it"),
        // It can still be gliding there.
        TempoBy::Hand { to, .. } => format!("left at {} by {who}, by hand", written(to)),
        TempoBy::Macro { node, .. } => {
            let name = stage.sound().name(node).unwrap_or("a macro");
            format!("{is} now, by {name}, which was turned by {who}")
        }
    };
    let own = written(stage.time_map().bpm(stage.now().song));
    Some(format!(
        "The tempo is moved: {how}. The song's own is {own}."
    ))
}

/// Why nobody hears a change to a tempo in the song, if it's one. If the tempo is about to be given back, it's heard soon enough.
pub(crate) fn unheard(
    stage: &Stage,
    number: u64,
    me: &Who,
    name_of: &dyn Fn(&Who) -> String,
) -> Option<String> {
    let taken = stage.tempo_taken()?;
    let facts = &stage.song().change(number)?.facts;
    let waiting = stage.waiting();
    let given_back = waiting
        .iter()
        .any(|one| one.acts.contains(&Act::GiveTempoBack));
    if given_back || !facts.iter().any(|fact| fact.id().kind() == Kind::Tempo) {
        return None;
    }
    let who = name_of(&taken.who);
    if let TempoBy::Hand { on: true, .. } = taken.by {
        return Some(format!(
            "{who} has a hand on the tempo, so this isn't heard now"
        ));
    }
    // What someone else moved isn't for an agent to take from them.
    let then = match taken.who == *me {
        true => ": ",
        false => ". If they agree: ",
    };
    Some(format!(
        "The tempo was moved by {who}, so this isn't heard until it's given back{then}cue {BACK}"
    ))
}

/// Whether anyone had it on these running ticks.
pub(crate) fn was_moved(stage: &Stage, (from, until): (Ticks, Ticks)) -> bool {
    let mut all = stage.tempo_was_set();
    all.any(|one| one.from < until && one.until.is_none_or(|over| over > from))
}

/// Whether this means the tempo, and nothing in the song has that name.
pub(crate) fn is_called(name: &str, names: &crate::names::Names) -> bool {
    match plain(name).as_str() {
        NAME => true,
        "tempo" => {
            let kinds = [Kind::Track, Kind::Node, Kind::Player];
            names.find_one_of(name, &kinds).is_err()
        }
        _ => false,
    }
}
