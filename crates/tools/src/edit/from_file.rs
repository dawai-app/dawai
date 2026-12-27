//! What the name of a sound file says, and the words for one that can't come in.
use crate::about::{from_outside, seconds};
use crate::find::folders::in_quotes;
use crate::{NotImported, Refusal};
use std::path::Path;

/// How far from a whole number of beats a tempo in a file's name may bring it.
const NEARLY: f64 = 0.05;

/// The file's own name, without its folder, from the path an agent wrote.
pub fn called(file: &str) -> String {
    let last = file.trim_end_matches('/').rsplit('/').next();
    from_outside(last.unwrap_or(file))
}

/// Its name without the ending.
fn stem(source: &str) -> &str {
    let stem = Path::new(source).file_stem().and_then(|stem| stem.to_str());
    stem.unwrap_or(source)
}

/// What a sample from this file is called.
pub fn name_from(source: &str) -> String {
    let name = from_outside(&stem(source).replace(['/', '.', '@', '|'], " "));
    match name.is_empty() {
        true => "Sample".into(),
        false => name,
    }
}

/// The one tempo in a file's name: a number right beside `bpm`. With two that differ, neither counts.
pub fn tempo_in(source: &str) -> Option<f64> {
    const BETWEEN: [char; 3] = [' ', '-', '_'];
    let name = stem(source).to_ascii_lowercase();
    let is_letter = |c: char| c.is_alphabetic();
    let is_digit = |c: char| c.is_ascii_digit() || c == '.';
    let read = |text: &str| {
        let number: f64 = text.trim_matches('.').parse().ok()?;
        (20.0..=999.0).contains(&number).then_some(number)
    };
    let mut found: Vec<f64> = vec![];
    for (at, word) in name.match_indices("bpm") {
        let (before, after) = (&name[..at], &name[at + word.len()..]);
        if !after.starts_with(is_letter) {
            let before = before.strip_suffix(BETWEEN).unwrap_or(before);
            let number = before.trim_end_matches(is_digit).len();
            found.extend(read(&before[number..]));
        }
        if !before.ends_with(is_letter) {
            let after = after.strip_prefix(BETWEEN).unwrap_or(after);
            let rest = after.trim_start_matches(is_digit);
            // `120bpm_24bit` says nothing of 24.
            if !rest.starts_with(is_letter) {
                found.extend(read(&after[..after.len() - rest.len()]));
            }
        }
    }
    let first = *found.first()?;
    found.iter().all(|one| *one == first).then_some(first)
}

/// How many beats long this is at that tempo, if it comes out whole. A wrong number would put every slice in the wrong place.
pub fn beats_at(bpm: f64, seconds: f64) -> Option<f64> {
    let beats = seconds * bpm / 60.0;
    let whole = beats.round();
    (whole >= 1.0 && (beats - whole).abs() <= NEARLY + 1e-9).then_some(whole)
}

pub fn in_no_folder() -> Refusal {
    Refusal::new(
        "This song isn't saved in a folder, so it can't take in files",
        "Build the sound from nodes instead",
    )
}

/// What the files are called.
pub fn took_too_long(files: &[String]) -> Refusal {
    let (what, shorter) = match files {
        [file] => (format!("{file} wasn't"), "a shorter file"),
        files => (
            format!("The {} sound files weren't", files.len()),
            "fewer or shorter files",
        ),
    };
    Refusal::new(
        format!("{what} read within 50 seconds"),
        format!(
            "Perhaps the Mac is asking the person whether dawai may read there: ask them to look, and then try again. If it \
             isn't, use {shorter}, or try when the Mac is less busy"
        ),
    )
}

