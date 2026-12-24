//! `edit` with `try`, `apply` or `drop`, and `undo` with `try`: an agent's private tries.
//!
//! What's said of a try never counts as having seen the song, because it's on top of what others did. So whether an agent
//! knows of that is only looked at when it applies the try.
use super::*;
use crate::about::{counted, listed};
use crate::private::{Edit, Tries, Try, name};
use serde_json::json;
use song::{LeftOut, NoFit, Together};

/// The most edits that are named when they're left out.
const MOST_NAMED: usize = 3;

/// What a call is about, if it isn't the song itself.
enum Way {
    Try(String),
    Apply(String),
    Drop(String),
}

fn has(call: &Call, field: &str) -> bool {
    call.fields.contains_key(field)
}

fn way(call: &Call) -> Result<Option<Way>, Refusal> {
    let text = |field: &str| call.fields.get(field).and_then(Json::as_str);
    let all = ["try", "apply", "drop"].map(text);
    let is_more = match all {
        [Some(_), None, None] | [None, None, None] => false,
        [None, Some(_), None] | [None, None, Some(_)] => has(call, "steps"),
        _ => true,
    };
    if is_more {
        let fix = "Give \"steps\" with \"try\", or \"apply\" alone";
        return Err(Refusal::new("That's more than one thing at once", fix));
    }
    Ok(match all {
        [Some(one), ..] => Some(Way::Try(name(one)?)),
        [_, Some(one), _] => Some(Way::Apply(one.trim().into())),
        [.., Some(one)] => Some(Way::Drop(one.trim().into())),
        _ => None,
    })
}

/// Does it if it's about a try. Whatever is refused, the tries are as they were.
pub(super) fn edit(call: &mut Call) -> Option<Result<String, Refusal>> {
    let way = match way(call) {
        Ok(way) => way?,
        Err(no) => return Some(Err(nothing_changed(no, false))),
    };
    let mut tries = call.dawai.take_tries(call.by);
    let said = match way {
        Way::Try(name) => add(call, &mut tries, &name),
        Way::Apply(name) => apply(call, &mut tries, &name),
        Way::Drop(name) => tries.remove(&name).map(|one| is_gone(&one.name)),
    };
    call.dawai.keep_tries(call.by, tries);
    let said = said.map(|text| plain_spaces(&text));
    Some(said.map_err(|no| Refusal {
        wrong: plain_spaces(&no.wrong),
        fix: plain_spaces(&no.fix),
    }))
}

fn is_gone(name: &str) -> String {
    format!("Your try \"{name}\" is gone. The song is as it was.")
}

/// `undo` with `try`: takes back the last edit in it.
pub(crate) fn take_back(call: &mut Call, name: &str) -> Result<String, Refusal> {
    if has(call, "change") {
        let wrong = "`change` is an edit in the song, and `try` is one of your tries";
        return Err(Refusal::new(wrong, "Give one of the two"));
    }
    nothing_lands(call)?;
    let mut tries = call.dawai.take_tries(call.by);
    let back = tries.take_back(name.trim());
    call.dawai.keep_tries(call.by, tries);
    back.map(|(name, left)| match left {
        0 => is_gone(&name),
        left => format!(
            "Took back edit {} of your try \"{name}\". It has {} now.",
            left + 1,
            counted(left, "edit")
        ),
    })
}

fn nothing_lands(call: &Call) -> Result<(), Refusal> {
    match has(call, "when") {
        true => Err(Refusal::new(
            "Nothing in a try lands, so it has no \"when\"",
            "Leave it out, and give it with \"apply\"",
        )),
        false => Ok(()),
    }
}

/// All its edits on the song as it is now.
fn together(call: &mut Call, one: &Try) -> Result<Together, Refusal> {
    let edits: Vec<&[Step]> = one.edits.iter().map(|edit| &edit.steps[..]).collect();
    let together = in_song(call, |song| song.together(&edits));
    together.map_err(|no| cant_be_one(call, &one.name, &no))
}

/// Each of its edits fits, but not all of them together.
fn cant_be_one(call: &Call, name: &str, no: &song::Refusal) -> Refusal {
    let why = with_reading(call, |reading| act::why(reading, no)).wrong;
    let why = without_middle(&why, LONGEST_WRONG);
    Refusal::new(
        format!(
            "Your try \"{name}\" can't be put together on the song as it is now: {why}. It's kept"
        ),
        "Take back its last edit with undo and \"try\", or drop it",
    )
}

