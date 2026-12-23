//! A song that's edited while it plays, with the nodes people use. What isn't edited doesn't notice, and once every edit
//! has landed it sounds as the finished song does.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// At 120 beats a minute, in samples.
const BEAT: usize = 24_000;
const BEATS: usize = 8;

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// Where the lead's track has got to.
#[derive(Clone)]
struct Lead {
    notes: Vec<Note>,
    cutoff: f32,
    level: f32,
    /// An envelope opens the filter: another patch.
    opens: bool,
    /// A compressor of its own.
    squeezed: bool,
    /// Another track that plays the same notes.
    second: bool,
}

enum Hear {
    Bass,
    All,
}

fn lead(w: &mut Write, lead: &Lead) -> NodeId {
    let holds = w.node("notes", &[("release", still(60.0))]);
    let saw = w.inside(holds, "saw", &[]);
    let filter = w.inside(holds, "filter", &[("cutoff", still(lead.cutoff))]);
    w.chain(&[saw, filter, holds]);
    let opens = w.inside(holds, "envelope", &[("decay", still(90.0))]);
    if lead.opens {
        w.cable(opens, filter, Goes::Setting("cutoff", 24.0));
    } else {
        w.find(holds).holds.retain(|node| node.id != opens);
    }
    w.plays(once(lead.notes.iter().copied()));
    holds
}

/// A bass with a filter that an LFO moves, and the lead. Every id is the same whatever is there and whatever isn't.
fn song(now: &Lead, hear: Hear) -> Plan {
    let mut w = Write::default();
    let mix = w.node("in", &[]);
    let all = w.node("limiter", &[]);
    w.chain(&[mix, all]);
    w.track();
    let holds = w.node("notes", &[("release", still(80.0))]);
    let saw = w.inside(holds, "saw", &[]);
    let filter = w.node("filter", &[("cutoff", still(500.0))]);
    let sways = w.node("lfo", &[("cycle", still(3.0))]);
    w.cable(sways, filter, Goes::Setting("cutoff", 12.0));
    let bass = w.node("level", &[("level", still(-9.0))]);
    w.chain(&[saw, holds, filter, bass, mix]);
    let notes = (0..BEATS as i64 * 2).map(|i| note(i * 480, 400, 33 + (i % 4) as u8, 100));
    w.plays(once(notes));
    w.track();
    let level = w.node("level", &[("level", still(now.level))]);
    w.chain(&[level, mix]);
    // It's always there, and only the cables come and go.
    let squeezed = w.node("compressor", &[("threshold", still(-24.0))]);
    let holds = lead(&mut w, now);
    if now.squeezed {
        w.chain(&[holds, squeezed, level]);
    } else {
        w.chain(&[holds, level]);
    }
    if now.second {
        w.track();
        let other = lead(&mut w, now);
        let quiet = w.node("level", &[("level", still(-20.0))]);
        w.chain(&[other, quiet, mix]);
    }
    let heard = match hear {
        Hear::Bass => bass,
        Hear::All => all,
    };
    w.plan(tempo(120.0), heard)
}

/// The song as it begins, and after each of these edits.
fn edits() -> Vec<Lead> {
    let line = [0, 3, 7, 10, 12, 7, 5, 3];
    let notes = (0..BEATS as i64 * 4)
        .map(|i| note(i * 240, 200, 57 + line[i as usize % 8], 90))
        .collect();
    let mut now = Lead {
        notes,
        cutoff: 900.0,
        level: -12.0,
        opens: false,
        squeezed: false,
        second: false,
    };
    let mut all = vec![now.clone()];
    let mut then = |change: &dyn Fn(&mut Lead)| {
        change(&mut now);
        all.push(now.clone());
    };
    then(&|lead| lead.cutoff = 2_000.0);
    then(&|lead| lead.opens = true);
    then(&|lead| lead.notes.iter_mut().for_each(|n| n.key += 2));
    then(&|lead| lead.squeezed = true);
    then(&|lead| lead.second = true);
    then(&|lead| lead.level = -6.0);
    then(&|lead| lead.notes.retain(|n| n.at.0 % 960 != 720));
    then(&|lead| lead.squeezed = false);
    then(&|lead| lead.opens = false);
    then(&|lead| {
        lead.notes
            .push(note(BEATS as i64 * 960 - 700, 500, 81, 110))
    });
    then(&|lead| lead.second = false);
    all
}

/// The whole song, with all of the edits on the way. Every other one comes 10 ms late. The last is a beat before the middle.
fn edited(hear: fn() -> Hear) -> Vec<[f32; 2]> {
    let all = edits();
    let asks: Vec<_> = (all.iter().enumerate().skip(1))
        .map(|(i, now)| {
            let lands = i * (BEATS / 2 - 1) * BEAT / (all.len() - 1) + i * 7 % 32;
            let asked = if i % 2 == 0 { lands - 900 } else { lands + 480 };
            change(asked, song(now, hear()), When::At(lands as i64))
        })
        .collect();
    play_on(song(&all[0], hear()), START, &asks, BEATS * BEAT)
}

#[test]
fn a_track_nobody_edits_is_the_same_sample_for_sample() {
    let alone = play_on(song(&edits()[0], Hear::Bass), START, &[], BEATS * BEAT);
    let heard = edited(|| Hear::Bass);
    assert!(alone.iter().any(|x| x[0].abs() > 0.05));
    let same = heard.iter().zip(&alone).position(|(a, b)| a != b);
    assert_eq!(same, None);
}

#[test]
fn once_every_edit_has_landed_it_sounds_as_the_finished_song() {
    let last = edits().pop().unwrap();
    let finished = play_on(song(&last, Hear::All), START, &[], BEATS * BEAT);
    let heard = edited(|| Hear::All);
    let apart = |range: std::ops::Range<usize>| {
        let pairs = heard[range.clone()].iter().zip(&finished[range]);
        let each = pairs.map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()));
        each.fold(0.0, f32::max)
    };
    let half = BEATS / 2 * BEAT;
    // Until then it's another song.
    assert!(apart(0..half) > 0.05);
    // A beat after the last one only rounding is left.
    let after = apart(half..BEATS * BEAT);
    println!("finished songs: {after} apart");
    assert!(after < 1e-4, "{after} apart");
}
