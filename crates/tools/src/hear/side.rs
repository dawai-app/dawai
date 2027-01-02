//! Where a track is between left and right, in words. Left and right are written as the window writes a pan.
use super::say;
use crate::places::Bars;
use measure::{Often, SPAN, Side, Sides, Spot};
use song::Records;
use time::Ticks;

/// Said under the numbers when a line says where a track is.
pub const MEANS_AFTER: &str = " Left and right are as `pan` counts them. Movement faster than about 5 times a second, or once a second in a wide sound, doesn't show.";

/// Said after that when there's a `Side by` line of a track that isn't said to move.
pub const WANDERS: &str =
    " A wide sound wanders by itself too, so compare with the same bars before your change.";

/// The most places that are told.
const MOST_PLACES: i64 = 16;

/// `60 % left`, or `the middle`.
fn at(pan: f64) -> String {
    match pan.abs().round() {
        0.0 => "the middle".into(),
        far if pan < 0.0 => format!("{far} % left"),
        far => format!("{far} % right"),
    }
}

/// `sits 30 % left`, or how it moves.
pub fn words(side: Side) -> String {
    match side {
        Side::Sits(pan) => format!("sits {}", at(pan)),
        Side::Goes { from, to } => format!("goes from {} to {}", at(from), at(to)),
        Side::Moves { left, right, often } => {
            let often = often.map_or_else(String::new, how_often);
            format!("moves between {} and {}{often}", at(left), at(right))
        }
    }
}

fn how_often(often: Often) -> String {
    match often.every {
        _ if !often.even => " (at uneven times)".into(),
        every if every < 0.5 => format!(" (about {} times a second)", say::tenths(1.0 / every)),
        every => format!(" (about every {} s)", say::tenths(every)),
    }
}

/// The parts of some bars that it can be told for.
#[derive(Clone, Debug, PartialEq)]
pub struct Parts {
    /// `beat`, `bar` or `2 bars`.
    each: String,
    /// What each is called, and where it begins and ends, in seconds after the first begins.
    parts: Vec<(String, f64, f64)>,
}

/// Every beat of these bars if they fit, or else every bar, or else groups of bars.
pub fn parts(records: &Records, bars: &Bars, to: Ticks, (first, last): (i64, i64)) -> Parts {
    let many = last - first + 1;
    let beats: Vec<Ticks> = match many <= MOST_PLACES {
        true => (first..=last).flat_map(|bar| bars.beats_in(bar)).collect(),
        false => vec![],
    };
    let group = (many + MOST_PLACES - 1) / MOST_PLACES;
    let (each, starts): (String, Vec<(String, Ticks)>) =
        if (1..=MOST_PLACES).contains(&(beats.len() as i64)) {
            let named = beats.iter().map(|&at| (bars.place(at), at));
            // A bar line is written with its beat too, like the rest.
            let named = named.map(|(name, at)| match name.contains('|') {
                true => (name, at),
                false => (format!("{name}|1"), at),
            });
            ("beat".into(), named.collect())
        } else {
            let starts = (first..=last).step_by(group as usize);
            let named = starts.filter_map(|bar| {
                let end = last.min(bar + group - 1);
                let name = match end > bar {
                    true => format!("{bar}-{end}"),
                    false => bar.to_string(),
                };
                Some((name, bars.start_of(bar)?))
            });
            let each = match group {
                1 => "bar".into(),
                group => format!("{group} bars"),
            };
            (each, named.collect())
        };
    let map = stage::time_map(records);
    let second = |at: Ticks| map.seconds(at).0;
    let began = starts.first().map_or(0.0, |start| second(start.1));
    let ends = starts.iter().skip(1).map(|start| start.1).chain([to]);
    let parts = starts.iter().zip(ends);
    let parts =
        parts.map(|((name, at), end)| (name.clone(), second(*at) - began, second(end) - began));
    Parts {
        each,
        parts: parts.filter(|part| part.2 > part.1).collect(),
    }
}

