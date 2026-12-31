//! What was measured, in words. It never says whether that's good.
use super::NotLoaded;
use super::in_time::{Broken, Shape};
use super::push::{Aimed, Push, Reach};
use super::side;
use crate::about::{IN_TUNE, counted, few};
use crate::{MOST, NotHere};
use measure::{Clash, Note, Numbers, Side, Swing};
use song::NoteNames;

/// Under the numbers in every reply: an agent has no other place to learn what they mean.
pub const MEANS: &str = "Balance is the share in 20-60, 60-250, 250-500, 500-2,000, 2,000-6,000 and over 6,000 Hz, in dB: 0 is all of the sound, -3 is half. Brightness is an average. Width: 0 % is mono, 50 % is one side only or two unrelated sides, 100 % is two opposite sides.";

/// More of it, once it's said how a track moves.
const MOVES: &str = " Moves is how many dB each of those six ranges goes down and comes back while a note is held; - is too quiet to tell. Movement slower than the notes doesn't show: measure one long `note` for that, such as \"C2 16\".";

/// The same under some bars. If it isn't said how a track moves, it says how to see that.
pub fn means_for_bars(all: &[Track]) -> String {
    let hint = match all {
        [track] if track.moves().is_some() => return format!("{MEANS}{MOVES}"),
        // Others go into it, so no note of its own tells how it moves.
        [track] if track.is_fed => return MEANS.into(),
        [_] => "measure one long `note`, such as \"C2 16\"",
        _ => "name one track in `what`, or measure one long `note`",
    };
    let average = "Brightness is an average";
    let more = format!("{average}: to see how it moves within a sound, {hint}");
    MEANS.replace(average, &more)
}

/// One track, as it was heard by itself.
#[derive(Clone, Debug)]
pub struct Track {
    pub name: String,
    pub numbers: Numbers,
    /// What's said if nothing is heard of it, from `silence::why`.
    pub why_silent: String,
    /// How many it plays, the lowest and the highest. Nothing for one that plays none.
    pub notes: Option<(usize, i64, i64)>,
    /// How many of those begin with a kick's note. Nothing if the song has no kick, or all it plays is the kick.
    pub on_kick: Option<usize>,
    /// Where each separate piece of it begins and ends, in seconds. None unless it's the only track listened to.
    pub pieces: Vec<(f64, f64)>,
    /// How it moves while a note is held. None unless it's the only track listened to, and holds one for long enough.
    pub swing: Option<Swing>,
    /// How many semitones brighter it gets along the bars, or duller below 0. None unless it's the only track listened to, and
    /// clearly does.
    pub brighter: Option<f64>,
    /// Where it is between left and right, if that isn't simply the middle.
    pub side: Option<Side>,
    /// Where it is in each part of the bars, for the only track listened to, if it moves.
    pub by_part: Option<String>,
    /// Other tracks go into it.
    pub is_fed: bool,
    /// How the song's key spells them.
    pub spelled: NoteNames,
    pub goes_nowhere: bool,
}

/// All of it. `all` are the tracks that get a line, and `rest` is the line about the others. If there are more tracks than
/// fit, it's cut at a whole one, and says how to hear the rest.
pub fn reply(
    first: &str,
    master: &str,
    numbers: &Numbers,
    (all, rest_line): (&[Track], &str),
    clashes: &str,
    along: &str,
    after: &str,
) -> String {
    let together = together(master, numbers);
    let by_itself = "Each track by itself, after its level:";
    let whole = |shown: usize| {
        let (shown, rest) = all.split_at(shown);
        let mut text = format!("{first}\n{together}{clashes}{along}");
        if !shown.is_empty() {
            text += &format!("\n\n{by_itself}\n{}", tracks(shown));
        }
        if let [next, ..] = rest {
            let more = counted(rest.len(), "more track");
            let name = &next.name;
            text += &format!(
                "\n{more} don't fit here, from {name} on. To hear them, name them in `what`."
            );
        }
        text += rest_line;
        let mut means = means_for_bars(all) + &sides_means(shown);
        if !along.is_empty() {
            means = format!("{means} {}", super::along::MEANS);
        }
        format!("{text}{after}\n\n{means}")
    };
    let mut shown = all.len();
    while shown > 0 && whole(shown).chars().count() >= MOST {
        shown -= 1;
    }
    whole(shown)
}

/// What goes under the numbers if a line says where its track is, or was.
fn sides_means(all: &[Track]) -> String {
    let heard = || all.iter().filter(|track| !track.numbers.silent);
    if !heard().any(|track| track.side.is_some() || track.by_part.is_some()) {
        return String::new();
    }
    let moves = |track: &Track| matches!(track.side, Some(Side::Goes { .. } | Side::Moves { .. }));
    let wanders = heard().any(|track| track.by_part.is_some() && !moves(track));
    let wanders = if wanders { side::WANDERS } else { "" };
    format!("{}{wanders}", side::MEANS_AFTER)
}

/// One note through one track.
pub fn note(
    first: &str,
    master: &str,
    track: &Track,
    together_numbers: &Numbers,
    shape: Option<String>,
    after: &str,
) -> String {
    let together = together(master, together_numbers);
    let shape = shape.map_or(String::new(), |shape| format!("\n{shape}"));
    let tracks = tracks(std::slice::from_ref(track));
    let more = track.moves().map_or("", |_| MOVES);
    let sides = sides_means(std::slice::from_ref(track));
    format!("{first}\n{tracks}\n{together}{shape}{after}\n\n{MEANS}{more}{sides}")
}

/// One that falls by less than this stays about as loud.
const FALLS: f64 = 1.0; // dB

/// Under this, its windows are longer than the sound is.
pub(super) const SHORT: f64 = 0.17; // seconds

