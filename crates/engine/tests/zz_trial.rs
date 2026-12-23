//! Reviewer's trial for #393. Not for main.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

struct Luck(u64);
impl Luck {
    fn below(&mut self, n: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % n as u64) as i64
    }
}

#[derive(Clone, Debug)]
struct Song {
    notes: Vec<Note>,
    /// Samples a tick: 25, 50 or 20.
    spt: i64,
    more: usize,
    later: bool,
}

const LATER: i64 = 373;

fn build(s: &Song, play: i64, choke: bool) -> Plan {
    let mut w = Write::default();
    let set = [
        ("release", Set::Still(1.0)),
        ("voices", Set::Still(56.0)),
        ("play", Set::Still(play as f32)),
    ];
    let holds = w.notes_box(&set);
    let count = w.inside(holds, "test_count_up", &[("on", Set::Still(1.0))]);
    w.chain(&[count, holds]);
    let out = w.node("out", &[]);
    w.chain(&[holds, out]);
    if choke {
        for key in 40..43 {
            let values = vec![
                EntryValue::Text("Hat".into()),
                EntryValue::Number(key as f32),
                EntryValue::Number(if key < 42 { 1.0 } else { 2.0 }),
            ];
            w.find(holds).list.push(Entry { id: key, values });
        }
    }
    w.plays(once(s.notes.iter().copied()));
    if s.later {
        let tone = w.node("test_tone", &[]);
        let late = w.node("test_later", &[]);
        let follow = w.node("test_follow", &[]);
        w.chain(&[tone, late, follow]);
        w.cable(follow, holds, Goes::Setting("release", 1.001));
    }
    for _ in 0..s.more {
        w.inside(holds, "saw", &[]);
    }
    w.plan(tempo(3_000.0 / s.spt as f64), out)
}

struct Taken {
    song: Song,
    at: i64,
    asked: i64,
}

#[derive(Debug)]
struct Voice {
    starts: i64,
    /// Key, running tick it's written on, sample it ends on, and the sample it sounds to at least, if it began late.
    notes: Vec<(u8, i64, i64, i64)>,
    patch: usize,
    late: i64,
    over: Option<i64>,
}

struct Model {
    voices: Vec<Voice>,
    play: i64,
    choke: bool,
    patch: usize,
    late: i64,
}

fn group(key: u8) -> u8 {
    match key {
        40 | 41 => 1,
        42 => 2,
        _ => 0,
    }
}

impl Model {
    fn sweep(&mut self, now: i64) {
        for v in self.voices.iter_mut().filter(|v| v.over.is_none()) {
            let ends = v.notes.iter().map(|n| n.2).max().unwrap();
            if ends <= now {
                v.over = Some(ends);
            }
        }
    }
    fn begin(&mut self, now: i64, key: u8, written: i64, ends: i64, own: i64) {
        self.sweep(now);
        let note = (key, written, ends.max(own), own);
        let (patch, late) = (self.patch, self.late);
        let mut live = self.voices.iter_mut().filter(|v| v.over.is_none());
        if self.play == 2
            && let Some(v) = live.find(|v| v.patch == patch)
        {
            v.notes.push(note);
            return;
        }
        for v in self.voices.iter_mut().filter(|v| v.over.is_none()) {
            let chokes = self.choke && group(key) > 0 && group(v.notes[0].0) == group(key);
            if self.play > 0 || chokes && v.notes[0].1 != written {
                v.over = Some(now);
            }
        }
        self.voices.push(Voice {
            starts: now,
            notes: vec![note],
            patch,
            late,
            over: None,
        });
    }
}

