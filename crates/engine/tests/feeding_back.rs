//! Sound that goes round through a Delay.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// A source into a mix, on through nodes that are late, and through a Delay. From there it's heard and goes back to the mix.
#[derive(Clone)]
struct Song {
    source: &'static str,
    /// The tick it plays at.
    hit: i64,
    ms: f32,
    /// How loud it goes back. Without it nothing goes round.
    round: Option<f32>,
    /// Late nodes: before the Delay, on the way back, and beside the way from the source.
    late: [Option<&'static str>; 3],
    /// A second way round, only through the Delay.
    second: Option<f32>,
    /// The Delay is on.
    on: bool,
    /// The source goes to the speakers too.
    plain: bool,
    /// Something silent on another track.
    other: bool,
    reversed: bool,
}

const SONG: Song = Song {
    source: "test_kick",
    hit: 100,
    ms: 20.0,
    round: Some(-0.5),
    late: [None; 3],
    second: None,
    on: true,
    plain: false,
    other: false,
    reversed: false,
};

fn plan(s: &Song) -> Plan {
    let mut w = Write::default();
    let set = match s.source {
        "test_tone" => vec![("pitch", still(50.0))],
        _ => vec![("hit", changes([s.hit]))],
    };
    let source = w.node(s.source, &set);
    let mix = w.node("in", &[]);
    let delay = w.node("delay", &[("time", still(s.ms)), ("feedback", still(0.0))]);
    w.find(delay).on = s.on;
    let out = w.node("in", &[]);
    // Each has its own id, so what isn't there leaves the others as they are.
    let levels =
        [s.round, s.second].map(|db| w.node("level", &[("level", still(db.unwrap_or(0.0)))]));
    let lates = s.late.map(|is| w.node(is.unwrap_or("test_late"), &[]));
    let way = |place: usize| s.late[place].map(|_| lates[place]);
    let mut used = vec![source, mix, delay, out];
    used.extend((0..3).filter_map(way));

    let through = |all: &[Option<NodeId>]| all.iter().flatten().copied().collect::<Vec<_>>();
    w.chain(&[source, mix]);
    w.chain(&through(&[Some(mix), way(0), Some(delay)]));
    w.chain(&[delay, out]);
    if s.plain {
        w.chain(&[source, out]);
    }
    if let Some(beside) = way(2) {
        w.chain(&[source, beside, mix]);
    }
    if s.round.is_some() {
        used.push(levels[0]);
        w.chain(&through(&[Some(delay), Some(levels[0]), way(1), Some(mix)]));
    }
    if s.second.is_some() {
        used.push(levels[1]);
        w.chain(&[delay, levels[1], delay]);
    }
    if s.other {
        w.track();
        let sides = w.node("test_sides", &[]);
        let mute = w.node("mute", &[("mute", still(1.0))]);
        w.chain(&[sides, mute, out]);
        used.extend([sides, mute]);
    }
    let mut plan = w.plan(tempo(120.0), out);
    for track in &mut plan.tracks {
        track.nodes.retain(|node| used.contains(&node.id));
    }
    // A cable says by its id where it goes, so in every plan the same one has the same.
    for cable in &mut plan.cables {
        cable.id = CableId(cable.from.0 * 100 + cable.to.0);
    }
    if s.reversed {
        plan.tracks.reverse();
        plan.tracks.iter_mut().for_each(|t| t.nodes.reverse());
        plan.cables.reverse();
    }
    plan
}

/// Only its source, right to the speakers.
fn bare(s: &Song) -> Plan {
    let mut plan = plan(&Song {
        plain: true,
        ..s.clone()
    });
    let stay = [NodeId(1), NodeId(4)];
    for track in &mut plan.tracks {
        track.nodes.retain(|node| stay.contains(&node.id));
    }
    plan.cables
        .retain(|c| stay.contains(&c.from) && stay.contains(&c.to));
    plan
}

type Sound = Vec<[f32; 2]>;

/// Each song from its sample on. The first plays from the start.
fn play(first: &Song, then: &[(usize, Song)], long: usize) -> Sound {
    let asks: Vec<_> = then
        .iter()
        .map(|(at, s)| change(at - 2_000, plan(s), When::At(*at as i64)))
        .collect();
    play_on(plan(first), START, &asks, long)
}

fn loudest(sound: &[[f32; 2]]) -> f32 {
    sound.iter().fold(0.0, |most, x| x[0].abs().max(most))
}

/// The loudest above 2 kHz from this sample on, in dB. The tone has nothing there, so it's what clicks.
fn clicks(sound: &Sound, from: usize) -> f64 {
    let sound = sound[from - 14_000..].iter().map(|x| x[0]);
    loudest_above_2_khz(RATE, sound)
}

#[test]
fn a_round_is_as_long_as_the_delay_or_as_what_is_late_on_the_way() {
    for rate in [44_100, 48_000, 96_000] {
        for ms in [1.0, 5.0, 100.0] {
            for (late, takes) in [
                ([None; 3], 0.0),
                ([Some("test_late"), None, None], 3.0),
                ([None, Some("test_later"), None], 7.77),
                // Beside the way round it's kept in time with, and makes no round longer.
                ([None, None, Some("test_late")], 0.0),
            ] {
                let s = Song {
                    source: "test_click",
                    ms,
                    late,
                    round: Some(-3.0),
                    ..SONG
                };
                let samples = |ms: f32| ms * rate as f32 / 1_000.0;
                // A block, and what reading between samples needs.
                let least = samples(takes).round() + 38.0;
                let round = samples(ms).max(least);
                let sound = play_on_at(rate, plan(&s), START, &[], 60_000);
                let first = sound.iter().position(|x| x[0].abs() > 0.4).unwrap();
                for turn in 1..5 {
                    let about = first + (turn as f32 * round).round() as usize;
                    let near = about - 12..about + 13;
                    let peak = near.max_by(|a, b| sound[*a][0].total_cmp(&sound[*b][0]));
                    let off = peak.unwrap() as f32 - first as f32 - turn as f32 * round;
                    assert!(
                        off.abs() <= 1.5,
                        "{rate} Hz, {ms} ms, {late:?}: round {turn} is {off} samples out"
                    );
                }
            }
        }
    }
}

/// Nothing else in the song decides how it sounds, nor does an edit elsewhere while it rings.
#[test]
fn it_sounds_the_same_whatever_else_there_is_and_however_often_it_is_handed_over() {
    let long = 60_000;
    for (second, late) in [
        (None, [None; 3]),
        (Some(-12.0), [None; 3]),
        (Some(-12.0), [Some("test_later"), None, None]),
    ] {
        let s = Song {
            second,
            late,
            round: Some(-6.0),
            ..SONG
        };
        let reversed = Song {
            reversed: true,
            ..s.clone()
        };
        let other = Song {
            other: true,
            ..s.clone()
        };
        let whole = play(&s, &[], long);
        assert!(loudest(&whole[30_000..]) > 1e-4, "it rings");
        assert!(whole == play(&reversed, &[], long), "in another order");
        assert!(whole == play(&other, &[], long), "beside another track");
        let again: Vec<_> = (0..10)
            .map(|i| (10_000 + i * 4_003, [&s, &reversed, &other][i % 3].clone()))
            .collect();
        assert!(whole == play(&s, &again, long), "handed over");
    }
}

/// What nothing carries over to begins at its exact place, without a slide or a fade.
#[test]
fn played_rendered_opened_again_or_put_into_a_song_it_is_the_same() {
    // What's late leaves a moment of silence before all of it, and a new node in a song that plays may leave another one.
    let same = |a: &Sound, b: &Sound| {
        let begins = |sound: &Sound| sound.iter().position(|x| x[0].abs() > 1e-6).unwrap();
        let (a, b) = (&a[begins(a)..], &b[begins(b)..]);
        let both = a.len().min(b.len());
        assert!(both > 20_000);
        a[..both] == b[..both]
    };
    let long = 60_000;
    for ms in [1.0, 20.0, 100.0] {
        for late in [[None; 3], [None, Some("test_later"), None]] {
            let s = Song {
                hit: 1_200,
                ms,
                late,
                ..SONG
            };
            let played = play(&s, &[], long);
            assert!(played == play(&s, &[], long), "opened again");
            let mut rendered = vec![];
            let ready = Ready::new(plan(&s), RATE).unwrap();
            render(ready, START, long, |piece| {
                rendered.extend_from_slice(piece)
            })
            .unwrap();
            assert!(same(&played, &rendered), "{ms} ms, {late:?}, rendered");
            // The Delay comes while the song plays, 15,000 samples before the drum.
            let comes = change(10_000, plan(&s), When::At(15_007));
            let sound = play_on(bare(&s), START, &[comes], long);
            assert!(same(&played, &sound), "{ms} ms, {late:?}, put in");
        }
    }
}

/// A steady tone plays through while a way round so quiet that it does nothing is closed and opened. So whatever comes twice or
/// is missing is heard.
#[test]
fn closing_and_opening_it_never_clicks() {
    let at = 30_007;
    for ms in [1.0, 20.0, 100.0] {
        for late in [
            [None; 3],
            [Some("test_later"), None, None],
            [None, Some("test_late"), None],
        ] {
            let open = Song {
                source: "test_tone",
                ms,
                late,
                round: None,
                ..SONG
            };
            let shut = Song {
                round: Some(-60.0),
                ..open.clone()
            };
            for (what, a, b) in [("closed", &open, &shut), ("opened", &shut, &open)] {
                let clicks = clicks(&play(a, &[(at, b.clone())], 45_000), at);
                assert!(clicks < -40.0, "{ms} ms, {late:?}, {what}: {clicks} dB");
            }
        }
    }
}

/// Before it has got to its new timing.
#[test]
fn closing_and_opening_it_quickly_never_clicks_either() {
    for late in [[None; 3], [Some("test_later"), None, None]] {
        let open = Song {
            source: "test_tone",
            late,
            round: None,
            second: Some(-60.0),
            ..SONG
        };
        let shut = Song {
            round: Some(-60.0),
            ..open.clone()
        };
        for apart in [300, 5_000] {
            let turns: Vec<_> = (0..6)
                .map(|i| (30_007 + i * apart, [&shut, &open][i % 2].clone()))
                .collect();
            let clicks = clicks(&play(&open, &turns, 36_007 + 6 * apart), 30_007);
            assert!(clicks < -40.0, "{late:?}, {apart} apart: {clicks} dB");
        }
    }
}

/// A short Delay has a pitch, so with a late node put on the way it's right at once. A long one slides.
#[test]
fn a_late_node_on_the_way_leaves_a_short_delay_in_tune() {
    let at = 30_007;
    for is in ["test_late", "test_later"] {
        let tone = Song {
            source: "test_tone",
            round: Some(-60.0),
            ..SONG
        };
        let late = Song {
            late: [None, Some(is), None],
            ..tone.clone()
        };
        for (what, a, b) in [("put in", &tone, &late), ("taken out", &late, &tone)] {
            let clicks = clicks(&play(a, &[(at, b.clone())], 45_000), at);
            assert!(clicks < -40.0, "{is} {what}: {clicks} dB");
        }
        // The drum rings on, and 3,000 samples later each round is as long as it was.
        let rings = Song {
            round: Some(-0.1),
            ..SONG
        };
        let late = Song {
            late: [None, Some(is), None],
            ..rings.clone()
        };
        let sound = play(&rings, &[(at, late)], at + 9_000);
        let from = at + 3_000;
        let like = |round: usize| {
            let pairs = (from..from + 4_800).map(|i| (sound[i][0], sound[i - round][0]));
            pairs.map(|(a, b)| f64::from(a - b).powi(2)).sum::<f64>()
        };
        let round = (900..1_020).min_by(|a, b| like(*a).total_cmp(&like(*b)));
        assert_eq!(round, Some(960), "{is}");
    }
}

/// Louder each time round. It howls, but the Delay bends what comes round and never lets it past +18 dB.
fn howls(ms: f32, seconds: usize) {
    let s = Song {
        ms,
        round: Some(6.0),
        ..SONG
    };
    let calm = Song {
        round: Some(-20.0),
        ..s.clone()
    };
    let (half, long) = (seconds * 24_000, seconds * 48_000);
    // `play_on` fails if a node was switched off.
    let sound = play(&s, &[(half, calm)], long);
    assert!(sound.iter().all(|x| x[0].is_finite()));
    let most = loudest(&sound);
    assert!(most <= 8.0, "{ms} ms: {most}");
    let howl = &sound[half - 12_000..half];
    assert!(loudest(howl) > 2.0, "{ms} ms: it should howl");
    // It moves, and doesn't stick at one value.
    let (low, high) = howl.iter().fold((0f32, 0f32), |(low, high), x| {
        (low.min(x[0]), high.max(x[0]))
    });
    assert!(low < -1.0 && high > 1.0, "{ms} ms: from {low} to {high}");
    let end = loudest(&sound[long - 4_800..]);
    assert!(end < 1e-3, "{ms} ms: it should die away, and is {end}");
}

#[test]
fn however_much_it_grows_it_stays_under_the_limit_and_dies_away_when_turned_down() {
    howls(5.0, 4);
}

#[test]
#[ignore = "takes long: checks/full/tests-in-full runs it"]
fn a_howl_stays_under_the_limit_for_a_minute_in_full() {
    howls(1.0, 60);
    howls(500.0, 60);
}

/// Several ways into one Delay add up before the limit, and not after it.
#[test]
fn two_ways_round_are_held_together() {
    let s = Song {
        round: Some(6.0),
        second: Some(6.0),
        ms: 5.0,
        ..SONG
    };
    let most = loudest(&play(&s, &[], 96_000));
    assert!((2.0..=8.0).contains(&most), "{most}");
}

/// What's off lets nothing round. What's beside it plays on.
#[test]
fn switching_the_delay_off_opens_the_way_round_and_on_closes_it() {
    let on = Song {
        source: "test_tone",
        plain: true,
        round: Some(-20.0),
        ..SONG
    };
    let off = Song {
        on: false,
        ..on.clone()
    };
    let open = |s: &Song| Song {
        round: None,
        ..s.clone()
    };
    let switched = |on: &Song, off: &Song| {
        let sound = play(on, &[(30_007, off.clone()), (50_007, on.clone())], 70_000);
        assert!(sound.iter().all(|x| x[0].is_finite()));
        clicks(&sound, 30_007)
    };
    // A Delay that's switched on begins with an empty line, so the tone comes out of it all at once. With nothing going round
    // that's just as loud.
    let (round, plain) = (switched(&on, &off), switched(&open(&on), &open(&off)));
    assert!(round < plain + 1.5, "{round} dB, and {plain} dB without");
    // Off from the start, nothing builds up however loud it would go round.
    let loud = Song {
        round: Some(6.0),
        ..off
    };
    let most = loudest(&play(&loud, &[], 48_000));
    assert!(most < 2.5, "{most}");
}

/// Off, it all sounds as if nothing went back. The sound gets out right after the Delay, at the end of what comes after it, or
/// at both. It goes back from the middle of that, with or without a Level of its own on the way, where another source may come in.
#[test]
fn a_delay_that_is_off_silences_nothing_else() {
    #[derive(Clone, Copy, Debug)]
    struct Shape {
        boxed: bool,
        near: bool,
        end: bool,
        level: bool,
        other: bool,
    }
    let played = |s: Shape, back: bool| {
        let mut w = Write::default();
        let holds = w.notes_box(&[("release", still(5.0))]);
        let mut node = |is: &str, set: &[(&'static str, Set)]| match s.boxed {
            true => w.inside(holds, is, set),
            false => w.node(is, set),
        };
        let tone = node("test_tone", &[("pitch", still(50.0))]);
        let delay = node("delay", &[("feedback", still(0.0))]);
        let after = [(); 4].map(|()| node("filter", &[]));
        let level = node("level", &[]);
        let other = node("test_tone", &[("pitch", still(80.0))]);
        w.find(delay).on = false;
        let out = w.node("out", &[]);
        let to = if s.boxed { holds } else { out };
        w.chain(&[tone, delay, after[0], after[1], after[2], after[3]]);
        if s.near {
            w.chain(&[delay, to]);
        }
        if s.end {
            w.chain(&[after[3], to]);
        }
        if s.other {
            w.chain(&[other, level]);
        }
        if s.level {
            w.chain(&[level, delay]);
        }
        if back {
            w.chain(&[after[1], if s.level { level } else { delay }]);
        }
        if s.boxed {
            w.chain(&[holds, out]);
            w.plays(once([note(0, 1_800, 60, 100)]));
        }
        w.hear(tempo(120.0), out, START, 6_000)
    };
    for (near, end) in [(true, false), (false, true), (true, true)] {
        for (level, other) in [(false, false), (true, false), (true, true)] {
            for boxed in [false, true] {
                let shape = Shape {
                    boxed,
                    near,
                    end,
                    level,
                    other,
                };
                let open = played(shape, false);
                assert!(loudest(&open) > 0.3, "{shape:?} is heard");
                assert!(played(shape, true) == open, "{shape:?}");
            }
        }
    }
}

/// Two that break in the same block. Nothing holds what goes round through either any more.
#[test]
fn delays_that_fail_together_let_nothing_round() {
    let mut w = Write::default();
    // Each by itself is under the 120 dB where a node is switched off, and both together aren't.
    let how = || {
        [(
            "how",
            curve(&[(0, 0.0), (500, UNDER_120_DB), (600, 0.0)], Then::Hold),
        )]
    };
    let loud = [(); 2].map(|()| w.node("test_breaks", &how()));
    let out = w.node("out", &[]);
    let delays = [(); 2].map(|()| {
        let delay = w.node("delay", &[("time", still(5.0)), ("feedback", still(0.0))]);
        let back = w.node("level", &[]);
        w.chain(&[delay, back, delay]);
        w.chain(&[delay, out]);
        delay
    });
    for loud in loud {
        for delay in delays {
            w.chain(&[loud, delay]);
        }
    }
    let sound = w.hear(tempo(120.0), out, START, 30_000);
    assert!(loudest(&sound[..16_000]) > 1.0e6, "they broke");
    assert_eq!(loudest(&sound[20_000..]), 0.0);
}

/// A way round is opened, and what's on its way still slides back to where it's read at once. Then that cable goes too.
#[test]
fn a_cable_that_goes_while_it_is_still_on_its_way_never_clicks() {
    let round = Song {
        source: "test_tone",
        ms: 60.0,
        round: Some(-60.0),
        late: [None, Some("test_late"), None],
        plain: true,
        ..SONG
    };
    let open = Song {
        round: None,
        late: [None; 3],
        ..round.clone()
    };
    let gone = |s: &Song| {
        let mut plan = plan(s);
        plan.cables.retain(|cable| cable.id != CableId(203));
        plan
    };
    let clicks = |first: &Song| {
        let asks = [
            change(28_007, plan(&open), When::At(30_007)),
            change(32_007, gone(&open), When::At(34_007)),
        ];
        clicks(&play_on(plan(first), START, &asks, 60_000), 30_007)
    };
    let (round, never) = (clicks(&round), clicks(&open));
    assert!(round < never + 1.5, "{round} dB, and {never} dB without");
}

/// Inside a Notes box too, or a loud way round would grow with nothing to hold it.
#[test]
fn a_delay_in_a_notes_box_that_is_off_lets_nothing_round() {
    let played = |on: bool, round: bool| {
        let mut w = Write::default();
        let holds = w.notes_box(&[("release", still(5.0))]);
        let tone = w.inside(holds, "test_tone", &[("pitch", still(50.0))]);
        let delay = w.inside(holds, "delay", &[("feedback", still(0.0))]);
        w.find(delay).on = on;
        let back = w.inside(holds, "level", &[("level", still(6.0))]);
        w.chain(&[tone, delay, back]);
        if round {
            w.chain(&[back, delay]);
        }
        w.chain(&[delay, holds]);
        let out = w.node("out", &[]);
        w.chain(&[holds, out]);
        w.plays(once([note(0, 1_800, 60, 100)]));
        w.hear(tempo(120.0), out, START, 40_000)
    };
    let (round, open) = (played(false, true), played(false, false));
    let first = round.iter().zip(&open).position(|(a, b)| a != b);
    assert_eq!(first, None, "{} and {}", loudest(&round), loudest(&open));
    // What comes round is held under 8, and the tone is on top of that.
    let howl = loudest(&played(true, true));
    assert!(howl > 2.0 && howl <= 9.0, "{howl}");
}

/// A string: one click into a Delay that follows the note, round through a cable. `beside`: some of it goes round through
/// a late node too, so what comes by the first cable waits for that.
fn string(notes: &[Note], beside: bool, long: usize) -> Sound {
    let mut w = Write::default();
    let holds = w.notes_box(&[("release", still(5.0)), ("voices", still(1.0))]);
    let hit = w.inside(holds, "test_ping", &[]);
    let set = [("follow", still(1.0)), ("feedback", still(0.0))];
    let delay = w.inside(holds, "delay", &set);
    let much = if beside { -1.0 } else { -0.1 };
    let back = w.inside(holds, "level", &[("level", still(much))]);
    w.chain(&[hit, delay, back, delay]);
    if beside {
        let late = w.inside(holds, "test_late", &[]);
        let less = w.inside(holds, "level", &[("level", still(-20.0))]);
        w.chain(&[delay, late, less, delay]);
    }
    w.chain(&[delay, holds]);
    let out = w.node("out", &[]);
    w.chain(&[holds, out]);
    w.plays(once(notes.iter().copied()));
    w.hear(tempo(120.0), out, START, long)
}

/// Notes that cut each other short use the same voices again and again. The last sounds as if it were the only one.
#[test]
fn a_new_note_has_nothing_of_what_went_round_in_the_one_before() {
    let notes: Vec<_> = (0..30).map(|i| note(i * 60, 90, 48, 100)).collect();
    let last = *notes.last().unwrap();
    let (all, alone) = (string(&notes, true, 60_000), string(&[last], true, 60_000));
    // The one it cut short has faded out by then.
    let from = 29 * 1_500 + 1_000;
    assert!(loudest(&alone[from..]) > 0.05, "it rings");
    assert!(all[from..] == alone[from..]);
}

#[test]
fn in_a_notes_box_each_note_goes_round_by_itself() {
    // C8 would go round in 11 samples, and C3 in 367.
    for (key, round) in [(108, None), (48, Some(367))] {
        // The second begins at sample 24,000.
        let (first, second) = (note(0, 480, key, 100), note(960, 480, key, 100));
        let both = string(&[first, second], false, 48_000);
        let alone = string(&[second], false, 48_000);
        assert!(both.iter().all(|x| x[0].is_finite() && x[0].abs() <= 8.0));
        assert!(loudest(&both[2_000..10_000]) > 0.05, "key {key} rings");
        assert!(both[24_000..] == alone[24_000..], "key {key}");
        let Some(round) = round else { continue };
        let peak = |from: usize| {
            let near = from - 20..from + 21;
            near.max_by(|a, b| alone[*a][0].abs().total_cmp(&alone[*b][0].abs()))
                .unwrap()
        };
        let begins = peak(24_000 + round);
        for turn in 1..4 {
            let off = peak(begins + turn * round) as i64 - (begins + turn * round) as i64;
            // To ring in tune it's up to 3 samples longer, for what the low cut takes.
            assert!(
                (-1..=3 * turn as i64).contains(&off),
                "round {turn} is {off} out"
            );
        }
    }
}
