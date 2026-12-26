//! How much one core can play. `cargo run --release -p engine --example engine_speed`
use engine::*;
use kit::describe::{Unit, find};
use nodes as _;
use std::sync::Arc;
use std::time::Instant;
use time::*;

/// The least a node can do, so that what's left is the engine's own work.
mod hum {
    use kit::*;
    node! {
        id: "hum", name: "Hum", about: "One steady level.", takes: [], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(0.1)); BLOCK];
        }
    }
}

fn time(bpm: f64) -> TimeMap {
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempo = TempoChange {
        at: Ticks(0),
        bpm,
        glides: false,
    };
    TimeMap::new(&[signature], &[tempo]).expect("it's a good map")
}

/// Tracks like a song's: a sound, in, a compressor that the first track triggers, mute, level and out. An LFO moves the
/// compressor and a curve moves the level.
fn plan(tracks: u64) -> Plan {
    let mut cables = vec![];
    let mut cable = |from, to, into| {
        let id = CableId(cables.len() as u64);
        let (from, to) = (NodeId(from), NodeId(to));
        cables.push(Cable { id, from, to, into });
    };
    let node = |id, is| plan::Node::new(NodeId(id), find(is).expect("it's in the program"));
    let mut all = vec![Track {
        nodes: vec![node(1, "in"), node(2, "out")],
        loud: Some(NodeId(2)),
        ..Track::default()
    }];
    cable(1, 2, Goes::Sound);
    for track in 1..=tracks {
        let first = track * 10;
        let names = ["hum", "in", "compressor", "mute", "level", "out", "lfo"];
        let mut nodes: Vec<_> = (first..).zip(names).map(|(id, is)| node(id, is)).collect();
        let points = (0..64).map(|beat| Point {
            at: Ticks(beat * 960),
            value: -(beat as f32 % 7.0),
            then: Then::Line,
        });
        let curve = Curve {
            points: points.collect(),
            patterns: vec![],
        };
        nodes[4].set = vec![("level", Set::Curve(curve))];
        all.push(Track {
            loud: Some(NodeId(first + 5)),
            nodes,
            ..Track::default()
        });
        for i in 0..5 {
            cable(first + i, first + i + 1, Goes::Sound);
        }
        cable(10, first + 2, Goes::Trigger);
        cable(first + 6, first + 2, Goes::Setting("threshold", 6.0));
        cable(first + 5, 1, Goes::Sound);
    }
    Plan {
        time: time(133.7),
        tracks: all,
        cables,
        heard: NodeId(2),
    }
}

/// A Notes box with a saw through a filter that an envelope opens, and this many notes held. `more` begins eight new ones
/// every 5 ms, so that all of the spare voices are always fading.
fn voices(count: usize, more: bool) -> Plan {
    let node = |id, is| plan::Node::new(NodeId(id), find(is).expect("it's in the program"));
    let mut notes = node(1, "notes");
    let still = Set::Still;
    notes.set = vec![("voices", still(count as f32)), ("sustain", still(100.0))];
    notes.holds = vec![node(2, "saw"), node(3, "filter"), node(4, "envelope")];
    let cable = |id, from, to, into| Cable {
        id: CableId(id),
        from: NodeId(from),
        to: NodeId(to),
        into,
    };
    let note = |i: usize, at: i64| Note {
        at: Ticks(at),
        long: Ticks(1 << 30),
        key: 36 + (i % 60) as u8,
        velocity: 100,
    };
    let mut all: Vec<_> = (0..count).map(|i| note(i, 0)).collect();
    if more {
        // At 120 beats a minute, 10 ticks are 5.2 ms.
        all.extend((0..60_000).map(|i| note(count + i, (1 + i as i64 / 8) * 10)));
    }
    let plays = Pattern {
        counts: Clock::Song,
        from: Ticks(0),
        to: None,
        round: Ticks(1 << 40),
        into: Ticks(0),
        notes: all.into(),
    };
    Plan {
        time: time(120.0),
        tracks: vec![Track {
            over: None,
            nodes: vec![notes],
            plays: vec![plays],
            loud: None,
        }],
        cables: vec![
            cable(1, 2, 3, Goes::Sound),
            cable(2, 3, 1, Goes::Sound),
            cable(3, 4, 3, Goes::Setting("cutoff", 30.0)),
        ],
        heard: NodeId(1),
    }
}

