
/// Never merged: how long the longest edits hold the song's thread.
#[test]
#[ignore]
fn zz_how_long_the_longest_edits_take() {
    use std::time::Instant;
    {
        let mut made = Made::new();
        for t in 0..30 {
            let id = made.track(&format!("Track {t}"), f64::from(t));
            made.bass(id);
            let clip = made.clip(id, "Part", 0.0, 200.0, 200.0);
            let steps = (0..200).map(|n| {
                let id = made.stage.make_steps(|song| song.new_id(Kind::Note));
                let fields = [("in", clip.into()), ("at", quarters(f64::from(n))), ("pitch", 40i64.into()), ("len", quarters(0.5)), ("vel", 96i64.into())];
                Step::make(id, fields)
            }).collect();
            made.edit(steps, "Robin");
        }
        let song = Small { made, ..small() };
        let seen = Some(Seen::from_now(song.made.song()));
        let mut desk = Pretend { song, seen };
        for round in 0..5 {
            let steps: Vec<Json> = (0..50).map(|n| json!({"set": {format!("track {}.level", n % 30): -1 - round - n / 30}})).collect();
            let t = Instant::now();
            desk.call(edit, json!({"steps": steps})).unwrap();
            println!("50 steps: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
            let records = desk.song.made.song().records().clone();
            let t = Instant::now();
            for _ in 0..50 { std::hint::black_box(Names::new(&records)); }
            println!("  of which names, 50 times: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            for _ in 0..49 { std::hint::black_box(records.with(vec![])).ok(); }
            println!("  a copy with nothing changed, 49 times: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            for _ in 0..49 { stage::try_time_map(&records).ok(); }
            println!("  counting in bars, 49 times: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
            let lines: String = (0..5000).map(|n| format!("{}|{} C{} .25 v96\n", n / 16 + 1, 1.0 + f64::from(n % 16) / 4.0, 1 + (n + round) % 5)).collect();
            let t = Instant::now();
            desk.call(edit, json!({"steps": [{"add": "clip", "to": "track 1", "at": format!("{}|1", 400 * (round + 1)), "for": "313 bars", "name": format!("Big {round}"), "notes": lines}]})).unwrap();
            println!("a new clip of 5000 notes: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            desk.call(crate::undo::undo, json!({})).unwrap();
            println!("  undone: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
        }
    }
}
