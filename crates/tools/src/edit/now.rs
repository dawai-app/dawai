//! What a reply says of a whole edit: each track whose nodes or cables changed, as `look` shows its sound, and what's worth
//! knowing that nobody would see from that. Only what's so because of this edit.
use super::add::{Role, role};
use super::ends::is_control;
use super::members;
use super::send::{is_loud, sent_to};
use crate::about::{entries, in_order, info, inside, listed, track_of};
use crate::feeds_back;
use crate::look::outline::{connections, knob, unused};
use crate::look::values::Reading;
use crate::places::plain;
use song::{Fact, Hold, Id, Kind, NodeInfo, Outcome, Step, Value};
use std::collections::{BTreeSet, HashSet};

/// The most tracks a reply shows.
const MOST_TRACKS: usize = 5;

/// What the song was like, for telling what's new.
pub struct Before {
    /// Tracks and macros that something on them is taken from, or taken away from.
    touched: BTreeSet<Id>,
    has_sound: HashSet<Id>,
    fed: HashSet<Id>,
    unused: HashSet<Id>,
    /// What these steps may switch on again.
    off: HashSet<Id>,
    /// Tracks whose name a section had too, so what's said of that is said once.
    shared: HashSet<Id>,
}

/// The nodes on these tracks, in the order of their ids.
fn nodes_on<'a>(reading: &'a Reading, tracks: &[Id]) -> Vec<(Id, &'a NodeInfo)> {
    let nodes = reading.song.of(Kind::Node).map(|(id, _)| id);
    let nodes =
        nodes.filter(|id| track_of(reading.song, *id).is_some_and(|on| tracks.contains(&on)));
    nodes
        .filter_map(|id| Some((id, info(reading.song, id)?)))
        .collect()
}

impl Before {
    /// It only looks at the tracks that [`lines`] can ask about, because the song waits meanwhile.
    pub fn new(reading: &Reading, steps: &[Step]) -> Before {
        let touched = touched(reading, steps);
        let named = named_in(reading, steps).into_iter();
        let mut tracks: Vec<Id> = named.chain(touched.iter().copied()).collect();
        tracks.retain(|id| id.kind() == Kind::Track);
        tracks.sort();
        tracks.dedup();
        let with_sound = tracks.iter().filter(|id| reading.has_sound(**id));
        let shared = reading.names.shared().into_iter();
        Before {
            shared: shared.map(|(track, _)| track).collect(),
            has_sound: with_sound.copied().collect(),
            fed: fed(reading, &tracks),
            unused: tracks.iter().flat_map(|id| unused(reading, *id)).collect(),
            touched,
            off: switched(steps)
                .flat_map(|id| match id.kind() {
                    Kind::Rack => members(reading.song, id),
                    _ => vec![id],
                })
                .filter(|id| !song::is_on(reading.song, *id))
                .collect(),
        }
    }
}

/// What these steps switch on or off.
fn switched(steps: &[Step]) -> impl Iterator<Item = Id> {
    steps.iter().filter_map(|step| match step {
        Step::Set { id, field, .. } if field == "on" => Some(*id),
        _ => None,
    })
}

/// The nodes that sound from these tracks, or from anything on them, comes into. Whatever sound goes into on a track comes
/// from that track, or from its own first node.
fn fed(reading: &Reading, tracks: &[Id]) -> HashSet<Id> {
    let nodes = nodes_on(reading, tracks).into_iter();
    let nodes = nodes.filter(|(_, info)| info.gives_sound).map(|(id, _)| id);
    let from = nodes.chain(tracks.iter().copied());
    from.flat_map(|id| reading.next(id)).collect()
}

/// The track or macro that something is, or is on.
fn on(reading: &Reading, id: Id) -> Option<Id> {
    match track_of(reading.song, id) {
        None if id.kind() == Kind::Node => reading.song.get(id).map(|_| id),
        track => track,
    }
}

/// Where everything is that a new thing in these steps is put in or joined to, as far as it's in this song.
fn named_in(reading: &Reading, steps: &[Step]) -> BTreeSet<Id> {
    let mut all = BTreeSet::new();
    let mut names = |value: &Value| all.extend(value.id().and_then(|id| on(reading, id)));
    for step in steps {
        match step {
            Step::Make { fields, .. } => fields.iter().for_each(|(_, value)| names(value)),
            Step::Set { to, .. } => to.iter().for_each(&mut names),
            Step::Remove(_) => {}
        }
    }
    all
}