/// Where the drum track goes round. It's a whole number of blocks at 120 beats a minute.
const ROUND: (i64, i64) = (960, 960 + 768);

/// A drum track: 16 samplers, each in a box of its own for one key, in four choke groups. 48 hits on 16 ticks are still
/// held where the loop begins, so they all begin again in the block where it goes round.
fn drums() -> Plan {
    drums_by(Clock::Song)
}

/// `Running`: as a launched clip, so nothing is let go where the song goes back, and no hit begins there again.
fn drums_by(counts: Clock) -> Plan {
    let node = |id, is| plan::Node::new(NodeId(id), find(is).expect("it's in the program"));
    let mut cables = vec![];
    let mut cable = |from, to| {
        let id = CableId(cables.len() as u64);
        let (from, to) = (NodeId(from), NodeId(to));
        let into = Goes::Sound;
        cables.push(Cable { id, from, to, into });
    };
    let audio = Arc::new(kit::Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: vec![[0.1; 2]; 96_000].into(),
    });
    let mut nodes = vec![node(1, "in")];
    for drum in 0..16 {
        let (notes, sampler) = (10 + drum * 2, 11 + drum * 2);
        let key = 36.0 + drum as f32;
        let mut plays = node(sampler, "sampler");
        let each = plays.is.list.as_ref().expect("it has recordings").each;
        let values = each.iter().map(|s| match s.unit {
            Unit::Sample => EntryValue::Sample(Some(audio.clone())),
            _ => EntryValue::Number(s.start),
        });
        let values = values.collect();
        plays.list = vec![Entry { id: 1, values }];
        let mut holds = node(notes, "notes");
        holds.set = vec![("lowest", Set::Still(key)), ("highest", Set::Still(key))];
        let group = EntryValue::Number((1 + drum / 4) as f32);
        let values = vec![
            EntryValue::Text("Drum".into()),
            EntryValue::Number(key),
            group,
        ];
        holds.list = vec![Entry { id: 1, values }];
        holds.holds = vec![plays];
        nodes.push(holds);
        cable(sampler, notes);
        cable(notes, 1);
    }
    let hits = (0..48).map(|i| Note {
        at: Ticks(i / 3 * 60),
        long: Ticks(4_000),
        key: 36 + (i % 16) as u8,
        velocity: 100,
    });
    Plan {
        time: time(120.0),
        tracks: vec![Track {
            over: None,
            nodes,
            plays: vec![Pattern {
                counts,
                from: Ticks(0),
                to: None,
                round: match counts {
                    Clock::Song => Ticks(1 << 40),
                    Clock::Running => Ticks(4_000),
                },
                into: Ticks(0),
                notes: hits.collect(),
            }],
            loud: None,
        }],
        cables,
        heard: NodeId(1),
    }
}

/// The same with one long hit for each drum, and after them more notes than are looked at to see whether it was cut off.
fn long_walk() -> Plan {
    let mut plan = drums();
    let note = |at, long, key| Note {
        at: Ticks(at),
        long: Ticks(long),
        key,
        velocity: 100,
    };
    let hits = (0..16).map(|drum| note(0, 4_000, 36 + drum));
    let more = (0..1_900).map(|i| note(1 + i / 2, 1, 90));
    plan.tracks[0].plays[0].notes = hits.chain(more).collect();
    plan
}

