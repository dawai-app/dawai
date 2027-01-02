//! Puts another node in a node's place, or another instrument, ready-made sound or saved rack on a track. The song keeps what still fits;
//! here are the words around that, and what an agent could ask that the song would only refuse in its own.
use super::add::{Role, all_that_are, fill, kind_of, ready_sound, role, settings, within};
use super::remove::what_moved_it;
use super::step::{Fields, maybe, needed, only, with_article};
use super::{Found, Making, from_draft, saved};
use crate::about::{capital, few, info, kind_name, listed, track_of};
use crate::find::folders::in_quotes;
use crate::look::values::Reading;
use crate::names::Thing;
use crate::places::{Rows, plain};
use crate::players::{On, on as played_on};
use crate::slow::{self, Waits};
use crate::{Call, Refusal};
use song::{Id, Kind, NodeInfo, Record, Records, Step, Swap, SwapInstrument, Value, Went};
use stage::levels::{self, Fits, Measuring, ToFit};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// How long an agent waits at most until a new sound and the one it replaces are measured.
const MEASURES: Duration = Duration::from_secs(10);

/// What makes the sound of a track: see [`levels::makes_its_sound`].
type Makes = Vec<(Id, Record)>;

/// A swap of a track's instrument that's done to find out how loud the new one has to be, and then once more.
pub(crate) struct Asks {
    was: Makes,
    /// What there is to measure, if there's anything to compare.
    to_fit: Option<ToFit>,
}

pub(crate) struct ToMeasure {
    pub step: usize,
    was: Makes,
    of: ToFit,
}

/// What came of that.
pub(crate) struct Fitted {
    step: usize,
    was: Makes,
    fits: Fits,
}

/// What was measured for this step, the last time.
fn fits(making: &Making) -> Fits {
    let its = making.found.iter().rev().find_map(|one| match one {
        Found::Fits(one) if one.step == making.step => Some(one.fits),
        _ => None,
    });
    its.unwrap_or(Fits::Reckoned)
}

/// Whether this step puts another sound in a track's place that has to be measured first. In a try nothing is: there it's
/// [reckoned](Fits::Reckoned). What's written wrong is left to the step itself.
pub fn asks(making: &Making, fields: &Fields) -> Option<Asks> {
    if making.is_tried || saved::is_given(fields, "saved") {
        return None;
    }
    let named = maybe(fields, "swap").ok()??;
    let Thing { id: track, part } = making.reading().names.find(named).ok()?;
    if part.is_some() || track.kind() != Kind::Track {
        return None;
    }
    let was = levels::makes_its_sound(making.records(), track);
    // If somebody changed that sound meanwhile, it's measured once more.
    let of_this_step = making.found.iter().filter_map(|one| match one {
        Found::Fits(one) if one.step == making.step => Some(one),
        _ => None,
    });
    let before: Vec<&Fitted> = of_this_step.collect();
    let is_known = before.len() > 1 || before.iter().any(|one| one.was == was);
    (!is_known).then_some(Asks { was, to_fit: None })
}

impl Asks {
    /// What to wait for, once the step is done. Nothing if it can stay as it is.
    pub fn measures(self, step: usize) -> Option<ToMeasure> {
        let was = self.was;
        self.to_fit.map(|of| ToMeasure { step, was, of })
    }
}

pub(crate) fn measures(call: &mut Call, found: Vec<Found>, wanted: ToMeasure) -> Waits {
    let ToMeasure { step, was, of } = wanted;
    let until = Instant::now() + MEASURES;
    let measuring = call.dawai.fits(of, until);
    // Nobody tells this one anything, so it isn't measured.
    let measuring = measuring.unwrap_or_else(|| Measuring::new(until).1);
    let found_then = move |fits| Found::Fits(Fitted { step, was, fits });
    slow::measures(found, measuring, found_then)
}

/// The song before another sound comes, if it's to be measured.
struct Compares {
    track: Id,
    old: Records,
    done: usize,
}

/// How loud it begins. While it's asked that's what it's played at.
fn begins(making: &Making, track: Id) -> (Fits, Option<Compares>) {
    let old = making.records();
    let begins = Fits::begins(old, track).filter(|_| making.asks.is_some());
    let Some(begins) = begins else {
        return (fits(making), None);
    };
    let compares = Compares {
        track,
        old: old.clone(),
        done: making.draft.steps().len(),
    };
    (begins, Some(compares))
}