/// `file` is as the agent wrote it, and `name` is what it wants to call the sample.
pub fn refused(file: &str, name: Option<&str>, why: NotImported) -> Refusal {
    const OTHER_KIND: &str = "Use a WAV, AIFF, FLAC, MP3 or M4A file";
    let source = called(file);
    let says = |says: &str| format!("{source}: {}", says.trim_end_matches('.'));
    match why {
        NotImported::NotWhole => Refusal::new(
            format!("\"{}\" doesn't say where the file is", from_outside(file)),
            "Use its whole path, from / or ~/, or the number that `find` gave it",
        ),
        NotImported::NotThere => Refusal::new(says("The file isn't there"), "Check the path"),
        NotImported::NotAFile => {
            Refusal::new(says("This isn't a file"), "Use the path of a sound file")
        }
        NotImported::OnlyOnline => Refusal::new(
            says("It's only online, not on this Mac yet"),
            "Ask the person to download it in Finder, and then try again",
        ),
        NotImported::NotAllowed => Refusal::new(
            says("The Mac doesn't let dawai read it"),
            "Ask the person to allow it in System Settings, under Privacy & Security, or to copy the file to another folder",
        ),
        NotImported::NoAccess(why) => Refusal::new(
            says(&format!("The file can't be read: {why}")),
            "Ask the person to look at it",
        ),
        NotImported::NotSound => {
            Refusal::new(says("This isn't a sound file dawai can read"), OTHER_KIND)
        }
        NotImported::Unsupported(why) => Refusal::new(says(&why), OTHER_KIND),
        NotImported::Damaged(why) => {
            Refusal::new(says(&why), "Use another copy of it, or another file")
        }
        NotImported::MostlyOther => Refusal::new(
            says("There's much more in this file than its sound"),
            "Use a file with only the sound in it",
        ),
        NotImported::DoesntFit { needs, room, limit } => {
            const MB: u64 = 1_000_000;
            let name = name.map_or_else(|| name_from(&source), str::to_string);
            let gb = seconds((limit as f64 / 1e8).round() / 10.0);
            let wrong = format!(
                "{name} needs {} MB, and there's room for {} MB more. Recordings can take {gb} GB on this Mac",
                needs.div_ceil(MB),
                room / MB
            );
            Refusal::new(wrong, "Use a shorter file")
        }
        NotImported::NotCopied(why) => Refusal::new(
            format!("{source} couldn't be copied into the song: {why}"),
            "Ask the person to look at the disk",
        ),
        // Nobody waits for it any more, so nobody reads this.
        NotImported::Stopped => Refusal::new(says("Reading it was stopped"), "Try again"),
        NotImported::NotListed => Refusal::new(
            says("It isn't in the person's folders any more"),
            "Look for it again with `find` and \"kind\": \"folder\"",
        ),
        NotImported::Gone => Refusal::new(
            says("It isn't there now"),
            "Ask the person whether its disk is connected, or use another",
        ),
        NotImported::NotAnswering => Refusal::new(
            says("Its disk isn't answering"),
            "Ask the person whether it's connected, or use another",
        ),
        NotImported::Changed => Refusal::new(
            says("The file changed while dawai read it"),
            "Try again once whatever is writing it has finished",
        ),
    }
}

/// The same for one in the person's folders, by its number. `file` is what it's called. The agent never wrote that, so it
/// stands in quotes.
pub fn refused_found(
    number: u64,
    file: Option<&str>,
    name: Option<&str>,
    why: NotImported,
) -> Refusal {
    match file {
        Some(file) => {
            let sample = name.map_or_else(|| name_from(file), str::to_string);
            refused(&in_quotes(file), Some(&sample), why)
        }
        None => refused(&format!("Sound {number}"), name, why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tempo_counts_only_if_its_the_only_one_and_fits() {
        let fits = |name: &str, seconds: f64| {
            let bpm = tempo_in(name)?;
            beats_at(bpm, seconds)
        };
        for name in [
            "break_120bpm.wav",
            "120 BPM break.wav",
            "bpm-120.wav",
            "BPM_120.0 dusty.aiff",
            "120bpm_24bit.wav",
            "120bpm (120 bpm).wav",
        ] {
            assert_eq!(fits(name, 4.0), Some(8.0), "{name}");
        }
        assert_eq!(tempo_in("Break BPM 92.5.wav"), Some(92.5));
        for name in [
            "break.wav",
            "break 120.wav",
            "120bpms.wav",
            "abpm 120.wav",
            "120  bpm.wav",
            "19bpm.wav",
            "1000bpm.wav",
            "120bpm 90bpm.wav",
            "bpm.wav",
        ] {
            assert_eq!(tempo_in(name), None, "{name}");
        }
        // A twentieth of a beat is how wrongly a loop can be cut.
        assert_eq!(fits("120bpm.wav", 4.02), Some(8.0));
        assert_eq!(fits("120bpm.wav", 4.03), None);
        assert_eq!(fits("120bpm.wav", 120.03), None);
        assert_eq!(fits("120bpm.wav", 0.02), None);
    }

    #[test]
    fn a_sample_is_called_after_its_file() {
        for (source, name) in [
            ("break.wav", "break"),
            ("break.v2.wav", "break v2"),
            ("a|b@c .. d.wav", "a b c d"),
            ("two\nlines.wav", "two lines"),
            ("....wav", "Sample"),
            ("", "Sample"),
        ] {
            assert_eq!(name_from(source), name, "{source}");
        }
        assert_eq!(name_from(&"é".repeat(300)).chars().count(), 200);
        assert_eq!(called("/Users/anna/Loops/a\u{202e}b.wav"), "ab.wav");
    }
}
