//! The tempo is moved while the song plays, up to a hundred times a second. The player goes by the course it's handed, and here
//! a walk over every tick by the same courses says on which sample each note and each step of a curve has to be.
//!
//! `checks/deep/engine-random-sessions` runs many more. `ENGINE_SEED` is the first and `ENGINE_SESSIONS` how many, for looking
//! into one.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const PER_SECOND: f64 = RATE as f64;
/// How late the latest node runs: as long as any may.
const LATEST: i64 = 3_840;
/// A click comes so many samples after its note.
const CLICK: i64 = 10;
const SPAN: i64 = 4_000;

/// What's played: on which ticks of the song notes begin, on which running ticks, and where a switch changes.
struct Song {
    notes: Vec<i64>,
    launched: Vec<i64>,
    steps: Vec<i64>,
    late: bool,
}

impl Song {
    fn some(luck: &mut Luck, late: bool) -> Song {
        let mut ticks = |count: i64, below: i64| {
            let mut ticks: Vec<_> = (0..count).map(|_| luck.below(below)).collect();
            ticks.sort();
            ticks.dedup();
            ticks
        };
        Song {
            notes: ticks(80, SPAN),
            launched: ticks(200, 20_000),
            steps: ticks(40, SPAN),
            late,
        }
    }

    /// Clicks of notes on both sides, and those of the switch on the left only.
    fn plan(&self, time: &TimeMap) -> Plan {
        let mut w = Write::default();
        let set = [("release", Set::Still(200.0)), ("voices", Set::Still(56.0))];
        let points: Vec<_> = [(-1_000_000, 0.0)]
            .into_iter()
            .chain(
                (self.steps.iter().enumerate()).map(|(i, at)| (*at, (i % 2) as f32 * -1.0 + 1.0)),
            )
            .collect();
        let hits = w.node("test_hits", &[("hit", curve(&points, Then::Hold))]);
        let out = w.node("out", &[]);
        let own = w.notes_box(&set);
        let ping = w.inside(own, "test_ping", &[]);
        w.chain(&[ping, own]);
        if self.late {
            let late = w.node("test_latest", &[]);
            w.chain(&[own, late, hits, out]);
        } else {
            w.chain(&[own, hits, out]);
        }
        w.plays(once(self.notes.iter().map(|at| note(*at, 1, 60, 100))));
        w.track();
        let other = w.notes_box(&set);
        let ping = w.inside(other, "test_ping", &[]);
        w.chain(&[ping, other, out]);
        w.plays(launched(once(
            self.launched.iter().map(|at| note(*at, 1, 60, 100)),
        )));
        w.plan(time.clone(), out)
    }

    fn how_many(&self, song: Ticks, running: i64) -> i64 {
        let on = |ticks: &[i64], at: i64| ticks.binary_search(&at).is_ok() as i64;
        on(&self.notes, song.0) + on(&self.launched, running)
    }

    fn is_on(&self, song: Ticks) -> bool {
        self.steps.partition_point(|at| *at <= song.0) % 2 == 1
    }
}

/// From this sample on the song goes by this course and map.
type Leg = (i64, Course, TimeMap);

/// On every sample, how many notes begin and how often the switch changes.
fn walk(song: &Song, legs: &[Leg], all: i64) -> Vec<(i64, i64)> {
    let mut should = vec![(0, 0); all as usize];
    // The switch at the end of the last sample that had a tick on it.
    let (mut on, mut last) = (None, (0, false));
    for (i, (from, course, map)) in legs.iter().enumerate() {
        let to = legs.get(i + 1).map_or(all, |next| next.0).min(all);
        if to <= *from {
            continue;
        }
        let ticks = course.running_tick(*from, map).0..course.running_tick(to, map).0;
        for running in ticks {
            let (at, tick) = course.place_of(Ticks(running), map);
            let at = at.clamp(*from, to - 1);
            should[at as usize].0 += song.how_many(tick, running);
            if at != last.0 {
                should[last.0 as usize].1 = on.is_some_and(|on| on != last.1) as i64;
                on = Some(last.1);
            }
            last = (at, song.is_on(tick));
        }
    }
    should
}

fn some_tempo(luck: &mut Luck) -> f64 {
    40.0 + luck.below(3_600) as f64 / 10.0
}

fn some_map(luck: &mut Luck) -> TimeMap {
    let (a, b) = (some_tempo(luck), some_tempo(luck));
    tempos(&[(0, a, luck.below(2) == 0), (1_500, b, false)])
}

fn some_round(luck: &mut Luck) -> Option<(Ticks, Ticks)> {
    let from = luck.below(1_000);
    let long = 120 + luck.below(1_500);
    (luck.below(4) > 0).then_some((Ticks(from), Ticks(from + long)))
}