/// `Side by beat: 17|1 60 % left, 17|2 20 % left`, if the parts differ. Also for one that isn't said to move: these are
/// only numbers, and an agent sees its pan in them.
pub fn by_part(parts: &Parts, sides: &Sides) -> Option<String> {
    let spots = parts.parts.iter();
    let spots: Vec<(&str, Spot)> = spots
        .map(|(name, from, to)| (&name[..], sides.spot(*from, *to)))
        .collect();
    let pans = spots.iter().flat_map(|(_, spot)| match *spot {
        Spot::Silent => [None, None],
        Spot::At(pan) => [Some(pan), None],
        Spot::From(from, to) => [Some(from), Some(to)],
    });
    let (least, most) = pans
        .flatten()
        .fold((f64::MAX, f64::MIN), |(least, most), pan| {
            (least.min(pan), most.max(pan))
        });
    if most - least < SPAN {
        return None;
    }
    let each = spots.iter().map(|(name, spot)| {
        let spot = match *spot {
            Spot::Silent => "silent".into(),
            Spot::At(pan) => at(pan),
            Spot::From(from, to) => format!("{} to {}", at(from), at(to)),
        };
        format!("{name} {spot}")
    });
    let each: Vec<String> = each.collect();
    Some(format!("Side by {}: {}", parts.each, each.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::Names;
    use crate::test_song::Made;

    #[test]
    fn beats_if_they_fit_or_else_bars_or_groups_of_them() {
        let made = Made::new();
        let records = made.song().records();
        let names = Names::new(records);
        let bars = names.bars();
        let of = |first, last| {
            let to = bars.start_of(last + 1).unwrap();
            let parts = parts(records, bars, to, (first, last));
            let names: Vec<String> = parts.parts.iter().map(|part| part.0.clone()).collect();
            (parts.each, names)
        };
        let (each, named) = of(17, 20);
        assert_eq!((&each[..], named.len()), ("beat", 16));
        assert_eq!(named[..5], ["17|1", "17|2", "17|3", "17|4", "18|1"]);
        let (each, named) = of(1, 5);
        assert_eq!(
            (&each[..], &named[..2]),
            ("bar", &["1".to_string(), "2".to_string()][..])
        );
        let (each, named) = of(1, 33);
        assert_eq!((&each[..], named.len()), ("3 bars", 11));
        assert_eq!((&named[0][..], &named[10][..]), ("1-3", "31-33"));
    }

    #[test]
    fn the_parts_are_told_when_they_differ_also_of_one_that_isnt_said_to_move() {
        // Two unrelated tones, one on each side, and the right one a little quieter in the second second.
        let sides = |quieter: f64| {
            let sound: Vec<[f32; 2]> = (0..96_000)
                .map(|i| {
                    let t = f64::from(i) / 48_000.0;
                    let right = if t < 1.0 { 0.5 } else { 0.5 * quieter };
                    let [left, right] = [(440.0, 0.5), (600.0, right)]
                        .map(|(hz, loud)| loud * (std::f64::consts::TAU * hz * t).sin());
                    [left as f32, right as f32]
                })
                .collect();
            let mut meter = measure::SideMeter::new(48_000).unwrap();
            meter.add(&sound);
            meter.finish()
        };
        let parts = Parts {
            each: "beat".into(),
            parts: vec![("1|1".into(), 0.0, 1.0), ("1|2".into(), 1.0, 2.0)],
        };
        let uneven = sides(0.85);
        assert!(matches!(uneven.side(), None | Some(Side::Sits(_))));
        let says = by_part(&parts, &uneven).unwrap();
        assert_eq!(says, "Side by beat: 1|1 the middle, 1|2 35 % left");
        assert_eq!(by_part(&parts, &sides(1.0)), None);
    }

    #[test]
    fn places_are_written_as_a_pan_is() {
        assert_eq!(words(Side::Sits(-30.4)), "sits 30 % left");
        let goes = Side::Goes {
            from: -0.2,
            to: 59.6,
        };
        assert_eq!(words(goes), "goes from the middle to 60 % right");
        let moves = |often| Side::Moves {
            left: -60.0,
            right: 60.0,
            often,
        };
        let says = "moves between 60 % left and 60 % right";
        assert_eq!(words(moves(None)), says);
        let every = |every, even| moves(Some(Often { every, even }));
        assert_eq!(words(every(2.0, true)), format!("{says} (about every 2 s)"));
        assert_eq!(
            words(every(0.25, true)),
            format!("{says} (about 4 times a second)")
        );
        assert_eq!(
            words(every(2.0, false)),
            format!("{says} (at uneven times)")
        );
    }
}
