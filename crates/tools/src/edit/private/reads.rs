//! `hear` and `look` with a private try. They read the song as the try would leave it, and none of that counts as seen.
use super::super::{LONGEST as LONGEST_LIST, Shelf, Tried, only_tried, short_of, steps_of};
use super::{Refusal, Try, as_one, in_song, left_out, not_together, with_tries};
use crate::Call;
use crate::look::page::{Block, LONGEST, fit_in, once};
use crate::look::{MOST, full, values::Reading, written};
use serde_json::{Value as Json, json};
use song::{Id, Song};

/// Said once after the edits that don't fit, or "your try is in it" sounds as if they were in it all the same.
pub(crate) const NOT_IN_THIS: &str = "What doesn't fit isn't in this.";

/// The song with this try in it, and with the steps of the call on top if it has any.
pub(in crate::edit) fn as_if(call: &mut Call, name: &str) -> Result<Tried, Refusal> {
    let steps = match call.fields.contains_key("steps") {
        true => steps_of(call)?,
        false => vec![],
    };
    with_tries(call, |call, tries| {
        let one = &tries.0[tries.find(name)?];
        let by = call.name.to_string();
        let shelf = Shelf::of(call);
        let (fit, on_top) = in_song(call, |song| {
            song.on_top(&one.edits(), |song: &mut Song| match steps.is_empty() {
                true => Ok(Err(song.records().clone())),
                false => only_tried(song, &steps, &shelf, &by).map(Ok),
            })
        });
        let Some(on_top) = on_top else {
            return Err(not_together(call, one, &fit));
        };
        let mut done = fit.steps.clone();
        let (song, is_nothing) = match on_top? {
            Err(song) => (song, fit.is_nothing),
            Ok(whole) => {
                let (song, both) =
                    as_one(call, one, &fit, &whole, steps.len(), |song| song.clone())?;
                done.extend(whole.steps);
                (song, both.is_nothing)
            }
        };
        Ok(Tried {
            steps: steps.len(),
            done,
            song: (!is_nothing).then_some(song),
            in_try: Some(one.name.clone()),
            left_out: left_out(call, one, &fit.left_out),
        })
    })
}

/// `look` with `try`: its edits, or with `at` those things as they are in it.
pub(crate) fn look(call: &mut Call, name: &str) -> Result<String, Refusal> {
    let at = call.fields.get("at").and_then(Json::as_array);
    let at = at.into_iter().flatten().filter_map(Json::as_str);
    let at: Vec<String> = at.map(str::to_string).collect();
    let bars = call.fields.get("bars").and_then(Json::as_str);
    let bars = bars.map(str::to_string);
    if at.len() > MOST {
        let wrong = format!("That's {} things at once", at.len());
        return Err(Refusal::new(wrong, format!("Ask for {MOST} at most")));
    }
    if at.is_empty() && bars.is_some() {
        let wrong = "`bars` with `try` needs `at`";
        return Err(Refusal::new(
            wrong,
            "Say what to read there, such as \"at\": [\"bass\"]",
        ));
    }
    with_tries(call, |call, tries| {
        let one = &tries.0[tries.find(name)?];
        let (fit, blocks) = in_song(call, |song| {
            song.on_top(&one.edits(), |song| {
                let records = song.records();
                let blocks = all_of(&Reading::of(records), &at, bars.as_deref())?;
                let is_asked = blocks.iter().any(|block| block.shows.contains(&Id::SONG));
                // Who wrote it isn't said: it can be the try's own.
                let about = is_asked.then(|| written::whole(records, None)).flatten();
                Ok::<_, Refusal>((blocks, about))
            })
        });
        let Some(blocks) = blocks else {
            return Err(not_together(call, one, &fit));
        };
        let missing = left_out(call, one, &fit.left_out);
        if at.is_empty() {
            let edits = one.edits.iter().enumerate();
            let edits = edits.map(|(n, edit)| format!("{}. {}", n + 1, edit.does));
            // What doesn't fit comes first, because a long reply is cut at its end.
            let lines: Vec<String> = missing.into_iter().chain(edits).collect();
            return Ok(short_of(
                first_line(one),
                &lines,
                LONGEST_LIST,
                "later edits",
            ));
        }
        let mut head = vec![format!("As it is in your try {}:", json!(one.name))];
        if !missing.is_empty() {
            head.extend(missing);
            head.push(NOT_IN_THIS.to_string());
        }
        let (blocks, about) = blocks?;
        let mut head = head.join("\n") + "\n\n";
        head.extend(about.map(|about| about + "\n\n"));
        let room = LONGEST.saturating_sub(head.chars().count());
        Ok(head + &fit_in(&blocks, room).0)
    })
}

fn first_line(one: &Try) -> String {
    let name = json!(one.name);
    let apply = json!({"apply": one.name});
    format!(
        "Your try {name} has {}, not in the song. edit {apply} puts it in.",
        one.how_many()
    )
}

/// Each thing once, as in a `look` at the song.
fn all_of(reading: &Reading, at: &[String], bars: Option<&str>) -> Result<Vec<Block>, Refusal> {
    let mut blocks: Vec<Block> = vec![];
    for one in at {
        for block in full::full(reading, one, bars)? {
            if !blocks.contains(&block) {
                blocks.push(block);
            }
        }
    }
    once(&mut blocks);
    Ok(blocks)
}