/// Everything that should sound, from a walk over every tick.
fn model(
    first: &Song,
    plans: &[Taken],
    round: Option<(i64, i64)>,
    play: i64,
    choke: bool,
    all: i64,
) -> Vec<Voice> {
    let late = |s: &Song| if s.later { LATER } else { 0 };
    let mut m = Model {
        voices: vec![],
        play,
        choke,
        patch: 0,
        late: late(first),
    };
    let mut now = first.clone();
    let mut plans = plans.iter().peekable();
    // The next tick, the sample it's on, what makes it a running one, and the sample this pass began on.
    let (mut t, mut s, mut off, mut pass) = (0, 0, 0, 0);
    while s < all {
        if let Some(plan) = plans.next_if(|p| p.at <= s) {
            let a = plan.at;
            m.sweep(a);
            let next = &plan.song;
            let longest = 2_400 + late(&now);
            let asked = plan.asked.max(a - longest).max(pass);
            let since = t - (s - asked.min(a)).div_euclid(now.spt);
            if next.spt != now.spt {
                (s, pass) = (a, a);
            }
            let ends = |n: &Note| s + (n.at.0 + n.long.0 - t) * next.spt;
            for v in m.voices.iter_mut().filter(|v| v.over.is_none()) {
                for n in v.notes.iter_mut().filter(|n| n.2 > a) {
                    let same = next
                        .notes
                        .iter()
                        .find(|x| x.key == n.0 && x.at.0 + off == n.1);
                    n.2 = same.map_or(a, |x| ends(x).max(a).max(n.3));
                }
            }
            m.sweep(a);
            if (next.more, next.later) != (now.more, now.later) {
                m.patch += 1;
                m.late = late(next);
            }
            for n in next.notes.iter().filter(|n| (since..t).contains(&n.at.0)) {
                if now.notes.iter().any(|x| (x.key, x.at) == (n.key, n.at)) {
                    continue;
                }
                let (e, long) = (ends(n), n.long.0 * next.spt);
                // The rule at de1bb39, and with RULE=new the one the chief architect has said yes to since.
                let (e, own) = match std::env::var("RULE").as_deref() {
                    Ok("new") => (e, a + long.min(2_400)),
                    _ if e <= a => (a + long, 0),
                    _ => (e, 0),
                };
                m.begin(a, n.key, n.at.0 + off, e, own);
            }
            now = next.clone();
            continue;
        }
        let ends = |n: &Note, t: i64| s + (n.at.0 + n.long.0 - t) * now.spt;
        if let Some((from, to)) = round
            && t == to
        {
            m.sweep(s);
            m.voices
                .iter_mut()
                .filter(|v| v.over.is_none())
                .for_each(|v| v.over = Some(s));
            (t, off, pass) = (from, off + to - from, s);
            for n in now
                .notes
                .iter()
                .filter(|n| n.at.0 < t && n.at.0 + n.long.0 > t)
            {
                m.begin(s, n.key, n.at.0 + off, ends(n, t), 0);
            }
        }
        for n in now.notes.iter().filter(|n| n.at.0 == t) {
            m.begin(s, n.key, t + off, ends(n, t), 0);
        }
        t += 1;
        s += now.spt;
    }
    m.sweep(all);
    m.voices
}

const SPAN: i64 = 1_400;

fn some_note(luck: &mut Luck) -> Note {
    let long = if luck.below(4) == 0 {
        1 + luck.below(30)
    } else {
        20 + luck.below(500)
    };
    note(luck.below(SPAN), long, 40 + luck.below(5) as u8, 100)
}

fn tidy(notes: &mut Vec<Note>, play: i64) {
    notes.sort_by_key(|n| (n.at, n.key));
    notes.dedup_by_key(|n| (n.at, if play > 0 { 0 } else { n.key }));
}