/// `It's loudest 8 ms in, and rings for 240 ms after the note ends.` Nothing if it's never heard. `ends` is when the note does, and
/// `note` what's known of it while it's held.
pub fn shape(shape: &Shape, ends: f64, note: &Note) -> Option<String> {
    let over = shape.over?;
    let loudest = long(shape.loudest);
    let after = over - ends;
    let then = if shape.still_sounds {
        let most = long(shape.all - ends);
        format!("still rings {most} after the note ends, where this stops")
    } else if after >= 0.001 {
        format!("rings for {} after the note ends", long(after))
    } else if after > -0.001 {
        "over as the note ends".into()
    } else {
        format!("over after {}, before the note ends", long(over))
    };
    let held = note
        .falls
        .filter(|_| after > -0.001)
        .map(|falls| match falls.by >= FALLS {
            true => format!(
                "While it's held it settles {} dB below its loudest, and is halfway there {} in.",
                tenths(falls.by),
                long(falls.halfway)
            ),
            false => "After that it stays about as loud while it's held.".into(),
        });
    // What happens while it's held comes before what happens once it's let go.
    let mut line = match held {
        None => format!("It's loudest {loudest} in, and {then}."),
        Some(held) => {
            let it = if then.starts_with("over") {
                "It's"
            } else {
                "It"
            };
            format!("It's loudest {loudest} in. {held} {it} {then}.")
        }
    };
    if over < SHORT {
        line += " It's very short, so its brightness and balance are rough.";
    }
    Some(line)
}

/// Brightness that moves by less than this stays about the same.
const STEADY: f64 = 1.15;
/// If it starts this near its brightest, that's where it's brightest.
const AS_BRIGHT: f64 = 0.98;

/// A line for the brightness and one for the pitch. Nothing for a silent note.
pub fn moves(note: &Note, spelled: NoteNames) -> String {
    let Some(moves) = note.brightness else {
        return String::new();
    };
    let [start, top, settled] = [moves.start, moves.top, moves.settled].map(hertz);
    let brightness = if moves.top <= moves.start.min(moves.settled) * STEADY {
        format!("stays at about {settled}")
    } else if moves.start >= moves.top * AS_BRIGHT {
        format!("is {start} as it starts, which is its brightest, and {settled} once it settles")
    } else {
        let at = long(moves.top_at);
        format!(
            "is {start} as it starts, {top} at its brightest, {at} in, and {settled} once it settles"
        )
    };
    let pitch = match note.pitch {
        None => "It has no clear pitch, like most drums, noise and chords".into(),
        Some(pitch) => {
            let name = spelled.write(pitch.note.into());
            let cents = whole(pitch.cents.abs());
            match pitch.cents {
                off if off.abs() <= IN_TUNE => format!("Its pitch is {name}"),
                off if off > 0.0 => format!("Its pitch is {cents} cents above {name}"),
                _ => format!("Its pitch is {cents} cents below {name}"),
            }
        }
    };
    format!("\nIts brightness {brightness}.\n{pitch}.")
}

/// `240 ms`, and from a second on `1.2 s`.
fn long(seconds: f64) -> String {
    let ms = (seconds * 1_000.0).round();
    match ms < 1_000.0 {
        true => format!("{ms} ms"),
        false => format!("{} s", tenths(seconds)),
    }
}

/// For one note of a track that has automation.
pub fn left_out(name: &str) -> String {
    format!(
        "\n\n{name} has automation, and it's left out here: each setting is as it's set. To hear it with that, use `bars`."
    )
}

/// The line about the push that reaches `aim`. Nothing if there's no loudness to start from, which the reply has said.
pub(super) fn push(
    aimed: &Aimed,
    now: Option<f64>,
    found: &Push,
    broke: &[Broken],
) -> Option<String> {
    let Aimed {
        aim,
        name,
        set,
        written,
        ..
    } = aimed;
    // With its sign, as `edit` can be sent it.
    let db = |push: f64| match push > 0.0 {
        true => format!("+{}", written.write(push)),
        false => written.write(push),
    };
    let (push, loudness, how) = match *found {
        Push::Found {
            push,
            loudness,
            how,
        } => (push, loudness, how),
        Push::Broke(_) => {
            let names = some(broke);
            return Some(format!(
                "No push was found, because {names} broke while it was tried. If you've just changed it, undo that. Otherwise remove it."
            ));
        }
        Push::Nothing | Push::OutOfTime => return None,
    };
    let lufs = |x: f64| format!("{:.1}", (x * 10.0).round() / 10.0 + 0.0);
    // What was measured is never rounded to look like the aim.
    let exact = lufs(loudness) == lufs(*aim) && ((aim * 10.0).round() - aim * 10.0).abs() < 1e-9;
    let is = lufs(loudness);
    let near = match exact {
        true => format!("{is} LUFS"),
        false => format!("{is} LUFS, within 0.1 of {aim}"),
    };
    let was = |now: f64| format!("(now {}, {} LUFS)", db(*set), lufs(now));
    let now = now.map(was)?;
    Some(match how {
        Reach::Reached if push == *set => {
            format!("{name} is right as it is: {} gives {near}", db(push))
        }
        Reach::Reached => {
            let verb = if exact { "reaches" } else { "gives" };
            format!("{name} {} {verb} {near} {now}", db(push))
        }
        Reach::CantReach => format!(
            "{name} can't reach {} LUFS. The closest is {}, {is} LUFS {now}",
            lufs(*aim),
            db(push)
        ),
        Reach::NotFound => format!(
            "{name} {} gives {is} LUFS, the closest in 8 tries. Another push may still reach {} LUFS {now}",
            db(push),
            lufs(*aim)
        ),
    })
}

/// At most three names of nodes, and how many more.
fn some(broken: &[Broken]) -> String {
    let mut names: Vec<String> = broken.iter().map(|one| one.name.clone()).collect();
    if names.len() > 3 {
        let more = names.split_off(3).len();
        names.push(format!("{more} more"));
    }
    few(&names)
}

