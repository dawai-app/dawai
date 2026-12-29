//! `export`, `stems` and `cancel`, and the lines `list` has about exports.
//!
//! The song's thread only reads what's asked, looks whether it can be done, and hands over a copy of the song. Everything
//! else is done on the agent's own thread, and the file is made on another one that goes on by itself.
use crate::NotHere;
use crate::about::{few, info};
use crate::hear::{self, MOST_BARS, NotLoaded, bar_ends, not_loaded};
use crate::look::values::Reading;
use crate::mcp::Turns;
use crate::names::Names;
use crate::performed::together;
use crate::places::plain;
use crate::players;
use crate::project::stems;
use crate::songs::{Asks, LONGEST, MOST_BYTES, a_sentence, check_name};
use crate::{
    Call, Depth, Exported, Exporter, Exporting, Finished, HowItIs, NewExport, Refusal, slow,
};
use serde_json::Value;
use song::{Id, Kind, Records, Who};
use stage::{InAFile, Stage};
use std::thread::sleep;
use std::time::{Duration, Instant};
use time::Ticks;

/// The most characters `list` has about exports, so that they fit in a reply after the songs.
const MOST_EXPORTS: usize = 1_900;

/// How often it looks how far an export is.
const LOOKS: Duration = Duration::from_millis(20);

/// How long `cancel` waits for an export to stop.
const STOPS: Duration = Duration::from_secs(2);

/// What's to be exported, for an agent or a person.
pub struct WantsExport {
    /// With `.wav` or without. If there's none it's called after the song.
    pub name: Option<String>,
    /// A folder with a file for each track, and not one file of the whole mix.
    pub stems: bool,
    /// The first bar and the last, as `17-24`. All of the song without it.
    pub bars: Option<String>,
    pub depth: Depth,
    /// Samples a second: 48,000 or 44,100.
    pub rate: u32,
    /// The number of a folder that the person picked for exports. An agent can't name one: theirs go into `Exports`.
    pub folder: Option<u64>,
}

/// Why nothing is exported.
#[derive(Debug)]
pub struct NoExport {
    for_agents: Refusal,
    for_a_person: String,
    /// `name` or `bars`, if it's about one of them.
    pub field: Option<&'static str>,
}

impl From<Refusal> for NoExport {
    fn from(refusal: Refusal) -> NoExport {
        NoExport {
            for_a_person: refusal.wrong.clone(),
            for_agents: refusal,
            field: None,
        }
    }
}

impl NoExport {
    /// What the program says of it, in a sentence or two.
    fn because(why: &str) -> NoExport {
        let (wrong, fix) = why.split_once(". ").unwrap_or((why, "Tell the person"));
        NoExport {
            for_a_person: why.into(),
            ..Refusal::new(wrong, fix).into()
        }
    }

    fn about(field: &'static str) -> impl Fn(Refusal) -> NoExport {
        move |refusal| NoExport {
            field: Some(field),
            ..refusal.into()
        }
    }

    /// In whole sentences.
    pub fn for_a_person(&self) -> String {
        format!("{}.", a_sentence(self.for_a_person.trim_end_matches('.')))
    }
}

/// What the song's thread hands over.
struct Ready {
    exporter: Box<dyn Exporter>,
    records: Records,
    name: String,
    /// The first and the last bar, if only some were asked for.
    some: Option<(i64, i64)>,
    /// The number of the first bar that's exported.
    first: i64,
    ends: Vec<f64>,
    stems: Option<Vec<(Id, String)>>,
    by: Who,
    /// What the one who asks is called.
    by_name: String,
    /// What sounds different now from what will be in it, or nothing.
    apart: String,
    /// What hasn't landed and is in it, or nothing.
    waiting: String,
}