/// The tracks and macros whose nodes or cables these steps change, as far as they're in this song.
fn touched(reading: &Reading, steps: &[Step]) -> BTreeSet<Id> {
    let song = reading.song;
    let on = |id: Id| on(reading, id);
    let mut all = BTreeSet::new();
    for step in steps {
        let (Step::Make { id, .. } | Step::Set { id, .. } | Step::Remove(id)) = step;
        match id.kind() {
            Kind::Node if !matches!(step, Step::Set { .. }) => all.extend(on(*id)),
            Kind::Cable => {
                let end = |field| song.value(*id, field).and_then(|end| end.id());
                all.extend(end("from").and_then(on));
                // A track that's only sent to looks the same as before.
                let to = end("to").filter(|to| to.kind() == Kind::Node);
                all.extend(to.and_then(on));
            }
            _ => {}
        }
    }
    all
}

pub fn lines(reading: &Reading, before: &Before, steps: &[Step], outcome: &Outcome) -> Vec<String> {
    let song = reading.song;
    let mut touched = touched(reading, steps);
    touched.extend(&before.touched);
    touched.retain(|id| song.get(*id).is_some());
    let (tracks, macros): (Vec<Id>, Vec<Id>) =
        touched.iter().partition(|id| id.kind() == Kind::Track);

    let mut lines = vec![];
    let shown: Vec<(Id, Vec<String>)> = tracks
        .iter()
        .map(|id| (*id, connections(reading, *id)))
        .filter(|(_, lines)| !lines.is_empty())
        .collect();
    for (track, connections) in shown.iter().take(MOST_TRACKS) {
        lines.push(format!("{} now:", reading.names.with_id(*track)));
        lines.extend(connections.iter().map(|line| format!("  {line}")));
    }
    if shown.len() > MOST_TRACKS {
        let more = crate::about::counted(shown.len() - MOST_TRACKS, "more track");
        lines.push(format!("and {more}: `look` shows them"));
    }
    if !macros.is_empty() {
        let macros: Vec<String> = macros.iter().map(|id| knob(reading, *id)).collect();
        lines.push(format!("Macros: {}", macros.join(", ")));
    }
    lines.extend(worth_knowing(reading, before, &tracks, outcome));
    let shared = reading.names.shared().into_iter();
    for (_, sections) in shared.filter(|(track, _)| !before.shared.contains(track)) {
        lines.push(reading.names.too(&sections));
    }
    // Those on a track are in there. That a new one moves nothing yet is in its own line.
    let is_macro = |id: &&Id| {
        song.get(**id)
            .is_some_and(|one| one.owner() == Some(Id::SONG))
    };
    for id in outcome.move_nothing.iter().filter(is_macro) {
        lines.push(format!("{} moves nothing now", reading.names.name(*id)));
    }
    lines
}

/// The same for an undo, from what it did. Nothing if it only changed values, notes or clips.
pub fn after_undoing(reading: &Reading, facts: &[Fact]) -> Option<Vec<String>> {
    let joins = |fact: &Fact| match fact.id().kind() {
        Kind::Cable => true,
        Kind::Node => !matches!(fact, Fact::Set { .. }),
        _ => false,
    };
    if !facts.iter().any(joins) {
        return None;
    }
    let mut old = reading.song.clone();
    let back = facts.iter().rev().cloned().map(Fact::reversed);
    old.apply_again(back.collect()).ok()?;
    let steps = facts.iter().map(|fact| match fact.clone() {
        Fact::Made(id, record) => {
            let fields = record.fields();
            Step::make(
                id,
                fields.map(|(field, value)| (field.to_string(), value.clone())),
            )
        }
        Fact::Gone(id, _) => Step::Remove(id),
        Fact::Set { id, field, now, .. } => match now {
            Some(now) => Step::set(id, field.to_string(), now),
            None => Step::clear(id, field.to_string()),
        },
    });
    let steps: Vec<Step> = steps.collect();
    let before = Before::new(&Reading::of(&old), &steps);
    let outcome = Outcome::of(&old, reading.song, facts);
    Some(lines(reading, &before, &steps, &outcome))
}