/// Once the new one is there, at what [`begins`] says.
fn compares(making: &mut Making, fits: Fits, its: Option<Compares>) {
    let Some(Compares { track, old, done }) = its else {
        return;
    };
    let steps = making.draft.steps()[done..].to_vec();
    if let Some(asks) = &mut making.asks {
        asks.to_fit = Some(ToFit {
            track,
            old,
            steps,
            begins: fits,
        });
    }
}

/// The sentence for when how loud the old one was is only a guess.
fn may_be_quieter(old: &levels::Old, name: &str) -> String {
    match old.is_a_guess() {
        true => format!(
            ". How much the effects in the old box took away couldn't be measured, so {name} may be quieter than it was"
        ),
        false => String::new(),
    }
}

const SWAP: &str = "Use {\"swap\": \"bass/filter\", \"is\": \"stutter\"}";

pub fn swap(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(
        fields,
        "swap",
        &["swap", "is", "sound", "saved", "name", "set", "inside"],
    )?;
    let id = {
        let reading = draft.reading();
        let Thing { id, part } = reading.names.find(needed(fields, "swap", SWAP)?)?;
        if part.is_some() || ![Kind::Node, Kind::Track].contains(&id.kind()) {
            let name = super::values::name(&reading, Thing { id, part });
            let wrong = format!("{name} isn't a node or a track, so it can't be swapped");
            return Err(Refusal::new(wrong, SWAP));
        }
        id
    };
    let has_sound = saved::is_given(fields, "sound");
    let is_saved = saved::is_given(fields, "saved");
    match id.kind() {
        Kind::Track if is_saved => with_saved(draft, fields, id),
        _ if is_saved => {
            let wrong = "A \"saved\" rack takes the place of a track's whole instrument";
            let fix = "Name the track in \"swap\". To put it behind this, use {\"add\": \"rack\"} with \"after\"";
            Err(Refusal::new(wrong, fix))
        }
        Kind::Track if has_sound => with_sound(draft, fields, id),
        _ if has_sound => {
            let wrong = "A ready-made \"sound\" takes the place of a track's whole instrument";
            let fix = "Name the track in \"swap\", or say \"is\" for one node";
            Err(Refusal::new(wrong, fix))
        }
        Kind::Track => instrument(draft, fields, id),
        _ => node(draft, fields, id),
    }
}

/// `cutoff 400 Hz`: what can be lost, each with the step that takes it away.
pub(super) struct Kept {
    pub(super) id: Id,
    /// A setting, or nothing if the whole thing goes.
    field: Option<String>,
    says: String,
}

impl Kept {
    /// The same, with what it's of, for something in a box.
    pub(super) fn of(self, name: &str) -> Kept {
        let says = format!("{} (on {name})", self.says);
        Kept { says, ..self }
    }
}

/// Everything of a node that another in its place may have no room for.
pub(super) fn all_it_has(reading: &Reading, node: Id) -> Vec<Kept> {
    let song = reading.song;
    let Some(kind) = info(song, node) else {
        return vec![];
    };
    let set = kind.settings.iter().filter_map(|setting| {
        let field = format!("set.{}", setting.id);
        song.value(node, &field)?;
        Some(Kept {
            id: node,
            says: format!("{} {}", setting.id, reading.before(node, setting)),
            field: Some(field),
        })
    });
    let mut all: Vec<Kept> = set.collect();
    let whole = |id, says| Kept {
        id,
        field: None,
        says,
    };
    for id in song.naming_of(node, Kind::Curve) {
        let setting = song.value(id, "setting");
        let setting = setting.as_ref().and_then(Value::text).unwrap_or_default();
        let clip = song.get(id).and_then(Record::owner);
        let place = clip.map_or("the song".into(), |clip| reading.names.name(clip));
        all.push(whole(id, format!("the curve of {setting} in {place}")));
    }
    for id in song.naming_of(node, Kind::Cable) {
        let end = |field| song.value(id, field).and_then(|end| end.id());
        let into = song.value(id, "into");
        let into = into.as_ref().and_then(Value::text).unwrap_or_default();
        let (Some(from), Some(to)) = (end("from"), end("to")) else {
            continue;
        };
        let says = match to == node {
            true if kind.setting(into).is_some() => {
                format!("{}, which moved {into}", reading.names.name(from))
            }
            true => format!("the {into} from {}", reading.names.name(from)),
            false => format!("where it went, {}", reading.names.setting(to, into)),
        };
        all.push(whole(id, says));
    }
    for id in song.naming_of(node, Kind::Player) {
        all.push(whole(id, "a player that moved it".into()));
    }
    for id in song.naming_of(node, Kind::Entry) {
        let list = song.value(id, "list");
        let list = list.as_ref().and_then(Value::text).unwrap_or_default();
        all.push(whole(id, format!("a line of its {list}")));
        let set = song.get(id).into_iter().flat_map(Record::fields);
        for (field, _) in set {
            let field = field.to_string();
            if let Some(name) = field.strip_prefix("set.") {
                all.push(Kept {
                    id,
                    says: format!("{name} in its {list}"),
                    field: Some(field),
                });
            }
        }
    }
    all
}