/// The nodes that broke on the way, or nothing. Each broke by itself: the engine looks at every node before the next one gets
/// its sound.
pub fn broken(broken: &[Broken]) -> String {
    let [was, it] = match broken.len() {
        0 => return String::new(),
        1 => ["was", "it"],
        _ => ["were", "them"],
    };
    let names = some(broken);
    format!(
        "\n\n{names} broke while this played and {was} switched off, so the numbers are without {it} from there on. If you've just changed {it}, undo that. Otherwise remove {it}."
    )
}

/// The recordings that dawai hasn't loaded, or nothing.
pub fn missing(not_loaded: &[NotLoaded]) -> String {
    silent_in(not_loaded, "here").map_or(String::new(), |says| format!("\n\n{says}."))
}

/// `The recording "break" is missing, so it's silent here`
pub(crate) fn silent_in(not_loaded: &[NotLoaded], here: &str) -> Option<String> {
    Some(match not_loaded {
        [] => return None,
        [one] => format!(
            "The recording \"{}\" {}, so it's silent {here}",
            one.name,
            one.is()
        ),
        some => format!("These recordings are silent {here}: {}", with_why(some)),
    })
}

/// `"break" (missing) and "my kick" (still loading)`
pub fn with_why(not_loaded: &[NotLoaded]) -> String {
    let each = not_loaded.iter().map(|one| {
        let why = one.why.as_ref().map_or("not loaded", NotHere::word);
        format!("\"{}\" ({why})", one.name)
    });
    few(&each.collect::<Vec<_>>())
}

/// `Together, as it leaves Master: loudness -14.2 LUFS, …`
pub fn together(master: &str, numbers: &Numbers) -> String {
    let mut line = format!("Together, as it leaves {master}: ");
    line += &measured(numbers, true).unwrap_or("silent".into());
    if numbers.over > 0 {
        line += &format!(", {} over 0 dB, so it clips", samples(numbers.over));
    }
    line
}

/// The notes of one track that don't sound where they're written.
pub struct OffTime {
    pub name: String,
    /// How many were looked at.
    pub notes: usize,
    /// Where each late one is written, and how many seconds late it is.
    pub late: Vec<(String, f64)>,
    /// Where each that makes no sound is written.
    pub silent: Vec<String>,
    /// How many it isn't clear of.
    pub unclear: usize,
}

/// How many tracks get a line, and how many places of each kind are told.
const OFF_TRACKS: usize = 8;
const OFF_PLACES: usize = 3;

/// The lines about notes that start late or make no sound, or nothing. It's a number, never a judgement.
pub fn timing(all: &[OffTime]) -> String {
    if all.is_empty() {
        return String::new();
    }
    let mut lines =
        "\n\nNotes that don't sound where they're written (those at the same moment count as one):"
            .to_string();
    for track in all.iter().take(OFF_TRACKS) {
        lines += &format!("\n{}: {}", track.name, off(track));
    }
    if let more @ 1.. = all.len().saturating_sub(OFF_TRACKS) {
        let more = counted(more, "more track");
        lines += &format!("\nAnd {more}. To see them, name them in `what`.");
    }
    lines
}

/// `1 of 8 starts 24 ms late, at 17|3, and for 3 it isn't clear`
fn off(track: &OffTime) -> String {
    let of = track.notes;
    let mut parts = vec![];
    let by = track.late.iter().map(|(_, by)| (by * 1_000.0).round());
    let least = by.clone().reduce(f64::min);
    if let (Some(least), Some(most)) = (least, by.reduce(f64::max)) {
        let many = track.late.len();
        let start = if many == 1 { "starts" } else { "start" };
        let by = match least == most {
            true => whole(least),
            false => format!("{} to {}", whole(least), whole(most)),
        };
        let places: Vec<&String> = track.late.iter().map(|(place, _)| place).collect();
        let places = at(&places);
        parts.push(format!("{many} of {of} {start} {by} ms late, at {places}"));
    }
    if !track.silent.is_empty() {
        let many = track.silent.len();
        let make = if many == 1 { "makes" } else { "make" };
        // After the late ones it's already said of how many.
        let of = match parts.is_empty() {
            true => format!(" of {of}"),
            false => String::new(),
        };
        let places: Vec<&String> = track.silent.iter().collect();
        parts.push(format!("{many}{of} {make} no sound, at {}", at(&places)));
    }
    let mut line = parts.join(". ");
    if track.unclear > 0 {
        line += &format!(", and for {} it isn't clear", track.unclear);
    }
    line
}

/// The first few places, and how many more.
fn at(places: &[&String]) -> String {
    let mut told: Vec<String> = places
        .iter()
        .take(OFF_PLACES)
        .map(|&place| place.clone())
        .collect();
    if let more @ 1.. = places.len().saturating_sub(OFF_PLACES) {
        told.push(format!("{more} more"));
    }
    few(&told)
}

/// The line for tracks that play notes and are left out of the clashes, or nothing.
pub fn not_compared(names: &[&str]) -> String {
    let it = match names.len() {
        0 => return String::new(),
        1 => "it",
        _ => "them",
    };
    let names: Vec<String> = names.iter().map(|&name| name.into()).collect();
    format!(
        "\nNot compared for clashes, as other tracks go into {it}: {}.",
        few(&names)
    )
}

/// How many moments are told of each clash.
const MOMENTS: usize = 3;

