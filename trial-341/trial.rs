//! Throwaway trials of the reviewer.
use common::disk::{Left, Pretend, Says};
use common::*;
use song::random::{Dice, allowed};
use song::saving::testing::Steps;
use song::*;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

mod common;

fn env(name: &str, usual: u64) -> u64 { std::env::var(name).ok().map_or(usual, |n| n.parse().unwrap()) }
fn name(song: &mut Song, name: &str) -> u64 {
    song.edit(vec![Step::set(Id::SONG, "name", name)], by("person")).unwrap().unwrap()
}
fn same(a: &Song, b: &Song) -> bool { a.records() == b.records() && a.since(0).eq(b.since(0)) }

/// Every field of every record there is, by way of every odd value, and back.
#[test]
fn every_value_reads_back() {
    let mut song = Song::new(all_nodes());
    let mut dice = Dice::new(5);
    for _ in 0..400 { let s = allowed(&mut song, &mut dice); song.edit(s, by("person")).unwrap(); }
    let mut odd: Vec<Value> = vec![
        "".into(), "t3".into(), "\u{0}\u{1f}\"\\\u{2028}\u{1F3B5}\u{feff}\r\n".into(), "{\"id\":\"a3\"}".into(),
        true.into(), false.into(), Id::MAIN.into(), Id::SONG.into(), Id::new(Kind::Note, Id::LAST_NUMBER).into(),
        i64::MIN.into(), i64::MAX.into(), 0i64.into(), (-1i64).into(), (1i64 << 53).into(),
        f64::INFINITY.into(), f64::NEG_INFINITY.into(), f64::NAN.into(), f64::MIN_POSITIVE.into(), 5e-324.into(), f64::MAX.into(),
        0.0.into(), (-0.0).into(), 1e15.into(), 1e16.into(), 1e17.into(), 1e21.into(), 1e22.into(), 1e23.into(), 1e-7.into(),
        9007199254740993.0.into(), 18446744073709551616.0.into(), 0.1.into(), 123456.0.into(), 7.0.into(),
    ];
    for t in [0, 1, -1, 7, 959, 961, i64::MAX, i64::MIN, 1 << 53, (1 << 53) + 1, 9_600_000_000, 9_600_000_001] { odd.push(time::Ticks(t).into()); }
    let (mut took, mut not) = (0, 0);
    let all: Vec<(Id, Vec<(String, Value)>)> = song.records().iter().map(|(id, r)| (id, r.fields().map(|(f, v)| (f.to_string(), v.clone())).collect())).collect();
    for (id, fields) in all {
        for (field, back) in fields {
            for odd in &odd {
                let steps = vec![Step::set(id, field.clone(), odd.clone()), Step::set(id, field.clone(), back.clone())];
                match song.edit(steps, by("person")) { Ok(Some(_)) => took += 1, _ => not += 1 }
            }
        }
    }
    // Orders aren't rounded, so any number at all.
    let track = song.records().of(Kind::Track).next().unwrap().0;
    for _ in 0..20_000 {
        let x = f64::from_bits(((dice.whole(0, u32::MAX as i64) as u64) << 32 | dice.whole(0, u32::MAX as i64) as u64));
        if x.is_finite() { song.edit(vec![Step::set(track, "order", x)], by("person")).unwrap(); }
    }
    for (n, text) in ["", "\"", "\u{0}", "a\nb", "\u{2028}", "\\u0041", "é→\u{1F3B5}"].iter().enumerate() {
        let who = By { title: Some(text.to_string()), date: i64::MIN, bar: i64::MAX, ..By::new(&Who::new(text), 0, 1) };
        song.edit_group(text, vec![Step::set(Id::SONG, "name", format!("N{n}"))], who).unwrap();
    }
    let steps = Steps::make(Pretend::default(), &Song::new(all_nodes())).unwrap();
    let mut steps = steps; steps.add(&song).unwrap();
    let early = steps.disk().clone();
    for disk in [early, steps.close(&song).unwrap()] {
        let (opened, _, notes) = Steps::open(disk, all_nodes()).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        for (a, b) in song.since(0).zip(opened.since(0)) { assert_eq!(a, b); }
        assert!(same(&song, &opened));
    }
    println!("{took} detours taken, {not} refused");
    assert!(took > 1000);
}