/// What these steps took away of all that, and nothing put back.
pub(super) fn lost(all: Vec<Kept>, steps: &[Step], after: &Reading) -> Vec<String> {
    let is_gone = |kept: &Kept| {
        steps.iter().any(|step| match (step, &kept.field) {
            (Step::Remove(id), None) => *id == kept.id,
            (Step::Set { id, field, to }, Some(lost)) => {
                *id == kept.id && field == lost && to.is_none()
            }
            _ => false,
        })
    };
    let is_back = |kept: &Kept| match &kept.field {
        Some(field) => after.song.value(kept.id, field).is_some(),
        None => after.song.get(kept.id).is_some(),
    };
    let lost = all
        .into_iter()
        .filter(|kept| is_gone(kept) && !is_back(kept));
    let mut says: Vec<String> = vec![];
    for kept in lost {
        // Lines of a list can lose the same.
        if !says.contains(&kept.says) {
            says.push(kept.says);
        }
    }
    says
}

fn sort(role: Role) -> &'static str {
    match role {
        Role::Source => "a source",
        Role::Effect => "an effect",
        Role::Control => "a control",
    }
}

/// `a Notes box`, `an envelope`
fn a_kind(info: &NodeInfo) -> String {
    match info.holds_nodes {
        true => "a Notes box".into(),
        false => with_article(&plain(&kind_name(info))),
    }
}

/// Whether the new one may stand there. The song asks the same, but this says what to do instead.
fn can_take_its_place(reading: &Reading, id: Id, new: &NodeInfo) -> Result<(), Refusal> {
    let song = reading.song;
    let name = reading.names.name(id);
    let Some(old) = info(song, id) else {
        return Ok(());
    };
    let owner = song.get(id).and_then(Record::owner);
    let track = track_of(song, id).map(|track| plain(&reading.names.name(track)));
    let track = track.unwrap_or_default();
    let is_own = song.get(id).is_some_and(|node| node.get("own").is_some());
    if is_own {
        let wrong = "Every track has its own level, mute, in and out, so they can't be swapped";
        let fix = format!("Set {track}.level or {track}.mute instead");
        return Err(Refusal::new(wrong, fix));
    }
    if owner == Some(Id::SONG) {
        let wrong = format!("{name} is a macro, and nothing else can take its place");
        return Err(Refusal::new(wrong, "Connect the macro to something else"));
    }
    if old.only_sends_on {
        let wrong = format!("{name} only sends sound to another track, so it can't be swapped");
        let fix = "Disconnect that track, and connect another";
        return Err(Refusal::new(wrong, fix));
    }
    if role(new) == Role::Source && track_of(song, id) == Some(Id::MAIN) {
        return Ok(()); // The song refuses it in the same words as anything else that would make sound there.
    }
    if role(old) != role(new) {
        let wrong = format!(
            "{name} is {}, and {} is {}",
            sort(role(old)),
            a_kind(new),
            sort(role(new))
        );
        let fix = format!(
            "Use one of the same sort: {}",
            all_that_are(song, role(old))
        );
        return Err(Refusal::new(wrong, fix));
    }
    if old.holds_nodes != new.holds_nodes {
        let is = if old.holds_nodes { "is" } else { "isn't" };
        let wrong = format!(
            "{name} {is} a Notes box, so {} can't take its place",
            a_kind(new)
        );
        let fix = format!(
            "Swap the track's whole instrument: {{\"swap\": \"{track}\", \"is\": \"{}\"}}",
            new.id
        );
        return Err(Refusal::new(wrong, fix));
    }
    let in_a_box = owner.is_some_and(|owner| owner.kind() == Kind::Node);
    if in_a_box && new.runs_once {
        let what = capital(&a_kind(new));
        let wrong = format!("{what} works on the whole sound, so it can't go in a Notes box");
        let fix = format!("Remove {name}, and add the new one to \"{track}\"");
        return Err(Refusal::new(wrong, fix));
    }
    if !in_a_box && new.plays_notes && role(new) == Role::Control {
        let what = capital(&a_kind(new));
        let wrong = format!("{what} follows the notes of a Notes box, so it goes in one");
        let fix = format!("Remove {name}, and add the new one to a Notes box");
        return Err(Refusal::new(wrong, fix));
    }
    Ok(())
}

