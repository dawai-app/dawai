//! `add: "rack"` and `swap` with `saved`: a rack that was saved to the browser comes into the song. It's the way the window's Add
//! goes, by the same functions of `stage`: here are the words around that.
//!
//! Its samples are copied, and its loudness measured, away from the song and before any of the edit is done. An `add` of a rack
//! without samples needs neither, so nobody waits for it.
use super::add::{Role, node_after, role};
use super::node::came_says;
use super::rack::{members, place};
use super::step::{Fields, maybe, only};
use super::{Found, Making, Wanted, from_draft, gone_by, in_step, too_late};
use crate::about::{capital, few, from_outside, info, track_of};
use crate::find::folders::in_quotes;
use crate::look::values::Reading;
use crate::places::plain;
use crate::saved::{Saved, called, has_samples};
use crate::slow::{self, Waits};
use crate::{BroughtIn, Call, InPlaceOf, RackHere, Refusal};
use serde_json::Value as Json;
use song::saving::SavedRack;
use song::{Id, Kind, Place, RackSort};
use stage::Ask;
use std::sync::Arc;

/// The most in one edit, and how many of them in the place of a sound: measuring one can take ten seconds.
const MOST: usize = 4;
const MOST_IN_PLACE: usize = 1;

/// A step whose rack isn't here yet.
pub(crate) struct ToBring {
    pub step: usize,
    number: u64,
    name: String,
    instead: Option<InPlaceOf>,
}

impl ToBring {
    /// Whether it takes the place of a track's sound.
    pub fn is_instead(&self) -> bool {
        self.instead.is_some()
    }
}

/// One that is, with the step it's for.
pub(crate) struct Brought {
    step: usize,
    pub name: String,
    /// The track whose sound it was measured against.
    instead: Option<Id>,
    here: RackHere,
}

impl Brought {
    pub fn new(&self) -> impl Iterator<Item = &BroughtIn> {
        self.here.new.iter().map(|one| &one.new)
    }
}

pub fn is_given(fields: &Fields, name: &str) -> bool {
    fields.get(name).is_some_and(|value| !value.is_null())
}

fn is_add(fields: &Fields) -> bool {
    fields.get("add").is_some_and(|what| what == "rack")
}

fn is_swap(fields: &Fields) -> bool {
    !fields.contains_key("add") && is_given(fields, "swap") && is_given(fields, "saved")
}

/// Before any step of an edit is done.
pub fn not_too_many(steps: &[Json]) -> Result<(), Refusal> {
    let count = |is: fn(&Fields) -> bool| {
        let all = steps.iter().filter_map(Json::as_object);
        all.filter(|fields| is(fields)).count()
    };
    let (added, swapped) = (count(is_add), count(is_swap));
    if swapped > MOST_IN_PLACE {
        let wrong = "Only one saved rack in an edit can take the place of a sound";
        return Err(Refusal::new(wrong, "Send the others in edits of their own"));
    }
    if added + swapped > MOST {
        let wrong = format!("That's {} saved racks in one edit", added + swapped);
        let fix = format!("Send {MOST} at most, and the rest in another edit");
        return Err(Refusal::new(wrong, fix));
    }
    Ok(())
}

/// What this step needs first, if it's about a saved rack. What can be known without that is refused at once. What's written wrong
/// is left to the step itself.
pub fn wants(making: &Making, fields: &Fields) -> Result<Option<Wanted>, Refusal> {
    let is_one = is_given(fields, "saved") && (is_add(fields) || is_swap(fields));
    if !is_one || making.brought().is_some() {
        return Ok(None);
    }
    let instead = match is_swap(fields) {
        true => {
            let named = maybe(fields, "swap")?.unwrap_or_default();
            let thing = making.reading().names.find(named)?;
            if thing.part.is_some() || thing.id.kind() != Kind::Track {
                return Ok(None);
            }
            Some(thing.id)
        }
        false => None,
    };
    let saved = making
        .shelf
        .racks
        .find(&fields["saved"], making.records().nodes())?;
    let rack = saved.usable()?;
    match instead {
        Some(track) => is_an_instrument(making, saved, rack, track)?,
        None => {
            where_to(&making.reading(), fields, &saved.name)?;
        }
    }
    if instead.is_none() && !has_samples(rack) {
        return Ok(None);
    }
    Ok(Some(Wanted::Rack(ToBring {
        step: making.step,
        number: saved.number,
        name: saved.name.clone(),
        instead: instead.map(|track| InPlaceOf {
            track,
            before: making.draft.steps().to_vec(),
        }),
    })))
}

/// Has it brought into the song's folder, and measured if it's to take a sound's place.
pub(crate) fn bring_in(
    call: &mut Call,
    found: Vec<Found>,
    wanted: ToBring,
    all: usize,
    ask: &Ask,
) -> Result<Waits, Refusal> {
    let ToBring {
        step,
        number,
        name,
        instead,
    } = wanted;
    if let Some(bar) = gone_by(call, ask) {
        let wrong = format!("Bar {bar} has already gone by");
        let fix = "Ask for a later bar, or leave `when` out";
        return Err(too_late(&found, bar).unwrap_or_else(|| Refusal::new(wrong, fix)));
    }
    let track = instead.as_ref().map(|its| its.track);
    let brings = call.dawai.brings_rack(number, instead);
    let brings = brings.map_err(|no| in_step(step, all, on_one_line(no)))?;
    let busy = Refusal::new(
        capital(&format!("{} wasn't ready within 50 seconds", called(&name))),
        "Try again when the Mac is less busy",
    );
    slow::read_files(call, found, busy, move |is_wanted| {
        let here = brings(is_wanted).map_err(|no| in_step(step, all, on_one_line(no)))?;
        Ok(Found::Rack(Brought {
            step,
            name,
            instead: track,
            here,
        }))
    })
}