/// Takes an export on, and doesn't wait for it. The rules are the same for an agent and the person.
pub fn begin_export(asks: &impl Asks, wants: WantsExport) -> Result<Box<dyn Exporting>, NoExport> {
    let WantsExport {
        name,
        stems,
        bars,
        depth,
        rate,
        folder,
    } = wants;
    if ![44_100, 48_000].contains(&rate) {
        return Err(NoExport::because("dawai exports at 44.1 or 48 kHz"));
    }
    let name = name.map(|name| without_wav(&name).to_string());
    if let Some(name) = &name {
        check_name(name).map_err(|refusal| NoExport {
            for_a_person: match name.trim().is_empty() {
                true => "Give it a name".into(),
                false => refusal.wrong.clone(),
            },
            ..NoExport::about("name")(refusal)
        })?;
    }

    let ready = asks.turn(move |call| ready(call, name, bars.as_deref(), stems))??;
    let Ready {
        exporter,
        records,
        name,
        some,
        first,
        ends,
        stems,
        by,
        by_name,
        apart,
        waiting,
    } = ready;
    let what = match some {
        None => "all of the song".to_string(),
        Some((one, last)) if one == last => format!("bar {one}"),
        Some((one, last)) => format!("bars {one}-{last}"),
    };
    let bars = ends.len();
    let is_stems = stems.is_some();
    let asked = NewExport {
        name,
        stems,
        depth,
        rate,
        folder,
        bars: ends,
        some,
        by,
        by_name,
        says: Box::new(move |made| {
            let form = form_name(depth, rate);
            let said = match is_stems {
                true => stems::says(made, &Names::new(&records), &what, &form),
                false => says(made, &what, &form, (first, bars)),
            };
            Finished {
                said: with_the_rest(said, made, &records, [&apart, &waiting]),
                seconds: made.seconds,
                over: made.over,
                silent: runs(&made.silent, first),
                files: is_stems.then_some(made.stems.len()),
                still_sounding: made.still_sounding,
                broke: hear::broken_names(&records, made.off.clone()),
            }
        }),
    };
    exporter.begin(asked).map_err(|why| NoExport::because(&why))
}

/// `stems`: a folder with a file for each track, and not one file of the whole mix.
pub(super) fn export(turns: &Turns, stems: bool) -> Result<String, Refusal> {
    let text = |field| turns.fields.get(field).and_then(Value::as_str);
    let (depth, rate) = text("as").map_or(Ok((Depth::Int24, 48_000)), form)?;
    let wants = WantsExport {
        name: text("name").map(String::from),
        stems,
        bars: text("bars").map(String::from),
        depth,
        rate,
        folder: None,
    };
    let export = begin_export(turns, wants).map_err(|no| no.for_agents)?;

    // As long as `hear` takes at most, counted from the call.
    let until = turns.until - slow::MOST.saturating_sub(hear::MOST);
    loop {
        let done = match export.how() {
            HowItIs::Done(done) => return Ok(done.said),
            HowItIs::Failed(why) => return Err(failed(&export.name(), &why)),
            HowItIs::Cancelled { by } => return Ok(cancelled(&export.name(), by.as_ref())),
            HowItIs::Going { done } => done,
            HowItIs::Waiting => 0.0,
        };
        // Whoever has gone isn't waited for, and the export goes on. If dawai is closing it's stopped, and this says so.
        turns.goes_on()?;
        if Instant::now() >= until {
            return Ok(format!(
                "Still exporting {}, {} % done. It goes on by itself. Before you say it's done, look with {{\"do\": \"list\"}}.",
                export.name(),
                percent(done)
            ));
        }
        sleep(LOOKS);
    }
}