/// `Filter` or `Filter 2` for a filter. Once it's something else, that name would mislead. One that someone chose stays.
fn is_named_by_dawai(name: &str, info: &NodeInfo) -> bool {
    let name = plain(name);
    let kind = plain(&kind_name(info));
    name.strip_prefix(&kind).is_some_and(|rest| {
        let number = rest.strip_prefix(' ').and_then(|n| n.parse::<u32>().ok());
        rest.is_empty() || number.is_some()
    })
}

fn node(draft: &mut Making, fields: &Fields, id: Id) -> Result<String, Refusal> {
    if fields.get("inside").is_some_and(|inside| !inside.is_null()) {
        let wrong = "\"inside\" is for swapping a track's whole instrument";
        return Err(Refusal::new(
            wrong,
            "Swap each node in the box by its own name",
        ));
    }
    let (swap, was, all) = {
        let reading = draft.reading();
        let names = &reading.names;
        let track = track_of(reading.song, id);
        let on = track.map_or("bass".into(), |track| names.name(track));
        let kind = kind_of(reading.song, maybe(fields, "is")?, &on)?;
        can_take_its_place(&reading, id, kind)?;
        let name = maybe(fields, "name")?;
        if let Some(name) = name {
            names.can_call(Some(id), track, name)?;
        }
        let new_name = || {
            let free = |track| names.free(track, &kind_name(kind));
            let old = info(reading.song, id).filter(|old| old.id != kind.id)?;
            let is_dawais = is_named_by_dawai(reading.song.name(id)?, old);
            track.filter(|_| is_dawais).map(free)
        };
        let swap = Swap {
            node: id,
            is: kind.id.into(),
            name: name.map(|name| name.trim().to_string()).or_else(new_name),
            box_name: track.map_or(String::new(), |track| names.free(track, "Notes box")),
            set: vec![],
        };
        (swap, names.name(id), all_it_has(&reading, id))
    };
    let set = fields.get("set").filter(|set| !set.is_null());
    // A source is about as loud as the one that was there. A level the agent gives wins over that, but its curves move all
    // the same, or they'd still play the old one's numbers. It's asked before the swap.
    let says_level = set.and_then(|set| set.as_object()).is_some_and(|set| {
        let is_level = |name: &String| plain(name).replace([' ', '-'], "_") == "level";
        set.keys().any(is_level)
    });
    let song = draft.records();
    let old_kind = song.value(id, "is");
    let level = old_kind
        .as_ref()
        .and_then(Value::text)
        .and_then(|was| levels::Level::of(song, id, was, &swap.is));
    let before = draft.draft.steps().len();
    let added = from_draft(draft, |draft| draft.swap(swap))?;
    let (new_level, less_lift) = match level {
        Some(level) => made_as_loud(draft, id, &level)?,
        None => (None, false),
    };
    if let Some(set) = set {
        settings(draft, id, set)?;
    }
    let steps = draft.draft.steps()[before..].to_vec();
    let reading = draft.reading();
    let names = &reading.names;
    let is = info(reading.song, id).map_or("another node".into(), a_kind);
    let mut says = format!("{was} is {is} now ({id})");
    let now = names.name(id);
    if now != was {
        says.push_str(&format!(", called {now}"));
    }
    if let Some(around) = added.around {
        says.push_str(&format!(", in a new Notes box, {}", names.with_id(around)));
    }
    let lost = lost(all, &steps, &reading);
    if !lost.is_empty() {
        says.push_str(&format!(". It couldn't keep {}", few(&lost)));
    }
    if let Some(points) = new_level
        && let Some(level) = info(reading.song, id).and_then(|kind| kind.setting("level"))
    {
        let curve = if points == 1 { "point" } else { "points" };
        if !says_level {
            let name = names.setting(id, "level");
            let now = reading.before(id, level);
            says.push_str(&format!(
                ". {name} is {now} now, so it's no louder than before"
            ));
            if points > 0 {
                says.push_str(&format!(
                    ", and {points} {curve} of its curves moved with it"
                ));
            }
        } else if points > 0 {
            says.push_str(&format!(
                ". {points} {curve} of its level's curves moved too, so it's no louder than before"
            ));
        }
    }
    if less_lift {
        says.push_str(". What lifts its level lifts it less now, so it's no louder than before");
    }
    Ok(says)
}