/// `Edit 2 of your try "swirl" is left out, because it doesn't fit the song any more: Fern took Bass away in #418.`
fn left_out(call: &Call, one: &Try, all: &[LeftOut]) -> Option<String> {
    let name = &one.name;
    if let [LeftOut { edit, why }] = all
        && let NoFit::Refused(no) = why
    {
        let why = why_left_out(call, one, *edit, no);
        let n = edit + 1;
        return Some(format!(
            "Edit {n} of your try \"{name}\" is left out, because it doesn't fit the song any more: {why}."
        ));
    }
    let named = all.iter().take(MOST_NAMED);
    let numbers: Vec<String> = named.map(|left| (left.edit + 1).to_string()).collect();
    let numbers = match all.len() - numbers.len() {
        0 if numbers.is_empty() => return None,
        0 => listed(&numbers),
        more => format!("{}, and {more} more", numbers.join(", ")),
    };
    let each = why_each(call, one, all, "");
    Some(format!(
        "Edits {numbers} of your try \"{name}\" are left out. {each}."
    ))
}

/// `Edit 2 doesn't fit the song any more: Fern took Bass away in #418. Edit 4 needs what edit 2 makes`. `whose` goes after
/// the first number.
fn why_each(call: &Call, one: &Try, all: &[LeftOut], whose: &str) -> String {
    let named = all.iter().take(MOST_NAMED).enumerate();
    let lines = named.map(|(place, left)| {
        let n = left.edit + 1;
        let whose = if place == 0 { whose } else { "" };
        match &left.why {
            NoFit::Refused(no) => {
                let why = why_left_out(call, one, left.edit, no);
                format!("Edit {n}{whose} doesn't fit the song any more: {why}")
            }
            NoFit::Needs(edit) => format!("Edit {n}{whose} needs what edit {} makes", edit + 1),
        }
    });
    lines.collect::<Vec<_>>().join(". ")
}

fn why_left_out(call: &Call, one: &Try, edit: usize, no: &song::Refusal) -> String {
    let records = call.dawai.stage().song().records();
    let named = one.edits[edit].steps.iter().flat_map(Step::names);
    let mut missing = named.filter(|id| records.get(*id).is_none());
    if let Some(gone) = missing.find_map(|id| gone(call, id)) {
        return gone;
    }
    let why = with_reading(call, |reading| act::why(reading, no)).wrong;
    without_middle(&why, LONGEST_WRONG)
}

/// `Fern took Bass away in #418`, if it was ever in the song.
fn gone(call: &Call, id: Id) -> Option<String> {
    let mut changes = call.dawai.stage().song().since(0).rev();
    let (change, record) = changes.find_map(|change| {
        let gone = change.facts.iter().find_map(|fact| match fact {
            Fact::Gone(gone, record) if *gone == id => Some(record),
            _ => None,
        });
        Some((change, gone?))
    })?;
    let name = record.get("name").and_then(song::Value::text);
    let what = name.filter(|name| !name.is_empty());
    let what = what.unwrap_or("what it's about");
    let who = call.name_of(&change.by.who);
    Some(format!("{who} took {what} away in #{}", change.number))
}

/// An edit that goes with the rest of its try.
struct Added {
    edit: Edit,
    lines: Vec<String>,
}

fn add(call: &mut Call, tries: &mut Tries, name: &str) -> Result<String, Refusal> {
    let there = tries.to_go_on(name);
    let there = there.map_err(|no| nothing_changed(no, false))?;
    let is_new = there.is_none();
    let new = Try {
        name: name.into(),
        edits: vec![],
    };
    let one = there.unwrap_or(&new);
    let name = one.name.clone();
    let under = together(call, one)?;
    let left_out = left_out(call, one, &under.left_out);
    let added = put_in(call, one, under).map_err(|no| match is_new {
        true => nothing_changed(no, false),
        false => Refusal {
            fix: format!("{}. Your try \"{name}\" is as it was", no.fix),
            ..no
        },
    })?;
    let Some(Added { edit, lines }) = added else {
        return Ok(format!(
            "It was all like that already, so this isn't in your try \"{name}\"."
        ));
    };
    let first = match tries.add(&name, edit) {
        1 => {
            let apply = json!({"me": call.name, "apply": name});
            format!(
                "In your try \"{name}\", which nobody else sees or hears.\nTo put it in the song: edit {apply}"
            )
        }
        n => format!("In your try \"{name}\", now {n} edits."),
    };
    let lines: Vec<String> = left_out.into_iter().chain(lines).collect();
    Ok(short(first, &lines))
}

