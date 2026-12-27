//! "Keep what I'm hearing", as a window asks for it: what it would do, or do it. `stage` works all of it out. Here it's only
//! put into messages, with the designer's words for why it didn't. "Keep as notes", for one player on a clip, is here too.
use crate::messages::Answer;
use crate::{Dawai, Someone};
use serde_json::{Map, Value as Json, json};
use song::{Id, Who};
use stage::{
    Act, Ask, CantKeep, GoesRound, Keep, KeepPress, NoNotes, NotKept, ToKeep, When, WhichBars,
};
use std::collections::BTreeMap;
use time::Ticks;

/// The press that's asked about. `now`: the running tick, which is the moment of a new press that doesn't say one. If it
/// can't be read, why, and the field of the box that's about.
fn read(ask: &Map<String, Json>, now: Ticks) -> Result<KeepPress, (String, Option<&'static str>)> {
    let no = |name: &str| (format!("\"{name}\" isn't a number that it can be"), None);
    let whole = |name| {
        let number = ask.get(name).map(|n| n.as_u64().ok_or_else(|| no(name)));
        number.transpose()
    };
    let place = |name| {
        let number = ask.get(name).map(|n| n.as_f64().ok_or_else(|| no(name)));
        number.transpose().map(|n| n.map(Ticks::from_quarters))
    };
    let bars = match ask.get("bars").and_then(Json::as_u64) {
        Some(bars @ 1..) => WhichBars::Last(bars as usize),
        _ => return Err(("Use whole bars, 1 or more.".into(), Some("bars"))),
    };
    // Counted back from the last bar line, also if something goes round.
    let bars = match (ask.get("newest").and_then(Json::as_bool), bars) {
        (Some(true), WhichBars::Last(bars)) => WhichBars::Newest(bars),
        _ => bars,
    };
    let at = place("at")?;
    let moment = place("moment")?;
    match whole("of")? {
        Some(_) if moment.is_some() => {
            Err(("A keep that's changed already has its moment.".into(), None))
        }
        Some(of) => Ok(KeepPress::Instead { of, bars, at }),
        None if moment.is_some_and(|moment| moment > now) => {
            Err(("That moment hasn't come yet.".into(), None))
        }
        None => Ok(KeepPress::New(ToKeep {
            bars,
            moment: moment.unwrap_or(now),
            at,
        })),
    }
}

/// What a keep does, or would do, as data. The window makes the sentences.
fn kept(keep: &Keep) -> Json {
    let mut tracks: BTreeMap<Id, usize> = BTreeMap::new();
    let mut players = vec![];
    for one in &keep.replaces {
        *tracks.entry(one.track).or_default() += 1;
        // A clip that's only cut keeps its players.
        for its in one.players.iter().filter(|_| one.is_whole) {
            let mut player = json!({"id": its.player.to_string(), "track": one.track.to_string()});
            if its.is_kept {
                player["notes_stay"] = true.into();
            }
            players.push(player);
        }
    }
    let replaces = tracks.iter();
    let replaces =
        replaces.map(|(track, clips)| json!({"track": track.to_string(), "clips": clips}));
    let mut said = json!({
        "moment": keep.moment.quarters(),
        "bars": keep.bars,
        "from": keep.at.quarters(),
        "to": keep.until.quarters(),
        "replaces": replaces.collect::<Vec<_>>(),
    });
    if !players.is_empty() {
        said["players"] = players.into();
    }
    let left_out = keep.left_out.iter().map(|(track, node, setting)| {
        let mut left = json!({"node": node.to_string(), "setting": setting});
        if let Some(track) = track {
            left["track"] = track.to_string().into();
        }
        left
    });
    let left_out: Vec<Json> = left_out.collect();
    if !left_out.is_empty() {
        said["left_out"] = left_out.into();
    }
    let named =
        |(node, setting): &(Id, String)| json!({"node": node.to_string(), "setting": setting});
    let moved: Vec<Json> = keep.moved.keys().map(named).collect();
    if !moved.is_empty() {
        said["moved"] = moved.into();
    }
    let stay: Vec<Json> = keep.stay().map(named).collect();
    if !stay.is_empty() {
        said["still"] = stay.into();
    }
    if let Some(top) = keep.top.filter(|top| top.newer > 0) {
        said["newer"] = top.newer.into();
        if let GoesRound::Clip(clip) = top.of {
            said["round"] = clip.to_string().into();
        }
    }
    if let Some(stage::First::Stays(stays)) = &keep.first {
        let mut first = json!({"from": stays.at.quarters(), "to": stays.until.quarters()});
        if let Some(who) = &stays.who {
            first["who"] = who.to_string().into();
        }
        said["stays"] = first;
    }
    said
}

fn name_of<'a>(people: &'a [Someone], who: Option<&Who>) -> &'a str {
    let one = people
        .iter()
        .find(|one| who.is_some_and(|who| one.id == who.to_string()));
    one.map_or("Someone", |one| &one.name)
}