/// On the song's thread, and quick.
fn ready(
    call: &mut Call,
    name: Option<String>,
    bars: Option<&str>,
    stems: bool,
) -> Result<Ready, NoExport> {
    let records = call.dawai.stage().song().records().clone();
    let names = Names::new(&records);
    let stretch = bars.map(|text| names.bars().read_stretch(text));
    let stretch = stretch.transpose().map_err(NoExport::about("bars"))?;
    let some =
        stretch.map(|(from, to)| (names.bars().bar(from), names.bars().bar(Ticks(to.0 - 1))));
    if let Some((first, last)) = some
        && last - first >= MOST_BARS
    {
        return Err(NoExport::about("bars")(Refusal::new(
            "That's more than dawai can export as bars at once",
            "Leave \"bars\" out for the whole song, or use fewer",
        )));
    }
    let time = |clip: &song::Record, field| clip.get(field).and_then(song::Value::time);
    let clips_end = records
        .of(Kind::Clip)
        .filter_map(|(_, clip)| Some(time(clip, "at")?.0 + time(clip, "for")?.0))
        .max();
    let Some(clips_end) = clips_end else {
        return Err(Refusal::new(
            "There's nothing on the timeline, so there's nothing to export",
            "Put a clip on it with \"at\"",
        )
        .into());
    };
    let tracks: Vec<Id> = records.of(Kind::Track).map(|(id, _)| id).collect();
    let lacks = not_loaded(&*call.dawai, &records, &tracks);
    // One that won't come by itself goes first: waiting doesn't help there.
    let is_coming = |one: &&NotLoaded| matches!(one.why, None | Some(NotHere::Loading));
    if let Some(one) = lacks.iter().find(|one| !is_coming(one)).or(lacks.first()) {
        let (name, is) = (&one.name, one.is());
        let fix = match is_coming(&one) {
            true => "Try again in a moment",
            false => "Ask the person to look at it",
        };
        return Err(Refusal::new(
            format!("The recording \"{name}\" {is}, so it would be silent in the file"),
            fix,
        )
        .into());
    }
    let from = stretch.map_or(Ticks(0), |(from, _)| from);
    let (first, last) = some.unwrap_or_else(|| (1, names.bars().bar(Ticks(clips_end - 1))));
    // A whole song with more bars than `bar_ends` counts gets no line about silent ones: it would be about some of them.
    // Which bars are silent isn't said for stems.
    let ends = match last - first < MOST_BARS && !stems {
        true => bar_ends(&names, from, (first, last)),
        false => vec![],
    };
    let name = name.unwrap_or_else(|| {
        let name = file_called(records.name(Id::SONG).unwrap_or_default(), "Song");
        match stems {
            true => format!("{name} stems"),
            false => name,
        }
    });
    let set = stems.then(|| stems::stems(&names, &name)).transpose()?;
    let waiting = hear::waiting(call.dawai.stage()).trim().to_string();
    let stage = call.dawai.stage();
    let left_out = stage.left_out_of_a_file(stretch, stems);
    let file = if stems { "files" } else { "file" };
    let left_out = players::left_out(&names, &left_out, file, "export");
    let lines = [apart(stage, &names, stems), left_out.unwrap_or_default()];
    let apart = lines.join("\n").trim().to_string();
    let exporter = call.dawai.exporter(stretch, stems);
    let exporter = exporter.map_err(|why| NoExport::because(&why))?;
    Ok(Ready {
        exporter,
        name,
        some,
        first,
        ends,
        stems: set,
        by: call.by.clone(),
        by_name: call.name.to_string(),
        apart,
        waiting,
        records,
    })
}