/// The slowest block of every time round, in milliseconds: the best of them, the middle one and the worst.
fn slowest(plan: Plan, rounds: usize) -> Result<[f64; 3], String> {
    let start = Start {
        at: Ticks(ROUND.0),
        round: Some((Ticks(ROUND.0), Ticks(ROUND.1))),
    };
    let (mut player, _remote) = Player::new(Ready::new(plan, 48_000)?, start)?;
    // At 120 beats a minute a tick is 25 samples.
    let blocks = (ROUND.1 - ROUND.0) * 25 / 32;
    let mut sound = [[0.0; 2]; 32];
    let each = (0..rounds).map(|_| {
        let block = (0..blocks).map(|_| {
            let began = Instant::now();
            player.fill(&mut sound);
            began.elapsed().as_secs_f64() * 1_000.0
        });
        block.fold(0.0, f64::max)
    });
    let mut each: Vec<_> = each.collect();
    each.sort_by(f64::total_cmp);
    Ok([each[0], each[rounds / 2], each[rounds - 1]])
}

/// Only the block in which the song goes back, every time round: the best, the middle one and the worst.
fn goes_back(plan: Plan, rounds: i64) -> Result<[f64; 3], String> {
    let start = Start {
        at: Ticks(ROUND.0),
        round: Some((Ticks(ROUND.0), Ticks(ROUND.1))),
    };
    let (mut player, _remote) = Player::new(Ready::new(plan, 48_000)?, start)?;
    let mut sound = [[0.0; 2]; 32];
    let (mut played, mut took) = (0, vec![]);
    for round in 1..=rounds {
        let back = (ROUND.1 - ROUND.0) * 25 * round;
        while played <= back {
            let began = Instant::now();
            player.fill(&mut sound);
            if back < played + 32 {
                took.push(began.elapsed().as_secs_f64() * 1_000.0);
            }
            played += 32;
        }
    }
    took.sort_by(f64::total_cmp);
    Ok([took[0], took[took.len() / 2], took[took.len() - 1]])
}

/// 200 tracks of seven nodes, and three more in each that do nothing much.
fn large() -> Plan {
    let mut plan = plan(200);
    for (i, track) in plan.tracks.iter_mut().enumerate().skip(1) {
        for more in 7..10 {
            let level = find("level").expect("it's in the program");
            (track.nodes).push(plan::Node::new(NodeId(i as u64 * 10 + more), level));
        }
    }
    plan
}

/// The most that can come together: another plan takes over at another tempo, right where the song goes round. How long that
/// block takes, in milliseconds: the best, the middle one and the worst.
fn all_at_once(song: impl Fn() -> Plan, (from, to): (i64, i64)) -> Result<[f64; 3], String> {
    let start = Start {
        at: Ticks(from),
        round: Some((Ticks(from), Ticks(to))),
    };
    let (mut player, mut remote) = Player::new(Ready::new(song(), 48_000)?, start)?;
    let mut sound = [[0.0; 2]; 32];
    let (mut played, mut back, mut took) = (0, 0, vec![]);
    for i in 0..40 {
        // Samples a tick: at 120 beats a minute, and at 150.
        let (now, next) = if i % 2 == 0 { (25, 150.0) } else { (20, 120.0) };
        back += (to - from) * now;
        let mut plan = song();
        plan.time = time(next);
        remote.change(plan, When::At(back), &[])?;
        while played <= back {
            let began = Instant::now();
            player.fill(&mut sound);
            if back < played + 32 {
                took.push(began.elapsed().as_secs_f64() * 1_000.0);
            }
            played += 32;
        }
        remote.tidy();
    }
    took.sort_by(f64::total_cmp);
    Ok([took[0], took[took.len() / 2], took[took.len() - 1]])
}