/// Why it can't be kept, and the field of the box that's about. Most are the designer's words.
fn why_not(cant: &CantKeep, people: &[Someone]) -> (String, Option<&'static str>) {
    let gone = "None of those bars are remembered any more, so they can’t be captured again.";
    let (wrong, field) = match cant {
        CantKeep::NothingYet => ("Nothing to keep yet. Play at least one full bar.", None),
        CantKeep::NothingNew { .. } => (
            "That was the song as written, so there’s nothing new to keep.",
            None,
        ),
        CantKeep::TooLongAgo { most: 0 } | CantKeep::CantChange => (gone, None),
        CantKeep::TooLongAgo { most } => {
            let are = if *most == 1 { "bar is" } else { "bars are" };
            let wrong = format!("Only {most} of those {are} still remembered.");
            return (wrong, Some("bars"));
        }
        // A window only asks for the last bars.
        CantKeep::NotHeard => ("Those bars weren’t all heard in one go.", None),
        CantKeep::NeedsAPlace { .. } => (
            "The song jumped while you played, so they have no place of their own.",
            Some("at"),
        ),
        CantKeep::NotOnABar => (
            "The bar lines there don’t match. Choose another bar.",
            Some("at"),
        ),
        CantKeep::TooMuch { bars: 0 } => {
            ("Even one bar is too much to keep at once.", Some("bars"))
        }
        CantKeep::TooMuch { bars } => {
            let fit = match *bars {
                1 => "Only 1 bar fits.".into(),
                bars => format!("Up to {bars} bars fit."),
            };
            let wrong = format!("That’s too much to keep at once. {fit}");
            return (wrong, Some("bars"));
        }
        CantKeep::InTheWay(stays) => {
            let who = name_of(people, stays.who.as_ref());
            let wrong = format!(
                "Not changed. {who} has edited those bars since. You can keep them somewhere else."
            );
            return (wrong, None);
        }
    };
    (wrong.into(), field)
}

/// `would_keep`, which changes nothing, or `keep`.
pub fn carry_out(
    number: u64,
    does: bool,
    ask: &Map<String, Json>,
    by: song::By,
    you: &Who,
    dawai: &mut impl Dawai,
) -> Answer {
    let now = dawai.stage().now().running;
    // Every refusal of a new press says its moment, so a box that opens after it asks from that press.
    let given = ask.get("moment").and_then(Json::as_f64);
    let given = given
        .map(Ticks::from_quarters)
        .filter(|moment| *moment <= now);
    let moment = (!ask.contains_key("of")).then(|| given.unwrap_or(now));
    let mut answer = match read(ask, now) {
        Err((wrong, field)) => Answer::not_kept(number, &wrong, field),
        Ok(press) if does => {
            let mut by = by;
            // Its line in What's happened says what it was, not what it did to the clips.
            if let Ok(keep) = dawai.would_press(&press) {
                by.title = Some(title(&keep, dawai));
            }
            match dawai.keep(&press, Ask::person(by)) {
                Ok((keep, asked)) => {
                    return Answer::kept(number, Some(asked.number), kept(&keep));
                }
                Err(NotKept::Cant(cant)) => match unchanged(&press, &cant, dawai) {
                    Some(first) => return Answer::kept(number, None, kept(&first)),
                    None => cannot(number, &press, &cant, dawai),
                },
                Err(NotKept::Refused(refused)) => {
                    Answer::refused(number, &refused, &Default::default(), you, dawai.people())
                }
            }
        }
        Ok(press) => {
            let would = match dawai.would_press(&press) {
                Ok(keep) => Ok(keep),
                Err(cant) => unchanged(&press, &cant, dawai).ok_or(cant),
            };
            match would {
                Ok(keep) => {
                    let mut said = kept(&keep);
                    // Told a place, it doesn't say whether there's one without, and a box has to know which choices it has.
                    if has_no_place(&press, dawai) {
                        said["jumped"] = true.into();
                    }
                    return Answer::kept(number, None, said);
                }
                Err(cant) => cannot(number, &press, &cant, dawai),
            }
        }
    };
    if let Some(moment) = moment {
        answer.by_itself["moment"] = moment.quarters().into();
    }
    answer
}

/// The keep that a change asks for again, as it is: the same bars in the same place. A box starts out that way, and then it
/// says what was done, and Keep does nothing. No place means where they were heard, which isn't the same if the first went
/// somewhere else.
fn unchanged(press: &KeepPress, cant: &CantKeep, dawai: &impl Dawai) -> Option<Keep> {
    let KeepPress::Instead { of, bars, at } = press else {
        return None;
    };
    let first = dawai.stage().can_change(*of)?;
    let are_those = match *bars {
        WhichBars::Last(bars) => bars == first.bars,
        // Only if the first didn't leave any newer bars out.
        WhichBars::Newest(bars) => bars == first.bars && first.top.is_none_or(|top| top.newer == 0),
        WhichBars::OfTheSong { .. } => false,
    };
    let is_same = are_those && at.map_or(!first.is_elsewhere, |at| at == first.at);
    (is_same && matches!(cant, CantKeep::NothingNew { .. })).then(|| first.clone())
}

