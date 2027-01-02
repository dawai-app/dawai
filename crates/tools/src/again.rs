//! `again`: a refused edit is kept, so that its agent sends only what was wrong with it. What's kept is put together with
//! that into an ordinary edit, which starts from the beginning with every check: all of it happens, or nothing.
//!
//! **It's taken out when it's used,** so the same call sent twice isn't done twice. It's found by its number, and only in
//! the song it was refused in. A `try` stays with it: nothing that's left out takes an edit out of a try.
use crate::Refusal;
use crate::edit::MOST_STEPS;
use serde_json::{Map, Value, json};

/// How many of an agent's refused edits are kept: the newest.
const MOST: usize = 4;
/// A shorter one is quicker to send again, so its refusal stays short. In characters of its steps.
const SHORTEST: usize = 500;
/// Nothing bigger is kept, in bytes.
const LARGEST: usize = 1 << 20;
/// What's kept of an edit, and what can be passed beside `again` in place of it.
const FIELDS: [&str; 4] = ["steps", "when", "say", "try"];

/// A refused edit that may be worth keeping.
#[derive(Clone)]
pub(crate) struct Refused {
    /// The song it was for, by its `Dawai::run`.
    song: u64,
    fields: Map<String, Value>,
    /// How many steps it has.
    steps: usize,
    leaves: Option<Leaves>,
}

/// The steps a `try` can't have. Its refusal gives the call that sends the others.
#[derive(Clone)]
pub(crate) struct Leaves {
    /// By their places from 0, in order. Never all of them.
    pub steps: Vec<usize>,
    /// They go in once the try is applied, and not before the others are sent.
    pub after_apply: bool,
}

impl Refused {
    pub(crate) fn leaving(self, leaves: Leaves) -> Refused {
        Refused {
            leaves: Some(leaves),
            ..self
        }
    }
}

/// Numbers from 0 in a row, as their first and last from 1: `1-12` and `15`.
pub(crate) fn ranges(steps: &[usize]) -> Vec<String> {
    let runs = steps.chunk_by(|one, next| one + 1 == *next);
    let runs = runs.map(|run| match run {
        [one] => format!("{}", one + 1),
        _ => format!("{}-{}", run[0] + 1, run[run.len() - 1] + 1),
    });
    runs.collect()
}

/// One that's kept.
#[derive(Clone)]
pub(crate) struct Kept {
    number: u64,
    edit: Refused,
}

/// What an edit that was refused leaves behind. Nothing if it isn't worth keeping. One that was mended is kept however
/// short it has become, because its agent doesn't have it written out.
pub(crate) fn refused(song: u64, fields: &Map<String, Value>, is_mended: bool) -> Option<Refused> {
    let steps = fields.get("steps")?.as_array()?;
    // "The last 8 bars" are other bars later.
    let keeps = steps.iter().any(|step| step.get("keep").is_some());
    let tried = fields.contains_key("apply") || fields.contains_key("drop");
    if steps.is_empty() || keeps || tried {
        return None;
    }
    let written = serde_json::to_string(steps).ok()?;
    if !is_mended && written.chars().count() < SHORTEST {
        return None;
    }
    let mut kept = fields.clone();
    kept.retain(|name, _| FIELDS.contains(&name.as_str()));
    let size = serde_json::to_string(&kept).ok()?.len();
    (size <= LARGEST).then(|| Refused {
        song,
        steps: steps.len(),
        fields: kept,
        leaves: None,
    })
}

/// Keeps it under its number, and gives what its refusal says then about how to go on.
pub(crate) fn keep(
    all: &mut Vec<Kept>,
    number: u64,
    me: &str,
    edit: Refused,
    mut no: Refusal,
) -> Refusal {
    let steps = edit.steps;
    let call = |with: String| {
        format!(
            "edit {{\"me\": {}, \"steps\": [{{\"again\": {number}, \"with\": {{{with}}}}}]}}",
            json!(me)
        )
    };
    no.fix += &match (&edit.leaves, steps.checked_sub(MOST_STEPS)) {
        (Some(leaves), _) => {
            let without = ranges(&leaves.steps);
            let without: Vec<String> = without
                .iter()
                .map(|range| format!("\"{range}\": []"))
                .collect();
            let call = call(without.join(", "));
            let then = match leaves.after_apply {
                true => "To send the others in the try now",
                false => "After that `edit`, send the others in the try",
            };
            format!(". All {steps} steps are kept, and the try with them. {then}: {call}")
        }
        (None, Some(over)) if over > 0 => {
            let first = MOST_STEPS + 1;
            let (range, rest) = match over {
                1 => (format!("{first}"), "the last one in another edit".into()),
                _ if over <= MOST_STEPS => (
                    format!("{first}-{steps}"),
                    format!("the last {over} in another edit"),
                ),
                _ => (
                    format!("{first}-{steps}"),
                    format!("the other {over} in more edits"),
                ),
            };
            let call = call(format!("\"{range}\": []"));
            format!(
                ". All {steps} steps are kept. To send the first {MOST_STEPS}: {call}. Then {rest}"
            )
        }
        _ => {
            let kept = match steps {
                1 => "The step is".into(),
                _ => format!("All {steps} steps are"),
            };
            let call = call("\"<step>\": {…}".into());
            format!(
                ". {kept} kept. To send only what's wrong: {call}. Without `with` it's sent as it was"
            )
        }
    };
    all.push(Kept { number, edit });
    // Two that were sent together can end in either order.
    all.sort_by_key(|kept| kept.number);
    let older = all.len().saturating_sub(MOST);
    all.drain(..older);
    no
}

