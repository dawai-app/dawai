//! Putting a node somewhere else, also on another track. The song joins it up. What it's called and how loud it is there isn't
//! the song's to know, and it's the same for agents and windows, so both go through this.
use crate::levels;
use song::{Id, Kind, Place, Record, Records, Refusal, SongDraft, Step};

/// What's different for a node that has come to another track.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameAcross {
    /// It, or something in it, whose name was taken there: which, and what it was called.
    pub renamed: Vec<(Id, String)>,
    /// By how many dB the sources in a Notes box were turned down. 0 for not at all.
    pub lower: f64,
}

/// Puts a node there, as [`SongDraft::move_node`] does. If that's another track, what shares its name with something there gets
/// the next free one, and a Notes box that comes to a track that has a source already comes in no louder than a new one would.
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
    draft.move_node(node, place)?;
    if let Some(name) = name {
        draft.step(Step::set(node, "name", name))?;
    }
    let mut came = CameAcross::default();
    let Some(track) = track.filter(|_| is_new_there) else {
        return Ok(came);
    };
    let all = with_what_is_in_it(draft.records(), node);
    for id in &all {
        let records = draft.records();
        let Some(was) = records.name(*id).map(String::from) else {
            continue;
        };
        if is_taken(records, track, &was, &all) {
            let free = records.free_name(track, &was);
            draft.step(Step::set(*id, "name", free))?;
            came.renamed.push((*id, was));
        }
    }
    if has_a_source {
        came.lower = levels::comes_beside(draft, &all)?;
    }
    Ok(came)
}

/// Whether there's anything on this track that makes sound, a Notes box too. One that's switched off counts: it can be switched on.
fn has_a_source(records: &Records, track: Id) -> bool {
    records.naming_of(track, Kind::Node).any(|id| {
        let is = records.value(id, "is");
        let info = is.and_then(|is| records.nodes().get(is.text()?));
        info.is_some_and(|info| info.gives_sound && !info.takes_sound())
    })
}

fn with_what_is_in_it(records: &Records, node: Id) -> Vec<Id> {
    let mut all = vec![node];
    let inside = records.naming_of(node, Kind::Node);
    all.extend(inside.filter(|id| records.get(*id).and_then(Record::owner) == Some(node)));
    all
}

/// Whether something else on this track has the name, as [`Records::free_name`] sees it.
fn is_taken(records: &Records, track: Id, name: &str, except: &[Id]) -> bool {
    let plain = |name: &str| name.replace('\u{a0}', " ").trim().to_lowercase();
    let name = plain(name);
    let all = records.of(Kind::Node).chain(records.of(Kind::Clip));
    let mut others = all.filter(|(id, _)| !except.contains(id));
    others.any(|(id, _)| {
        records.name(id).is_some_and(|other| plain(other) == name)
            && records.track_of(id) == Some(track)
    })
}
