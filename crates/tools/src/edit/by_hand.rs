//! "Turn into a sample": a person has some bars of a track or a box recorded, or a clip or a row of the grid. It's the step an agent sends, done as the
//! person's own edit, so nothing here knows how a recording is made.
use super::from_file::name_from;
use super::{Found, Put, Wanted, in_song, put_together, record};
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

/// A new sample in the song.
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
    let mut found = vec![];
    loop {
        let step = step.clone();
        match asks.turn(move |call| turn(call, step, found))?? {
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
        let name = name_from(&of_what);
        return Ok(json!({"add": "sample", "name": name, "render": [of.to_string()]}));
    };
    let word = if one == last { "bar" } else { "bars" };
    let bars = written(one, last);
    let name = name_from(&format!("{of_what} {word} {bars}"));
    Ok(json!({"add": "sample", "name": name, "render": [of.to_string()], "bars": bars}))
}

fn turn(call: &mut Call, mut step: Json, found: Vec<Found>) -> Result<Turn, Refusal> {
    // Someone can have used the name since the last turn.
    let name = step["name"].as_str().unwrap_or_default();
    let name = Names::new(call.dawai.stage().song().records()).free_alone(name);
    step["name"] = name.into();
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let date = since.map_or(0, |since| since.as_millis() as i64);
    let at = call.dawai.playback().at;
    let bar = call.dawai.stage().time_map().bar_beat(at).bar;
    let ask = Ask::person(By::new(call.by, date, bar));
    let ready = call.dawai.stage().ready_sounds().clone();
    let steps = std::slice::from_ref(&step);
    let by = call.name.to_string();
    let put = in_song(call, |song| {
        put_together(song, steps, &found, &ready, (&by, false))
    });
    let whole = match put? {
        Put::Whole(whole) => whole,
        Put::Wants(Wanted::Recording(asked)) => {
            return record::record(call, found, asked, 1, &ask).map(Turn::Waits);
        }
        Put::Wants(_) => unreachable!("the step only records"),
    };
    let new: Vec<&BroughtIn> = found.iter().flat_map(Found::new).collect();
    let sample = whole.steps.iter().find_map(|step| match step {
        song::Step::Make { id, .. } if id.kind() == Kind::Sample => Some(*id),
        _ => None,
    });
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
    let notes = notes.collect();
    match asked.zip(sample) {
        Some((asked, sample)) => Ok(Turn::Made(Made {
            sample,
            number: asked.number,
            notes,
        })),
        None => Err(Refusal::new("There's nothing new to make", "Try again")),
    }
}
