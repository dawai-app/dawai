//! What was measured, in words. It never says whether that's good.
use crate::MOST;
use crate::about::{counted, few};
use measure::Numbers;
use song::note_name;

/// Under the numbers in every reply: an agent has no other place to learn what they mean.
pub const MEANS: &str = "Balance is the share in 20-60, 60-250, 250-500, 500-2,000, 2,000-6,000 and over 6,000 Hz, in dB: 0 is all of the sound, -3 is half. Brightness is an average. Width: 0 % is mono, 50 % is one side only or two unrelated sides, 100 % is two opposite sides.";

const BROKEN: &str = ", and something in it is broken: some of its sound isn't a number. The rest of this line leaves those moments out. Undo your last change to it, or take its nodes out one at a time";

/// One track, as it was heard by itself.
#[derive(Clone, Debug)]
pub struct Track {
    pub name: String,
    pub numbers: Numbers,
    /// What's said if nothing is heard of it, from `silence::why`.
    pub why_silent: String,
    /// How many it plays, the lowest and the highest. Nothing for one that plays none.
    pub notes: Option<(usize, i64, i64)>,
    pub goes_nowhere: bool,
}

/// All of it. If there are more tracks than fit, it's cut at a whole one, and says how to hear the rest.
pub fn reply(
    first: &str,
    master: &str,
    numbers: &Numbers,
    all: &[Track],
    not_loaded: &[String],
) -> String {
    let together = together(master, numbers);
    let by_itself = "Each track by itself, after its level:";
    let silent = match not_loaded {
        [] => String::new(),
        [one] => format!("\n\nThe recording \"{one}\" isn't loaded, so it's silent here."),
        some => {
            let quoted: Vec<String> = some.iter().map(|name| format!("\"{name}\"")).collect();
            let names = few(&quoted);
            format!("\n\nThe recordings {names} aren't loaded, so they're silent here.")
        }
    };
    let whole = |shown: usize| {
        let (shown, rest) = all.split_at(shown);
        let mut text = format!("{first}\n{together}");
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
        format!("{text}{silent}\n\n{MEANS}")
    };
    let mut shown = all.len();
    while shown > 0 && whole(shown).chars().count() >= MOST {
        shown -= 1;
    }
    whole(shown)
}

/// `Together, as it leaves Master: loudness -14.2 LUFS, …`
pub fn together(master: &str, numbers: &Numbers) -> String {
    let mut line = format!("Together, as it leaves {master}: ");
    line += &measured(numbers).unwrap_or("silent".into());
    if numbers.over > 0 {
        line += &format!(", {} over 0 dB, so it clips", samples(numbers.over));
    }
    broken(line, numbers)
}

/// A line for each track, and once that they may go over 0 dB, if one does.
pub fn tracks(tracks: &[Track]) -> String {
    let mut lines: Vec<String> = tracks.iter().map(Track::line).collect();
    if tracks.iter().any(|track| track.numbers.over > 0) {
        lines.push("A track may go over 0 dB. Only what leaves Master can clip".into());
    }
    lines.join("\n")
}

impl Track {
    pub fn line(&self) -> String {
        let numbers = &self.numbers;
        let Some(mut line) = measured(numbers) else {
            // What's broken is the reason then, and a better one than any other.
            let why = match numbers.not_a_number {
                true => "silent".into(),
                false => self.why_silent.clone(),
            };
            return broken(format!("{}: {why}", self.name), numbers);
        };
        if numbers.over > 0 {
            line += &format!(", {} over 0 dB", samples(numbers.over));
        }
        if let Some((many, low, high)) = self.notes {
            line += &format!(", {} {}", counted(many, "note"), note_name(low));
            if high != low {
                line += &format!(" to {}", note_name(high));
            }
        }
        if self.goes_nowhere {
            line += ", goes nowhere, so it isn't in the mix";
        }
        broken(format!("{}: {line}", self.name), numbers)
    }
}

fn broken(line: String, numbers: &Numbers) -> String {
    match numbers.not_a_number {
        true => line + BROKEN,
        false => line,
    }
}

/// Nothing if there's no sound at all.
fn measured(numbers: &Numbers) -> Option<String> {
    let peak = tenths(numbers.peak?);
    if numbers.silent {
        return Some(format!("almost silent: its peak is {peak} dB"));
    }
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
        "{loudness}, peak {peak} dB, brightness {brightness}, width {width}, balance {balance}"
    ))
}

fn samples(many: u64) -> String {
    counted(many as usize, "sample")
}

/// `-14.2`, `-1`: one decimal, if it isn't 0.
fn tenths(x: f64) -> String {
    let x = (x * 10.0).round() / 10.0;
    (x + 0.0).to_string() // never "-0"
}

fn whole(x: f64) -> String {
    (x.round() + 0.0).to_string()
}

/// `190 Hz` or `1.8 kHz`. It's an average, so more digits would promise too much.
fn hertz(x: f64) -> String {
    let short = x.round();
    match short < 1_000.0 {
        true => format!("{} Hz", whole(short)),
        false => format!("{} kHz", tenths(x / 1_000.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            goes_nowhere: false,
        }
    }

    #[test]
    fn a_track_with_all_it_has() {
        let mut track = drums(DRUMS);
        let line = "Drums: loudness -17.9 LUFS, peak -4.1 dB, brightness 2.6 kHz, width 0 %, balance -5 -4 0 none -9 -12";
        assert_eq!(track.line(), format!("{line}, 48 notes C2 to F#2"));
        track.notes = Some((1, 36, 36));
        assert_eq!(track.line(), format!("{line}, 1 note C2"));
        track.notes = None;
        track.goes_nowhere = true;
        track.numbers.over = 12;
        let more = ", 12 samples over 0 dB, goes nowhere, so it isn't in the mix";
        assert_eq!(track.line(), format!("{line}{more}"));
        track.numbers.not_a_number = true;
        assert_eq!(track.line(), format!("{line}{more}{BROKEN}"));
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
        // Its being broken is why, whatever else is so.
        let broken = Numbers {
            not_a_number: true,
            ..NOTHING
        };
        assert_eq!(drums(broken).line(), format!("Drums: silent{BROKEN}"));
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
        let said = reply(first, "Master", &DRUMS, &some, &[]);
        assert!(said.chars().count() < MOST, "{}", said.chars().count());
        assert!(said.starts_with(first) && said.ends_with(MEANS));
        assert!(said.contains("\nTrack number 30: ") && !said.contains("don't fit"));

        let many: Vec<Track> = (1..=120).map(track).collect();
        let said = reply(first, "Master", &DRUMS, &many, &["break".into()]);
        assert!(said.chars().count() < MOST && said.ends_with(MEANS));
        let shown = said.matches("\nTrack number ").count();
        assert!(shown >= 30);
        let next = format!(
            "\n{} more tracks don't fit here, from Track number {} on. To hear them, name them in `what`.\n",
            120 - shown,
            shown + 1
        );
        assert!(said.contains(&next), "{said}");
        assert!(
            said.contains("\n\nThe recording \"break\" isn't loaded, so it's silent here.\n\n")
        );
        let two = ["break".into(), "my kick".into()];
        let said = reply(first, "Master", &DRUMS, &some, &two);
        let says = "\n\nThe recordings \"break\" and \"my kick\" aren't loaded, so they're silent here.\n\n";
        assert!(said.contains(says), "{said}");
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