/// Names in it are as they stand in the rack's file, and can hold anything.
fn on_one_line(no: Refusal) -> Refusal {
    Refusal::new(from_outside(&no.wrong), from_outside(&no.fix))
}

impl<'a> Making<'a> {
    /// What came in for this step.
    fn brought(&self) -> Option<&'a Brought> {
        let found: &'a [Found] = self.found;
        found.iter().find_map(|one| match one {
            Found::Rack(one) if one.step == self.step => Some(one),
            _ => None,
        })
    }
}

/// `{"add": "rack", "saved": "Growl", "to": "bass"}`.
pub fn add(making: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    if !is_given(fields, "saved") {
        let fix = "Use {\"add\": \"rack\", \"saved\": \"Growl\", \"to\": \"bass\"}. To make one from devices on a track: \
                   {\"group\": [\"bass/filter\", \"bass/drive\"], \"name\": \"Growl\"}";
        return Err(Refusal::new("Only a saved rack can be added", fix));
    }
    if is_given(fields, "name") {
        let wrong = "A saved rack comes under its own name";
        let fix = "Leave \"name\" out, and set the name afterwards";
        return Err(Refusal::new(wrong, fix));
    }
    only(fields, "add", &["add", "saved", "to", "after"])?;
    let (rack, name) = match making.brought() {
        // As it was when it was brought, whatever became of it since.
        Some(one) => (one.here.rack.clone(), one.name.clone()),
        None => {
            let nodes = making.records().nodes();
            let one = making.shelf.racks.find(&fields["saved"], nodes)?;
            (one.usable()?.clone(), one.name.clone())
        }
    };
    let (place, beside) = {
        let reading = making.reading();
        let place = where_to(&reading, fields, &name)?;
        let (Place::In(on) | Place::After(on)) = place;
        let (sort, _) = rack.about(reading.song.nodes());
        let beside = match (sort, track_of(reading.song, on)) {
            (RackSort::Instrument, Some(track)) => sources(&reading, track),
            _ => vec![],
        };
        (place, beside)
    };
    let (new, came) = from_draft(making, |draft| stage::add_saved(draft, &rack, place))?;
    let reading = making.reading();
    let mut says = format!(
        "Added the rack {}, a copy of the saved {}, with {} in it",
        reading.names.with_id(new),
        called(&name),
        in_it(&reading, new)
    );
    if !beside.is_empty() {
        says.push_str(&format!(". It plays beside {}", few(&beside)));
    }
    says.push_str(&came_says(&reading, &came));
    Ok(says)
}

/// The rack that takes the place of this track's sound, what it's called, and by how many dB it goes down if that was measured.
pub fn to_swap(
    making: &Making,
    track: Id,
) -> Result<(Arc<SavedRack>, String, Option<f64>), Refusal> {
    // Without that nobody knows how loud it would be.
    let one = making.brought();
    let one = one.ok_or_else(|| Refusal::new("The rack isn't here", "Try again"))?;
    if one.instead != Some(track) {
        let wrong = "The song's tracks changed while the rack was being measured";
        return Err(Refusal::new(wrong, "Look at the tracks, and try again"));
    }
    Ok((one.here.rack.clone(), one.name.clone(), one.here.lower))
}

pub fn in_it(reading: &Reading, rack: Id) -> String {
    let all = members(reading.song, rack);
    let all: Vec<String> = all.into_iter().map(|id| reading.short(id)).collect();
    few(&all)
}

fn is_an_instrument(
    making: &Making,
    saved: &Saved,
    rack: &SavedRack,
    track: Id,
) -> Result<(), Refusal> {
    let reading = making.reading();
    let what = match rack.about(reading.song.nodes()).0 {
        RackSort::Instrument => return Ok(()),
        RackSort::Effect => "is an effect",
        RackSort::Control => "only has controls",
    };
    let on = reading.names.name(track);
    let wrong = format!(
        "{} {what}, so it can't be what makes the sound of {on}",
        called(&saved.name)
    );
    let fix = format!(
        "Add it to what's there: {{\"add\": \"rack\", \"saved\": {}, \"to\": {}}}",
        making.shelf.racks.as_asked(saved),
        in_quotes(&plain(&on))
    );
    Err(Refusal::new(wrong, fix))
}

/// The boxes and other sources on this track, but for those in a box.
fn sources(reading: &Reading, track: Id) -> Vec<String> {
    let song = reading.song;
    let all = song.naming_of(track, Kind::Node).filter(|id| {
        let is_on_it = |node: &song::Record| {
            // What brings in the sound of other tracks isn't one that anybody put there.
            node.owner() == Some(track) && node.get("own").is_none()
        };
        song.get(*id).is_some_and(is_on_it)
            && info(song, *id).is_some_and(|info| role(info) == Role::Source)
    });
    all.map(|id| reading.short(id)).collect()
}

fn where_to(reading: &Reading, fields: &Fields, name: &str) -> Result<Place, Refusal> {
    // Behind a device that's named with its track, there's nothing more to say.
    if let (None, Some(after)) = (maybe(fields, "to")?, maybe(fields, "after")?) {
        let id = reading
            .names
            .find_one_of(after, &[Kind::Node, Kind::Rack])?
            .id;
        let track = track_of(reading.song, id).unwrap_or(id);
        return Ok(Place::After(node_after(reading, track, after)?));
    }
    let place = place(reading, None, fields)?;
    place.ok_or_else(|| {
        let fix =
            "Use \"to\" with a track, or \"after\" with the name of what should come before it";
        Refusal::new(format!("Say where {} goes", called(name)), fix)
    })
}