/// One song, stopped again and again: power cuts, kills, failures, full disks, one after another.
#[test]
fn stopped_again_and_again() {
    let from = env("SEED", 1);
    let mut seen: BTreeMap<&str, u64> = BTreeMap::new();
    for seed in from..from + env("SESSIONS", 60) {
        let run = AssertUnwindSafe(|| chain(seed, &mut seen));
        if let Err(e) = catch_unwind(run) { println!("SEED={seed}"); std::panic::resume_unwind(e); }
    }
    println!("{seen:?}");
}

fn chain(seed: u64, seen: &mut BTreeMap<&str, u64>) {
    let mut dice = Dice::new(seed.wrapping_mul(0x9e3779b97f4a7c15));
    let first = Song::new(all_nodes());
    let mut disk = Steps::make(Pretend::default(), &first).unwrap().disk().clone();
    let mut states: Vec<(u64, Song)> = vec![(0, first)];
    let mut says = Says::default();
    let mut most = (0, 0); // the most that was ever given out
    for _ in 0..12 {
        // Sometimes it can't write while it's opened. Then it's opened again.
        let mut d = disk.clone().recording();
        d.says = says;
        let opened = Steps::open(d, all_nodes());
        let (mut song, mut steps, notes) = opened.unwrap();
        let last = song.since(0).next_back().map_or(0, |c| c.number);
        assert!((says.saved..=says.handed).contains(&last), "{last} {says:?}");
        let at = states.iter().position(|(n, _)| *n == last).expect("a state there was");
        assert!(same(&states[at].1, &song), "another song after {last}");
        if !notes.is_empty() { *seen.entry("told").or_default() += 1; }
        states.truncate(at + 1);
        let probe = |song: &Song| { let mut s = song.clone(); (s.new_number() - 1, s.new_id(Kind::Note).number() - 1) };
        let start = probe(&song);
        assert!(start.0 >= most.0 && start.1 >= most.1, "given twice: {start:?} {most:?}");
        assert!(steps.saved() >= says.saved);
        says = Says { saved: steps.saved(), handed: last, given: start };
        let base = steps.disk().steps();
        if dice.one_in(3) { let f = base + dice.whole(0, 25) as usize; steps.disk().fails = f..f + dice.whole(1, 6) as usize; *seen.entry("fails").or_default() += 1; }
        if dice.one_in(4) { let u = steps.disk().used(); steps.disk().room = Some(u + dice.whole(0, 9000) as usize); *seen.entry("full").or_default() += 1; }
        for _ in 0..dice.whole(1, 8) {
            for _ in 0..dice.whole(1, 3) {
                let last = states.last().unwrap().0;
                let done = if last > 0 && dice.one_in(4) {
                    let n = dice.whole(1, last as i64) as u64;
                    song.undo(n, by("agent 1")).ok()
                } else {
                    let s = allowed(&mut song, &mut dice);
                    if dice.one_in(2) { song.edit_group("g", s, by("person")).unwrap() } else { song.edit(s, by("person")).unwrap() }
                };
                if dice.one_in(3) { song.new_number(); song.new_id(Kind::Note); }
                if let Some(n) = done { states.push((n, song.clone())); }
            }
            let now = probe(&song);
            says.given = now;
            says.handed = states.last().unwrap().0;
            let whole = dice.one_in(3);
            for what in 0..3 {
                says.saved = steps.saved();
                steps.disk().says = says;
                let done = match what { 0 => steps.add(&song), 1 if whole => steps.write_song(), 2 if dice.one_in(4) => steps.set_aside(), _ => Ok(()) };
                if done.is_err() { *seen.entry("said no").or_default() += 1; if what == 0 { break; } }
            }
            says.saved = steps.saved();
            steps.disk().says = says;
        }
        let moments = steps.disk().moments.take().unwrap();
        // Closed, or stopped at any moment, or at the very end.
        steps.disk().fails = 0..0;
        if dice.one_in(6) {
            steps.disk().room = None;
            disk = steps.close(&song).unwrap();
            let n = states.last().unwrap().0;
            most = says.given;
            says = Says { saved: n, handed: n, given: (0, 0) };
            *seen.entry("closed").or_default() += 1;
            continue;
        }
        let moment = &moments[dice.whole(0, moments.len() as i64 - 1) as usize];
        says = moment.says;
        most = (most.0.max(says.given.0), most.1.max(says.given.1));
        disk = if dice.one_in(2) { *seen.entry("killed").or_default() += 1; moment.killed().with_room() } else {
            *seen.entry("power cut").or_default() += 1;
            let u = moment.unsure();
            let left = match dice.whole(0, 5) { 0 => Left::Empty, 1 => Left::SecondHalf, 2 => Left::Part(0), _ => Left::Part(dice.whole(0, u as i64) as usize) };
            moment.crash(dice.whole(0, moment.ways() as i64 - 1) as usize, left)
        };
        // At most what was really given out by then.
        disk.moments = None;
    }
}