/// Puts these steps together on top of a try. Nothing if they change nothing in it.
fn put_in(call: &mut Call, one: &Try, on: Together) -> Result<Option<Added>, Refusal> {
    nothing_lands(call)?;
    let steps = steps_of(call)?;
    let say = call.fields.get("say").and_then(Json::as_str);
    let say = say.map(heard::titled).transpose()?.flatten();
    let is_in = |n: usize| on.left_out.iter().all(|left| left.edit != n);
    let kept = one.edits.iter().enumerate().filter(|(n, _)| is_in(*n));
    let under = Under {
        cut: kept.flat_map(|(_, edit)| &edit.cut).copied().collect(),
        steps: on.steps,
    };
    let as_it_is = |call: &Call| call.dawai.stage().song().records().clone();
    let before = on.song.unwrap_or_else(|| as_it_is(call));

    let whole = match in_song(call, |song| put_together(song, &under, &steps, &[], true))? {
        Put::Whole(whole) => whole,
        Put::Wants(wanted) => return Err(takes_long(&wanted)),
    };
    one.has_room(whole.steps.len())?;
    let all = [&under.steps[..], &whole.steps].concat();
    let then = match in_song(call, |song| song.as_if(all)) {
        Ok(then) => then.unwrap_or_else(|| as_it_is(call)),
        Err(no) => {
            let no = why_not(call, &under, &whole, steps.len(), &no);
            let alone = in_song(call, |song| song.as_if(whole.steps));
            return Err(match alone.is_ok() && !under.steps.is_empty() {
                true => Refusal {
                    wrong: format!(
                        "This doesn't go together with the rest of your try \"{}\": {}",
                        one.name, no.wrong
                    ),
                    ..no
                },
                false => no,
            });
        }
    };
    if then == before {
        return Ok(None);
    }

    let was = with_tried(call, &before, |reading| {
        now::Before::new(reading, &whole.steps)
    });
    let lines = with_tried(call, &then, |reading| {
        let mut told = HashSet::new();
        let acts = whole.acts.iter();
        let mut lines: Vec<String> = acts.flat_map(|act| act.lines(reading, &mut told)).collect();
        lines.extend(now::lines(reading, &was, &whole.steps, &whole.outcome));
        lines
    });
    let edit = Edit {
        steps: whole.steps,
        say,
        numbers: whole.numbers,
        cut: whole.cut.difference(&under.cut).copied().collect(),
    };
    Ok(Some(Added { edit, lines }))
}

fn takes_long(wanted: &Wanted) -> Refusal {
    let does = match wanted {
        Wanted::Hits(_) => "cuts",
        Wanted::Recording(_) => "records",
        Wanted::Files(_) => "loads",
    };
    let n = wanted.step() + 1;
    Refusal::new(
        format!("Step {n} {does} a sound, and a try can't do that yet"),
        "Do that step in the song first, without \"try\", and then use the sample in your try",
    )
}

/// Puts all of it in the song as one change, or none of it, and then it's gone as a try.
fn apply(call: &mut Call, tries: &mut Tries, name: &str) -> Result<String, Refusal> {
    let one = tries.get(name)?;
    let name = one.name.clone();
    let all = together(call, one)?;
    if !all.left_out.is_empty() {
        let whose = format!(" of your try \"{name}\"");
        let each = why_each(call, one, &all.left_out, &whose);
        let back = json!({"me": call.name, "try": name});
        return Err(Refusal::new(
            format!("{each}. Your try is kept"),
            format!(
                "{back} in undo takes back its last edit, and \"drop\" in edit throws all of it away"
            ),
        ));
    }
    let kept = |no: Refusal| Refusal {
        fix: format!("{}. Your try is kept", no.fix),
        ..no
    };
    let title = title(call, one);
    let ask = heard::ask(call, Some(&title)).map_err(kept)?;
    let numbers = one.edits.iter().flat_map(|edit| &edit.numbers);
    let numbers: Vec<Numbered> = numbers.copied().collect();
    unseen::check(call, &all.steps, &numbers, true).map_err(kept)?;
    let asked = call.dawai.edit(all.steps, ask);
    let asked = asked.map_err(|no| match no {
        Refused::Stage { wrong, fix } => kept(Refusal { wrong, fix }),
        Refused::Song(no) => cant_be_one(call, &name, &no),
        no @ Refused::PersonsLoop { .. } => kept(only_a_loop(&no)),
    })?;
    tries.remove(&name)?;
    let gone = format!("Your try \"{name}\" is in the song, and gone as a try.");
    let Some(asked) = asked else {
        return Ok(format!(
            "It was all like that already, so nothing was changed.\n{gone}"
        ));
    };
    let mut lines = vec![gone];
    lines.extend(heard::silent(call, asked.number));
    Ok(short(heard::first_line(call.dawai, &asked), &lines))
}

/// What the log says of it: what the agent says now, or said in the one edit it said anything of, or what the try is called.
fn title(call: &Call, one: &Try) -> String {
    let said = call.fields.get("say").and_then(Json::as_str);
    if let Some(said) = said.filter(|said| !said.trim().is_empty()) {
        return said.into();
    }
    let mut says = one.edits.iter().filter_map(|edit| edit.say.as_ref());
    match (says.next(), says.next()) {
        (Some(only), None) => only.clone(),
        _ => one.name.clone(),
    }
}

/// A song that isn't there, but on this stage. Nothing of what plays or waits is about it.
fn with_tried<T>(call: &Call, records: &Records, work: impl FnOnce(&Reading) -> T) -> T {
    with_room(call, |room| {
        let room = Room {
            while_playing: false,
            ..*room
        };
        work(&Reading {
            room: Some(&room),
            ..Reading::of(records)
        })
    })
}
