//! The loudness of the last 3 seconds, against what `Meter` says of the same sound.
use measure::{LatelyMeter, Meter};

const RATE: u32 = 48_000;

fn tone(rate: u32, hz: f32, level: f32, seconds: f32) -> Vec<[f32; 2]> {
    let turn = std::f32::consts::TAU * hz / rate as f32;
    (0..(seconds * rate as f32) as usize)
        .map(|i| [level * ((i % rate as usize) as f32 * turn).sin(); 2])
        .collect()
}

fn whole(rate: u32, sound: &[[f32; 2]]) -> f64 {
    let mut meter = Meter::new(rate).unwrap();
    meter.add(sound);
    meter.finish().loudness.unwrap()
}

#[track_caller]
fn near(is: Option<f64>, wanted: f64) {
    let is = is.expect("there's a number");
    assert!((is - wanted).abs() < 0.1, "{is}, not {wanted}");
}

#[test]
fn a_steady_tone_is_as_loud_as_the_other_meter_says() {
    for (rate, hz, level) in [
        (RATE, 1_000.0, 0.5),
        (RATE, 60.0, 0.9),
        (44_100, 5_000.0, 0.05),
        (96_000, 200.0, 1.5),
    ] {
        let sound = tone(rate, hz, level, 4.0);
        let mut meter = LatelyMeter::new(rate).unwrap();
        for piece in sound.chunks(137) {
            meter.add(piece);
        }
        near(meter.loudness(), whole(rate, &sound));
    }
}

#[test]
fn what_is_older_than_3_seconds_is_forgotten() {
    let mut meter = LatelyMeter::new(RATE).unwrap();
    meter.add(&tone(RATE, 1_000.0, 0.9, 5.0));
    let quiet = tone(RATE, 1_000.0, 0.01, 4.0);
    meter.add(&quiet);
    near(meter.loudness(), whole(RATE, &quiet));
}

#[test]
fn without_3_whole_seconds_or_in_silence_there_is_no_number() {
    let mut meter = LatelyMeter::new(RATE).unwrap();
    let sound = tone(RATE, 1_000.0, 0.5, 3.0);
    meter.add(&sound[1..]);
    assert_eq!(meter.loudness(), None);
    meter.add(&sound[..1]);
    assert!(meter.loudness().is_some());
    meter.clear();
    meter.add(&sound[1..]);
    assert_eq!(meter.loudness(), None, "it begins anew");
    // Under -60 dB, which is silent for the other meter too.
    meter.add(&tone(RATE, 1_000.0, 0.000_9, 4.0));
    assert_eq!(meter.loudness(), None);
    meter.add(&[[f32::NAN, f32::INFINITY]; 100]);
    meter.add(&sound);
    assert!(meter.loudness().unwrap().is_finite());
}