/// Whether an edit with these fields is one that goes on from a kept one.
pub(crate) fn is_asked(fields: &Map<String, Value>) -> bool {
    let steps = fields.get("steps").and_then(Value::as_array);
    steps.is_some_and(|steps| steps.iter().any(|step| step.get("again").is_some()))
}

/// The edit that `sent` asks for, in the song with this `run`. The kept one is taken out, unless what was sent is wrong.
pub(crate) fn mended(
    all: &mut Vec<Kept>,
    song: u64,
    sent: &Map<String, Value>,
) -> Result<Map<String, Value>, Refusal> {
    let steps = sent.get("steps").and_then(Value::as_array);
    let Some([step]) = steps.map(Vec::as_slice) else {
        let wrong = "`again` has to be the only step of its edit";
        let fix = "Put the changed steps in its `with`, and send others in another edit. Nothing was changed";
        return Err(Refusal::new(wrong, fix));
    };
    let Some(number) = step["again"].as_u64() else {
        let wrong = "`again` needs the number of the refused edit";
        let fix = "Pass the one its refusal gave, such as {\"again\": 7}. Nothing was changed";
        return Err(Refusal::new(wrong, fix));
    };
    let Some(at) = all.iter().position(|kept| kept.number == number) else {
        let wrong = format!("Edit {number} isn't kept any more");
        return Err(Refusal::new(
            wrong,
            "Send the whole edit. Nothing was changed",
        ));
    };
    let kept = &all[at].edit;
    if kept.song != song {
        let wrong = format!("Edit {number} was for another song");
        let fix = "`look` first, and send a whole edit. Nothing was changed";
        return Err(Refusal::new(wrong, fix));
    }
    let edit = put_together(&kept.fields, step, sent).map_err(|(wrong, fix)| {
        let fix = format!("{fix}. Nothing was changed, and edit {number} is still kept");
        Refusal::new(wrong, fix)
    })?;
    all.remove(at);
    Ok(edit)
}

type Wrong = (String, String);

/// The kept fields with what `step` changes in their steps, and with what's passed beside them.
fn put_together(
    kept: &Map<String, Value>,
    step: &Value,
    sent: &Map<String, Value>,
) -> Result<Map<String, Value>, Wrong> {
    let wrong = |wrong: &str, fix: &str| Err((wrong.into(), fix.into()));
    let mut extra = step.as_object().into_iter().flat_map(Map::keys);
    if extra.any(|name| name != "again" && name != "with") {
        return wrong("`again` takes only `with`", "Put changed steps in `with`");
    }
    if sent.keys().any(|name| !FIELDS.contains(&name.as_str())) {
        return wrong(
            "`again` can't go with `apply` or `drop`",
            "Send them by themselves",
        );
    }
    let mut edit = kept.clone();
    let steps = kept.get("steps").and_then(Value::as_array);
    let steps = changed(steps.map_or(&[], Vec::as_slice), &step["with"])?;
    edit.insert("steps".into(), steps.into());
    // Nothing in a try lands.
    if sent.contains_key("try") {
        edit.remove("when");
    }
    for name in ["when", "say", "try"] {
        if let Some(value) = sent.get(name) {
            edit.insert(name.into(), value.clone());
        }
    }
    Ok(edit)
}

/// The steps with those that `with` names, by their numbers from 1, in another's place.
fn changed(steps: &[Value], with: &Value) -> Result<Vec<Value>, Wrong> {
    let with = match with {
        Value::Null => return Ok(steps.to_vec()),
        Value::Object(with) => with,
        _ => {
            let fix = "Pass the steps to change by their numbers, such as {\"12\": {…}}";
            return Err(("`with` isn't an object".into(), fix.into()));
        }
    };
    let all = steps.len();
    // What goes where each step was. `None` leaves it as it was.
    let mut places: Vec<Option<Vec<Value>>> = vec![None; all];
    for (name, new) in with {
        let (first, last) = name
            .split_once('-')
            .unwrap_or((name.as_str(), name.as_str()));
        let range = first.parse::<usize>().ok().zip(last.parse::<usize>().ok());
        let Some((first, last)) =
            range.filter(|(first, last)| (1..=*last).contains(first) && *last <= all)
        else {
            let wrong = format!("There's no step {name:?} to change");
            return Err((wrong, format!("The steps are numbered 1-{all}")));
        };
        let new = match new {
            Value::Object(_) if !name.contains('-') => vec![new.clone()],
            Value::Array(new) if new.iter().all(Value::is_object) => new.clone(),
            _ => {
                let wrong = format!("`with` can't put that at {name:?}");
                let fix = "A step takes one object, or a list of steps. A range takes a list";
                return Err((wrong, fix.into()));
            }
        };
        for n in first..=last {
            if places[n - 1].is_some() {
                let wrong = format!("Step {n} is in `with` twice");
                return Err((wrong, "Name each step once".into()));
            }
            // A range is replaced once, where it begins.
            places[n - 1] = Some(if n == first { new.clone() } else { vec![] });
        }
    }
    let each = steps.iter().zip(places);
    let changed: Vec<Value> = each
        .flat_map(|(old, new)| new.unwrap_or_else(|| vec![old.clone()]))
        .collect();
    if changed.is_empty() {
        let fix = "Leave at least one step in";
        return Err(("`with` leaves no steps".into(), fix.into()));
    }
    Ok(changed)
}