fn session(seed: u64, only: &str) -> Result<usize, String> {
    let mut luck = Luck(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed + 1));
    let has = |x: char| only.is_empty() || only.contains(x);
    let loops = has('r') && luck.below(3) > 0;
    let round = loops.then(|| {
        let from = luck.below(3) * 100;
        (from, from + 150 + luck.below(500))
    });
    let play = if has('m') { luck.below(3) } else { 0 };
    let choke = has('c') && play == 0 && luck.below(2) == 0;
    let mut song = Song {
        notes: vec![],
        spt: 25,
        more: 0,
        later: false,
    };
    song.notes = (0..12 + luck.below(12))
        .map(|_| some_note(&mut luck))
        .collect();
    tidy(&mut song.notes, play);
    let first = song.clone();
    let start = Start {
        at: Ticks(0),
        round: round.map(|(a, b)| (Ticks(a), Ticks(b))),
    };
    let ready = Ready::new(build(&song, play, choke), RATE)?;
    let (mut player, mut remote) = Player::new(ready, start)?;
    let all = 60_000;
    let mut sound = vec![[0.0f32; 2]; all as usize];
    let (mut played, mut patches) = (0i64, 0);
    let mut asked = vec![];
    let mut taken: Vec<Taken> = vec![];
    while played < all {
        let burst = if luck.below(3) == 0 {
            1 + luck.below(4)
        } else {
            1
        };
        for _ in 0..burst {
            for _ in 0..1 + luck.below(3) {
                let i = luck.below(song.notes.len().max(1) as i64) as usize;
                let new = some_note(&mut luck);
                match luck.below(4) {
                    0 if !song.notes.is_empty() => drop(song.notes.remove(i)),
                    1 if !song.notes.is_empty() => song.notes[i].long = new.long,
                    2 if !song.notes.is_empty() => song.notes[i].at = new.at,
                    _ => song.notes.push(new),
                }
            }
            tidy(&mut song.notes, play);
            if has('t') && luck.below(4) == 0 {
                song.spt = [25, 50, 20][luck.below(3) as usize];
            }
            if patches < 4 && has('p') && luck.below(3) == 0 {
                patches += 1;
                if has('d') && luck.below(2) == 0 {
                    song.later = !song.later
                } else {
                    song.more += 1
                }
            }
            let when = match luck.below(4) {
                0 => When::Now,
                1 if has('l') => When::At(played - luck.below(3_000)),
                _ => When::At(played + luck.below(1_500)),
            };
            let before = asked.len() as u64;
            match remote.change(build(&song, play, choke), when, &[]) {
                Ok(n) => assert_eq!(n, before + 1),
                Err(why) if why.contains("hasn't taken") => {
                    // Not asked, so the song isn't this one. The model takes only what was.
                    song = asked
                        .last()
                        .map_or(first.clone(), |(s, _): &(Song, When)| s.clone());
                    continue;
                }
                Err(why) => return Err(why),
            }
            asked.push((song.clone(), when));
        }
        let much = (1 + luck.below(6_000)).min(all - played);
        player.fill(&mut sound[played as usize..(played + much) as usize]);
        played += much;
        while let Some((n, at)) = remote.landed() {
            let (song, when) = asked[n as usize - 1].clone();
            let asked = match when {
                When::Now => at,
                When::At(x) => x,
            };
            taken.push(Taken { song, at, asked });
        }
    }
    let voices = model(&first, &taken, round, play, choke, all);
    let mut calm = vec![true; all as usize + 1];
    for v in &voices {
        for e in [Some(v.starts), v.over].into_iter().flatten() {
            let e = (e + v.late).min(all);
            calm[e as usize..(e + 420).min(all) as usize].fill(false);
        }
    }
    let mut seen = 0;
    for c in (0..all).filter(|&c| calm[c as usize]).step_by(7) {
        let on = voices
            .iter()
            .filter(|v| v.starts + v.late <= c && v.over.is_none_or(|o| o + v.late > c));
        let (n, sum) = on.fold((0, 0), |(n, sum), v| {
            (n + 1, sum + c + 1 - v.starts - v.late)
        });
        if sound[c as usize] != [sum as f32, n as f32] {
            let last: Vec<_> = taken.iter().filter(|t| t.at <= c).collect();
            let last = last.iter().rev().take(3).map(|t| {
                format!(
                    "  taken {} asked {} spt {} more {} later {}\n",
                    t.at, t.asked, t.song.spt, t.song.more, t.song.later
                )
            });
            let on: Vec<_> = voices
                .iter()
                .filter(|v| v.starts < c && v.over.is_none_or(|o| o > c - 3_000))
                .collect();
            return Err(format!(
                "seed {seed} at {c}: heard {:?}, should be [{sum}, {n}]; round {round:?} play {play} choke {choke}\n{}  {on:?}",
                sound[c as usize],
                last.collect::<String>()
            ));
        }
        seen += 1;
    }
    Ok(seen)
}

#[test]
fn zz_random() {
    let get = |name: &str, or: &str| std::env::var(name).unwrap_or(or.into());
    let count: u64 = get("SESSIONS", "2000").parse().unwrap();
    let from: u64 = get("FROM", "0").parse().unwrap();
    // r loop, m mono/legato, c choke, t tempo, p patch, d delay, l late plans. "x" is none of them.
    for only in get(
        "ONLY",
        "x r l rl p pl pd pdl mpl cpl rmpl rcpl t tl rt rtl rmcptdl",
    )
    .split(' ')
    {
        let (mut wrong, mut seen, mut told) = (0, 0, 0);
        for seed in from..from + count {
            match session(seed, only) {
                Ok(n) => seen += n,
                Err(why) => {
                    wrong += 1;
                    if told < 2 {
                        println!("[{only}] {why}");
                        told += 1;
                    }
                }
            }
        }
        println!("== {only}: {wrong} of {count} wrong, {seen} moments compared");
    }
}

