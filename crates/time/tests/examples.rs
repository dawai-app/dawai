//! Runs examples.json, which the window's tests will run too.
use serde_json::Value;
use time::*;

fn whole(value: &Value) -> i64 {
    value
        .as_i64()
        .unwrap_or_else(|| panic!("{value} should be a whole number"))
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} should be a number"))
}

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value[name]
        .as_array()
        .unwrap_or_else(|| panic!("no list called {name} in {value}"))
}

fn build(song: &Value) -> Result<TimeMap, TimeError> {
    let signature = |s: &Value| SignatureChange {
        at: Ticks(whole(&s["at"])),
        top: whole(&s["top"]) as u32,
        bottom: whole(&s["bottom"]) as u32,
    };
    let tempo = |t: &Value| TempoChange {
        at: Ticks(whole(&t["at"])),
        bpm: number(&t["bpm"]),
        glides: t["glides"].as_bool().unwrap(),
    };
    TimeMap::new(
        &list(song, "signatures")
            .iter()
            .map(signature)
            .collect::<Vec<_>>(),
        &list(song, "tempos").iter().map(tempo).collect::<Vec<_>>(),
    )
}

fn close(found: f64, expected: f64, within: f64, about: &str) {
    assert!(
        (found - expected).abs() <= within,
        "{about}: found {found}, expected {expected}"
    );
}

#[test]
fn every_example_holds() {
    let file: Value = serde_json::from_str(include_str!("../examples.json")).unwrap();

    for song in list(&file, "songs") {
        let map = build(song).unwrap();
        let about = |example: &Value| format!("{}: {example}", song["name"]);

        for place in list(song, "places") {
            let about = about(place);
            let ticks = Ticks(whole(&place["ticks"]));
            let bar_beat = BarBeat {
                bar: whole(&place["bar"]),
                beat: number(&place["beat"]),
            };
            let seconds = Seconds(number(&place["seconds"]));
            assert_eq!(map.bar_beat(ticks), bar_beat, "{about}");
            assert_eq!(map.ticks_at_bar_beat(bar_beat), Ok(ticks), "{about}");
            close(map.seconds(ticks).0, seconds.0, 1e-9, &about);
            close(
                map.ticks_at_seconds(seconds).0,
                ticks.0 as f64,
                1e-6,
                &about,
            );
        }
        for place in list(song, "between ticks") {
            let about = about(place);
            let (ticks, seconds) = (number(&place["ticks"]), number(&place["seconds"]));
            close(map.seconds(FineTicks(ticks)).0, seconds, 1e-9, &about);
            close(
                map.ticks_at_seconds(Seconds(seconds)).0,
                ticks,
                1e-6,
                &about,
            );
        }
        for next in list(song, "next") {
            let from = Ticks(whole(&next["from"]));
            for (name, line) in [
                ("beat", Line::Beat),
                ("bar", Line::Bar),
                ("2 bars", Line::Bars(2.try_into().unwrap())),
                ("4 bars", Line::Bars(4.try_into().unwrap())),
            ] {
                let expected = Ticks(whole(&next[name]));
                assert_eq!(
                    map.next(line, from),
                    expected,
                    "next {name}, {}",
                    about(next)
                );
            }
        }
        for place in list(song, "no such place") {
            let bar_beat = BarBeat {
                bar: whole(&place["bar"]),
                beat: number(&place["beat"]),
            };
            let refusal = map.ticks_at_bar_beat(bar_beat).unwrap_err();
            assert_eq!(refusal.to_string(), place["says"].as_str().unwrap());
        }
    }

    for song in list(&file, "refused") {
        assert_eq!(
            build(song).unwrap_err().to_string(),
            song["says"].as_str().unwrap()
        );
    }
}
