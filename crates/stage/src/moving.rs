//! Putting a node or a whole rack somewhere else, also on another track. The song joins it up. What it's called and how loud it
//! is there isn't the song's to know, and it's the same for agents and windows, so both go through this.
use crate::levels::{self, Heard};
use song::saving::SavedRack;
use song::{CopyRack, Id, Kind, NodeInfo, Place, Record, Records, Refusal, SongDraft, Step};

/// What's different for a node or a rack that has come to another track.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameAcross {
    /// It, or something in it, whose name was taken there: which, and what it was called.
    pub renamed: Vec<(Id, String)>,
    /// By how many dB the sources in a Notes box or a rack were turned down. 0 for not at all.
    pub lower: f64,
}

/// Puts a node there, as [`SongDraft::move_node`] does. If that's another track, what shares its name with something there gets
/// the next free one, and a Notes box that comes to a track that has a source already comes in no louder than a new one would,
/// or than it was heard on its old track, if that's known.
/// `name` is what it's called from now on, if that's to be something else.
pub fn move_node(
    draft: &mut SongDraft,
    node: Id,
    place: Place,
    name: Option<&str>,
) -> Result<CameAcross, Refusal> {
    let (Place::In(on) | Place::After(on)) = place;
    let records = draft.records();
    let track = records.track_of(on);
    let is_new_there = track != records.track_of(node);
    let has_a_source = track.is_some_and(|track| has_a_source(records, track));
    let comes_beside = is_new_there && has_a_source;
    let was = if comes_beside {
        heard(draft, node)
    } else {
        None
    };
    let cleared = draft.cleared().len();
    draft.move_node(node, place)?;
    // What it couldn't take along may have held it back.
    let was = was.filter(|_| draft.cleared().len() == cleared);
    if let Some(name) = name {
        draft.step(Step::set(node, "name", name))?;
    }
    let Some(track) = track.filter(|_| is_new_there) else {
        return Ok(CameAcross::default());
    };
    let all = with_what_is_in_it(draft.records(), node);
    let mut came = CameAcross {
        renamed: with_free_names(draft, track, &all)?,
        lower: 0.0,
    };
    if comes_beside {
        let enough = was.and_then(|was| was.enough(draft.records(), &all));
        came.lower = levels::comes_beside(draft, &all, enough)?;
    }
    Ok(came)
}

/// Puts a rack with all that's in it there, as [`SongDraft::move_rack`] does. On another track, names that are taken there get the
/// next free one, and its sources come in as those of one Notes box would with [`move_node`]. How loud they were heard is known
/// only of a rack with one Notes box, and no other source or effect.
pub fn move_rack(draft: &mut SongDraft, rack: Id, place: Place) -> Result<CameAcross, Refusal> {
    let (Place::In(on) | Place::After(on)) = place;
    let records = draft.records();
    let track = records.track_of(on);
    if track == records.track_of(rack) {
        draft.move_rack(rack, place)?;
        return Ok(CameAcross::default());
    }
    let comes_beside = track.is_some_and(|track| has_a_source(records, track));
    let was = match comes_beside {
        true => heard(draft, rack),
        false => None,
    };
    let cleared = draft.cleared().len();
    draft.move_rack(rack, place)?;
    // What it couldn't take along may have held it back.
    let was = was.filter(|_| draft.cleared().len() == cleared);
    let all = with_what_is_in_it(draft.records(), rack);
    let mut came = CameAcross::default();
    if let Some(track) = track {
        let mut named = vec![rack];
        named.extend(&all);
        came.renamed = with_free_names(draft, track, &named)?;
    }
    if comes_beside {
        let enough = was.and_then(|was| was.enough(draft.records(), &all));
        came.lower = levels::comes_beside(draft, &all, enough)?;
    }
    Ok(came)
}

