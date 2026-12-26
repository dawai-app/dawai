//! One sample, slice by slice, straight from its recording: nothing is played. It takes its time, so it's measured where
//! it doesn't hold up the song.
use super::say::{SHORT, hertz, tenths};
use super::{MOST, Played, cant_play, waiting, waits};
use crate::about::slices;
use crate::cuts::{Measure, rounded};
use crate::names::Names;
use crate::{Dawai, Later, NotHere, Recording, Refusal};
use measure::{Meter, Numbers, UnusableRate};
use song::Id;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Instant;

pub(super) fn hear(
    dawai: &mut dyn Dawai,
    song: Played,
    sample: Id,
    called: Instant,
) -> Result<Later, Refusal> {
    let records = &song.records;
    let name = Names::new(records).name(sample);
    let file = records
        .value(sample, "file")
        .and_then(|file| file.text().map(String::from));
    let recording = dawai.recording(&file.unwrap_or_default());
    let recording = recording.map_err(|why| not_here(&name, why))?;
    let measure = Measure::of(records, sample);
    let frames = records
        .value(sample, "frames")
        .and_then(|value| value.whole());
    let frames = frames.unwrap_or(1).max(1);
    // In frames of the song, which can count them another way than the recording does.
    let starts: Vec<i64> = slices(records, sample)
        .into_iter()
        .map(|slice| {
            let at = records
                .value(slice, "set.at")
                .and_then(|value| value.whole());
            at.unwrap_or(0)
        })
        .collect();
    let ends = waiting(dawai.stage()) + &song.tried;
    let (tell, told) = channel();
    // Once this is gone, nobody wants it any more.
    let wanted = Arc::new(());
    let is_wanted = Arc::downgrade(&wanted);
    let job_name = name.clone();
    let job = Box::new(move || {
        let goes_on = || is_wanted.strong_count() > 0 && called.elapsed() < MOST;
        let measured = measured(&recording, frames, &starts, &goes_on);
        let says = measured.map(|numbers| match numbers {
            Some(numbers) => Ok(reply(&job_name, &measure, &starts, &numbers, &ends)),
            None => Err(late(&job_name)),
        });
        let says =
            says.unwrap_or_else(|_| Err(not_here(&job_name, NotHere::CantBeRead(String::new()))));
        let _ = tell.send(says); // whoever asked can be gone
    });
    dawai.works(job).map_err(cant_play)?;
    Ok(Box::new(move |goes_on| {
        let _wanted = wanted;
        waits(&told, called, goes_on, || late(&name))?
    }))
}

/// Each slice by itself, or all of it if it isn't cut. `None` if it's no longer wanted, or there's no time for the rest.
fn measured(
    recording: &Recording,
    frames: i64,
    starts: &[i64],
    goes_on: &dyn Fn() -> bool,
) -> Result<Option<Vec<Numbers>>, UnusableRate> {
    let sound = &recording.sound;
    let long = sound.len();
    let place = |frame: i64| {
        let at = (i128::from(frame.max(0)) * long as i128 * 2 + i128::from(frames))
            / (i128::from(frames) * 2);
        usize::try_from(at).map_or(long, |at| at.min(long))
    };
    let from: Vec<usize> = match starts.is_empty() {
        true => vec![0],
        false => starts.iter().map(|&at| place(at)).collect(),
    };
    let mut all = vec![];
    for (at, &start) in from.iter().enumerate() {
        let end = from.get(at + 1).copied().unwrap_or(long).max(start);
        let mut meter = Meter::new(recording.rate)?;
        // About a second at a time, to stop soon if nobody waits any more.
        for piece in sound[start..end].chunks(recording.rate as usize) {
            if !goes_on() {
                return Ok(None);
            }
            meter.add(piece);
        }
        all.push(meter.finish());
    }
    Ok(Some(all))
}

fn reply(name: &str, measure: &Measure, starts: &[i64], numbers: &[Numbers], ends: &str) -> String {
    let long = measure.written(rounded(measure.long));
    let first = format!("{name}, {long}, as it was recorded");
    if starts.is_empty() {
        let says = numbers.first().map_or_else(String::new, one);
        let stop = if ends.is_empty() { "" } else { "." };
        return format!("{first}: {says}{stop}{ends}\n\nBrightness is an average.");
    }
    let colon = match ends.is_empty() {
        true => ":".into(),
        false => format!(".{ends}"),
    };
    let mut text = format!("{first}, slice by slice{colon}\n");
    for (n, (&at, numbers)) in starts.iter().zip(numbers).enumerate() {
        let at = measure.shown(at);
        text += &format!("{name}/{} at {at}: {}\n", n + 1, one(numbers));
    }
    let unit = measure.unit();
    let short = (SHORT * 1000.0).round();
    text + &format!(
        "\nPlaces are in {unit}. Brightness is an average, and rough for a slice under {short} ms."
    )
}

/// Only what a sound that short has: it's often too short for a loudness.
fn one(numbers: &Numbers) -> String {
    let Some(peak) = numbers.peak else {
        return "silent".into();
    };
    let peak = tenths(peak);
    if numbers.silent {
        return format!("almost silent: its peak is {peak} dB");
    }
    let brightness = numbers.brightness.map_or("none".into(), hertz);
    format!("peak {peak} dB, brightness {brightness}")
}

fn late(name: &str) -> Refusal {
    let wrong = format!("dawai was busy, and {name} wasn't measured in time");
    Refusal::new(wrong, "Try again in a moment")
}

fn not_here(name: &str, why: NotHere) -> Refusal {
    let cant = "so it can't be measured";
    let (wrong, fix) = match why {
        NotHere::Loading => (
            format!("{name} isn't loaded yet, {cant}"),
            "Try again in a moment",
        ),
        NotHere::Missing => (
            format!("The file of {name} is missing, {cant}"),
            "Ask the person where it is",
        ),
        NotHere::CantBeRead(_) => (
            format!("{name} can't be read, {cant}"),
            "Ask the person to look at the file",
        ),
        NotHere::DoesntFit { .. } => (
            format!("There isn't enough memory to read {name}, {cant}"),
            "Use a shorter recording",
        ),
    };
    Refusal::new(wrong, fix)
}