/// Changes a song of 200 tracks and 2,000 nodes while it plays: how long it takes to make each change ready, and the block
/// it takes over in, next to an ordinary one. All in milliseconds, the middle one of so many.
fn changes(times: usize) -> Result<(), String> {
    let song = large;
    let middle = |mut all: Vec<f64>| {
        all.sort_by(f64::total_cmp);
        all[all.len() / 2] * 1_000.0
    };
    for what in ["nothing", "one knob", "one note", "one new node"] {
        let (mut player, mut remote) =
            Player::new(Ready::new(song(), 48_000)?, Start::at(Ticks(0)))?;
        let (mut ready, mut block, mut ordinary) = (vec![], vec![], vec![]);
        let mut sound = [[0.0; 2]; 32];
        for i in 0..times {
            let mut next = song();
            let track = &mut next.tracks[1 + i % 200];
            match what {
                "one knob" => {
                    track.nodes[2].set = vec![("threshold", Set::Still(-(i as f32) - 1.0))]
                }
                "one note" => {
                    track.plays = vec![Pattern {
                        counts: Clock::Song,
                        from: Ticks(0),
                        to: None,
                        round: Ticks(1 << 40),
                        into: Ticks(0),
                        notes: [Note {
                            at: Ticks(i as i64 * 10),
                            long: Ticks(100),
                            key: 60,
                            velocity: 100,
                        }]
                        .into(),
                    }]
                }
                "one new node" => {
                    let level = find("level").expect("it's in the program");
                    (track.nodes).push(plan::Node::new(NodeId(100_000 + i as u64), level));
                }
                _ => {}
            }
            let began = Instant::now();
            remote.change(next, When::Now, &[])?;
            ready.push(began.elapsed().as_secs_f64());
            // The compressors are late, so it's over a few hundred samples after that.
            for n in 0..60 {
                let began = Instant::now();
                player.fill(&mut sound);
                let took = began.elapsed().as_secs_f64();
                match n {
                    0 => block.push(took),
                    40.. => ordinary.push(took),
                    _ => {}
                }
            }
            remote.tidy();
        }
        let (ready, block, ordinary) = (middle(ready), middle(block), middle(ordinary));
        println!(
            "200 tracks, {what} changes: {ready:.2} ms to make it ready. The block it takes over in: {block:.3} ms, and an \
             ordinary one {ordinary:.3} ms.",
        );
    }
    Ok(())
}

/// 120 tracks with a curve each, and a note that's held in a Notes box beside every one.
fn with_notes() -> Plan {
    let mut plan = plan(120);
    let mut cable = 1_000_000;
    for (i, track) in plan.tracks.iter_mut().enumerate().skip(1) {
        let (own, song) = (100_000 + i as u64 * 10, voices(1, false));
        let up = |id: NodeId| NodeId(own + id.0);
        let [voice] = <[Track; 1]>::try_from(song.tracks).unwrap_or_default();
        for mut notes in voice.nodes {
            notes.id = up(notes.id);
            notes
                .holds
                .iter_mut()
                .for_each(|node| node.id = up(node.id));
            track.nodes.push(notes);
        }
        track.plays = voice.plays;
        let sum = Cable {
            id: CableId(0),
            from: NodeId(1),
            to: NodeId(0),
            into: Goes::Sound,
        };
        for mut new in song.cables.into_iter().chain([sum]) {
            cable += 1;
            (new.id, new.from) = (CableId(cable), up(new.from));
            new.to = match new.to {
                NodeId(0) => NodeId(i as u64 * 10 + 1),
                to => up(to),
            };
            plan.cables.push(new);
        }
    }
    plan
}

/// Two players with the same song play turn about, a second each, and in one of them the tempo is moved 60 times a second, as
/// by hand. Says for each how much of a core it takes in the middle second, and how long its slowest block is in the middle
/// second, in milliseconds.
fn moves(seconds: usize) -> Result<[(f64, f64); 2], String> {
    let middle = |all: &mut Vec<f64>| {
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    };
    let song = with_notes();
    let map = song.time.clone();
    let begin = || Player::new(Ready::new(song.clone(), 48_000)?, Start::at(Ticks(0)));
    let mut players = [begin()?, begin()?];
    let mut clock = Course::begin(Ticks(0), None, (0, Ticks(0)), &map, 48_000.0);
    let mut took = [(); 2].map(|_| (vec![], vec![]));
    let (mut sound, mut played) = ([[0.0; 2]; 32], 0);
    for _ in 0..seconds {
        for (i, (player, remote)) in players.iter_mut().enumerate() {
            let (mut all, mut slowest) = (0.0, 0.0f64);
            for block in 0..1_500 {
                let at = played + block * 32 + 480;
                if i == 1 && block % 25 == 0 {
                    let to = 90.0 + ((at / 800) % 60) as f64;
                    let until = Ticks(clock.running_tick(at, &map).0 + 80);
                    clock = clock.moves(to, until, at, &map);
                    if !remote.goes_by(clock) {
                        return Err("There was no room for a move.".into());
                    }
                }
                let began = Instant::now();
                player.fill(&mut sound);
                let took = began.elapsed().as_secs_f64();
                (all, slowest) = (all + took, slowest.max(took));
            }
            took[i].0.push(all);
            took[i].1.push(slowest * 1_000.0);
        }
        played += 48_000;
    }
    Ok(took.map(|(mut all, mut slowest)| (middle(&mut all), middle(&mut slowest))))
}

