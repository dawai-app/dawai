//! A new instrument made from nodes, tried where only the agent hears it (#46), and a drum kit from the agent's own sound
//! files. One undo takes each of them back to the start.
use super::agent::{Agent, song};
use super::common::{Dawai, Place};
use super::{has, loaded};
use serde_json::{Value, json};
use sound_files::float_wav;
use std::fs;

/// What `hear` says of one note, which has to sound.
fn one_note(agent: &Agent, mut ask: Value, note: &str) -> String {
    ask["note"] = note.into();
    let said = agent.does("hear", ask);
    assert!(!said.contains("silent"), "{said}");
    said
}

#[test]
fn an_agent_makes_a_new_instrument_in_private_and_one_undo_takes_it_back() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let new = song(&dawai, &place);

    juniper.does(
        "edit",
        json!({"try": "swirl", "steps": [
            {"add": "track", "name": "Lead"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "set": {"release": "250 ms"}, "inside": [
                {"is": "saw", "name": "Low", "set": {"tune": "-0.08 st"}},
                {"is": "saw", "name": "High", "set": {"tune": "0.08 st"}},
                {"is": "filter", "set": {"cutoff": "500 Hz"}},
                {"is": "envelope", "set": {"decay": "600 ms", "sustain": "20 %"}}
            ]},
            {"add": "node", "is": "echo", "to": "lead"},
            {"add": "node", "is": "lfo", "name": "Slow", "to": "lead", "set": {"cycle": "16 beats"}},
            {"connect": "lead/envelope", "to": "lead/filter.cutoff", "by": "+36 st"},
            {"connect": "lead/slow", "to": "lead/echo.mix", "by": "+20 %"}
        ]}),
    );
    let said = one_note(
        &juniper,
        json!({"try": "swirl", "what": ["lead"]}),
        "F3 2 v100",
    );
    assert!(
        said.contains("through Lead alone") && said.contains("peak "),
        "{said}"
    );
    assert!(
        song(&dawai, &place) == new,
        "the person has some of the try"
    );

    juniper.does("edit", json!({"apply": "swirl", "say": "a two-saw lead"}));
    assert!(has(&song(&dawai, &place), "Lead"));
    juniper.does("undo", json!({}));
    assert!(song(&dawai, &place) == new, "something stayed behind");
}

/// A short hit, as loud as `peak`.
fn hit(peak: f32) -> Vec<u8> {
    let sound: Vec<[f32; 2]> = (0..4_800)
        .map(|i| [peak * (-(i as f32) / 800.0).exp() * (i as f32 * 0.3).cos(); 2])
        .collect();
    float_wav(&sound, 48_000).unwrap()
}

/// The peak that `hear` gives, in dB.
fn peak(said: &str) -> f64 {
    let (_, rest) = said.split_once("peak ").unwrap_or_else(|| panic!("{said}"));
    let number = rest.split(' ').next().expect("a number").parse();
    number.unwrap_or_else(|_| panic!("{said}"))
}

#[test]
fn an_agent_makes_a_drum_kit_from_its_own_files_and_one_undo_takes_it_back() {
    let place = Place::new();
    fs::create_dir(place.at("Music")).unwrap();
    // Each is half as loud as the one before, so what's heard says which one played.
    let drums = [
        ("thud", "C2", 0.8),
        ("crack", "D2", 0.4),
        ("tick", "F#2", 0.2),
        ("tshh", "A#2", 0.1),
    ];
    for (name, _, loud) in drums {
        fs::write(place.at(&format!("Music/{name}.wav")), hit(loud)).unwrap();
    }
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let juniper = Agent::joins(&place, &dawai);
    let new = song(&dawai, &place);

    let mut steps: Vec<Value> = drums
        .iter()
        .map(|(name, _, _)| {
            json!({"add": "sample", "name": name, "file": format!("~/Music/{name}.wav")})
        })
        .collect();
    let samples: Vec<Value> = drums
        .iter()
        .map(|(name, note, _)| {
            json!({"sample": name, "lowest": note, "highest": note, "follow": "off"})
        })
        .collect();
    steps.extend([
        json!({"add": "track", "name": "Kit"}),
        json!({"add": "node", "is": "notes", "name": "Voices", "to": "kit", "set": {"until": "The end"},
            "inside": [{"is": "sampler", "set": {"samples": samples}}]}),
        json!({"add": "clip", "to": "kit", "name": "Beat", "at": "1|1", "for": "1 bar",
            "notes": "1|1 C2 1\n1|2 D2 1\n1|3 F#2 1\n1|4 A#2 1"}),
    ]);
    juniper.does("edit", json!({"steps": steps}));
    assert_eq!(loaded(&mut dawai), drums.len());

    let of_kit = || json!({"what": ["kit"]});
    let peaks =
        drums.map(|(_, note, _)| peak(&one_note(&juniper, of_kit(), &format!("{note} .25"))));
    for pair in peaks.windows(2) {
        assert!(
            (pair[0] - pair[1] - 6.0).abs() < 0.5,
            "each note plays its own file: {peaks:?}"
        );
    }
    let said = juniper.does("hear", json!({"what": ["kit"], "note": "E2 .25"}));
    assert!(
        said.contains("silent") && said.contains("no recording for E2"),
        "{said}"
    );

    juniper.does("undo", json!({}));
    assert!(song(&dawai, &place) == new, "something stayed behind");
}