/// A tempo change where a loop goes round: notes held over its end, one held over its start, one on its start.
#[test]
fn zz_tempo_at_the_loops_end() {
    let round = Some((200, 600));
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(200), Ticks(600))),
    };
    let notes = vec![
        note(100, 300, 40, 100),
        note(200, 100, 41, 100),
        note(500, 400, 43, 100),
    ];
    let song = |spt| Song {
        notes: notes.clone(),
        spt,
        more: 0,
        later: false,
    };
    for spt in [25, 50] {
        for at in (14_970..15_030).step_by(5).chain([14_999, 15_001]) {
            let asks = [change(12_000, build(&song(spt), 0, false), When::At(at))];
            let heard = play_on(build(&song(25), 0, false), start, &asks, 20_000);
            let taken = [Taken {
                song: song(spt),
                at,
                asked: at,
            }];
            let v = model(&song(25), &taken, round, 0, false, 20_000);
            let c = 15_600;
            let on = v
                .iter()
                .filter(|v| v.starts <= c && v.over.is_none_or(|o| o > c));
            let should = on.fold([0.0, 0.0], |[a, b], v| {
                [a + (c + 1 - v.starts) as f32, b + 1.0]
            });
            println!(
                "spt {spt} at {at}: heard {:?}, should {should:?}",
                heard[c as usize]
            );
        }
    }
}

/// A short hit in a late plan: how long it's heard, by how late the plan is.
#[test]
fn zz_short_hit_late() {
    let empty = Song {
        notes: vec![],
        spt: 25,
        more: 0,
        later: false,
    };
    let hit = Song {
        notes: vec![note(400, 40, 60, 100)],
        ..empty.clone()
    };
    for block in [313, 320, 330, 343, 344, 345, 360] {
        let taken = block * 32;
        let asks = [change(taken, build(&hit, 0, false), When::At(9_990))];
        let heard = play_on(build(&empty, 0, false), Start::at(Ticks(0)), &asks, 14_000);
        let long = heard.iter().filter(|x| x[1] > 0.5).count();
        println!(
            "a hit of 1000 samples, taken {} after its beat: heard for {long}",
            taken - 10_000
        );
    }
}

/// A drum with a short note that plays to its end, deleted once the note is over but the sound isn't.
#[test]
fn zz_deleted_drum() {
    let plan = |notes: &[Note]| {
        let mut w = Write::default();
        let holds = w.notes_box(&[("until", Set::Still(1.0)), ("release", Set::Still(1.0))]);
        let ends = w.inside(holds, "test_ends", &[("blocks", Set::Still(400.0))]);
        w.chain(&[ends, holds]);
        w.plays(once(notes.iter().copied()));
        w.plan(tempo(120.0), holds)
    };
    for long in [20, 300] {
        let asks = [change(4_000, plan(&[]), When::At(5_000))];
        let heard = play_on(
            plan(&[note(0, long, 60, 100)]),
            Start::at(Ticks(0)),
            &asks,
            14_000,
        );
        println!(
            "note of {long} ticks deleted at tick 200: 5_100 gives {}, 12_000 gives {}",
            heard[5_100][0], heard[12_000][0]
        );
    }
}