/// Any damage at all: it never panics, and what opens can be worked on, saved and opened again.
#[test]
fn damage_never_panics() {
    let mut dice = Dice::new(env("SEED", 1));
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    for n in 0..25 {
        let s = allowed(&mut song, &mut dice);
        song.edit_group("g", s, by("person")).unwrap();
        if n == 15 { steps.add(&song).unwrap(); steps.write_song().unwrap(); }
    }
    steps.add(&song).unwrap();
    let disk = steps.disk().clone();
    let (mut opened, mut refused, mut quiet) = (0, 0, 0);
    let mut why: BTreeMap<String, u64> = BTreeMap::new();
    for _ in 0..env("SESSIONS", 4000) {
        let mut d = disk.clone();
        let file = dice.pick(["song.jsonl", "history.jsonl", "history.jsonl", "numbers.json"]).unwrap();
        let all = d.file(file);
        for _ in 0..dice.whole(1, 2) {
            if all.is_empty() { break; }
            let at = dice.whole(0, all.len() as i64 - 1) as usize;
            let to = (at + dice.whole(1, 300) as usize).min(all.len());
            match dice.whole(0, 5) {
                0 => all[at] = dice.whole(0, 255) as u8,
                1 => all[at] ^= 1,
                2 => { all.drain(at..to); }
                3 => all[at..to].fill(0),
                4 => { let copy = all[at..to].to_vec(); all.splice(at..at, copy); }
                _ => all.truncate(at),
            }
        }
        let d_text = d.file("history.jsonl").clone();
        match Steps::open(d, all_nodes()) {
            Err(e) => { refused += 1; let e: String = e.chars().filter(|c| !c.is_ascii_digit()).take(60).collect(); *why.entry(format!("{file}: {e}")).or_default() += 1; }
            Ok((mut s, mut steps, notes)) => {
                opened += 1;
                if notes.is_empty() && !s.since(0).eq(song.since(0)) { quiet += 1; let (a, b) = (song.since(0).count(), s.since(0).count()); let half = !d_text.ends_with(b"\n"); *why.entry(format!("QUIET {file} fewer={} ends_in_half_a_line={half}", b < a)).or_default() += 1; }
                assert!(s.records().check().is_ok() && s.records().lookups_are_right());
                name(&mut s, "Afterwards");
                steps.add(&s).unwrap();
                let (again, _, notes) = Steps::open(steps.disk().clone(), all_nodes()).unwrap();
                assert!(notes.is_empty(), "{notes:?}");
                assert!(same(&s, &again));
            }
        }
    }
    println!("{opened} opened, {quiet} of them with another history and no word, {refused} refused");
    for (e, n) in why { println!("{n:5} {e}"); }
}