/// Sets the level a source has in another's place. Gives how many points of its curves moved with it, or nothing if its level
/// is what it would have been anyway. And whether what lifts it lifts it less now.
fn made_as_loud(
    draft: &mut Making,
    node: Id,
    level: &levels::Level,
) -> Result<(Option<usize>, bool), Refusal> {
    let song = draft.records();
    let set = song
        .value(node, "set.level")
        .and_then(|level| level.number());
    let start = info(song, node)
        .and_then(|kind| kind.setting("level"))
        .and_then(|level| level.start.as_ref()?.number());
    let would_be = set.or(start);
    let levels::Moved { points, less_lift } = from_draft(draft, |draft| level.put(draft, node))?;
    let is = draft.records().value(node, "set.level");
    let same = is.and_then(|level| level.number()) == would_be;
    Ok(((points > 0 || !same).then_some(points), less_lift))
}

/// A cable that moves a setting, with the names at both ends while they're still there.
struct Moved {
    cable: Id,
    from: Id,
    to: Id,
    says: String,
}

/// Everything that moves a setting of one of these, or that one of these moves elsewhere.
fn what_moves(reading: &Reading, nodes: &[(Id, String)]) -> Vec<Moved> {
    let song = reading.song;
    let cables = nodes
        .iter()
        .flat_map(|(node, _)| song.naming_of(*node, Kind::Cable));
    let cables: BTreeSet<Id> = cables.collect();
    let moved = cables.into_iter().filter_map(|cable| {
        let record = song.get(cable)?;
        let [from, to] = ["from", "to"].map(|end| record.get(end).and_then(Value::id));
        let (from, to) = (from?, to?);
        let setting = info(song, to)?.setting(record.get("into")?.text()?)?;
        let names = &reading.names;
        let (mover, moved) = (names.name(from), names.setting(to, setting.id));
        Some(Moved {
            cable,
            from,
            to,
            says: format!("{mover} no longer moves {moved}"),
        })
    });
    moved.collect()
}

const LEVEL: &str = "set.level";

/// Whether it makes sound and has a level.
fn is_a_source(draft: &Making, node: Id) -> bool {
    let kind = info(draft.records(), node);
    kind.is_some_and(|kind| role(kind) == Role::Source && kind.setting("level").is_some())
}

/// The sources of these whose level the agent didn't give.
fn without_a_level(draft: &Making, all: &[Id]) -> Vec<Id> {
    // `value` would give the one it has by itself.
    let given = |id: &Id| draft.records().get(*id)?.get(LEVEL);
    let is_given = |id: &Id| given(id).is_some();
    let all = all.iter().copied();
    all.filter(|id| is_a_source(draft, *id) && !is_given(id))
        .collect()
}

/// A source without a level of its own begins low, as with Use in the window: no louder than the `old` instrument was, and
/// the song may be playing. Without `old` it's as on a new track, and then both are measured.
fn begins_low(draft: &mut Making, node: Id, old: Option<&levels::Old>) -> Result<(), Refusal> {
    let song = draft.records();
    let Some(kind) = info(song, node) else {
        return Ok(());
    };
    let level = match old {
        Some(old) => old.begins(song, node, kind.id),
        None => levels::listed(kind.id).unwrap_or(levels::RECORDING),
    };
    from_draft(draft, |draft| draft.step(Step::set(node, LEVEL, level)))
}

/// Turns the new sound up or down by what was measured, and gives by how many dB.
fn shifts(draft: &mut Making, track: Id, fits: Fits) -> Result<f64, Refusal> {
    let (steps, by) = levels::shifted(draft.records(), track, fits.by());
    from_draft(draft, |draft| {
        steps.into_iter().try_for_each(|step| draft.step(step))
    })?;
    Ok(by)
}

/// The setting and its level.
fn level_said(draft: &Making, node: Id) -> Option<String> {
    let level = draft.records().value(node, LEVEL)?.number()?;
    let name = draft.reading().names.setting(node, "level");
    Some(format!("{name} is {} dB", tenths(level)))
}

