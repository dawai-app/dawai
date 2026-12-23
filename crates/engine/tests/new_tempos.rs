//! New tempos while the song plays. Whoever says when things land hands over where the song is, and the player follows that,
//! however late a plan comes.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const PER_SECOND: f64 = RATE as f64;

/// Numbers that look random, the same every time.
struct Random(u64);

impl Random {
    fn below(&mut self, end: i64) -> i64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as i64 % end
    }
}

/// A click for each of these notes, 10 samples after it begins. `late`: with a node after it that delays everything.
fn pings(ticks: impl IntoIterator<Item = i64>, time: TimeMap, late: bool) -> Plan {
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let ping = w.inside(notes, "test_ping", &[]);
    w.chain(&[ping, notes]);
    w.plays(once(ticks.into_iter().map(|at| note(at, 50, 60, 100))));
    if !late {
        return w.plan(time, notes);
    }
    let out = w.node("test_late", &[]);
    w.chain(&[notes, out]);
    w.plan(time, out)
}

fn course(start: Start, time: &TimeMap) -> Course {
    Course::begin(start.at, start.round, (0, Ticks(0)), time, PER_SECOND)
}

/// A plan with the song's place, handed over once so many samples have been played, for this sample.
fn follow<'a>(played: usize, plan: Plan, at: i64, course: Course) -> Ask<'a> {
    let ask = move |remote: &mut Remote| {
        let asked = remote.change_course(plan.clone(), When::At(at), &[], course);
        asked.unwrap();
    };
    (played, Box::new(ask))
}

#[test]
fn sixty_new_tempos_a_second_keep_the_player_and_the_clock_on_the_same_tick() {
    for (late, seconds) in [(false, 60), (true, 10)] {
        let start = Start {
            at: Ticks(500),
            round: Some((Ticks(960), Ticks(2_400))),
        };
        let mut now = tempo(120.0);
        let plan = |time: &TimeMap| pings([0, 960, 1_500, 2_399], time.clone(), late);
        let (mut player, mut remote) =
            Player::new(Ready::new(plan(&now), RATE).unwrap(), start).unwrap();
        let mut clock = course(start, &now);
        let mut r = Random(1);
        let mut played = 0;
        let mut taken = 0;
        // How many samples the clock is ahead, and what's played between two tempos.
        for _ in 0..seconds * 60 {
            let ahead = played + 200;
            let new = tempo(60.0 + r.below(240) as f64);
            clock = clock.go_on(ahead, &now, &new);
            now = new;
            assert!(remote.has_room());
            let asked = remote.change_course(plan(&now), When::At(ahead), &[], clock);
            asked.unwrap();
            for piece in [300, 500] {
                player.fill(&mut vec![[0.0; 2]; piece]);
                played += piece as i64;
                let heard = played - player.late() as i64;
                if heard >= clock.began() {
                    assert_eq!(remote.next().running, clock.running_tick(heard, &now));
                }
            }
            while let Some((_, at)) = remote.landed() {
                assert!(at >= clock.began() - 1_600);
                taken += 1;
            }
        }
        assert_eq!(taken, seconds * 60);
        assert_eq!(remote.failed(), None);
    }
}

#[test]
fn however_late_a_new_tempo_comes_every_note_is_played_once_and_then_in_its_place() {
    let ticks: Vec<i64> = (0..80).map(|i| i * 50).collect();
    let start = Start::at(Ticks(0));
    for (was, new) in [
        (120.0, 180.0),
        (180.0, 120.0),
        (100.0, 400.0),
        (400.0, 60.0),
    ] {
        for late in [0, 1, 31, 32, 100, 480, 1_000, 2_000] {
            let plan = |bpm| pings(ticks.iter().copied(), tempo(bpm), false);
            let asked = 12_000;
            let clock = course(start, &tempo(was)).go_on(asked, &tempo(was), &tempo(new));
            let asks = [follow(asked as usize + late, plan(new), asked, clock)];
            let heard = play_on(plan(was), start, &asks, 40_000);
            let clicks: Vec<_> = clicks(&heard).iter().map(|at| *at as i64 - 10).collect();
            // On time from the moment on, but for those that began while the plan was on its way.
            let places = ticks
                .iter()
                .map(|tick| clock.place_of(Ticks(*tick), &tempo(new)).0);
            let gone = asked + late as i64 + 32;
            let should: Vec<_> = places
                .clone()
                .filter(|at| *at > gone && *at < 39_000)
                .collect();
            let is: Vec<_> = clicks
                .iter()
                .copied()
                .filter(|at| *at > gone && *at < 39_000)
                .collect();
            // The first of them can be one that was played already, or the last before it can come late.
            let what = format!("{was} to {new}, {late} late");
            assert!(is.len().abs_diff(should.len()) <= 1, "{what}");
            let ends = is.len().min(should.len());
            assert_eq!(
                is[is.len() - ends..],
                should[should.len() - ends..],
                "{what}"
            );
            // Two notes that begin on the same sample are one click, twice as high. Each is there once.
            let sum: f32 = heard[..39_000].iter().map(|x| x[0]).sum();
            let one = heard[10][0];
            let all = places.filter(|at| *at < asked + 1).count() + should.len();
            let between = (sum / one).round() as usize;
            assert!(
                between >= all && between <= all + 5,
                "{what}: {between}, not {all}"
            );
        }
    }
}

