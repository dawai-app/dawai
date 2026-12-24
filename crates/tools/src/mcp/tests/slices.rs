//! `hear` on a sample, through the whole way an agent asks.
use super::*;
use song::{Kind, Song};
use std::sync::mpsc::channel;

const RATE: u32 = 48_000;

/// A low tone, then noise, then silence, a third of a second each. The tone ends where a wave of it does.
fn three() -> Vec<[f32; 2]> {
    let third = RATE as usize / 3;
    let tone = (0..third).map(|i| 0.5 * (i as f32 * 99.0 * std::f32::consts::TAU / 48_000.0).sin());
    let mut seed = 1u32;
    let noise = (0..third).map(move |_| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as f32 / 65_535.0 * 0.5 - 0.25
    });
    let all = tone.chain(noise).map(|x| [x; 2]);
    all.chain((0..third).map(|_| [0.0; 2])).collect()
}

fn recording(rate: u32, sound: Vec<[f32; 2]>) -> crate::Recording {
    let sound = sound.into();
    crate::Recording { rate, sound }
}

/// A desk where the agent Juniper has looked, with a sample for each of these: its name, its file and how many frames the
/// song says it has. Each is 4 beats.
fn with(samples: &[(&str, &'static str, i64)]) -> Desk {
    with_stand(samples).0
}

fn with_stand(samples: &[(&str, &'static str, i64)]) -> (Desk, Arc<Mutex<Stand>>) {
    let (desk, stand) = desk();
    let (tell, slow) = channel::<Slow>();
    thread::spawn(move || slow.into_iter().for_each(|job| job()));
    {
        let mut stand = stand.lock().unwrap();
        stand.slow = Some(tell);
        stand
            .recordings
            .insert("three.wav", recording(RATE, three()));
        let faint = vec![[0.0002; 2]; 4_800];
        stand.recordings.insert("faint.wav", recording(RATE, faint));
        let none = vec![[0.0; 2]; 4_800];
        stand.recordings.insert("none.wav", recording(RATE, none));
        stand.recordings.insert("odd.wav", recording(100, three()));
        for &(name, file, frames) in samples {
            adds(&mut stand, name, file, frames);
        }
    }
    look(&desk, json!({}));
    (desk, stand)
}

fn adds(stand: &mut Stand, name: &str, file: &str, frames: i64) {
    let mut sample = None;
    stand
        .stage
        .make_steps(&mut |song: &mut Song| sample = Some(song.new_id(Kind::Sample)));
    let fields = [
        ("name", name.into()),
        ("file", file.into()),
        ("rate", i64::from(RATE).into()),
        ("frames", frames.into()),
        ("channels", 1i64.into()),
        ("beats", 4.0.into()),
    ];
    let ask = Ask::person(song::By::new(&Who::new("p1"), 0, 1));
    let made = stand
        .stage
        .edit(vec![Step::make(sample.unwrap(), fields)], ask);
    made.unwrap();
}

fn hears(desk: &Desk, mut fields: Value) -> (String, bool) {
    fields["me"] = "Juniper".into();
    call(desk, "hear", fields)
}

fn cuts(desk: &Desk, steps: Value) -> String {
    let (says, is_error) = call(desk, "edit", json!({"me": "Juniper", "steps": steps}));
    assert!(!is_error, "{says}");
    says
}

#[test]
fn each_slice_has_what_is_in_it() {
    // The second song counts twice as many frames as its recording has.
    for frames in [48_000, 96_000] {
        let desk = with(&[("Chop", "three.wav", frames)]);
        let says = cuts(&desk, json!([{"set": {"chop.slices": "3 equal"}}]));
        let finds = "\nhear with \"what\": [\"Chop\"] says how loud and how bright each one is";
        assert!(says.contains(finds), "{says}");
        let (says, is_error) = hears(&desk, json!({"what": ["chop"]}));
        assert!(!is_error, "{says}");
        let lines: Vec<&str> = says.lines().collect();
        // The stand's song never plays, so the reply also says what hasn't landed.
        let first = "Chop, 4 beats, as it was recorded, slice by slice";
        assert!(lines[0].starts_with(first), "{says}");
        assert!(
            lines[1].starts_with("Chop/1 at 0: peak -6 dB, brightness "),
            "{says}"
        );
        assert!(
            lines[1].ends_with(" Hz") && !lines[1].ends_with("kHz"),
            "{says}"
        );
        assert!(lines[2].starts_with("Chop/2 at 1.333: peak -1"), "{says}");
        assert!(lines[2].ends_with(" kHz"), "{says}");
        assert_eq!(lines[3], "Chop/3 at 2.667: silent");
        assert_eq!(
            lines[4..],
            [
                "",
                "Places are in beats. Brightness is an average, and rough for a slice under 170 ms."
            ]
        );
    }
}

#[test]
fn a_sample_that_isnt_cut_is_one_line_and_another_cut_can_be_tried() {
    let desk = with(&[
        ("Chop", "three.wav", 48_000),
        ("Faint", "faint.wav", 4_800),
        ("None", "none.wav", 4_800),
    ]);
    let (says, _) = hears(&desk, json!({"what": ["chop"]}));
    assert!(
        says.starts_with("Chop, 4 beats, as it was recorded: peak -")
            && says.ends_with("\n\nBrightness is an average."),
        "{says}"
    );
    let (says, _) = hears(&desk, json!({"what": ["faint"]}));
    assert!(says.contains(": almost silent: its peak is -7"), "{says}");
    let (says, _) = hears(&desk, json!({"what": ["none"]}));
    assert!(says.contains(": silent"), "{says}");
    let steps = json!([{"set": {"chop.slices": "2 equal"}}]);
    let (says, _) = hears(&desk, json!({"what": ["chop"], "steps": steps}));
    assert!(
        says.starts_with("Chop, 4 beats, as it was recorded, slice by slice.")
            && says.contains(" Your step is in it too, but not in the song.\n")
            && says.contains("\nChop/2 at 2: "),
        "{says}"
    );
    let (says, _) = hears(&desk, json!({"what": ["chop"]}));
    assert!(!says.contains("Chop/"), "{says}");
}

#[test]
fn a_track_of_the_same_name_is_heard_with_bars() {
    let (desk, stand) = with_stand(&[]);
    cuts(&desk, json!([{"add": "track", "name": "Chop"}]));
    // dawai refuses to add a second thing of one name, but a song can come to have them.
    adds(&mut stand.lock().unwrap(), "Chop", "three.wav", 48_000);
    let (says, is_error) = hears(&desk, json!({"what": ["Chop"]}));
    assert!(!is_error && says.contains("as it was recorded"), "{says}");
    let (says, is_error) = hears(&desk, json!({"what": ["Chop"], "bars": "1"}));
    assert!(!is_error && says.starts_with("Bar 1"), "{says}");
}

#[test]
fn what_cant_be_measured_says_why() {
    let desk = with(&[
        ("Chop", "three.wav", 48_000),
        ("Lost", "lost.wav", 48_000),
        ("Odd", "odd.wav", 48_000),
    ]);
    cuts(&desk, json!([{"set": {"chop.slices": "3 equal"}}]));
    let refused = |fields, expected: &str| {
        assert_eq!(hears(&desk, fields), (expected.into(), true));
    };
    refused(
        json!({"what": ["chop", "lost"]}),
        "Chop is a sample, and hear takes one of those by itself. Leave the others out.",
    );
    refused(
        json!({"what": ["chop/3"]}),
        "hear measures all the slices of a sample at once. Use \"what\": [\"Chop\"].",
    );
    refused(
        json!({"what": ["chop"], "bars": "1"}),
        "Chop is a sample, so it takes no \"bars\". Leave them out.",
    );
    refused(
        json!({"what": ["chop"], "note": "C2 1 v100"}),
        "Chop is a sample, and a note goes through a track. Name the track that plays it, or leave \"note\" out.",
    );
    refused(
        json!({"what": ["lost"]}),
        "The file of Lost is missing, so it can't be measured. Ask the person where it is.",
    );
    refused(
        json!({"what": ["odd"]}),
        "Odd can't be read, so it can't be measured. Ask the person to look at the file.",
    );
}