/// Copies a rack there, as [`SongDraft::copy_rack`] does. It's called `name`, or as the first one with the next free number, and
/// so is all in it whose name is taken there. On another track that has a source it comes in no louder than new sources
/// would: what held the first one back may not have come along.
pub fn copy_rack(
    draft: &mut SongDraft,
    rack: Id,
    place: Place,
    name: Option<&str>,
) -> Result<(Id, CameAcross), Refusal> {
    let (Place::In(on) | Place::After(on)) = place;
    let records = draft.records();
    let track = records.track_of(on);
    let is_new_there = track != records.track_of(rack);
    let comes_beside = is_new_there && track.is_some_and(|track| has_a_source(records, track));
    let was = records.name(rack).unwrap_or_default();
    let name = name.map_or_else(|| records.free_name(on, was), String::from);
    let copy = draft.copy_rack(CopyRack { rack, place, name })?;
    let all = with_what_is_in_it(draft.records(), copy);
    let mut came = CameAcross::default();
    if let Some(track) = track {
        came.renamed = with_free_names(draft, track, &all)?;
    }
    if comes_beside {
        came.lower = levels::comes_beside(draft, &all, None)?;
    }
    Ok((copy, came))
}

/// Puts a saved rack there. Its name and the names of its devices are free ones, as with a copy that comes from another track. How
/// loud it is stays as it was saved, so it's not for one with an instrument beside another sound.
pub fn put_rack(draft: &mut SongDraft, rack: &SavedRack, place: Place) -> Result<Id, Refusal> {
    put(draft, rack, place).map(|(new, _)| new)
}

/// The same, also beside another sound: then one with an instrument comes in no louder than new sources would, as with
/// [`copy_rack`]. Its own name is never among those that were taken.
pub fn add_saved(
    draft: &mut SongDraft,
    rack: &SavedRack,
    place: Place,
) -> Result<(Id, CameAcross), Refusal> {
    let (Place::In(on) | Place::After(on)) = place;
    let records = draft.records();
    let track = records.track_of(on);
    let comes_beside = track.is_some_and(|track| has_a_source(records, track));
    let (new, renamed) = put(draft, rack, place)?;
    let mut came = CameAcross {
        renamed,
        lower: 0.0,
    };
    if comes_beside {
        let all = in_a_rack(draft.records(), new);
        came.lower = levels::comes_beside(draft, &all, None)?;
    }
    Ok((new, came))
}

/// Gives what's in it that's called something else now, too.
fn put(
    draft: &mut SongDraft,
    rack: &SavedRack,
    place: Place,
) -> Result<(Id, Vec<(Id, String)>), Refusal> {
    let (Place::In(on) | Place::After(on)) = place;
    let name = draft.records().free_name(on, &rack.name);
    let new = draft.put_rack(rack, place, &name)?;
    let mut renamed = vec![];
    if let Some(track) = draft.records().track_of(on) {
        let all = with_what_is_in_it(draft.records(), new);
        renamed = with_free_names(draft, track, &all)?;
    }
    Ok((new, renamed))
}

/// A saved rack that has taken the place of a track's sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Used {
    pub rack: Id,
    /// By how many dB it was turned down.
    pub lower: f64,
    /// The effects that stayed of the old racks, because another track's sound goes through them.
    pub stayed: Vec<Id>,
}

/// Puts a saved rack with an instrument in the place of all that makes a track's sound. Each rack with some of that in it goes whole,
/// but for what another track's sound goes through. It's turned down by `lower` dB. Where nobody could measure that, it comes in no
/// louder than a new sound beside others would.
pub fn use_rack(
    draft: &mut SongDraft,
    rack: &SavedRack,
    track: Id,
    lower: Option<f64>,
) -> Result<Used, Refusal> {
    let put = |draft: &mut SongDraft| put_rack(draft, rack, Place::In(track));
    let (rack, went) = draft.replace_sound_and_racks(track, put)?;
    let all = in_a_rack(draft.records(), rack);
    let lower = match lower {
        Some(lower) => {
            let steps = levels::turned_down(draft.records(), &all, lower);
            steps.into_iter().try_for_each(|step| draft.step(step))?;
            lower
        }
        None => levels::comes_beside(draft, &all, None)?,
    };
    Ok(Used {
        rack,
        lower,
        stayed: went.stayed,
    })
}