/// Each of these leaves the player where the clock isn't, if it goes by its own past.
#[test]
fn a_refused_plan_and_two_tempos_in_one_are_put_right_by_the_next_plan() {
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(300), Ticks(1_260))),
    };
    let plan = |bpm| pings([0, 300, 700], tempo(bpm), false);
    let same = |remote: &Remote, clock: &Course, played: i64, map: &TimeMap| {
        assert_eq!(remote.next().running, clock.running_tick(played, map));
        let (_, song) = clock.place_of(remote.next().running, map);
        assert_eq!(remote.next().tick, song);
    };
    let begin = || Player::new(Ready::new(plan(120.0), RATE).unwrap(), start).unwrap();
    let [first, second, third] = [120.0, 90.0, 171.0].map(tempo);

    // One that's refused, and then an ordinary edit.
    let (mut player, mut remote) = begin();
    let clock = course(start, &first).go_on(9_000, &first, &second);
    let mut broken = plan(90.0);
    broken.heard = NodeId(9_999);
    assert!(
        remote
            .change_course(broken, When::At(9_000), &[], clock)
            .is_err()
    );
    player.fill(&mut vec![[0.0; 2]; 20_000]);
    assert_ne!(remote.next().running, clock.running_tick(20_000, &second));
    let asked = remote.change_course(plan(90.0), When::At(20_500), &[], clock);
    asked.unwrap();
    player.fill(&mut vec![[0.0; 2]; 20_000]);
    same(&remote, &clock, 40_000, &second);

    // Two tempos of which only the last is handed over.
    let (mut player, mut remote) = begin();
    let clock = course(start, &first).go_on(9_000, &first, &second);
    let clock = clock.go_on(9_700, &second, &third);
    player.fill(&mut vec![[0.0; 2]; 9_100]);
    // It's never taken before the last tempo in it.
    let asked = remote.change_course(plan(171.0), When::At(9_000), &[], clock);
    asked.unwrap();
    player.fill(&mut vec![[0.0; 2]; 900]);
    assert_eq!(remote.landed(), Some((1, 9_700)));
    same(&remote, &clock, 10_000, &third);
    player.fill(&mut vec![[0.0; 2]; 200_000]);
    same(&remote, &clock, 210_000, &third);
}

#[test]
fn a_tempo_that_comes_late_around_where_the_song_goes_back_leaves_both_on_the_same_tick() {
    // At 120 it first goes back on sample 24_000.
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(300), Ticks(960))),
    };
    for new in [40.0, 97.0, 133.0, 390.0] {
        for asked in [23_300, 23_900, 23_990, 24_000, 24_010] {
            for late in [0, 5, 100, 700] {
                let plan = |bpm| pings([0, 300, 700, 959], tempo(bpm), false);
                let (was, now) = (tempo(120.0), tempo(new));
                let clock = course(start, &was).go_on(asked, &was, &now);
                let ready = Ready::new(plan(120.0), RATE).unwrap();
                let (mut player, mut remote) = Player::new(ready, start).unwrap();
                player.fill(&mut vec![[0.0; 2]; (asked + late) as usize]);
                let mut last = remote.next().running;
                let plan = remote.change_course(plan(new), When::At(asked), &[], clock);
                plan.unwrap();
                let mut played = asked + late;
                for _ in 0..3_000 {
                    player.fill(&mut [[0.0; 2]; 32]);
                    played += 32;
                    let next = remote.next().running;
                    assert!(next >= last, "it went back");
                    last = next;
                }
                let should = clock.running_tick(played, &now);
                assert!((last.0 - should.0).abs() <= 1, "{last:?}, not {should:?}");
                assert_eq!(remote.next().tick, clock.place_of(last, &now).1);
            }
        }
    }
}

/// A plan brings the song's place along each time. If the song is there already, nobody hears that.
#[test]
fn the_same_place_changes_nothing() {
    let start = Start {
        at: Ticks(77),
        round: Some((Ticks(200), Ticks(777))),
    };
    let time = tempos(&[(0, 133.0, true), (600, 91.0, false)]);
    let plan = || pings((0..15).map(|i| i * 60), time.clone(), true);
    let whole = play_on(plan(), start, &[], 60_000);
    let clock = course(start, &time);
    let asks: Vec<_> = (1..50)
        .map(|i| follow(i * 1_100, plan(), i as i64 * 1_100 + 371, clock))
        .collect();
    assert!(play_on(plan(), start, &asks, 60_000) == whole);
}

/// A voice that's held through several new tempos goes on as if nothing had happened.
#[test]
fn what_sounds_is_never_cut_by_a_new_tempo() {
    let plan = |bpm| {
        let mut w = Write::default();
        let notes = w.notes_box(&[]);
        let count = w.inside(notes, "test_count_up", &[("on", Set::Still(1.0))]);
        w.chain(&[count, notes]);
        w.plays(once([note(0, 100_000, 60, 100)]));
        w.plan(tempo(bpm), notes)
    };
    let start = Start::at(Ticks(0));
    let whole = play_on(plan(120.0), start, &[], 50_000);
    let (mut clock, mut was) = (course(start, &tempo(120.0)), 120.0);
    let mut asks = vec![];
    // Some on time and some late.
    for (i, bpm) in [90.0, 200.0, 61.0, 350.0, 120.0, 100.0]
        .into_iter()
        .enumerate()
    {
        let at = 5_000 + 6_000 * i as i64;
        clock = clock.go_on(at, &tempo(was), &tempo(bpm));
        was = bpm;
        let late = [0, 300, 900][i % 3];
        asks.push(follow((at + late) as usize - 100, plan(bpm), at, clock));
    }
    assert!(play_on(plan(120.0), start, &asks, 50_000) == whole);
}