/// Where a keep is in the song, such as "bars 12–19".
fn place_of(keep: &Keep, dawai: &impl Dawai) -> String {
    let map = dawai.stage().time_map();
    let bar = |at: Ticks| map.bar_beat(at).bar;
    let (first, last) = (bar(keep.at), bar(Ticks(keep.until.0 - 1)));
    match first == last {
        true => format!("bar {first}"),
        false => format!("bars {first}–{last}"),
    }
}

/// What a keep is called in What's happened.
fn title(keep: &Keep, dawai: &impl Dawai) -> String {
    let at = place_of(keep, dawai);
    // With newer bars left out, they aren't the last.
    let is_last = keep.top.is_none_or(|top| top.newer == 0);
    let which = match (is_last, keep.bars) {
        (true, 1) => "the last bar".into(),
        (true, bars) => format!("the last {bars} bars"),
        (false, 1) => "1 bar".into(),
        (false, bars) => format!("{bars} bars"),
    };
    format!("captured {which} as {at}")
}

fn has_no_place(press: &KeepPress, dawai: &mut impl Dawai) -> bool {
    let mut as_heard = press.clone();
    match &mut as_heard {
        KeepPress::New(wish) if wish.at.is_some() => wish.at = None,
        KeepPress::Instead { at, .. } if at.is_some() => *at = None,
        _ => return false,
    }
    matches!(
        dawai.would_press(&as_heard),
        Err(CantKeep::NeedsAPlace { .. })
    )
}

/// Why nothing changes when a keep that went somewhere else is to be where they were heard, and the song has them there
/// already. The first keep stays, and it says where.
fn written_there(press: &KeepPress, cant: &CantKeep, dawai: &impl Dawai) -> Option<String> {
    let KeepPress::Instead { of, at: None, .. } = press else {
        return None;
    };
    let first = dawai.stage().can_change(*of)?;
    (first.is_elsewhere && matches!(cant, CantKeep::NothingNew { .. })).then(|| {
        let stays = place_of(first, dawai);
        format!(
            "Those bars are already written where you heard them, so nothing would change there. What you captured stays at {stays}."
        )
    })
}

fn cannot(number: u64, press: &KeepPress, cant: &CantKeep, dawai: &impl Dawai) -> Answer {
    let (mut wrong, field) = why_not(cant, dawai.people());
    if let Some(there) = written_there(press, cant, dawai) {
        wrong = there;
    }
    let mut answer = Answer::not_kept(number, &wrong, field);
    if matches!(cant, CantKeep::NeedsAPlace { .. }) {
        answer.by_itself["needs_place"] = true.into();
    }
    answer
}

/// "Keep as notes": writes the last full loop of a clip's player into its clip, and stops the player at the same moment. If the
/// clip has just those notes already, it only stops, and there's no change.
pub fn keep_notes(
    number: u64,
    player: Option<Id>,
    mut by: song::By,
    you: &Who,
    dawai: &mut impl Dawai,
) -> Answer {
    let there = player.filter(|player| dawai.stage().song().records().get(*player).is_some());
    let Some(player) = there else {
        return Answer::cannot(number, "that player isn't in the song");
    };
    let change = match dawai.stage().notes_to_keep(player) {
        Ok(change) => change,
        Err(why) => {
            let why = match why {
                NoNotes::NotYet => "It hasn’t finished a loop yet.",
                NoNotes::OnlySettings => "It only moves settings, so it has no notes to keep.",
                NoNotes::NotRunning => "It isn’t running.",
                NoNotes::NotOnAClip => "It isn’t on a clip.",
                NoNotes::ClipIsGone => "Its clip isn’t in the song any more.",
            };
            return Answer::not_kept(number, why, None);
        }
    };
    let records = dawai.stage().song().records();
    let name = |id: Id| records.name(id).unwrap_or_default().to_string();
    let (its_name, clip) = (name(player), name(change.clip));
    by.title = Some(format!("converted {its_name} to notes in “{clip}”"));
    let mut made = None;
    dawai.draft(&mut |song| {
        let mut draft = song.draft();
        let done = draft.replace_notes(change.clone());
        made = Some(done.map(|()| draft.done().0));
    });
    let steps = match made.expect("a draft is made at once") {
        Ok(steps) => steps,
        Err(refusal) => {
            return Answer::refused(
                number,
                &refusal.into(),
                &Default::default(),
                you,
                dawai.people(),
            );
        }
    };
    let ask = Ask::person(by.clone()).at(When::Now);
    let went = match dawai.edit(steps, ask.ending(player)) {
        Ok(None) => {
            let stop = vec![Act::EndPlayer { player }];
            let stopped = dawai.performs(&format!("Stop {its_name}"), stop, Some(When::Now), by);
            stopped.map(|_| None)
        }
        Ok(Some(asked)) => Ok(Some(asked.number)),
        Err(refused) => Err(refused),
    };
    match went {
        Ok(change) => Answer::done(number, change, &Default::default()),
        Err(refused) => Answer::refused(number, &refused, &Default::default(), you, dawai.people()),
    }
}