/// The lines under `together` about where tracks clash. `names` are the tracks that were compared, and `place` writes a
/// place counted in beats.
pub fn clashes(
    found: &[Clash],
    names: &[&str],
    place: &dyn Fn(f64) -> String,
    only_two: bool,
) -> String {
    let closer = match only_two {
        true => "",
        false => " to look closer at two tracks, name just those two in `what`.",
    };
    if found.is_empty() {
        let closer = closer.replacen(" to", " To", 1);
        return format!("\nNo clashes among the loudest sounds.{closer}");
    }
    let mut lines = "\nClashes, the worst first:".to_string();
    for clash in found {
        let [one, other] = clash.tracks.map(|track| names[track]);
        let (low, high) = (hertz(clash.hz.0), hertz(clash.hz.1));
        let db = tenths(clash.db);
        let moments = clash.beats.iter().take(MOMENTS);
        let moments: Vec<String> = moments
            .map(|&(from, to)| format!("{} to {}", place(from), place(to)))
            .collect();
        let moments = moments.join(", ");
        lines += &format!("\n{one} and {other}: {low} to {high}, {db} dB, at {moments}");
        if let more @ 1.. = clash.beats.len().saturating_sub(MOMENTS) {
            lines += &format!(" and {more} more");
        }
    }
    lines += "\nA clash is two tracks that are loud in the same range at the same moment. It's a place to look, not a fault: a kick and a snare on one beat can be one. -3 dB is the most there can be, -15 the least told here. The range is blurred, so it can reach past the notes.";
    if !only_two {
        lines += &format!(" Quieter clashes aren't told:{closer}");
    }
    lines
}

/// A line for each track, and once that they may go over 0 dB, if one does.
pub fn tracks(tracks: &[Track]) -> String {
    let mut lines: Vec<String> = vec![];
    for track in tracks {
        lines.push(track.line());
        lines.extend(track.by_part.clone().filter(|_| !track.numbers.silent));
        lines.extend(pieces(&track.name, &track.pieces));
    }
    if tracks.iter().any(|track| track.numbers.over > 0) {
        lines.push("A track may go over 0 dB. Only what leaves Master can clip".into());
    }
    lines.join("\n")
}

/// From more pieces than this on, only the shortest and the longest are told.
const PIECES: usize = 5;

/// `Bird is heard as 2 separate pieces, 2 s and 1.7 s long.` and what counts as a gap. Nothing if there's no piece.
fn pieces(name: &str, all: &[(f64, f64)]) -> Option<String> {
    let mut lengths: Vec<f64> = all.iter().map(|(from, to)| to - from).collect();
    let many = lengths.len();
    let heard = match many {
        0 => return None,
        1 => "one piece, without a gap".into(),
        2..=PIECES => {
            let each: Vec<String> = lengths.into_iter().map(long).collect();
            format!("{many} separate pieces, {} long", few(&each))
        }
        _ => {
            lengths.sort_by(f64::total_cmp);
            let (shortest, longest) = (long(lengths[0]), long(lengths[many - 1]));
            let each = match shortest == longest {
                true => format!("each {longest}"),
                false => format!("{shortest} to {longest}"),
            };
            format!("{many} separate pieces, {each} long")
        }
    };
    Some(format!(
        "{name} is heard as {heard}.\nA gap is 50 ms or more at least 20 dB below its loudest."
    ))
}

impl Track {
    pub fn line(&self) -> String {
        let numbers = &self.numbers;
        let Some(mut line) = measured(numbers, false) else {
            return format!("{}: {}", self.name, self.why_silent);
        };
        if let Some(side) = self.side.filter(|_| !numbers.silent) {
            line += &format!(", {}", side::words(side));
        }
        line += &self.moves().unwrap_or_default();
        if numbers.over > 0 {
            line += &format!(", {} over 0 dB", samples(numbers.over));
        }
        if let Some((many, low, high)) = self.notes {
            line += &format!(", {} {}", counted(many, "note"), self.spelled.write(low));
            if high != low {
                line += &format!(" to {}", self.spelled.write(high));
            }
            if let Some(on) = self.on_kick {
                line += &format!(", {on} on a kick");
            }
        }
        if self.goes_nowhere {
            line += ", goes nowhere, so it isn't in the mix";
        }
        if let Some(by) = self.brighter.filter(|_| !numbers.silent) {
            let how = if by > 0.0 { "brighter" } else { "duller" };
            let times = tenths(2f64.powf(by.abs() / 12.0));
            line += &format!(", gets {times} times {how} along the bars");
        }
        format!("{}: {line}", self.name)
    }

    /// `, moves 5.9 4.9 3.3 2 - - dB (the most about every 2.5 s)`. Nothing if that isn't known.
    fn moves(&self) -> Option<String> {
        let swing = self
            .swing
            .filter(|swing| swing.by.iter().any(Option::is_some));
        let swing = swing.filter(|_| !self.numbers.silent)?;
        let short = |by: f64| match by < 10.0 {
            true => tenths(by),
            false => whole(by),
        };
        let by = swing.by.map(|by| by.map_or("-".into(), short));
        let often = swing.often.map(|often| match often.every {
            _ if !often.even => " (the most at uneven times)".into(),
            every if every < 0.5 => {
                format!(" (the most about {} times a second)", tenths(1.0 / every))
            }
            every => format!(" (the most about every {} s)", tenths(every)),
        });
        let often = often.unwrap_or_default();
        Some(format!(", moves {} dB{often}", by.join(" ")))
    }
}

/// `peak -1 dB (8.5 dB above that)`: "that" is the loudness, said just before. Without one there's nothing to be above.
/// It's worked out before rounding, and it's below for a sound that's both very dense and wide.
pub(super) fn peak_beside(peak: f64, loudness: Option<f64>) -> String {
    let mut said = format!("peak {} dB", tenths(peak));
    if let Some(loudness) = loudness {
        let above = peak - loudness;
        let side = match tenths(above).starts_with('-') {
            true => "below",
            false => "above",
        };
        said += &format!(" ({} dB {side} that)", tenths(above.abs()));
    }
    said
}

/// Nothing if there's no sound at all. With `is_mix`, it says how far the peak is above the loudness: a track's line
/// doesn't, to stay short.
fn measured(numbers: &Numbers, is_mix: bool) -> Option<String> {
    let peak = numbers.peak?;
    if numbers.silent {
        return Some(format!("almost silent: its peak is {} dB", tenths(peak)));
    }
    let peak = peak_beside(peak, numbers.loudness.filter(|_| is_mix));
    let loudness = match numbers.loudness {
        Some(loudness) => format!("loudness {} LUFS", tenths(loudness)),
        None => "too quiet for a loudness".into(),
    };
    let brightness = numbers.brightness.map_or("none".into(), hertz);
    let width = numbers
        .width
        .map_or("none".into(), |x| format!("{} %", whole(x)));
    let balance = numbers.balance.map(|x| x.map_or("none".into(), whole));
    let balance = balance.join(" ");
    Some(format!(
        "{loudness}, {peak}, brightness {brightness}, width {width}, balance {balance}"
    ))
}