/// Without what's left behind it by adding and taking away.
fn tenths(by: f64) -> f64 {
    (by * 10.0).round() / 10.0
}

/// What was on a track, to tell what went with its old sound.
struct Before {
    nodes: Vec<(Id, String)>,
    moved: Vec<Moved>,
    /// Curves and players, also those in clips, which stay.
    movers: [BTreeSet<Id>; 2],
}

impl Before {
    fn of(reading: &Reading, track: Id) -> Before {
        // What went can't be asked for its name afterwards.
        let nodes = reading.song.of(Kind::Node).map(|(id, _)| id);
        let nodes = nodes.filter(|id| track_of(reading.song, *id) == Some(track));
        let nodes: Vec<(Id, String)> = nodes.map(|id| (id, reading.names.name(id))).collect();
        let moved = what_moves(reading, &nodes);
        let movers = [Kind::Curve, Kind::Player].map(|kind| {
            let all = nodes.iter();
            all.flat_map(|(node, _)| reading.song.naming_of(*node, kind))
                .collect::<BTreeSet<Id>>()
        });
        Before {
            nodes,
            moved,
            movers,
        }
    }

    /// The sentences about what went, once it has. `went` is what the song took away.
    fn gone<'a>(self, reading: &Reading, went: impl Iterator<Item = &'a Id>) -> String {
        let went = went.filter_map(|id| {
            let mut all = self.nodes.iter();
            all.find(|(one, _)| one == id).map(|(_, name)| name.clone())
        });
        let went: Vec<String> = went.collect();
        let mut says = match went.is_empty() {
            true => ". It had none before".into(),
            false => format!(". Gone with the old one: {}", listed(&went)),
        };
        let song = reading.song;
        let [curves, players] = self
            .movers
            .map(|all| all.iter().filter(|id| song.get(**id).is_none()).count());
        let with = what_moved_it(curves, players);
        if !with.is_empty() {
            says.push_str(&format!(", and with it {}", few(&with)));
        }
        // What lost its trigger is told at the end of every edit. If both ends went, there's nothing left to say it of.
        let lost = self.moved.into_iter().filter(|one| {
            let stays = |id: Id| song.get(id).is_some();
            !stays(one.cable) && (stays(one.from) || stays(one.to))
        });
        let lost: Vec<String> = lost.map(|one| one.says).collect();
        if !lost.is_empty() {
            says.push_str(&format!(". {}", few(&lost)));
        }
        says
    }
}

/// Whether the track has notes, and nothing on it plays any of them: a drum on a bass line. Only the notes that are written are
/// looked at, so with a player on the song or on one of its clips nobody says: it can write others.
fn plays_none(song: &Records, track: Id, rows: &Rows) -> bool {
    let clips = song.naming_of(track, Kind::Clip);
    let notes = clips.flat_map(|clip| song.naming_of(clip, Kind::Note));
    let pitches = notes.filter_map(|note| song.value(note, "pitch")?.whole());
    let pitches: BTreeSet<i64> = pitches.collect();
    let writes_notes = song
        .of(Kind::Player)
        .any(|(player, _)| match played_on(song, player) {
            Some(On::Song) => true,
            Some(On::Clip(clip)) => track_of(song, clip) == Some(track),
            _ => false,
        });
    if rows.is_empty() || pitches.is_empty() || writes_notes {
        return false;
    }
    // A source plays a note only if every box that it's in takes it.
    let takes = |source: Id, pitch: i64| {
        let owner = |id: &Id| song.get(*id).and_then(Record::owner);
        let mut boxes = std::iter::successors(owner(&source), owner)
            .take_while(|holder| holder.kind() == Kind::Node);
        boxes.all(|holder| {
            let end = |field, open| {
                let set = song.value(holder, field);
                set.and_then(|set| set.number()).unwrap_or(open)
            };
            let pitch = pitch as f64;
            end("set.lowest", 0.0) <= pitch && pitch <= end("set.highest", 127.0)
        })
    };
    let sources = song::heard_sources(song, track);
    pitches.iter().all(|pitch| {
        rows.name(*pitch).is_none() && !sources.iter().any(|source| takes(*source, *pitch))
    })
}

/// The names of the notes that a new instrument has, and that it's silent if the track plays none of them.
fn names_said(rows: &Rows, silent: bool) -> String {
    let all = rows.said();
    if all.is_empty() {
        return String::new();
    }
    let mut says = format!(". Its notes have names: {}", few(&all));
    if silent {
        says.push_str(
            ". None of the track's notes is one of these, so it's silent until you write some there",
        );
    }
    says
}