fn worth_knowing(
    reading: &Reading,
    before: &Before,
    touched: &[Id],
    outcome: &Outcome,
) -> Vec<String> {
    let (song, names) = (reading.song, &reading.names);
    let mut lines = vec![];
    let made = |id: Id| outcome.made.contains(&id);
    let mut nodes = nodes_on(reading, touched);
    nodes.retain(|(id, _)| song.get(*id).is_some_and(|node| node.get("own").is_none()));

    for (id, info) in nodes.iter().filter(|(id, _)| made(*id)) {
        if let Some(setting) = no_recording(reading, *id, info) {
            let name = names.name(*id);
            lines.push(format!(
                "{name} has no sample yet, so it makes no sound. Set its {setting}"
            ));
        }
    }
    for (id, _) in nodes.iter().filter(|(id, _)| made(*id)) {
        if sounds_by_itself(reading, *id) {
            let name = names.name(*id);
            lines.push(format!(
                "{name} plays no notes, so it sounds all the time. In a Notes box it sounds with each note"
            ));
        }
    }
    for track in touched.iter().filter(|id| **id != Id::MAIN) {
        let name = names.name(*track);
        let no_clip = inside(song, *track, Kind::Clip).next().is_none();
        let mut on_it = inside(song, *track, Kind::Node);
        let needs_none = reading.arrives(*track) || on_it.any(|id| sounds_by_itself(reading, id));
        if outcome.silent.contains(track) && reading.waits_for_sound(*track) {
            let to = plain(&name);
            let send = match a_track_to_send(reading, *track) {
                Some(other) => {
                    format!("{{\"connect\": \"{other}\", \"to\": \"{to}\", \"by\": \"-12 dB\"}}")
                }
                None => format!("connect a track to \"{to}\", with \"by\": \"-12 dB\""),
            };
            lines.push(format!(
                "Nothing goes into {name} yet, so it's silent. To send a track there: {send}"
            ));
        } else if made(*track) && no_clip && !needs_none {
            lines.push(format!("{name} has no clip yet, so nothing plays on it"));
        } else if before.has_sound.contains(track) && !reading.has_sound(*track) {
            lines.push(format!("Nothing on {name} makes a sound now"));
        }
    }
    let fed = fed(reading, touched);
    for (id, _) in nodes.iter().filter(|(_, info)| role(info) == Role::Effect) {
        let is_new = made(*id) || before.fed.contains(id);
        if is_new && !fed.contains(id) {
            let name = names.name(*id);
            lines.push(format!("Nothing comes into {name}, so it does nothing"));
        }
    }
    let unused = touched.iter().flat_map(|track| unused(reading, *track));
    for id in unused.filter(|id| made(*id) || !before.unused.contains(id)) {
        let name = names.name(id);
        lines.push(match (is_control(reading, id), made(id)) {
            (true, true) => format!("{name} moves nothing until you connect it"),
            (true, false) => format!("{name} moves nothing now"),
            (false, _) => format!("{name} goes nowhere, so nobody hears it"),
        });
    }
    let new_cables = outcome.made.iter().filter(|id| id.kind() == Kind::Cable);
    let new_cables: Vec<(Id, Id, Option<Value>)> = new_cables
        .filter_map(|id| {
            let end = |field| song.value(*id, field)?.id();
            Some((end("from")?, end("to")?, song.value(*id, "amount")))
        })
        .collect();
    let new: Vec<Id> = outcome.made.iter().copied().collect();
    let new: Vec<Id> = new
        .into_iter()
        .filter(|id| id.kind() == Kind::Cable)
        .collect();
    let on = before.off.iter().filter(|id| song::is_on(song, **id));
    let on: BTreeSet<Id> = on.copied().collect();
    let new: Vec<Id> = new
        .into_iter()
        .chain(on.into_iter().flat_map(|id| feeds_back::into(song, id)))
        .collect();
    lines.extend(feeds_back::now(reading, &new));
    let mut said: Vec<Id> = vec![];
    for (from, _, _) in new_cables.iter().filter(|(.., amount)| amount.is_some()) {
        if said.contains(from) {
            continue;
        }
        said.push(*from);
        lines.extend(at_nothing(reading, *from).or_else(|| heard_too(reading, *from)));
    }
    for (around, _) in &outcome.boxes {
        lines.extend(how_notes_end(reading, *around));
    }
    for (from, to, _) in &new_cables {
        // A new way from a track to its own send.
        let is_send = info(song, *to).is_some_and(|info| info.only_sends_on);
        let still_goes = reading.goes_to(*from).contains(&Id::MAIN);
        if is_send && made(*to) && still_goes && is_loud(reading, *to) {
            let (name, main) = (names.name(*from), names.name(Id::MAIN));
            let there = sent_to(reading, *from, *to);
            lines.push(format!(
                "{name} still goes to {main} as well. If {there} is a group, {{\"disconnect\": \"{}\", \"from\": \
                 \"{main}\"}} takes it off {main}",
                plain(&name)
            ));
        }
    }
    for track in &outcome.go_nowhere {
        let name = names.name(*track);
        lines.push(format!(
            "{name} goes nowhere now, so nobody hears it. {{\"connect\": \"{}\", \"to\": \"{}\"}} puts it back",
            plain(&name),
            names.name(Id::MAIN)
        ));
    }
    // One that was swapped for another without a trigger follows nothing.
    let has_one =
        |id: &&Id| info(reading.song, **id).is_some_and(|info| info.inputs.contains(&"trigger"));
    for node in outcome.lost_trigger.iter().filter(has_one) {
        let name = names.name(*node);
        lines.push(format!(
            "{name} has no trigger now, so it follows its own sound"
        ));
    }
    for one in &outcome.hears_all {
        let [name, on] = [one.node, one.track].map(|id| names.name(id));
        let heard = listed(&one.heard);
        lines.push(format!(
            "{name} was triggered by {heard} only. That's gone, so all of {on}'s new sound triggers it now"
        ));
    }
    lines
}