/// All the devices in a rack, and those in its Notes boxes.
pub fn in_a_rack(records: &Records, rack: Id) -> Vec<Id> {
    with_what_is_in_it(records, rack)
}

/// Gives each of these that shares its name with something else on the track the next free one. Gives those, and what each was
/// called.
fn with_free_names(
    draft: &mut SongDraft,
    track: Id,
    all: &[Id],
) -> Result<Vec<(Id, String)>, Refusal> {
    let mut renamed = vec![];
    for id in all {
        let records = draft.records();
        let Some(was) = records.name(*id).map(String::from) else {
            continue;
        };
        if is_taken(records, track, &was, all) {
            let free = records.free_name(track, &was);
            draft.step(Step::set(*id, "name", free))?;
            renamed.push((*id, was));
        }
    }
    Ok(renamed)
}

/// How it's heard where it is, a Notes box or a rack with only one of those. Nothing if this edit has made that different first: nobody has heard it so.
fn heard(draft: &mut SongDraft, node: Id) -> Option<Heard> {
    let of = |records: &Records| {
        let all = with_what_is_in_it(records, node);
        let gives = |id: &&Id| {
            let on_the_track = records.get(**id).and_then(Record::owner) == records.track_of(node);
            on_the_track && gives_sound(records, **id)
        };
        // What's in a rack is heard by itself only if nothing else there gives sound. That one comes first in `all`.
        let is_one = all.iter().filter(gives).count() == 1;
        is_one.then(|| Heard::of(records, &all)).flatten()
    };
    let now = of(draft.records())?;
    (draft.before(of).as_ref() == Some(&now)).then_some(now)
}

/// Whether there's anything on this track that makes sound, a Notes box too. One that's switched off counts: it can be switched on.
fn has_a_source(records: &Records, track: Id) -> bool {
    let mut all = records.naming_of(track, Kind::Node);
    all.any(|id| info(records, id).is_some_and(|info| info.gives_sound && !info.takes_sound()))
}

fn info(records: &Records, id: Id) -> Option<&NodeInfo> {
    records.nodes().get(records.get(id)?.get("is")?.text()?)
}

fn gives_sound(records: &Records, id: Id) -> bool {
    info(records, id).is_some_and(|info| info.gives_sound)
}

/// The nodes it is: a node with what's in it, or all that's in a rack, with what gives sound there first.
fn with_what_is_in_it(records: &Records, of: Id) -> Vec<Id> {
    if of.kind() == Kind::Rack {
        let mut inside: Vec<Id> = records.naming_of(of, Kind::Node).collect();
        inside.sort_by_key(|id| !gives_sound(records, *id));
        let all = inside
            .iter()
            .flat_map(|id| with_what_is_in_it(records, *id));
        return all.collect();
    }
    let mut all = vec![of];
    let inside = records.naming_of(of, Kind::Node);
    all.extend(inside.filter(|id| records.get(*id).and_then(Record::owner) == Some(of)));
    all
}

/// Whether something else on this track has the name, as [`Records::free_name`] sees it.
fn is_taken(records: &Records, track: Id, name: &str, except: &[Id]) -> bool {
    let plain = |name: &str| name.replace('\u{a0}', " ").trim().to_lowercase();
    let name = plain(name);
    let kinds = [Kind::Node, Kind::Clip, Kind::Rack].into_iter();
    let all = kinds.flat_map(|kind| records.of(kind));
    let mut others = all.filter(|(id, _)| !except.contains(id));
    others.any(|(id, _)| {
        records.name(id).is_some_and(|other| plain(other) == name)
            && records.track_of(id) == Some(track)
    })
}
