//! What was measured, in words. It never says whether that's good.
use super::in_time::{Broken, Shape};
use crate::MOST;
use crate::about::{counted, few};
use measure::{Clash, Moves, Note, Numbers};
use song::note_name;

/// Under the numbers in every reply: an agent has no other place to learn what they mean.
pub const MEANS: &str = "Balance is the share in 20-60, 60-250, 250-500, 500-2,000, 2,000-6,000 and over 6,000 Hz, in dB: 0 is all of the sound, -3 is half. Brightness is an average: to hear how a sound moves, use `note`. Width: 0 % is mono, 50 % is one side only or two unrelated sides, 100 % is two opposite sides.";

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
    clashes: &str,
    after: &str,
) -> String {
    let together = together(master, numbers);
    let by_itself = "Each track by itself, after its level:";
    let whole = |shown: usize| {
        let (shown, rest) = all.split_at(shown);
        let mut text = format!("{first}\n{together}{clashes}");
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
        format!("{text}{after}\n\n{MEANS}")
    };
    let mut shown = all.len();
    while shown > 0 && whole(shown).chars().count() >= MOST {
        shown -= 1;
    }
    whole(shown)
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
    format!("{first}\n{tracks}\n{together}{shape}{after}\n\n{MEANS}")
}

/// Under this, its windows are longer than the sound is.
const SHORT: f64 = 0.17; // seconds

/// `It's loudest 8 ms in, and rings for 240 ms after the note ends.` Nothing if it's never heard. `ends` is when the note does.
pub fn shape(shape: &Shape, ends: f64) -> Option<String> {
    let over = shape.over?;
    let loudest = long(shape.loudest);
    let after = over - ends;
    let mut line = if shape.still_sounds {
        let most = long(shape.all - ends);
        format!(
            "It's loudest {loudest} in, and still rings {most} after the note ends, where this stops."
        )
    } else if after >= 0.001 {
        let rings = long(after);
        format!("It's loudest {loudest} in, and rings for {rings} after the note ends.")
    } else if after > -0.001 {
        format!("It's loudest {loudest} in, and over as the note ends.")
    } else {
        let over = long(over);
        format!("It's loudest {loudest} in, and over after {over}, before the note ends.")
    };
    if over < SHORT {
        line += " It's very short, so its brightness and balance are rough.";
    }
    Some(line)
}

/// Brightness that moves by less than this isn't said to move.
const STEADY: f64 = 1.15;

/// A line for the pitch, and one for how the brightness moves. Nothing for what isn't there.
pub fn moves(note: &Note) -> String {
    let mut lines = String::new();
    if note.brightness.is_some() {
        lines += &match note.pitch {
            None => "\nIt has no clear pitch.".into(),
            Some(pitch) => {
                let name = note_name(pitch.note.into());
                let off = match pitch.cents.round() {
                    0.0 => String::new(),
                    cents if cents > 0.0 => format!(", {} too high", hundredths(cents)),
                    cents => format!(", {} too low", hundredths(-cents)),
                };
                format!("\nIts pitch is {name}{off}.")
            }
        };
    }
    if let Some(Moves {
        start,
        top,
        top_at,
        settled,
    }) = note.brightness
    {
        let least = start.min(settled);
        lines += &match top <= least * STEADY {
            true => format!("\nIts brightness stays near {}.", hertz(settled)),
            false => format!(
                "\nIts brightness: {} as it starts, {} at its brightest, {} in, and {} once it settles.",
                hertz(start),
                hertz(top),
                long(top_at),
                hertz(settled)
            ),
        };
    }
    lines
}

fn hundredths(cents: f64) -> String {
    let cents = whole(cents);
    let s = if cents == "1" { "" } else { "s" };
    format!("{cents} cent{s}")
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

/// The nodes that broke on the way, or nothing. Each broke by itself: the engine looks at every node before the next one gets
/// its sound.
pub fn broken(broken: &[Broken]) -> String {
    let mut names: Vec<String> = broken.iter().map(|one| one.name.clone()).collect();
    let [was, it] = match names.len() {
        0 => return String::new(),
        1 => ["was", "it"],
        _ => ["were", "them"],
    };
    if names.len() > 3 {
        let more = names.split_off(3).len();
        names.push(format!("{more} more"));
    }
    let names = few(&names);
    format!(
        "\n\n{names} broke while this played and {was} switched off, so the numbers are without {it} from there on. If you've just changed {it}, undo that. Otherwise remove {it}."
    )
}

/// The recordings that dawai hasn't loaded, or nothing.
pub fn missing(not_loaded: &[String]) -> String {
    match not_loaded {
        [] => String::new(),
        [one] => format!("\n\nThe recording \"{one}\" isn't loaded, so it's silent here."),
        some => {
            let quoted: Vec<String> = some.iter().map(|name| format!("\"{name}\"")).collect();
            let names = few(&quoted);
            format!("\n\nThe recordings {names} aren't loaded, so they're silent here.")
        }
    }
}

/// `Together, as it leaves Master: loudness -14.2 LUFS, …`
pub fn together(master: &str, numbers: &Numbers) -> String {
    let mut line = format!("Together, as it leaves {master}: ");
    line += &measured(numbers).unwrap_or("silent".into());
    if numbers.over > 0 {
        line += &format!(", {} over 0 dB, so it clips", samples(numbers.over));
    }
    line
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
            return format!("{}: {}", self.name, self.why_silent);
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
        format!("{}: {line}", self.name)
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
        let note = |pitch: Option<(u8, f64)>, moves: [f64; 4]| {
            let [start, top, top_at, settled] = moves;
            super::moves(&Note {
                pitch: pitch.map(|(note, cents)| measure::Pitch { note, cents }),
                brightness: Some(Moves {
                    start,
                    top,
                    top_at,
                    settled,
                }),
                not_a_number: false,
            })
        };
        let opens = [372.0, 1_900.0, 0.62, 900.0];
        let line = "\nIts brightness: 372 Hz as it starts, 1.9 kHz at its brightest, 620 ms in, and 900 Hz once it settles.";
        for (pitch, says) in [
            (Some((36, 0.4)), "Its pitch is C2."),
            (Some((36, 12.6)), "Its pitch is C2, 13 cents too high."),
            (Some((36, -1.2)), "Its pitch is C2, 1 cent too low."),
            (None, "It has no clear pitch."),
        ] {
            assert_eq!(note(pitch, opens), format!("\n{says}{line}"));
        }
        let steady = note(None, [440.0, 460.0, 0.2, 450.0]);
        assert!(
            steady.ends_with("\nIts brightness stays near 450 Hz."),
            "{steady}"
        );
        assert_eq!(super::moves(&Note::default()), "");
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
        let said = reply(first, "Master", &DRUMS, &some, "", "");
        assert!(said.chars().count() < MOST, "{}", said.chars().count());
        assert!(said.starts_with(first) && said.ends_with(MEANS));
        assert!(said.contains("\nTrack number 30: ") && !said.contains("don't fit"));

        let many: Vec<Track> = (1..=120).map(track).collect();
        let said = reply(
            first,
            "Master",
            &DRUMS,
            &many,
            "",
            &missing(&["break".into()]),
        );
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
        let said = reply(first, "Master", &DRUMS, &some, "", &missing(&two));
        let says = "\n\nThe recordings \"break\" and \"my kick\" aren't loaded, so they're silent here.\n\n";
        assert!(said.contains(says), "{said}");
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
            shape(&it, 1.0).unwrap()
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
        assert_eq!(shape(&Shape::default(), 1.0), None);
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