/// The first track with a sound of its own that could be sent to this one, as a step writes its name.
pub fn a_track_to_send(reading: &Reading, to: Id) -> Option<String> {
    let tracks = in_order(reading.song, Kind::Track).into_iter();
    let mut tracks = tracks.filter(|id| *id != to && *id != Id::MAIN);
    let other = tracks.find(|id| reading.has_sound(*id));
    other.map(|id| plain(&reading.names.name(id)))
}

/// A source right on a track that plays no notes, such as noise.
fn sounds_by_itself(reading: &Reading, node: Id) -> bool {
    let holder = reading.song.get(node).and_then(|node| node.owner());
    let on_track = holder.is_some_and(|holder| holder.kind() == Kind::Track);
    on_track
        && info(reading.song, node).is_some_and(|info| {
            role(info) == Role::Source && !info.plays_notes && !info.holds_nodes
        })
}

/// The setting or list of a source that needs a recording and has none.
fn no_recording(reading: &Reading, node: Id, info: &NodeInfo) -> Option<&'static str> {
    let is_empty = |setting: &str| {
        let value = reading.song.value(node, &format!("set.{setting}"));
        value.is_none()
    };
    let mut settings = info.settings.iter();
    let setting = settings.find(|s| s.holds == Hold::Recording && is_empty(s.id));
    let mut lists = info.lists.iter();
    let list = lists.find(|list| {
        let holds = list.values.iter().any(|v| v.holds == Hold::Recording);
        holds && entries(reading.song, node, list.id).is_empty()
    });
    setting
        .map(|setting| setting.id)
        .or(list.map(|list| list.id))
}

/// A macro that's connected and turned all the way down.
fn at_nothing(reading: &Reading, from: Id) -> Option<String> {
    let knob = reading.names.knob(from)?;
    let setting = info(reading.song, from)?.setting(knob)?;
    let value = reading.song.value(from, &format!("set.{knob}"));
    let value = value.or(setting.start.clone())?.number()?;
    (value == 0.0).then(|| {
        format!(
            "{} is at {}, so it moves nothing until it's turned up",
            reading.names.name(from),
            reading.before(from, setting)
        )
    })
}

/// A sound that was joined to the others as every new one is, and now moves a setting as well.
fn heard_too(reading: &Reading, from: Id) -> Option<String> {
    if from.kind() != Kind::Node || is_control(reading, from) {
        return None;
    }
    let to = reading.next(from).first().copied()?;
    let name = reading.names.name(from);
    let end = plain(&reading.names.name(match reading.song.get(to)?.get("own") {
        Some(_) => track_of(reading.song, to)?,
        None => to,
    }));
    let from = plain(&name);
    Some(format!(
        "{name} is also heard by itself. {{\"disconnect\": \"{from}\", \"from\": \"{end}\"}} stops that"
    ))
}

/// How a new box ends its notes, for whoever only asked for what's in it. A kick that's cut short isn't what they meant.
fn how_notes_end(reading: &Reading, around: Id) -> Option<String> {
    let info = info(reading.song, around)?;
    let is = |name| Some(reading.before(around, info.setting(name)?));
    if is("until")? != "Let go" {
        return None;
    }
    let name = reading.names.name(around);
    Some(format!(
        "{name} plays a note until it's let go, then fades over {}. A longer release fades it more slowly. If the \
         sound ends by itself, as a kick does, {{\"set\": {{\"{}.until\": \"The end\"}}}} lets it ring out",
        is("release")?,
        plain(&name)
    ))
}
