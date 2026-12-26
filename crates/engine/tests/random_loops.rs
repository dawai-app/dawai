//! Songs that change at random while they go round, against a walk over every tick that says which notes should sound. Notes,
//! tempo, patches and what a box delays all change, in plans that come on time or late, for Poly, Mono and Legato and with
//! choke groups. In half of the sessions another track goes by the running clock, as with a launched clip: its notes play on
//! over it when the song goes back. It doesn't hear tails.
//!
//! `checks/deep/engine-random-sessions` runs many more. `ENGINE_SEED` is the first and `ENGINE_SESSIONS` how many, for looking
//! into one.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

#[derive(Clone, Debug)]
struct Song {
    notes: Vec<Note>,
    /// Those of a track that goes by the running clock, if there is one.
    launched: Option<Vec<Note>>,
    /// Samples a tick, one of [`TEMPOS`].
    spt: i64,
    more: usize,
    later: bool,
}

const LATER: i64 = 373;

/// Samples a tick. They're odd, so that no part of a tick is ever right between two samples, where either is right.
const TEMPOS: [i64; 3] = [25, 45, 21];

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
    if let Some(notes) = &s.launched {
        w.track();
        let holds = w.notes_box(&set);
        let count = w.inside(holds, "test_count_up", &[("on", Set::Still(1.0))]);
        w.chain(&[count, holds, out]);
        w.plays(launched(once(notes.iter().copied())));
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

/// Where a walk over every tick is.
struct Walk {
    /// The next tick, and the exact sample it's on.
    tick: i64,
    exact: f64,
    /// It's never before this one: nothing from before a new tempo is played after it.
    first: i64,
    spt: i64,
    round: Option<(i64, i64)>,
    /// How many samples late this time round began, because a new tempo came right where the song went back. All of its
    /// ticks are, and the next time round isn't.
    late: i64,
}

impl Walk {
    fn new(spt: i64, round: Option<(i64, i64)>) -> Walk {
        Walk {
            tick: 0,
            exact: 0.0,
            first: 0,
            spt,
            round,
            late: 0,
        }
    }

    fn sample(&self) -> i64 {
        self.on(self.tick).max(self.first)
    }

    /// The sample a tick is on by this tempo, also one that's long gone.
    fn on(&self, tick: i64) -> i64 {
        let exact = self.exact + ((tick - self.tick) * self.spt) as f64;
        let within = (self.round).is_none_or(|(from, to)| (from..to).contains(&tick));
        exact.round() as i64 + if within { self.late } else { 0 }
    }

    /// The song goes back, if it's there. Says on which sample.
    fn goes_back(&mut self) -> Option<i64> {
        let (from, _) = self.round.filter(|(_, to)| *to == self.tick)?;
        let sample = self.sample();
        self.late = sample - self.exact.round() as i64;
        (self.tick, self.first) = (from, sample);
        Some(sample)
    }

    /// Another tempo from this sample on. The song is on the same part of a tick.
    fn turns(&mut self, at: i64, spt: i64) {
        if spt != self.spt {
            self.exact = at as f64 + (self.exact - at as f64) * spt as f64 / self.spt as f64;
            (self.first, self.spt, self.late) = (at, spt, 0);
        }
    }

    fn goes_on(&mut self) {
        self.tick += 1;
        self.exact += self.spt as f64;
    }
}

/// Everything that should sound, from a walk over every tick: of the first track, or of the one that's `launched`.
fn model(
    first: &Song,
    plans: &[Taken],
    round: Option<(i64, i64)>,
    play: i64,
    choke: bool,
    launched: bool,
    all: i64,
) -> Vec<Voice> {
    let late = |s: &Song| if s.later { LATER } else { 0 };
    let notes = |s: &Song| match launched {
        true => s.launched.clone().unwrap_or_default(),
        false => s.notes.clone(),
    };
    let mut m = Model {
        voices: vec![],
        play,
        choke,
        patch: 0,
        late: late(first),
    };
    let mut now = first.clone();
    let mut plans = plans.iter().peekable();
    let mut walk = Walk::new(first.spt, round);
    // What makes a tick a running one, and the first tick since the song last went back.
    let (mut off, mut pass) = (0, 0);
    // A tick further than what's compared, or a plan after the last tick would be missed. The longest has 45 samples.
    while walk.sample() < all + 50 {
        let (t, s) = (walk.tick, walk.sample());
        if let Some(plan) = plans.next_if(|p| p.at <= s) {
            let a = plan.at;
            m.sweep(a);
            let next = &plan.song;
            let longest = 2_400 + late(&now);
            let asked = plan.asked.max(a - longest).min(a);
            // What's launched has notes from before the song last went back too.
            let pass = if launched { -off } else { pass };
            let gone = (1..).take_while(|gone| t - gone >= pass && walk.on(t - gone) >= asked);
            let since = t - gone.count() as i64;
            walk.turns(a, next.spt);
            // What makes a note's own tick a tick of the song, and a running one.
            let (song, runs) = if launched { (off, 0) } else { (0, off) };
            let ends = |n: &Note| walk.on(n.at.0 + n.long.0 - song);
            let (had, has) = (notes(&now), notes(next));
            for v in m.voices.iter_mut().filter(|v| v.over.is_none()) {
                for n in v.notes.iter_mut().filter(|n| n.2 > a) {
                    let same = has.iter().find(|x| x.key == n.0 && x.at.0 + runs == n.1);
                    n.2 = same.map_or(a, |x| ends(x).max(a).max(n.3));
                }
            }
            m.sweep(a);
            if (next.more, next.later) != (now.more, now.later) {
                m.patch += 1;
                m.late = late(next);
            }
            for n in (has.iter()).filter(|n| (since..t).contains(&(n.at.0 - song))) {
                if had.iter().any(|x| (x.key, x.at) == (n.key, n.at)) {
                    continue;
                }
                let long = n.long.0 * next.spt;
                m.begin(a, n.key, n.at.0 + runs, ends(n), a + long.min(2_400));
            }
            now = next.clone();
            continue;
        }
        let mut t = t;
        if let Some((from, to)) = round
            && t == to
        {
            m.sweep(s);
            (t, off, pass) = (from, off + to - from, from);
            walk.goes_back();
            let notes = notes(&now);
            for v in m.voices.iter_mut().filter(|v| v.over.is_none()) {
                if !launched {
                    v.over = Some(s);
                    continue;
                }
                // It's held on, and ends where it's written to by the song's place now.
                for n in &mut v.notes {
                    let same = notes.iter().find(|x| (x.key, x.at.0) == (n.0, n.1));
                    let ends = same.map_or(s, |x| walk.on(x.at.0 + x.long.0 - off));
                    n.2 = ends.max(s).max(n.3);
                }
            }
            let held = |n: &&Note| !launched && n.at.0 < t && n.at.0 + n.long.0 > t;
            // One that a later note had cut off by then doesn't begin again.
            let is_cut = |n: &Note| {
                let mut later = notes.iter().filter(|x| n.at < x.at && x.at.0 < t);
                let chokes = |x: &Note| choke && group(x.key) > 0 && group(x.key) == group(n.key);
                later.any(|x| play == 1 || chokes(x))
            };
            for n in notes.iter().filter(held).filter(|n| !is_cut(n)) {
                m.begin(s, n.key, n.at.0 + off, walk.on(n.at.0 + n.long.0), 0);
            }
        }
        let own = if launched { t + off } else { t };
        for n in notes(&now).iter().filter(|n| n.at.0 == own) {
            m.begin(s, n.key, t + off, walk.on(t + n.long.0), 0);
        }
        walk.goes_on();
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

/// The samples on which it goes back.
fn backs(first: &Song, plans: &[Taken], (from, to): (i64, i64), all: i64) -> Vec<i64> {
    let mut walk = Walk::new(first.spt, Some((from, to)));
    let mut plans = plans.iter().peekable();
    let mut backs = vec![];
    while walk.sample() < all {
        if let Some(plan) = plans.next_if(|p| p.at <= walk.sample()) {
            walk.turns(plan.at, plan.song.spt);
            continue;
        }
        backs.extend(walk.goes_back());
        walk.goes_on();
    }
    backs
}

/// Which sessions compare what, for looking into one: `r` for going round, `m` for Mono and Legato, `c` for choke groups, `t`
/// for tempo, `p` for patches, `d` for what a box delays, and `l` for plans that come late.
fn kinds(seed: u64) -> &'static str {
    if seed.is_multiple_of(2) {
        "rtl"
    } else {
        "rmcptdl"
    }
}

/// Says how many moments it has compared, and how often a new tempo came right where the song went back.
fn session(seed: u64) -> Result<(usize, usize), String> {
    let mut luck = Luck::of(seed + 1);
    let has = |x: char| kinds(seed).contains(x);
    let loops = has('r') && luck.below(3) > 0;
    let round = loops.then(|| {
        let from = luck.below(3) * 100;
        (from, from + 150 + luck.below(500))
    });
    let play = if has('m') { luck.below(3) } else { 0 };
    let choke = has('c') && play == 0 && luck.below(2) == 0;
    let mut song = Song {
        notes: vec![],
        launched: None,
        spt: 25,
        more: 0,
        later: false,
    };
    song.notes = (0..12 + luck.below(12))
        .map(|_| some_note(&mut luck))
        .collect();
    tidy(&mut song.notes, play);
    // By numbers of its own, so that the other track has the same notes as without it.
    let mut other = Luck::of(seed + 1_000_000);
    if round.is_some() && !has('d') {
        let notes = (0..12).map(|_| some_note(&mut other));
        let mut notes: Vec<_> = notes.collect();
        tidy(&mut notes, play);
        song.launched = Some(notes);
    }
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
            if let Some(notes) = &mut song.launched {
                let (i, new) = (
                    other.below(notes.len() as i64) as usize,
                    some_note(&mut other),
                );
                match other.below(3) {
                    0 => notes[i].long = new.long,
                    1 => notes[i] = new,
                    _ => notes.push(new),
                }
                tidy(notes, play);
            }
            if has('t') && luck.below(4) == 0 {
                song.spt = TEMPOS[luck.below(3) as usize];
            }
            if patches < 4 && has('p') && luck.below(3) == 0 {
                patches += 1;
                if has('d') && luck.below(2) == 0 {
                    song.later = !song.later
                } else {
                    song.more += 1
                }
            }
            let back = round.and_then(|round| {
                let backs = backs(&first, &taken, round, all);
                backs.into_iter().find(|&back| back > played + 100)
            });
            let when = match luck.below(4) {
                _ if has('t') && back.is_some() && luck.below(3) == 0 => {
                    // Another tempo, in the last tick before it goes back, right there or just after.
                    let others = TEMPOS.into_iter().filter(|spt| *spt != song.spt);
                    song.spt = others.collect::<Vec<_>>()[luck.below(2) as usize];
                    When::At(back.unwrap_or(0) + 5 - luck.below(35))
                }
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
    let mut voices = model(&first, &taken, round, play, choke, false, all);
    voices.extend(model(&first, &taken, round, play, choke, true, all));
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
    let backs = round.map_or(vec![], |round| backs(&first, &taken, round, all));
    let before = [&first].into_iter().chain(taken.iter().map(|t| &t.song));
    // In the last tick before it, or right there.
    let near = |at: i64, spt: i64| backs.iter().any(|back| (0..=spt).contains(&(back - at)));
    let there = (taken.iter().zip(before))
        .filter(|(plan, was)| plan.song.spt != was.spt && near(plan.at, plan.song.spt));
    Ok((seen, there.count()))
}

#[test]
fn every_note_sounds_that_a_walk_over_every_tick_says() {
    compares(0, 6);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn every_note_sounds_that_a_walk_over_every_tick_says_in_full() {
    let get = |name: &str, or: u64| std::env::var(name).map_or(or, |x| x.parse().unwrap());
    let count = get("ENGINE_SESSIONS", 60);
    let there = compares(get("ENGINE_SEED", 0), count);
    assert!(
        count < 60 || there > count / 6,
        "too few new tempos came where the song goes back: {there}"
    );
}

/// Says how often a new tempo came right where the song went back.
fn compares(from: u64, count: u64) -> u64 {
    let (mut wrong, mut seen, mut there) = (vec![], 0, 0);
    for seed in from..from + count {
        match session(seed) {
            Ok((moments, backs)) => (seen, there) = (seen + moments, there + backs),
            Err(why) => wrong.push(why),
        }
    }
    println!("{seen} moments compared, {there} new tempos where the song went back");
    let told = wrong[..wrong.len().min(3)].join("\n");
    assert!(wrong.is_empty(), "{} of {count}: {told}", wrong.len());
    assert!(seen > 0);
    there as u64
}