fn samples(many: u64) -> String {
    counted(many as usize, "sample")
}

/// `-14.2`, `-1`: one decimal, if it isn't 0.
pub(super) fn tenths(x: f64) -> String {
    let x = (x * 10.0).round() / 10.0;
    (x + 0.0).to_string() // never "-0"
}

fn whole(x: f64) -> String {
    (x.round() + 0.0).to_string()
}

/// `190 Hz` or `1.8 kHz`. It's an average, so more digits would promise too much.
pub(super) fn hertz(x: f64) -> String {
    let short = x.round();
    match short < 1_000.0 {
        true => format!("{} Hz", whole(short)),
        false => format!("{} kHz", tenths(x / 1_000.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use measure::Often;
    use song::Id;

    const DRUMS: Numbers = Numbers {
        loudness: Some(-17.94),
        peak: Some(-4.06),
        over: 0,
        silent: false,
        balance: [
            Some(-5.2),
            Some(-4.0),
            Some(-0.3),
            None,
            Some(-9.0),
            Some(-12.4),
        ],
        brightness: Some(2_649.0),
        width: Some(0.4),
        not_a_number: false,
    };
    const NOTHING: Numbers = Numbers {
        loudness: None,
        peak: None,
        over: 0,
        silent: true,
        balance: [None; 6],
        brightness: None,
        width: None,
        not_a_number: false,
    };

    fn drums(numbers: Numbers) -> Track {
        Track {
            name: "Drums".into(),
            numbers,
            why_silent: "silent. It's muted".into(),
            notes: Some((48, 36, 42)),
            on_kick: None,
            pieces: vec![],
            swing: None,
            brighter: None,
            side: None,
            by_part: None,
            is_fed: false,
            spelled: NoteNames::default(),
            goes_nowhere: false,
        }
    }

    #[test]
    fn a_wide_sound_that_isnt_said_to_move_is_said_to_wander() {
        let parts = |side| Track {
            side,
            by_part: Some("Side by bar: 1 the middle, 2 35 % left".into()),
            ..drums(DRUMS)
        };
        assert!(sides_means(&[parts(None)]).ends_with(side::WANDERS));
        let goes = Side::Goes {
            from: -50.0,
            to: 50.0,
        };
        assert_eq!(sides_means(&[parts(Some(goes))]), side::MEANS_AFTER);
    }

    #[test]
    fn notes_that_are_off_are_told_word_for_word() {
        let track = |name: &str, notes, late: &[(&str, f64)], silent: &[&str], unclear| OffTime {
            name: name.into(),
            notes,
            late: late.iter().map(|&(at, by)| (at.into(), by)).collect(),
            silent: silent.iter().map(|&at| at.into()).collect(),
            unclear,
        };
        let hats = [
            ("17|1", 0.038),
            ("17|1.5", 0.0394),
            ("17|2", 0.041),
            ("17|2.5", 0.04),
            ("17|3", 0.04),
            ("17|3.5", 0.04),
            ("17|4", 0.04),
            ("17|4.5", 0.04),
        ];
        let all = [
            track("Hats", 16, &hats, &[], 0),
            track("Snare", 4, &[], &["18|2", "18|4"], 0),
            track("Bass", 8, &[("17|3", 0.0242)], &[], 3),
            track("Clap", 16, &hats[..2], &["18|4"], 1),
            track("Kick", 4, &[], &["18|1"], 0),
        ];
        assert_eq!(
            timing(&all),
            "\n\nNotes that don't sound where they're written (those at the same moment count as one):\n\
             Hats: 8 of 16 start 38 to 41 ms late, at 17|1, 17|1.5, 17|2 and 5 more\n\
             Snare: 2 of 4 make no sound, at 18|2 and 18|4\n\
             Bass: 1 of 8 starts 24 ms late, at 17|3, and for 3 it isn't clear\n\
             Clap: 2 of 16 start 38 to 39 ms late, at 17|1 and 17|1.5. 1 makes no sound, at 18|4, and for 1 it isn't clear\n\
             Kick: 1 of 4 makes no sound, at 18|1"
        );
        let many: Vec<OffTime> = (1..=11)
            .map(|n| track(&format!("T{n}"), 2, &[], &["1|1"], 0))
            .collect();
        let said = timing(&many);
        assert!(
            said.contains("\nT8: ") && !said.contains("\nT9: "),
            "{said}"
        );
        assert!(said.ends_with("\nAnd 3 more tracks. To see them, name them in `what`."));
        assert_eq!(timing(&[]), "");
    }

    #[test]
    fn a_track_with_all_it_has() {
        let mut track = drums(DRUMS);
        let line = "Drums: loudness -17.9 LUFS, peak -4.1 dB, brightness 2.6 kHz, width 0 %, balance -5 -4 0 none -9 -12";
        assert_eq!(track.line(), format!("{line}, 48 notes C2 to F#2"));
        track.notes = Some((1, 36, 36));
        assert_eq!(track.line(), format!("{line}, 1 note C2"));
        track.on_kick = Some(0);
        assert_eq!(track.line(), format!("{line}, 1 note C2, 0 on a kick"));
        track.on_kick = None;
        track.notes = None;
        track.goes_nowhere = true;
        track.numbers.over = 12;
        let more = ", 12 samples over 0 dB, goes nowhere, so it isn't in the mix";
        assert_eq!(track.line(), format!("{line}{more}"));
        for (by, says) in [(11.1, "1.9 times brighter"), (-12.0, "2 times duller")] {
            track.brighter = Some(by);
            let brighter = format!(", gets {says} along the bars");
            assert_eq!(track.line(), format!("{line}{more}{brighter}"));
        }
    }

    #[test]
    fn a_track_by_itself_says_how_it_moves() {
        let swings = |often| Track {
            swing: Some(Swing {
                by: [Some(5.92), Some(12.4), Some(1.96), Some(-0.0), None, None],
                often,
            }),
            ..drums(DRUMS)
        };
        let even = |every| Some(Often { every, even: true });
        let uneven = Some(Often {
            every: 1.0,
            even: false,
        });
        for (often, says) in [
            (even(2.5), " (the most about every 2.5 s)"),
            (even(0.2), " (the most about 5 times a second)"),
            (uneven, " (the most at uneven times)"),
            (None, ""),
        ] {
            let moves = format!("-9 -12, moves 5.9 12 2 0 - - dB{says}, 48 notes C2 to F#2");
            assert!(swings(often).line().ends_with(&moves), "{moves}");
        }
        // What's too quiet everywhere, or silent, isn't said to move.
        let mut quiet = swings(None);
        quiet.swing = Some(Swing {
            by: [None; 6],
            often: None,
        });
        assert_eq!(quiet.line(), drums(DRUMS).line());
        let nearly = Numbers {
            peak: Some(-65.0),
            ..NOTHING
        };
        let nearly = Track {
            numbers: nearly,
            brighter: Some(12.0),
            ..swings(None)
        };
        let peak = "Drums: almost silent: its peak is -65 dB, 48 notes C2 to F#2";
        assert_eq!(nearly.line(), peak);
        assert!(!means_for_bars(&[nearly]).contains(MOVES));
    }

    #[test]
    fn under_the_numbers_it_says_what_moves_is_or_how_to_see_it() {
        let track = drums(DRUMS);
        let hint = |tracks: &[Track]| {
            let says = means_for_bars(tracks);
            let (_, after) = says.split_once("Brightness is an average").unwrap();
            after.split(". Width").next().unwrap().to_string()
        };
        assert_eq!(
            hint(std::slice::from_ref(&track)),
            ": to see how it moves within a sound, measure one long `note`, such as \"C2 16\""
        );
        assert_eq!(
            hint(&[track.clone(), track.clone()]),
            ": to see how it moves within a sound, name one track in `what`, or measure one long `note`"
        );
        let fed = Track {
            is_fed: true,
            ..track.clone()
        };
        assert_eq!(means_for_bars(&[fed]), MEANS);
        let moves = Track {
            swing: Some(Swing {
                by: [Some(1.0); 6],
                often: None,
            }),
            ..track.clone()
        };
        let says = means_for_bars(std::slice::from_ref(&moves));
        assert_eq!(says, format!("{MEANS}{MOVES}"));
        // The same under one note.
        assert!(note("", "Master", &moves, &DRUMS, None, "").ends_with(&says));
        assert!(note("", "Master", &track, &DRUMS, None, "").ends_with(MEANS));
    }

    #[test]
    fn a_track_by_itself_says_into_how_many_pieces_it_falls() {
        let says = |lengths: &[f64]| {
            let pieces = lengths.iter().enumerate();
            let pieces = pieces.map(|(at, long)| (at as f64 * 9.0, at as f64 * 9.0 + long));
            let track = Track {
                pieces: pieces.collect(),
                ..drums(DRUMS)
            };
            let said = tracks(std::slice::from_ref(&track));
            let more = said
                .strip_prefix(&track.line())
                .expect("its line comes first");
            more.to_string()
        };
        let gap = "A gap is 50 ms or more at least 20 dB below its loudest.";
        let heard = |how: &str| format!("\nDrums is heard as {how}.\n{gap}");
        assert_eq!(says(&[]), "");
        assert_eq!(says(&[1.0]), heard("one piece, without a gap"));
        assert_eq!(
            says(&[2.0, 1.7]),
            heard("2 separate pieces, 2 s and 1.7 s long")
        );
        let some = [0.32, 0.09, 0.1, 0.1, 0.1, 0.1];
        assert_eq!(
            says(&some[..3]),
            heard("3 separate pieces, 320 ms, 90 ms and 100 ms long")
        );
        assert_eq!(
            says(&some),
            heard("6 separate pieces, 90 ms to 320 ms long")
        );
        assert_eq!(
            says(&[0.09; 32]),
            heard("32 separate pieces, each 90 ms long")
        );
    }

    #[test]
    fn silent_and_almost_silent_and_too_faint_are_told_apart() {
        assert_eq!(drums(NOTHING).line(), "Drums: silent. It's muted");
        let almost = Numbers {
            peak: Some(-72.0),
            ..NOTHING
        };
        let said = drums(almost).line();
        assert_eq!(
            said,
            "Drums: almost silent: its peak is -72 dB, 48 notes C2 to F#2"
        );
        let faint = Numbers {
            loudness: None,
            ..DRUMS
        };
        let said = drums(faint).line();
        assert!(said.starts_with("Drums: too quiet for a loudness, peak -4.1 dB, "));
    }

    #[test]
    fn a_notes_pitch_and_how_its_brightness_moves() {
        let note = |cents: Option<f64>, [start, top, top_at, settled]: [f64; 4]| {
            let note = Note {
                pitch: cents.map(|cents| measure::Pitch { note: 53, cents }),
                brightness: Some(measure::Moves {
                    start,
                    top,
                    top_at,
                    settled,
                }),
                ..Note::default()
            };
            moves(&note, NoteNames::default())
        };
        let opens = [500.0, 4_000.0, 0.09, 758.0];
        for (numbers, says) in [
            (
                opens,
                "is 500 Hz as it starts, 4 kHz at its brightest, 90 ms in, and 758 Hz once it settles.",
            ),
            (
                [3_990.0, 4_000.0, 0.021, 758.0],
                "is 4 kHz as it starts, which is its brightest, and 758 Hz once it settles.",
            ),
            ([480.0, 510.0, 0.2, 500.0], "stays at about 500 Hz."),
        ] {
            let said = note(Some(0.0), numbers);
            assert_eq!(said, format!("\nIts brightness {says}\nIts pitch is F3."));
        }
        for (cents, says) in [
            (Some(4.4), "Its pitch is 4 cents above F3."),
            (Some(-13.0), "Its pitch is 13 cents below F3."),
            (Some(-2.9), "Its pitch is F3."),
            (
                None,
                "It has no clear pitch, like most drums, noise and chords.",
            ),
        ] {
            let said = note(cents, opens);
            assert!(said.ends_with(&format!("\n{says}")), "{said}");
        }
        assert_eq!(moves(&Note::default(), NoteNames::default()), "");
        let flat = Note {
            pitch: Some(measure::Pitch {
                note: 54,
                cents: 0.0,
            }),
            brightness: Some(measure::Moves {
                start: 500.0,
                top: 500.0,
                top_at: 0.0,
                settled: 500.0,
            }),
            ..Note::default()
        };
        let said = moves(&flat, NoteNames::of(Some("F minor")));
        assert!(said.ends_with("Its pitch is Gb3."), "{said}");
    }

    #[test]
    fn a_note_that_falls_while_its_held_says_how_far() {
        let says = |by: Option<f64>, over: f64| {
            let it = Shape {
                loudest: 0.008,
                over: Some(over),
                still_sounds: false,
                all: 3.0,
            };
            let falls = by.map(|by| measure::Falls { by, halfway: 0.06 });
            let note = Note {
                falls,
                ..Note::default()
            };
            shape(&it, 1.0, &note).unwrap()
        };
        let rings = "rings for 240 ms after the note ends.";
        assert_eq!(
            says(Some(6.04), 1.24),
            format!(
                "It's loudest 8 ms in. While it's held it settles 6 dB below its loudest, and is halfway there 60 ms in. It {rings}"
            )
        );
        assert_eq!(
            says(Some(0.9), 1.24),
            format!(
                "It's loudest 8 ms in. After that it stays about as loud while it's held. It {rings}"
            )
        );
        assert_eq!(
            says(Some(0.9), 1.0),
            "It's loudest 8 ms in. After that it stays about as loud while it's held. It's over as the note ends."
        );
        // It's still rising, or it's over already.
        assert_eq!(
            says(None, 1.24),
            format!("It's loudest 8 ms in, and {rings}")
        );
        assert!(!says(Some(60.0), 0.48).contains("While it's held"));
    }

    #[test]
    fn the_mix_says_how_far_its_peak_is_above_its_loudness() {
        // From the numbers before rounding: -4.06 is 13.88 above -17.94, though -4.1 is 13.8 above -17.9.
        let mix = together("Master", &DRUMS);
        assert!(
            mix.contains(" LUFS, peak -4.1 dB (13.9 dB above that), "),
            "{mix}"
        );
        assert_eq!(
            peak_beside(-6.0, Some(-6.04)),
            "peak -6 dB (0 dB above that)"
        );
        assert_eq!(
            peak_beside(-6.0, Some(-5.96)),
            "peak -6 dB (0 dB above that)"
        );
        assert_eq!(
            peak_beside(-1.0, Some(0.5)),
            "peak -1 dB (1.5 dB below that)"
        );
        let faint = Numbers {
            loudness: None,
            ..DRUMS
        };
        let mix = together("Master", &faint);
        assert!(mix.contains("loudness, peak -4.1 dB, brightness "), "{mix}");
    }

    #[test]
    fn only_the_whole_mix_clips() {
        let over = Numbers { over: 1, ..DRUMS };
        let mix = together("Master", &over);
        assert!(mix.starts_with("Together, as it leaves Master: loudness -17.9 LUFS, "));
        assert!(mix.ends_with(" -12, 1 sample over 0 dB, so it clips"));
        assert_eq!(
            together("Master", &NOTHING),
            "Together, as it leaves Master: silent"
        );
        let once = "A track may go over 0 dB. Only what leaves Master can clip";
        let said = tracks(&[drums(over), drums(over)]);
        assert_eq!(said.matches(once).count(), 1);
        assert!(said.ends_with(once));
        assert!(!tracks(&[drums(DRUMS)]).contains(once));
    }

    #[test]
    fn thirty_tracks_fit_and_with_more_it_says_what_is_missing() {
        let track = |n: usize| Track {
            name: format!("Track number {n}"),
            ..drums(Numbers {
                brightness: Some(12_345.0),
                balance: [Some(-58.0); 6],
                over: 48_000,
                ..DRUMS
            })
        };
        let first = "Bars 17-24 of the song after #417.";
        let some: Vec<Track> = (1..=30).map(track).collect();
        let said = reply(first, "Master", &DRUMS, (&some, ""), "", "", "");
        assert!(said.chars().count() < MOST, "{}", said.chars().count());
        // They still fit with all there can be said about clashes, and notes on a kick.
        let worst = Clash {
            tracks: [0, 1],
            hz: (12_000.0, 16_000.0),
            beats: [1_001.5, 2_001.5, 3_001.5, 4_001.5]
                .map(|at| (at, at + 500.25))
                .into(),
            db: -12.04,
        };
        let names: Vec<&str> = some.iter().map(|track| track.name.as_str()).collect();
        let place = |beat: f64| format!("2000|{beat}");
        let all_clashes = vec![worst; 3];
        let longest =
            clashes(&all_clashes, &names[28..], &place, false) + &not_compared(&names[..10]);
        let on_a_kick = |n| Track {
            on_kick: Some(9_999),
            ..track(n)
        };
        let beating: Vec<Track> = (1..=30).map(on_a_kick).collect();
        let full = reply(first, "Master", &DRUMS, (&beating, ""), &longest, "", "");
        assert!(full.chars().count() < MOST, "{}", full.chars().count());
        assert!(
            full.contains("\nTrack number 30: ") && !full.contains("don't fit"),
            "{full}"
        );
        assert!(said.starts_with(first) && said.ends_with(&means_for_bars(&some)));
        assert!(said.contains("\nTrack number 30: ") && !said.contains("don't fit"));

        let many: Vec<Track> = (1..=120).map(track).collect();
        let said = reply(
            first,
            "Master",
            &DRUMS,
            (&many, ""),
            "",
            "",
            &missing(&[lacks("break", NotHere::Missing)]),
        );
        assert!(said.chars().count() < MOST && said.ends_with(&means_for_bars(&many)));
        let shown = said.matches("\nTrack number ").count();
        assert!(shown >= 30);
        let next = format!(
            "\n{} more tracks don't fit here, from Track number {} on. To hear them, name them in `what`.\n",
            120 - shown,
            shown + 1
        );
        assert!(said.contains(&next), "{said}");
        assert!(said.contains("\n\nThe recording \"break\" is missing, so it's silent here.\n\n"));
        let two = [
            lacks("break", NotHere::CantBeRead("This file is damaged.".into())),
            lacks("my kick", NotHere::Loading),
        ];
        let said = reply(first, "Master", &DRUMS, (&some, ""), "", "", &missing(&two));
        let says = "\n\nThese recordings are silent here: \"break\" (can't be read) and \"my kick\" (still loading).\n\n";
        assert!(said.contains(says), "{said}");
    }

    fn lacks(name: &str, why: NotHere) -> NotLoaded {
        NotLoaded {
            id: song::Id::new(song::Kind::Sample, 1),
            name: name.into(),
            why: Some(why),
        }
    }

    #[test]
    fn a_clash_names_both_tracks_the_range_and_at_most_three_moments() {
        let clash = |beats| Clash {
            tracks: [0, 1],
            hz: (45.0, 90.0),
            beats,
            db: -4.04,
        };
        let place = |beat: f64| format!("17|{beat}");
        let names = ["Kick", "Bass"];
        let five = [1.0, 3.0, 5.0, 7.0, 9.0].map(|at| (at, at + 0.5));
        let said = clashes(&[clash(five.to_vec())], &names, &place, false);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines[..2], ["", "Clashes, the worst first:"]);
        assert_eq!(
            lines[2],
            "Kick and Bass: 45 Hz to 90 Hz, -4 dB, at 17|1 to 17|1.5, 17|3 to 17|3.5, 17|5 to 17|5.5 and 2 more"
        );
        assert!(lines[3].starts_with("A clash is two tracks ") && lines.len() == 4);
        let closer = "look closer at two tracks, name just those two in `what`.";
        assert!(lines[3].ends_with(&format!(" Quieter clashes aren't told: to {closer}")));
        let two = clashes(&[clash(five[..2].to_vec())], &names, &place, true);
        assert!(two.contains(", 17|3 to 17|3.5\nA clash is "), "{two}");
        assert!(two.ends_with("so it can reach past the notes."), "{two}");

        let none = "\nNo clashes among the loudest sounds.";
        assert_eq!(clashes(&[], &names, &place, true), none);
        assert_eq!(
            clashes(&[], &names, &place, false),
            format!("{none} To {closer}")
        );
    }

    #[test]
    fn what_broke_is_named_once() {
        let one = |name: &str| Broken {
            node: Id::MAIN,
            track: None,
            name: name.into(),
        };
        assert_eq!(broken(&[]), "");
        assert_eq!(
            broken(&[one("Bass/Filter")]),
            "\n\nBass/Filter broke while this played and was switched off, so the numbers are without it from there on. If you've just changed it, undo that. Otherwise remove it."
        );
        assert_eq!(
            broken(&["A", "B", "C", "D", "E"].map(one)),
            "\n\nA, B, C and 2 more broke while this played and were switched off, so the numbers are without them from there on. If you've just changed them, undo that. Otherwise remove them."
        );
    }

    #[test]
    fn how_a_note_comes_and_goes() {
        let says = |loudest, over: f64, still_sounds| {
            let over = Some(over);
            let all = 11.0;
            let it = Shape {
                loudest,
                over,
                still_sounds,
                all,
            };
            shape(&it, 1.0, &Note::default()).unwrap()
        };
        for (said, want) in [
            (
                says(0.008, 1.24, false),
                "It's loudest 8 ms in, and rings for 240 ms after the note ends.",
            ),
            (
                says(1.52, 3.04, false),
                "It's loudest 1.5 s in, and rings for 2 s after the note ends.",
            ),
            (
                says(0.0, 1.0, false),
                "It's loudest 0 ms in, and over as the note ends.",
            ),
            (
                says(0.002, 0.48, false),
                "It's loudest 2 ms in, and over after 480 ms, before the note ends.",
            ),
            (
                says(0.002, 0.12, false),
                "It's loudest 2 ms in, and over after 120 ms, before the note ends. It's very short, so its brightness and balance are rough.",
            ),
            (
                says(0.008, 11.0, true),
                "It's loudest 8 ms in, and still rings 10 s after the note ends, where this stops.",
            ),
        ] {
            assert_eq!(said, want);
        }
        assert_eq!(shape(&Shape::default(), 1.0, &Note::default()), None);
    }

    #[test]
    fn numbers_are_short_and_never_minus_0() {
        let short = [(-0.04, "0"), (-14.25, "-14.3"), (-1.0, "-1"), (2.04, "2")];
        for (x, says) in short {
            assert_eq!(tenths(x), says);
        }
        assert_eq!(whole(-0.4), "0");
        let hz = [
            (189.6, "190 Hz"),
            (999.4, "999 Hz"),
            (999.6, "1 kHz"),
            (1_849.0, "1.8 kHz"),
        ];
        for (x, says) in hz {
            assert_eq!(hertz(x), says);
        }
    }
}