/// The clock with another tempo from this sample on: at once, over a moment as by hand, over a long way, or the song's again.
fn moves(clock: &Course, at: i64, map: &TimeMap, luck: &mut Luck) -> Course {
    let running = clock.running_tick(at, map).0;
    let long = [0, 40, 80, 80, 5_000][luck.below(5) as usize];
    match luck.below(12) {
        0 => clock.given_back(at, map),
        _ => clock.moves(some_tempo(luck), Ticks(running + long), at, map),
    }
}

/// Everything comes in time. Says how many moves there were.
fn session(seed: u64) -> Result<usize, String> {
    let mut luck = Luck::of(seed + 1);
    let song = Song::some(&mut luck, seed.is_multiple_of(2));
    let late = if song.late { LATEST } else { 0 };
    let mut map = some_map(&mut luck);
    let start = Start {
        at: Ticks(luck.below(100)),
        round: some_round(&mut luck),
    };
    let (mut player, mut remote) = Player::new(Ready::new(song.plan(&map), RATE)?, start)?;
    let mut clock = Course::begin(start.at, start.round, (0, Ticks(0)), &map, PER_SECOND);
    let mut count = 0;
    if luck.below(2) == 0 {
        // A new player begins with a tempo that's moved already.
        clock = moves(&clock, 0, &map, &mut luck);
        assert!(remote.goes_by(clock));
        count += 1;
    }
    let mut plans = vec![];
    let mut legs: Vec<Leg> = vec![(0, clock, map.clone())];
    let all = 150_000;
    let mut sound = vec![[0.0; 2]; (all + late + 1_000) as usize];
    let (mut played, mut planned, mut last) = (0, 0, 0);
    while played < all {
        let mut at = (played + 400 + luck.below(200)).max(last + 480);
        if at > planned + 9_000 && luck.below(6) == 0 {
            planned = at;
            plans.push(at);
            let was = map.clone();
            clock = match luck.below(4) {
                0 => {
                    map = some_map(&mut luck);
                    clock.go_on(at, &was, &map)
                }
                1 => clock.go_round(some_round(&mut luck), at, &map),
                _ => {
                    let running = clock.running_tick(at, &map);
                    let to = Ticks(luck.below(SPAN - 1_000));
                    let round = some_round(&mut luck);
                    let there = Course::begin(to, round, (at, running), &map, PER_SECOND);
                    there.as_fast_as(&clock, &map)
                }
            };
            let from = clock.running_tick(at, &map);
            remote.change_course(song.plan(&map), from, &[], clock)?;
            legs.push((at, clock, map.clone()));
            // Another move right behind it, asked for while the plan waits. The plan lands with the first tick from there on.
            at = clock.sample_of(from, &map).max(at) + 1 + luck.below(50);
        }
        if at != planned || luck.below(2) == 0 {
            clock = moves(&clock, at, &map, &mut luck);
            assert!(remote.goes_by(clock));
            legs.push((at, clock, map.clone()));
            count += 1;
            last = at;
        }
        let until = played + 300 + luck.below(700);
        while played < until {
            let much = 1 + luck.below(until - played);
            player.fill(&mut sound[played as usize..(played + much) as usize]);
            played += much;
            let heard = played - late;
            if heard >= clock.began() {
                let (is, should) = (remote.next().running, clock.running_tick(heard, &map));
                if is != should {
                    return Err(format!("seed {seed} at {heard}: {is:?}, not {should:?}"));
                }
            }
        }
        while remote.landed().is_some() {}
    }
    if let Some(failed) = remote.failed() {
        return Err(format!("seed {seed}: {failed:?}"));
    }
    let should = walk(&song, &legs, all);
    let one = one_click();
    for at in 0..(all - 2_000 - late) {
        let [left, right] = sound[(at + late) as usize].map(|x| x as f64);
        let notes = (at >= CLICK).then(|| should[(at - CLICK) as usize].0);
        let is = [right / one, left - right];
        let expected = [notes.unwrap_or(0), should[at as usize].1];
        // A switch can change once in a block. With more of its steps in one, only the last can be heard, or none. And in
        // the block where a plan takes over, it steps with the plan.
        let block = at as usize / 32 * 32;
        let steps: i64 = should[block..block + 32].iter().map(|x| x.1).sum();
        let by_plan = plans.iter().any(|at| *at as usize / 32 * 32 == block);
        let compared = if steps > 1 || by_plan { 1 } else { 2 };
        if (0..compared).any(|i| (is[i] - expected[i] as f64).abs() > 0.3) {
            let near = legs.iter().filter(|leg| (leg.0 - at).abs() < 1_500);
            let near: Vec<_> = near.map(|leg| (leg.0, leg.1)).collect();
            return Err(format!(
                "seed {seed} at {at}, {late} late: heard {is:?}, should be {expected:?}\n{near:#?}"
            ));
        }
    }
    Ok(count)
}