/// Which settings sound different now from what the file has: a line for those with their automation off, and one for the
/// others that a hand, a ramp or a player has moved.
fn apart(stage: &Stage, names: &Names, stems: bool) -> String {
    let all = stage.apart_from_a_file(stems);
    let these = |is| all.iter().filter(move |one| one.in_a_file == Some(is));
    let called = |is| -> Vec<String> {
        let these = these(is);
        these
            .map(|one| names.setting(one.node, &one.setting))
            .collect()
    };
    let mut lines = vec![];
    let off = called(InAFile::Curve);
    if !off.is_empty() {
        let has = if off.len() == 1 {
            "has its"
        } else {
            "have their"
        };
        lines.push(format!(
            "{} {has} automation off now. The file has the automation.",
            together(&off)
        ));
    }
    let moved = called(InAFile::Stored);
    if let [one] = &moved[..] {
        let stored = these(InAFile::Stored).find_map(|one| {
            let setting = info(names.records, one.node)?.setting(&one.setting);
            let value = names
                .records
                .value(one.node, &format!("set.{}", one.setting));
            Some(Reading::of(names.records).value(setting, value.as_ref()))
        });
        let stored = stored.unwrap_or_default();
        lines.push(format!(
            "{one} was moved while playing. The file has the song's own value, {stored}."
        ));
    } else if !moved.is_empty() {
        lines.push(format!(
            "{} were moved while playing. The file has the song's own values.",
            together(&moved)
        ));
    }
    lines.join("\n")
}

/// What `as` asks for: how each value is written, and samples a second.
fn form(text: &str) -> Result<(Depth, u32), Refusal> {
    let words = plain(text);
    let (depth, rate) = match words.strip_suffix("44.1 khz") {
        Some(depth) => (depth, 44_100),
        None => (words.strip_suffix("48 khz").unwrap_or(&words), 48_000),
    };
    let depth = Depth::called(depth.trim()).ok_or_else(|| {
        Refusal::new(
            format!("dawai can't export as {:?}", text.trim()),
            "Use \"24-bit\", \"16-bit\" or \"32-bit float\", with \"44.1 kHz\" after it if wanted",
        )
    })?;
    Ok((depth, rate))
}

/// Without `.wav` at its end, if it has it.
fn without_wav(name: &str) -> &str {
    let at = name.len().saturating_sub(4);
    match name.get(at..) {
        Some(end) if end.eq_ignore_ascii_case(".wav") => &name[..at],
        _ => name,
    }
}

/// The name of the song, or of a track, as a file can have it. `otherwise` if nothing is left of it.
pub(super) fn file_called(name: &str, otherwise: &str) -> String {
    let mut kept = String::new();
    for letter in name.chars() {
        let letter = match letter {
            '/' | '\\' | ':' => '-',
            other if other.is_control() => '-',
            other => other,
        };
        let is_full =
            kept.chars().count() == LONGEST || kept.len() + letter.len_utf8() > MOST_BYTES;
        if is_full {
            break;
        }
        kept.push(letter);
    }
    match kept.trim_matches(['.', ' ']) {
        "" => otherwise.into(),
        kept => kept.into(),
    }
}

/// `24-bit 48 kHz`.
fn form_name(depth: Depth, rate: u32) -> String {
    let rate = match rate {
        44_100 => "44.1 kHz",
        _ => "48 kHz",
    };
    format!("{} {rate}", depth.name())
}

/// `1:05`.
pub(super) fn seconds(seconds: f64) -> String {
    let seconds = seconds.round() as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What came of it, once the file is there.
fn says(made: &Exported, what: &str, form: &str, (first, bars): (i64, usize)) -> String {
    let name = made.file.file_name().unwrap_or_default().to_string_lossy();
    let mut said = format!(
        "Exported {name}: {what}, {} long, {form}.\n{}",
        seconds(made.seconds),
        made.file.display()
    );
    if let Some(line) = silent(&made.silent, first, bars) {
        said += &format!("\n{line}");
    }
    if made.over > 0 {
        let were = match made.over {
            1 => "1 sample went over 0 dB and was".to_string(),
            over => format!("{over} samples went over 0 dB and were"),
        };
        said += &format!(
            "\n{were} cut off there. Turn Master down, or export \"as\": \"32-bit float\" to keep them."
        );
    }
    if made.still_sounding {
        said += "\nIt never went quiet, so it fades out 30 s after the last clip.";
    }
    said
}

/// And what's said of every export: what broke on the way, and what was known when it was asked for.
fn with_the_rest(
    mut said: String,
    made: &Exported,
    records: &Records,
    [apart, waiting]: [&str; 2],
) -> String {
    let broke = hear::broken_words(records, made.off.clone());
    for line in [broke.trim(), apart, waiting] {
        if !line.is_empty() {
            said += &format!("\n{line}");
        }
    }
    said
}

/// Which bars these are, as the first and the last of each run of them. `silent` counts from 0, which is bar `first`.
fn runs(silent: &[usize], first: i64) -> Vec<(i64, i64)> {
    let mut runs: Vec<(i64, i64)> = vec![];
    for bar in silent.iter().map(|bar| first + *bar as i64) {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == bar => *last = bar,
            _ => runs.push((bar, bar)),
        }
    }
    runs
}