/// One of the sounds that come with dawai in place of a track's instrument, as "Use" in the window does it: the file's own
/// records, at its own levels, or lower where the old one was turned down.
fn with_sound(draft: &mut Making, fields: &Fields, track: Id) -> Result<String, Refusal> {
    if let Some(other) = ["is", "name", "set", "inside"]
        .into_iter()
        .find(|field| saved::is_given(fields, field))
    {
        let wrong = format!("A ready-made sound comes as it is, so it can't have \"{other}\"");
        let fix = format!("Leave \"{other}\" out. Change what's in the sound in a later step");
        return Err(Refusal::new(wrong, fix));
    }
    let shelf = draft.shelf;
    let sound = ready_sound(&shelf.ready, maybe(fields, "sound")?.unwrap_or_default())?;
    from_draft(draft, |draft| draft.takes_sources(track))?;
    let (on, before) = {
        let reading = draft.reading();
        let on = reading.names.name(track);
        (on, Before::of(&reading, track))
    };
    // It's asked while the old one is still there.
    let (fits, its) = begins(draft, track);
    let old = levels::Old::of(draft.records(), track, fits);
    let (_, went): (_, Went) = from_draft(draft, |draft| {
        draft.replace_sound(track, |draft| draft.put_sound(sound, track))
    })?;
    let turned_down = match fits.is_from_new() {
        true => 0.0,
        false => from_draft(draft, |draft| old.turns_down(draft, track))?,
    };
    let moved = shifts(draft, track, fits)? - turned_down;
    compares(draft, fits, its);
    let reading = draft.reading();
    let mut says = format!("{on} has the sound {} now", sound.name);
    let rows = Rows::of_track(reading.song, track);
    // Then nothing was heard that could be compared with what was there.
    let silent = plays_none(reading.song, track, &rows);
    let went = went
        .sources
        .iter()
        .chain(&went.effects)
        .chain(&went.controls);
    says.push_str(&before.gone(&reading, went));
    if moved != 0.0 {
        let by = tenths(moved.abs());
        let way = if moved < 0.0 { "lower" } else { "higher" };
        let why = match fits {
            Fits::Reckoned => ", as the old one was turned down",
            _ if silent => "",
            _ if moved > 0.0 => ", to be about as loud as the track was before its swaps",
            _ => ", to be no louder than the track was before its swaps",
        };
        says.push_str(&format!(". It comes {by} dB {way} than by itself{why}"));
    }
    if !silent {
        says.push_str(&may_be_quieter(&old, &sound.name));
    }
    says.push_str(&names_said(&rows, silent));
    Ok(says)
}

/// A saved rack in place of a track's instrument, as the window's Add does it: no louder than what was heard there.
fn with_saved(draft: &mut Making, fields: &Fields, track: Id) -> Result<String, Refusal> {
    if let Some(other) = ["is", "sound", "name", "set", "inside"]
        .into_iter()
        .find(|field| saved::is_given(fields, field))
    {
        let wrong = format!("A saved rack comes as it is, so it can't have \"{other}\"");
        let fix = format!("Leave \"{other}\" out, and change what's in the rack afterwards");
        return Err(Refusal::new(wrong, fix));
    }
    let (rack, name, measured) = saved::to_swap(draft, track)?;
    from_draft(draft, |draft| draft.takes_sources(track))?;
    let (on, before) = {
        let reading = draft.reading();
        let on = reading.names.name(track);
        (on, Before::of(&reading, track))
    };
    let stage::Used {
        rack: new,
        lower,
        stayed,
    } = from_draft(draft, |draft| {
        stage::use_rack(draft, &rack, track, measured)
    })?;
    let reading = draft.reading();
    let mut says = format!(
        "{on} has the saved rack {} now: {}, with {} in it",
        in_quotes(&name),
        reading.names.with_id(new),
        saved::in_it(&reading, new)
    );
    let all = before.nodes.iter().map(|(id, _)| *id);
    let went: Vec<Id> = all.filter(|id| reading.song.get(*id).is_none()).collect();
    says.push_str(&before.gone(&reading, went.iter()));
    if !stayed.is_empty() {
        let (stay, them) = match stayed.len() {
            1 => ("stays", "it"),
            _ => ("stay", "them"),
        };
        let stayed: Vec<String> = stayed.iter().map(|id| reading.names.name(*id)).collect();
        let stayed = listed(&stayed);
        says.push_str(&format!(
            ". {stayed} {stay}, because sound from another track goes through {them}"
        ));
    }
    let rows = Rows::of_track(reading.song, track);
    let silent = plays_none(reading.song, track, &rows);
    if lower > 0.0 {
        says.push_str(&format!(". It's {lower} dB lower than it was saved"));
        says.push_str(match measured {
            Some(_) if silent => "",
            Some(_) => ", to be no louder than what was there",
            None => ", no louder than a new sound, as there was nothing to measure",
        });
    }
    says.push_str(&names_said(&rows, silent));
    Ok(says)
}