/// How high the click of a note is.
fn one_click() -> f64 {
    let song = Song {
        notes: vec![0],
        launched: vec![],
        steps: vec![],
        late: false,
    };
    let sound = play_on(song.plan(&tempo(120.0)), Start::at(Ticks(0)), &[], 100);
    sound[CLICK as usize][1] as f64
}

fn compares(from: u64, count: u64, session: impl Fn(u64) -> Result<usize, String>) {
    let (mut wrong, mut moves) = (vec![], 0);
    for seed in from..from + count {
        match session(seed) {
            Ok(count) => moves += count,
            Err(why) => wrong.push(why),
        }
    }
    let told = wrong[..wrong.len().min(3)].join("\n");
    assert!(wrong.is_empty(), "{} of {count}: {told}", wrong.len());
    assert!(moves as u64 > count * 50, "only {moves} moves");
}

#[test]
fn notes_and_curves_stay_on_the_beat_while_the_tempo_moves() {
    compares(0, 8, session);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn notes_and_curves_stay_on_the_beat_while_the_tempo_moves_in_full() {
    let get = |name: &str, or: u64| std::env::var(name).map_or(or, |x| x.parse().unwrap());
    let (from, count) = (get("ENGINE_SEED", 0), get("ENGINE_SESSIONS", 60));
    compares(from, count, session);
    compares(from, count, late_session);
}

/// Moves come late, and the song goes round. Where a note is heard then can't be said so easily, but each is heard once.
fn late_session(seed: u64) -> Result<usize, String> {
    let mut luck = Luck::of(seed + 1);
    let mut song = Song::some(&mut luck, seed.is_multiple_of(2));
    let late = if song.late { LATEST } else { 0 };
    let map = some_map(&mut luck);
    let start = Start {
        at: Ticks(luck.below(100)),
        round: some_round(&mut luck).map(|(from, to)| (from, Ticks(to.0 + 800))),
    };
    if let Some((_, to)) = start.round {
        // A late move can put the song past the end of what goes round. What's left there begins, and is let go with the next
        // sample because the song goes back. So nobody hears it. What's launched plays on over that, and has to be heard.
        song.notes.retain(|at| !(to.0 - 300..to.0).contains(at));
    }
    let (mut player, mut remote) = Player::new(Ready::new(song.plan(&map), RATE)?, start)?;
    let mut clock = Course::begin(start.at, start.round, (0, Ticks(0)), &map, PER_SECOND);
    let (all, mut played, mut count) = (150_000, 0, 0);
    let mut sound = vec![[0.0; 2]; (all + late + CLICK) as usize];
    while played < all - 20_000 {
        let much = 480 + luck.below(500);
        player.fill(&mut sound[played as usize..(played + much) as usize]);
        played += much;
        let by = [100, 700, 2_000][luck.below(3) as usize];
        let at = (played + 300 - luck.below(by)).max(clock.began() + 1);
        clock = moves(&clock, at, &map, &mut luck);
        assert!(remote.goes_by(clock));
        count += 1;
        if luck.below(12) == 0 && remote.has_room() {
            // The same song in another plan, which can be late too.
            let from = clock.running_tick(played + 300 - luck.below(3_000), &map);
            remote.change_course(song.plan(&map), from, &[], clock)?;
        }
        while remote.landed().is_some() {}
        remote.tidy();
    }
    // Up to where it's compared, and then the clicks of what has begun by then.
    let (before, after) = sound.split_at_mut((all + late) as usize);
    player.fill(&mut before[played as usize..]);
    let ends = remote.next().running;
    player.fill(after);
    // If the song got ahead while moves waited for a plan, it stands still until the clock is there. Then both go on together.
    let mut later = vec![[0.0; 2]; 30_000];
    let together = (1..=20).any(|i| {
        player.fill(&mut later);
        remote.next().running == clock.running_tick(all + CLICK + i * 30_000, &map)
    });
    if !together {
        return Err(format!("seed {seed}: it never gets to where the clock is"));
    }
    if let Some(failed) = remote.failed() {
        return Err(format!("seed {seed}: {failed:?}"));
    }
    // Which running tick is where in the song is the same however fast it goes, if nobody makes it jump.
    let ticks = start.at.0..ends.0 + start.at.0;
    let should: i64 = ticks
        .map(|tick| {
            let running = tick - start.at.0;
            let song_tick = match start.round {
                Some((from, to)) if tick >= to.0 => from.0 + (tick - to.0) % (to.0 - from.0),
                _ => tick,
            };
            song.how_many(Ticks(song_tick), running)
        })
        .sum();
    let is = sound.iter().map(|x| x[1] as f64).sum::<f64>() / one_click();
    if (is - should as f64).abs() > 0.4 {
        return Err(format!(
            "seed {seed}, {late} late: {is} notes, should be {should}"
        ));
    }
    Ok(count)
}

#[test]
fn moves_that_come_late_leave_no_note_out_and_play_none_twice() {
    compares(100, 8, late_session);
}

/// A held note goes on, and what goes by the song's place goes on without a step.
#[test]
fn what_sounds_is_never_cut_when_the_tempo_is_moved() {
    let map = tempo(120.0);
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let count = w.inside(notes, "test_count_up", &[("on", Set::Still(1.0))]);
    w.chain(&[count, notes]);
    w.plays(once([note(0, 100_000, 60, 100)]));
    let plan = w.plan(map.clone(), notes);
    let start = Start::at(Ticks(0));
    let whole = play_on(plan.clone(), start, &[], 50_000);
    let (mut player, mut remote) = Player::new(Ready::new(plan, RATE).unwrap(), start).unwrap();
    let mut clock = Course::begin(start.at, None, (0, Ticks(0)), &map, PER_SECOND);
    let (mut luck, mut sound) = (Luck::of(5), vec![[0.0; 2]; 50_000]);
    for (i, piece) in sound.chunks_mut(500).enumerate() {
        let at = i as i64 * 500 + 400 - luck.below(600);
        clock = moves(&clock, at.max(clock.began() + 1), &map, &mut luck);
        assert!(remote.goes_by(clock));
        player.fill(piece);
    }
    assert!(sound == whole);
}

/// Without room for another move the newest one is asked for again later, and the song is where that says.
#[test]
fn a_move_that_finds_no_room_is_told_and_the_newest_counts() {
    let map = tempo(120.0);
    let start = Start::at(Ticks(0));
    let song = Song::some(&mut Luck::of(3), true);
    let ready = Ready::new(song.plan(&map), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, start).unwrap();
    let mut clock = Course::begin(start.at, None, (0, Ticks(0)), &map, PER_SECOND);
    let mut refused = 0;
    for i in 0..300 {
        clock = clock.moves(60.0 + i as f64, Ticks(0), 1_000 + i * 40, &map);
        refused += !remote.goes_by(clock) as i32;
    }
    assert!(refused > 0);
    player.fill(&mut vec![[0.0; 2]; 20_000]);
    assert_ne!(
        remote.next().running,
        clock.running_tick(20_000 - LATEST, &map)
    );
    assert!(remote.goes_by(clock));
    player.fill(&mut vec![[0.0; 2]; 20_000]);
    assert_eq!(
        remote.next().running,
        clock.running_tick(40_000 - LATEST, &map)
    );
}

/// The song starts partway through a held note and a curve, and the tempo is moved within the block it starts in.
#[test]
fn a_move_right_after_the_start_leaves_what_the_song_starts_with() {
    let map = tempo(120.0);
    let start = Start::at(Ticks(480));
    let curve = curve(&[(0, 70.0)], Then::Hold);
    for late in [false, true] {
        let mut w = Write::default();
        let set = w.node("test_percent", &[("x", curve.clone())]);
        let out = w.node("out", &[]);
        if late {
            let late = w.node("test_latest", &[]);
            w.chain(&[late, set, out]);
        } else {
            w.chain(&[set, out]);
        }
        w.track();
        let notes = w.notes_box(&[]);
        let count = w.inside(notes, "test_count_up", &[("on", Set::Still(1.0))]);
        w.chain(&[count, notes, out]);
        w.plays(once([note(0, 100_000, 60, 100)]));
        let plan = w.plan(map.clone(), out);
        let whole = play_on(plan.clone(), start, &[], 8_000);
        assert!(whole[7_999][0] > 1_000.0 && whole[7_999][1] == 1.0);
        for (at, planned) in (0..40).flat_map(|at| [(at, false), (at, true)]) {
            let ready = Ready::new(plan.clone(), RATE).unwrap();
            let (mut player, mut remote) = Player::new(ready, start).unwrap();
            let clock = Course::begin(start.at, None, (0, Ticks(0)), &map, PER_SECOND);
            if planned {
                // The same song in another plan, which lands in that block too.
                let asked = remote.change(plan.clone(), When::At(at / 2), &[]);
                asked.unwrap();
            }
            assert!(remote.goes_by(clock.moves(90.0, Ticks(0), at, &map)));
            let mut sound = vec![[0.0; 2]; 8_000];
            player.fill(&mut sound);
            assert!(
                sound == whole,
                "moved on sample {at}, late: {late}, with a plan: {planned}"
            );
        }
    }
}