/// `Bars 5-6 are silent.`, or nothing. `silent` counts from 0, which is bar `first`, of `bars`.
fn silent(silent: &[usize], first: i64, bars: usize) -> Option<String> {
    if silent.is_empty() {
        return None;
    }
    if silent.len() == bars {
        return Some("All of it is silent.".into());
    }
    let runs: Vec<String> = runs(silent, first)
        .into_iter()
        .map(|(one, last)| match one == last {
            true => one.to_string(),
            false => format!("{one}-{last}"),
        })
        .collect();
    Some(match silent.len() {
        1 => format!("Bar {} is silent.", runs[0]),
        _ => format!("Bars {} are silent.", few(&runs)),
    })
}

fn percent(done: f64) -> u32 {
    (done * 100.0).clamp(0.0, 99.0) as u32
}

pub(super) fn failed(name: &str, why: &str) -> Refusal {
    Refusal::new(
        format!("{name} couldn't be exported: {why}. Nothing of it is left"),
        "Tell the person",
    )
}

/// An agent that isn't told it was the person would only export it again.
fn cancelled(name: &str, by: Option<&Who>) -> String {
    match by.is_some_and(Who::is_person) {
        true => format!(
            "The person cancelled {name}. Nothing of it is left. Don't export it again unless they ask."
        ),
        false => format!("Cancelled {name}. Nothing of it is left."),
    }
}

/// The exports as `list` has them, under their own heading, or nothing.
pub(super) fn lines(call: &mut Call) -> Vec<String> {
    let all = call.dawai.exports();
    let mut lines: Vec<(String, bool)> = all
        .iter()
        .map(|one| {
            let name = one.name();
            let is_picked = one.is_in_a_picked_folder();
            let going = |how: String| {
                let by = whose(call, &**one);
                let into = if is_picked {
                    " in a folder the person chose"
                } else {
                    ""
                };
                format!("Exporting {name}{into} for {by}: {how}")
            };
            let how = one.how();
            let ended = how.has_ended();
            let line = match how {
                HowItIs::Waiting => going("waiting for the one before it".into()),
                HowItIs::Going { done } => going(format!("{} % done", percent(done))),
                HowItIs::Done(done) => {
                    let said = done.said.lines().next().unwrap_or_default();
                    let place = if is_picked {
                        " It's in a folder the person chose."
                    } else {
                        ""
                    };
                    format!("{said}{place}")
                }
                HowItIs::Failed(why) => failed(&name, &why).wrong,
                HowItIs::Cancelled { by } => cancelled(&name, by.as_ref()),
            };
            (line, ended)
        })
        .collect();
    if lines.is_empty() {
        return vec![];
    }
    // The oldest that have ended are left out first.
    let long = |lines: &[(String, bool)]| {
        let each = lines.iter().map(|(line, _)| line.chars().count() + 1);
        each.sum::<usize>()
    };
    while long(&lines) > MOST_EXPORTS {
        let Some(at) = lines.iter().position(|(_, ended)| *ended) else {
            break;
        };
        lines.remove(at);
    }
    let heading = [String::new(), "Exports:".into()];
    let lines = lines.into_iter().map(|(line, _)| line);
    heading.into_iter().chain(lines).collect()
}

