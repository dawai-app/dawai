//! Edits in random order and at random moments, against a plain calculation of what should be heard.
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
const TICK: usize = 25;

/// Everything happens on a grid this wide, in ticks: notes begin on it, end 7 after it, and plans take over 10 after it. So
/// 36 after it all is calm, also where something delays the sound by 15.
const GRID: i64 = 40;
const MOMENT: i64 = 10;
const CALM: i64 = 36;
const LONG: i64 = 60;

struct Luck(u64);

impl Luck {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % n
    }
}

fn some_note(luck: &mut Luck) -> Note {
    let at = luck.below(LONG as u64) as i64 * GRID;
    let long = luck.below(12) as i64 * GRID + 7;
    note(at, long, 40 + luck.below(5) as u8, 100)
}

/// Adds, takes away, moves, or makes longer or shorter. No two have the same key and begin together.
fn edit(notes: &mut Vec<Note>, luck: &mut Luck) {
    for _ in 0..1 + luck.below(6) {
        let i = luck.below(notes.len().max(1) as u64) as usize;
        match luck.below(4) {
            0 if !notes.is_empty() => drop(notes.swap_remove(i)),
            1 if !notes.is_empty() => notes[i].long = some_note(luck).long,
            2 if !notes.is_empty() => notes[i].at = some_note(luck).at,
            _ => notes.push(some_note(luck)),
        }
    }
    notes.sort_by_key(|n| (n.at, n.key));
    notes.dedup_by_key(|n| (n.at, n.key));
}

/// A box in which every voice gives 1 on the right, and a node beside it that gives what it's set to on the left. `more`
/// makes it another patch, `idle` nodes come and go beside it, and with `later` something late moves the box, so that it
/// runs as late.
fn build(notes: &[Note], x: f32, more: usize, idle: usize, later: bool) -> (Plan, NodeId) {
    let mut w = Write::default();
    let set = [("release", Set::Still(1.0)), ("voices", Set::Still(56.0))];
    let holds = w.notes_box(&set);
    let count = w.inside(holds, "test_told", &[]);
    w.chain(&[count, holds]);
    w.plays(once(notes.iter().copied()));
    let right = w.node("test_semitones", &[]);
    w.chain(&[holds, right]);
    w.track();
    let probe = w.node("test_hz", &[("x", Set::Still(x))]);
    let mix = w.node("in", &[]);
    w.chain(&[right, mix]);
    w.chain(&[probe, mix]);
    for _ in 0..more {
        w.inside(holds, "saw", &[]);
    }
    for _ in 0..idle {
        let level = w.node("level", &[]);
        w.chain(&[probe, level]);
    }
    if later {
        let late = w.node("test_later", &[]);
        let follow = w.node("test_follow", &[]);
        w.chain(&[probe, late, follow]);
        w.cable(follow, holds, Goes::Setting("release", 1.001));
    }
    (w.plan(tempo(120.0), mix), probe)
}

/// What should sound: each note with the tick it ends on.
fn begin_and_end(sounds: &mut Vec<(Note, i64)>, notes: &[Note], from: i64, to: i64) {
    let begins = notes.iter().filter(|n| (from..to).contains(&n.at.0));
    sounds.extend(begins.map(|n| (*n, n.at.0 + n.long.0)));
}

#[test]
fn random_edits_leave_what_a_plain_calculation_says() {
    compares(0, 6);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn random_edits_leave_what_a_plain_calculation_says_in_full() {
    let get = |name: &str, or: u64| std::env::var(name).map_or(or, |x| x.parse().unwrap());
    compares(get("ENGINE_SEED", 0), get("ENGINE_SESSIONS", 25));
}

fn compares(from: u64, count: u64) {
    for seed in from + 1..=from + count {
        let mut luck = Luck(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed));
        let mut notes: Vec<_> = (0..25).map(|_| some_note(&mut luck)).collect();
        edit(&mut notes, &mut luck);
        let (mut x, mut more, mut later) = (500.0, 0, false);
        // How often its box has got another patch. No more than four old ones ring.
        let mut patches = 0;
        let (plan, probe) = build(&notes, x, more, 0, later);
        let (mut player, mut remote) = Player::new(Ready::new(plan, RATE).unwrap(), START).unwrap();
        // What each plan is, and the tick it takes over on.
        let mut sounds = vec![];
        let mut done = 0;
        let mut told = String::new();
        for grid in 0..LONG {
            let calm = grid * GRID + CALM;
            let moment = grid * GRID + MOMENT;
            let mut sound = vec![[0.0; 2]; GRID as usize * TICK];
            // Not every time, and early enough to be there: the grid's first 5 ticks are 125 samples.
            let what = luck.below(6);
            let next = (what < 3).then(|| {
                let mut next = notes.clone();
                edit(&mut next, &mut luck);
                x = 100.0 + luck.below(900) as f32;
                if patches < 4 && luck.below(3) == 0 {
                    patches += 1;
                    match luck.below(2) {
                        0 => more += 1,
                        _ => later = !later,
                    }
                }
                next
            });
            if let Some(next) = &next {
                let idle = luck.below(3) as usize;
                let sample = moment * TICK as i64 - luck.below(TICK as u64) as i64;
                let plan = build(next, x, more, idle, later).0;
                remote.change(plan, When::At(sample), &[]).unwrap();
                told = format!("{told} change@{moment}");
            }
            let knob = 5 * TICK;
            player.fill(&mut sound[..knob]);
            if what == 3 {
                x = 100.0 + luck.below(900) as f32;
                remote.turn(probe, "x", x).unwrap();
            }
            player.fill(&mut sound[knob..]);

            begin_and_end(&mut sounds, &notes, done, moment);
            sounds.retain(|(_, ends)| *ends > moment);
            if let Some(next) = next {
                notes = next;
                let same = |n: &Note| {
                    let now = notes.iter().find(|m| (m.key, m.at) == (n.key, n.at));
                    now.map(|m| m.at.0 + m.long.0)
                };
                sounds.retain_mut(|(n, ends)| match same(n) {
                    Some(now) => {
                        *ends = now;
                        now > moment
                    }
                    None => false,
                });
            }
            done = moment;
            let heard = sound[CALM as usize * TICK];
            let expected = [x, sounds.len() as f32];
            assert_eq!(heard, expected, "seed {seed}, tick {calm}:{told}");
        }
        assert_eq!(remote.failed(), None);
    }
}
