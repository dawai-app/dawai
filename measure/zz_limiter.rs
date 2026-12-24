//! A limiter comes on one of 200 tracks while the song plays, so all the others slide to the new timing. How long the pieces take
//! for the 2.5 seconds after that, beside the same song without it. #625, the chief architect's case.
#![allow(dead_code)]
use dawai::{Moves, OpenSong};
use serde_json::json;
use song::Song;
use std::time::Instant;
#[path = "/tmp/edit_speed_pub.rs"]
mod big;

const PIECE: usize = 128;

/// In milliseconds: the middle piece, the slowest of a hundred, and the slowest of all.
fn takes(song: &Song, edit: Option<serde_json::Value>) -> [f64; 4] {
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    big::asks(&mut open, tools::look, json!({})).unwrap();
    open.play().unwrap();
    open.go_on(48_000, |_| {}).unwrap();
    if let Some(step) = edit {
        let fields = json!({"steps": [step], "when": "now"});
        big::asks(&mut open, tools::edit, fields).unwrap();
    }
    let mut each = vec![];
    for _ in 0..(48_000 * 5 / 2) / PIECE {
        let began = Instant::now();
        open.go_on(PIECE, |_| {}).unwrap();
        each.push(began.elapsed().as_secs_f64() * 1e3);
    }
    assert_eq!(open.how_are_you().refused, None);
    each.sort_by(f64::total_cmp);
    let all = each.iter().sum::<f64>() / each.len() as f64;
    [
        all,
        each[each.len() / 2],
        each[each.len() * 99 / 100],
        each[each.len() - 1],
    ]
}

#[test]
fn a_limiter_comes() {
    let song = big::large(200).unwrap();
    for _ in 0..3 {
        for (what, edit) in [
            ("nothing changes", None),
            (
                "a knob changes",
                Some(json!({"set": {"Track 100.level": "-3 dB"}})),
            ),
            (
                "a limiter comes",
                Some(json!({"add": "node", "is": "limiter", "to": "Track 100"})),
            ),
        ] {
            let [mean, middle, slow, slowest] = takes(&song, edit);
            println!(
                "200 tracks, {what}: {PIECE} samples take {mean:.3} ms on average, {middle:.3} in the middle, {slow:.3} for the slowest \
                 of a hundred, {slowest:.3} at worst. They last 2.667 ms."
            );
        }
    }
}