/// Who asked for it. It may have been asked for in another song, which doesn't know them.
fn whose(call: &Call, one: &dyn Exporting) -> String {
    match one.by() == *call.by {
        true => format!("{} (you)", one.by_name()),
        false => one.by_name(),
    }
}

pub(super) fn cancel(turns: &Turns) -> Result<String, Refusal> {
    let name = turns.fields.get("name").and_then(Value::as_str);
    let name = name.ok_or_else(|| {
        Refusal::new(
            "`cancel` needs `name`, the export to stop",
            "{\"do\": \"list\"} has their names",
        )
    })?;
    let asked = name.to_string();
    let found = turns.turn(move |call| mine(call, &asked).map(|one| (one, call.by.clone())))?;
    let (export, by) = found?;
    export.cancel(Some(&by));
    let until = turns.until.min(Instant::now() + STOPS);
    loop {
        match export.how() {
            HowItIs::Waiting | HowItIs::Going { .. } => {}
            HowItIs::Done(_) => return Err(is_done(&export.name())),
            // Nothing of one that failed is left either.
            HowItIs::Failed(_) => return Ok(cancelled(&export.name(), None)),
            HowItIs::Cancelled { by } => return Ok(cancelled(&export.name(), by.as_ref())),
        }
        turns.goes_on()?;
        if Instant::now() >= until {
            return Ok(format!("{} is being cancelled.", export.name()));
        }
        sleep(LOOKS);
    }
}

/// The export with this name that's still going and that this agent asked for. A folder of stems and a file can be called
/// the same but for the file's ending, so the exact name goes first.
fn mine(call: &mut Call, asked: &str) -> Result<Box<dyn Exporting>, Refusal> {
    let mut all = call.dawai.exports();
    // Of one that failed or was cancelled nothing is left, so another can have its name by now.
    all.retain(|one| !matches!(one.how(), HowItIs::Failed(_) | HowItIs::Cancelled { .. }));
    let is_exact = |one: &dyn Exporting| one.name().to_lowercase() == asked.to_lowercase();
    if all.iter().any(|one| is_exact(&**one)) {
        all.retain(|one| is_exact(&**one));
    }
    let wanted = without_wav(asked).to_lowercase();
    let mut done = None;
    let mut theirs = None;
    for one in all {
        if without_wav(&one.name()).to_lowercase() != wanted {
            continue;
        }
        match one.how() {
            HowItIs::Waiting | HowItIs::Going { .. } if one.by() == *call.by => return Ok(one),
            HowItIs::Waiting | HowItIs::Going { .. } => theirs = Some((one.name(), one.by_name())),
            HowItIs::Done(_) => done = Some(one.name()),
            HowItIs::Failed(_) | HowItIs::Cancelled { .. } => {}
        }
    }
    if let Some((name, by)) = theirs {
        return Err(Refusal::new(
            format!("{name} is {by}'s export, and you can only cancel your own"),
            format!("Ask {by}, or leave it"),
        ));
    }
    Err(done.map_or_else(
        || {
            Refusal::new(
                format!("Nothing called {asked:?} is being exported"),
                "Use {\"do\": \"list\"} to see what is",
            )
        },
        |name| is_done(&name),
    ))
}

fn is_done(name: &str) -> Refusal {
    Refusal::new(
        format!("{name} is done already, so there's nothing to cancel"),
        // Every file has its ending, and a folder of stems has none.
        match without_wav(name) == name {
            true => "The files stay",
            false => "The file stays",
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_gives_its_export_a_name_that_stays_in_the_folder() {
        assert_eq!(file_called("../x: y", "Song"), "-x- y");
        assert!(check_name(&file_called("../x: y", "Song")).is_ok());
        assert_eq!(file_called("", "Song"), "Song");
    }
}