fn instrument(draft: &mut Making, fields: &Fields, track: Id) -> Result<String, Refusal> {
    from_draft(draft, |draft| draft.takes_sources(track))?;
    let (swap, on, inside, before) = {
        let reading = draft.reading();
        let names = &reading.names;
        let on = names.name(track);
        let kind = kind_of(reading.song, maybe(fields, "is")?, &on)?;
        if role(kind) != Role::Source {
            let wrong = format!(
                "{} makes no sound by itself, so it can't be the instrument of {on}",
                capital(&a_kind(kind))
            );
            let all = all_that_are(reading.song, Role::Source);
            let fix = format!("Use one of these: {all}. Or swap one node: {SWAP}");
            return Err(Refusal::new(wrong, fix));
        }
        let inside = within(fields, kind.holds_nodes)?;
        if kind.holds_nodes && inside.is_empty() {
            let wrong = "An empty Notes box makes no sound";
            let fix = "Say what goes in it: \"inside\": [{\"is\": \"saw\"}, {\"is\": \"filter\"}]";
            return Err(Refusal::new(wrong, fix));
        }
        let name = match maybe(fields, "name")? {
            Some(name) => {
                names.can_call_on(Kind::Node, Some(track), name)?;
                name.trim().to_string()
            }
            None => names.free(track, &kind_name(kind)),
        };
        let swap = SwapInstrument {
            track,
            is: kind.id.into(),
            name,
            box_name: names.free(track, "Notes box"),
            set: vec![],
        };
        (swap, on, inside, Before::of(&reading, track))
    };
    // It's asked while the old one is still there.
    let (mut fits, mut its) = begins(draft, track);
    let mut old = levels::Old::of(draft.records(), track, fits);
    let reckoned = levels::Old::of(draft.records(), track, Fits::Reckoned);
    let swapped = from_draft(draft, |draft| draft.swap_instrument(swap))?;
    let node = swapped.added.node;
    if let Some(set) = fields.get("set").filter(|set| !set.is_null()) {
        settings(draft, node, set)?;
    }
    let inside = fill(draft, node, &inside)?;
    let all: Vec<Id> = std::iter::once(node)
        .chain(inside.iter().copied())
        .collect();
    let sources = without_a_level(draft, &all);
    // A level that the agent gives wins, and then the others go by their settings too.
    if all
        .iter()
        .any(|id| is_a_source(draft, *id) && !sources.contains(id))
    {
        (fits, its, old) = (Fits::Reckoned, None, reckoned);
    }
    for id in &sources {
        begins_low(draft, *id, Some(&old).filter(|_| !fits.is_from_new()))?;
    }
    shifts(draft, track, fits)?;
    compares(draft, fits, its);
    let low: Vec<String> = sources
        .iter()
        .filter_map(|id| level_said(draft, *id))
        .collect();
    let reading = draft.reading();
    let mut says = format!(
        "{on} has another instrument: {}",
        reading.names.with_id(node)
    );
    if let Some(around) = swapped.added.around {
        let around = reading.names.with_id(around);
        says.push_str(&format!(", in a new Notes box, {around}"));
    }
    if !inside.is_empty() {
        let inside: Vec<String> = inside.iter().map(|id| reading.short(*id)).collect();
        says.push_str(&format!(", a Notes box with {} in it", few(&inside)));
    }
    let went = swapped.sources.iter().chain(&swapped.effects);
    let went = went.chain(&swapped.controls);
    says.push_str(&before.gone(&reading, went));
    if !low.is_empty() {
        says.push_str(match fits {
            Fits::AboveNew(_) => ". It's no louder than the track was before its swaps: ",
            _ => ". It begins low: ",
        });
        says.push_str(&few(&low));
        says.push_str(&may_be_quieter(&old, &reading.names.name(node)));
    }
    Ok(says)
}