/// How much of a core this takes, in the best of so many seconds: the one that other programs disturbed least.
fn cost(plan: Plan, seconds: usize) -> Result<f64, String> {
    let ready = Ready::new(plan, 48_000)?;
    let mut best = f64::MAX;
    let (mut player, _remote) = Player::new(ready, Start::at(Ticks(0)))?;
    let mut second = vec![[0.0; 2]; 48_000];
    for _ in 0..seconds {
        let began = Instant::now();
        player.fill(&mut second);
        best = best.min(began.elapsed().as_secs_f64());
    }
    Ok(best)
}

fn main() -> Result<(), String> {
    let [best, middle, worst] = slowest(drums(), 200)?;
    println!(
        "The block where a drum track goes round, 48 hits held: {best:.3} ms at best, {middle:.3} in the middle, {worst:.3} at \
         worst. A block lasts 0.667 ms."
    );
    let [best, middle, worst] = goes_back(long_walk(), 400)?;
    println!(
        "The same with 16 hits held and as many notes looked at as there can be: {best:.3} ms at best, {middle:.3} in the \
         middle, {worst:.3} at worst."
    );
    for (what, counts) in [
        ("on the timeline", Clock::Song),
        ("launched", Clock::Running),
    ] {
        let [best, middle, worst] = goes_back(drums_by(counts), 400)?;
        println!(
            "The block where the song goes back, a drum track {what}: {best:.3} ms at best, {middle:.3} in the middle, \
             {worst:.3} at worst."
        );
    }
    let [still, moved] = moves(30)?;
    println!(
        "120 tracks with curves and held notes: {:.2} % of a core, and {:.2} % while the tempo is moved 60 times a second. The \
         slowest block in a second: {:.3} ms, and {:.3} ms.",
        still.0 * 100.0,
        moved.0 * 100.0,
        still.1,
        moved.1,
    );
    changes(50)?;
    let songs: [(&str, fn() -> Plan, _); 2] = [
        ("48 hits held", drums, ROUND),
        ("200 tracks", large, (0, 480)),
    ];
    for (what, song, round) in songs {
        let [best, middle, worst] = all_at_once(song, round)?;
        println!(
            "Another tempo right where it goes round, {what}: {best:.3} ms at best, {middle:.3} in the middle, {worst:.3} at \
             worst."
        );
    }
    let seconds = 20;
    for tracks in [1, 10, 30, 100] {
        let best = cost(plan(tracks), seconds)?;
        let nodes = (tracks * 7 + 2) as f64;
        println!(
            "{tracks} tracks: {:.2} % of a core, so one core plays {:.0}. {:.0} ns a block for each node",
            best * 100.0,
            tracks as f64 / best,
            best / 1_500.0 / nodes * 1e9,
        );
    }
    for count in [1, 8, 64] {
        let (held, more) = (
            cost(voices(count, false), 5)?,
            cost(voices(count, true), 5)?,
        );
        println!(
            "{count} voices held: {:.2} % of a core. With all eight spare ones fading too: {:.2} %",
            held * 100.0,
            more * 100.0,
        );
    }
    Ok(())
}