/// Settings, cables and nodes that delay, edited at random. Some time after the last edit it has to be what a player gives
/// that had the last plan from the start.
fn mixed(luck: &mut Luck, seen: &mut (Vec<(i64, f32)>, Vec<(i64, f32)>, [i64; 7])) -> Plan {
    let (points, switch, is) = seen;
    match luck.below(9) {
        0 | 1 => {
            let i = luck.below(points.len() as i64) as usize;
            points[i].1 = 100.0 + luck.below(900) as f32;
        }
        2 => {
            let at = 1 + luck.below(SPAN);
            points.retain(|p| p.0 != at);
            points.push((at, 100.0 + luck.below(900) as f32));
            points.sort_by_key(|p| p.0);
        }
        3 => {
            let i = luck.below(switch.len() as i64) as usize;
            switch[i].1 = 1.0 - switch[i].1;
        }
        n => {
            let i = n as usize - 4 + if luck.below(3) == 0 { 2 } else { 0 };
            is[i.min(6)] = luck.below(3);
        }
    }
    let mut w = Write::default();
    let then = if is[0] == 0 { Then::Hold } else { Then::Line };
    let source = w.node("test_hz", &[("x", Set::Still(100.0 + 50.0 * is[1] as f32))]);
    let follow = w.node("test_follow", &[]);
    let fast = w.node("test_follow_fast", &[]);
    let a = w.node("test_hz", &[("x", curve(points, then))]);
    let b = w.node("test_level_fast", &[("x", Set::Still(-6.0 * is[2] as f32))]);
    let c = w.node("test_fade", &[("on", curve(switch, Then::Hold))]);
    let late = [w.node("test_late", &[]), w.node("test_later", &[])];
    let level = w.node("level", &[("level", Set::Still(-3.0 * is[3] as f32))]);
    let mix = w.node("in", &[]);
    w.track();
    let out = w.node("out", &[]);
    match is[4] {
        0 => w.chain(&[source, follow]),
        n => w.chain(&[source, late[n as usize - 1], follow]),
    };
    w.chain(&[source, fast]);
    if is[5] > 0 {
        w.cable(follow, a, Goes::Setting("x", is[5] as f32 * 0.001));
    }
    if is[5] < 2 {
        w.cable(fast, b, Goes::Setting("x", 0.001 + 0.001 * is[1] as f32));
    }
    w.chain(&[a, mix]);
    w.chain(&[c, mix]);
    if is[6] == 0 {
        w.chain(&[b, mix]);
    } else {
        w.chain(&[b, level, mix]);
    }
    w.chain(&[mix, out]);
    w.plan(tempo(120.0), out)
}

#[test]
fn zz_settings() {
    let get = |name: &str, or: &str| std::env::var(name).unwrap_or(or.into());
    let count: u64 = get("SESSIONS", "1000").parse().unwrap();
    let (mut wrong, mut most, mut told) = (0, 0.0f32, 0);
    for seed in 0..count {
        let mut luck = Luck(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed + 1));
        let mut is = (vec![(0, 500.0), (400, 200.0), (700, 900.0)], vec![(0, 0.0), (333, 1.0), (450, 0.0)], [0; 7]);
        let from = luck.below(3) * 100;
        let round = (luck.below(3) > 0).then(|| (Ticks(from), Ticks(from + 150 + luck.below(700))));
        let start = Start { at: Ticks(0), round };
        let mut last = mixed(&mut luck, &mut is);
        let (mut player, mut remote) = Player::new(Ready::new(last.clone(), RATE).unwrap(), start).unwrap();
        let mut sound = vec![[0.0f32; 2]; 60_000];
        let (mut played, mut landed) = (0, 0);
        while played < 60_000 {
            if played < 30_000 {
                for _ in 0..1 + luck.below(3) {
                    if luck.below(4) == 0 {
                        remote.turn(NodeId(4), "x", 100.0 + luck.below(900) as f32).unwrap();
                    }
                    let before = is.clone();
                    let next = mixed(&mut luck, &mut is);
                    let when = match luck.below(3) {
                        0 => When::Now,
                        1 => When::At(played as i64 - luck.below(3_000)),
                        _ => When::At(played as i64 + luck.below(1_500)),
                    };
                    match remote.change(next.clone(), when, &[]) {
                        Ok(_) => last = next,
                        Err(_) => is = before,
                    }
                }
            }
            let much = (1 + luck.below(5_000) as usize).min(60_000 - played);
            let uses = kit::CountMemory::uses();
            player.fill(&mut sound[played..played + much]);
            assert_eq!(uses, kit::CountMemory::uses(), "seed {seed}: it reserves or frees");
            played += much;
            while let Some((_, at)) = remote.landed() {
                landed = at;
            }
        }
        assert_eq!(remote.failed(), None);
        let whole = play_on(last, start, &[], 60_000);
        let from = landed as usize + 3_000;
        let apart = |i: usize| (sound[i][0] - whole[i][0]).abs().max((sound[i][1] - whole[i][1]).abs());
        most = (from..60_000).map(apart).fold(most, f32::max);
        if let Some(i) = (from..60_000).find(|&i| apart(i) > 0.02) {
            wrong += 1;
            if told < 4 {
                told += 1;
                println!("seed {seed} at {i}, last landed {landed}: {:?}, not {:?}; {round:?} {is:?}", sound[i], whole[i]);
            }
        }
    }
    println!("== settings: {wrong} of {count} wrong, at most {most} apart");
}
