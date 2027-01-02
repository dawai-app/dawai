//! "Turn into a sample" and "Cut into slices": what a person asks that takes a while. Each is the step an agent sends, done
//! as the person's own edit, so nothing here knows how a recording is made or where its hits are.
use super::from_file::name_from;
use super::{Found, Put, Shelf, Wanted, hits, in_song, put_together, record, slices};
use crate::about::few;
use crate::hear::written;
use crate::names::Names;
use crate::slow::Waits;
use crate::songs::Asks;
use crate::{BroughtIn, Call, Refusal};
use serde_json::{Value as Json, json};
use song::{By, Id, Kind};
use stage::{Ask, Refused};
use std::time::{SystemTime, UNIX_EPOCH};

/// A sample in the song that's new, or newly cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub sample: Id,
    /// The change that made it.
    pub number: u64,
    /// What there is to say of it, in sentences without a full stop.
    pub notes: Vec<String>,
}

enum Turn {
    Made(Made),
    Waits(Waits),
}

/// Where a person has a sample cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutAt {
    /// Into so many equal parts.
    Equal(i64),
    Hits,
}

/// Records these bars, by the numbers of the first and the last. `of`: a track or a node on one, or without
/// bars a clip or a row of the grid, once round. `tail`: the step's own word for what becomes of what rings after it.
/// It waits for the render, so never on the song's thread.
pub fn make_sample(
    asks: &impl Asks,
    of: Id,
    bars: Option<(i64, i64)>,
    tail: Option<&str>,
) -> Result<Made, Refusal> {
    let mut step = asks.turn(move |call| first(call, of, bars))??;
    if let Some(tail) = tail {
        step["tail"] = tail.into();
    }
    done(asks, step, None)
}

/// Cuts a sample into slices. Its notes don't say what that took away: the change does.
/// Finding hits takes a while, so never on the song's thread.
pub fn cut_sample(asks: &impl Asks, sample: Id, at: CutAt) -> Result<Made, Refusal> {
    let step = asks.turn(move |call| first_cut(call, sample, at))??;
    done(asks, step, Some(sample))
}

/// `cut`: the sample that's there already, if none is to be made.
fn done(asks: &impl Asks, step: Json, cut: Option<Id>) -> Result<Made, Refusal> {
    let mut found = vec![];
    loop {
        let step = step.clone();
        match asks.turn(move |call| turn(call, step, cut, found))?? {
            Turn::Made(made) => return Ok(made),
            Turn::Waits(waits) => found = waits.wait(asks.until(), || asks.goes_on())?,
        }
    }
}

/// The step, with a name for what's made.
fn first(call: &mut Call, of: Id, bars: Option<(i64, i64)>) -> Result<Json, Refusal> {
    let records = call.dawai.stage().song().records();
    if records.get(of).is_none() {
        return Err(Refusal::new("It isn't in the song any more", "Try another"));
    }
    let names = Names::new(records);
    // A name can't have these in it, and a box's has.
    let of_what = names.name(of).replace(['/', '.'], " ");
    let Some((one, last)) = bars else {
        // Clips often share a name, and a row can have a section's. What's found by it then is an id, which says nothing here.
        let own = |id: Id| records.name(id).filter(|name| !name.trim().is_empty());
        let track = records.get(of).and_then(song::Record::owner).and_then(own);
        let name = match own(of) {
            Some(its) => [track, Some(its)].into_iter().flatten().collect::<Vec<_>>(),
            None => vec![&*of_what],
        };
        let name = name_from(&name.join(" ").replace(['/', '.'], " "));
        return Ok(json!({"add": "sample", "name": name, "render": [of.to_string()]}));
    };
    let word = if one == last { "bar" } else { "bars" };
    let bars = written(one, last);
    let name = name_from(&format!("{of_what} {word} {bars}"));
    Ok(json!({"add": "sample", "name": name, "render": [of.to_string()], "bars": bars}))
}

/// The step, by the sample's id: a name can be there twice.
fn first_cut(call: &mut Call, sample: Id, at: CutAt) -> Result<Json, Refusal> {
    let records = call.dawai.stage().song().records();
    if records.get(sample).is_none() {
        return Err(Refusal::new("It isn't in the song any more", "Try another"));
    }
    let to = match at {
        CutAt::Equal(parts) => format!("{parts} equal"),
        CutAt::Hits => "hits".into(),
    };
    Ok(json!({"set": {format!("{sample}.slices"): to}}))
}

fn turn(
    call: &mut Call,
    mut step: Json,
    cut: Option<Id>,
    found: Vec<Found>,
) -> Result<Turn, Refusal> {
    // Someone can have used the name since the last turn.
    if cut.is_none() {
        let name = step["name"].as_str().unwrap_or_default();
        let name = Names::new(call.dawai.stage().song().records()).free_alone(name);
        step["name"] = name.into();
    }
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let date = since.map_or(0, |since| since.as_millis() as i64);
    let at = call.dawai.playback().at;
    let bar = call.dawai.stage().time_map().bar_beat(at).bar;
    let ask = Ask::person(By::new(call.by, date, bar));
    let shelf = Shelf::of(call);
    let steps = std::slice::from_ref(&step);
    let by = call.name.to_string();
    let put = in_song(call, |song| {
        put_together(song, steps, &found, &shelf, (&by, false))
    });
    let whole = match put? {
        Put::Whole(whole) => whole,
        Put::Wants(Wanted::Recording(asked)) => {
            return record::record(call, found, asked, 1, &ask).map(Turn::Waits);
        }
        Put::Wants(Wanted::Hits(wanted)) => {
            return hits::look_for(call, found, wanted, 1, &ask).map(Turn::Waits);
        }
        Put::Wants(Wanted::Files(_) | Wanted::Rack(_) | Wanted::Fits(_)) => {
            unreachable!("the step brings nothing in")
        }
    };
    let new: Vec<&BroughtIn> = found.iter().flat_map(Found::new).collect();
    let made = whole.steps.iter().find_map(|step| match step {
        song::Step::Make { id, .. } if id.kind() == Kind::Sample => Some(*id),
        _ => None,
    });
    let sample = cut.or(made);
    let asked = call.dawai.edit_with(whole.steps, ask, &new);
    let asked = asked.map_err(|no| match no {
        Refused::Stage { wrong, fix } => Refusal { wrong, fix },
        no => Refusal::new(no.to_string(), "Try again"),
    })?;
    let recorded = found.iter().filter_map(Found::recorded);
    let notes = recorded.flat_map(|one| {
        let live = (!one.live.is_empty())
            .then(|| format!("What {} plays live isn't in it", few(&one.live)));
        let unheard = match one.unheard {
            0 => None,
            1 => Some("A change that hasn't been heard yet is in it".into()),
            many => Some(format!(
                "{many} changes that haven't been heard yet are in it"
            )),
        };
        one.notes.iter().cloned().chain(live).chain(unheard)
    });
    let hits = found.iter().filter_map(|one| match one {
        Found::Hits(one) => Some(one.count()),
        _ => None,
    });
    let more = hits.filter(|count| *count > slices::MOST).map(|count| {
        let most = slices::MOST;
        format!("There are {count} hits. A sample can have {most} slices, so only the strongest are used")
    });
    let notes = notes.chain(more).collect();
    match asked.zip(sample) {
        Some((asked, sample)) => Ok(Turn::Made(Made {
            sample,
            number: asked.number,
            notes,
        })),
        None if cut.is_some() => Err(Refusal::new("It's cut there already", "")),
        None => Err(Refusal::new("There's nothing new to make", "Try again")),
    }
}
