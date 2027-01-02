//! What players cost the song's thread in a large song: 200 tracks full of notes, ten players on loops of one beat, on the shortest
//! loop there is, or on long ones, and ten that also move a setting in two points each loop. Then ten on settings and ten on the song,
//! which run for each four bars. First each call to the stage by itself,
//! and then the whole program beside a pretend sound device that plays by the real clock, with the players run in a helper.
//! `cargo run --release -p dawai --example players_speed`, and `-- "the shortest loop"` for only the cases with that in their name.
use common::Pretend;
use dawai::{Moves, OpenSong};
use players::{Gave, Helper, Moves as Sets, Note, Point, Setting, Then, To};
use song::{By, Id, Kind, Song, Step, Value, Who};
use speakers::{Out, Speakers};
use stage::{Act, Ask, LoopPlays, PlayerIs, Stage, When};
use std::thread;
use std::time::{Duration, Instant};
use time::Ticks;

#[path = "../../speakers/tests/common/mod.rs"]
mod common;

const RUNS_PLAYERS: &str = "run-players";
const RATE: u32 = 48_000;
const BEAT: i64 = time::TICKS_PER_QUARTER;
const SHORTEST: i64 = BEAT / 16;
const TRACKS: usize = 200;
/// By the song's clock in the first part, and by the real one in the second.
const SECONDS: i64 = 10;
const CODE: &str =
    "function loop({notes, tracks, random}) { return notes.filter(() => random() > 0.2) }";

/// What the players are on.
#[derive(Clone)]
enum On {
    /// Clips with loops as long as these.
    Clips(Vec<i64>),
    /// The same, and each also moves its own track's level.
    ClipsAndLevels(Vec<i64>),
    /// Ten, each on the level of a track.
    Levels,
    /// Ten, each with notes for twenty tracks, and it moves a level.
    Song,
}

const ON_A_LEVEL: &str =
    "function loop() { return [{at: 0, value: -6, then: \"line\"}, {at: 8, value: -3}] }";

/// The tracks that this one of ten on the song gives notes for.
fn tracks_of(n: usize) -> impl Iterator<Item = String> {
    (0..20).map(move |i| format!("Track {}", n * 20 + i))
}

fn on_the_song(n: usize) -> String {
    let each = tracks_of(n)
        .map(|name| format!("\"{name}\": tracks[\"{name}\"].filter(() => random() > 0.2)"));
    let each: Vec<String> = each.collect();
    format!(
        "function loop({{tracks, random}}) {{ return {{{}, set: {{\"Track {n}/Level.level\": -6}}}} }}",
        each.join(", ")
    )
}

fn by() -> By {
    By::new(&Who::new("a1"), 0, 1)
}

/// It moves its own track's level too.
fn that_sets(n: usize) -> String {
    let points = "[{at: 0, value: -6, then: \"line\"}, {at: 0.5, value: -3}]";
    format!(
        "function loop({{notes}}) {{ return {{notes, set: {{\"Track {n}/Level.level\": {points}}}}} }}"
    )
}

/// What such a player gives for settings, or nothing.
fn set_by(code: &str) -> Vec<(String, Sets)> {
    let point = |at, value, then| Point {
        at,
        value: Setting::Number(value),
        then,
    };
    let points = vec![point(0.0, -6.0, Then::Line), point(0.5, -3.0, Then::Hold)];
    let name = code.split('"').find(|part| part.ends_with(".level"));
    let set = name.map(|name| (name.to_string(), Sets::Along(points)));
    set.into_iter().collect()
}

/// Four notes a beat on every track. The first tracks have a player each, with loops as long as these. The rest go round every
/// 16 beats.
fn a_song(on: &On) -> Result<(Song, Vec<Id>), String> {
    let (loops, sets) = match on {
        On::Clips(loops) => (loops.as_slice(), false),
        On::ClipsAndLevels(loops) => (loops.as_slice(), true),
        On::Levels | On::Song => (&[][..], false),
    };
    let mut song = Song::new(translator::nodes());
    let mut players = vec![];
    for n in 0..TRACKS {
        let (track, mut steps) = song.new_track(&format!("Track {n}"), 1, n as f64);
        let long = loops.get(n).copied().unwrap_or(16 * BEAT);
        let time = |ticks| Value::Time(Ticks(ticks));
        let clip = song.new_id(Kind::Clip);
        let of_clip = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("loop", time(long)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(1_024 * BEAT)),
        ];
        steps.push(Step::make(clip, of_clip));
        let each = BEAT / 4;
        for i in 0..(long / each).max(1) {
            let of_note = [
                ("in", clip.into()),
                ("at", time(i * each)),
                ("len", time(each.min(long) / 2)),
                ("pitch", (40 + i % 24).into()),
                ("vel", 90i64.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Note), of_note));
        }
        if n < loops.len() {
            let code = if sets { that_sets(n) } else { CODE.into() };
            let player = song.new_id(Kind::Player);
            let of_player = [
                ("name", format!("Player {n}").as_str().into()),
                ("on", clip.into()),
                ("code", code.into()),
                ("seed", (n as i64).into()),
                ("by", "Agent".into()),
            ];
            steps.push(Step::make(player, of_player));
            players.push(player);
        }
        song.edit(steps, by()).map_err(|no| no.to_string())?;
        let its = match on {
            On::Levels => {
                let level = song.records().own_node(track, song::Part::Level);
                Some((level.ok_or("no level")?, ON_A_LEVEL.to_string()))
            }
            On::Song => Some((Id::SONG, on_the_song(n))),
            On::Clips(_) | On::ClipsAndLevels(_) => None,
        };
        if let Some((on, code)) = its.filter(|_| n < 10) {
            let player = song.new_id(Kind::Player);
            let mut of_player = vec![
                ("name", format!("Player {n}").as_str().into()),
                ("on", on.into()),
                ("code", code.as_str().into()),
                ("seed", (n as i64).into()),
                ("by", "Agent".into()),
            ];
            if on != Id::SONG {
                of_player.push(("setting", "level".into()));
            }
            let steps = vec![Step::make(player, of_player)];
            song.edit(steps, by()).map_err(|no| no.to_string())?;
            players.push(player);
        }
    }
    Ok((song, players))
}

fn starts(players: &[Id]) -> Vec<Act> {
    let each = players.iter();
    each.map(|player| Act::StartPlayer { player: *player })
        .collect()
}

/// The time something took each time.
#[derive(Default)]
struct Took(Vec<Duration>);

impl Took {
    fn of<T>(&mut self, does: impl FnOnce() -> T) -> T {
        let began = Instant::now();
        let gives = does();
        self.0.push(began.elapsed());
        gives
    }

    fn says(mut self, what: &str) {
        self.0.sort();
        let ms = |part: f64| {
            let at = (self.0.len().max(1) - 1) as f64 * part;
            let took = self.0.get(at as usize).copied().unwrap_or_default();
            took.as_secs_f64() * 1_000.0
        };
        let (half, most, slowest) = (ms(0.5), ms(0.99), ms(1.0));
        let times = self.0.len();
        println!(
            "  {what}: {times} times, half under {half:.2} ms, 99 of 100 under {most:.2}, slowest {slowest:.2}"
        );
    }
}

/// Every loop is answered at once.
fn by_itself(on: &On) -> Result<(), String> {
    let (song, players) = a_song(on)?;
    let mut stage = Stage::new(song, f64::from(RATE));
    stage.play();
    let ask = Ask::agent(by()).at(When::Now);
    let asked = stage.cue("start", starts(&players), ask);
    asked.map_err(|no| no.to_string())?;
    let [mut run, mut came, mut plays, mut tenth] = [(); 4].map(|()| Took::default());
    let mut count = 0;
    let gave = Gave {
        notes: Some(vec![Note {
            at: 0.0,
            pitch: 60.0,
            length: 0.05,
            velocity: 90.0,
        }]),
        ..Gave::default()
    };
    while stage.played() < SECONDS * i64::from(RATE) {
        // What it does for ten thousandths of a second of the song.
        tenth.of(|| {
            let next = stage.played() + i64::from(RATE) / 100;
            loop {
                let asks = run.of(|| stage.loops_to_run());
                count += asks.len();
                for (id, ask) in asks {
                    let gave = match ask.to {
                        To::Clip(_) => Gave {
                            set: set_by(&ask.code),
                            ..gave.clone()
                        },
                        To::Setting => Gave {
                            value: set_by("\".level").pop().map(|(_, moves)| moves),
                            ..Gave::default()
                        },
                        To::Song => {
                            let names = ask
                                .tracks
                                .iter()
                                .filter(|(name, _)| ask.code.contains(&format!("\"{name}\":")));
                            Gave {
                                tracks: names.cloned().collect(),
                                set: set_by(&ask.code),
                                ..Gave::default()
                            }
                        }
                    };
                    came.of(|| stage.loop_came(id, Ok(gave), &tools::settings_called));
                }
                stage.loops_let_go();
                if plays.of(|| stage.play_to_next(next)).is_none() {
                    break;
                }
            }
        });
        stage.take_news();
    }
    println!("  {count} loops in {SECONDS} seconds of the song");
    let first = came.0.first().copied().unwrap_or_default();
    let has = stage.settings().len();
    println!(
        "  the first loop_came took {:.2} ms, and players have {has} settings at the end",
        first.as_secs_f64() * 1_000.0
    );
    run.says("loops_to_run");
    came.says("loop_came");
    plays.says("play_to_next");
    tenth.says("all of it for 10 ms of the song");
    Ok(())
}

fn in_the_program(on: &On) -> Result<(), String> {
    let (song, players) = a_song(on)?;
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let out = Out {
        db: 0.0,
        rises: Duration::ZERO,
        eases: Duration::ZERO,
        muted: false,
    };
    let speakers = Speakers::open(device.clone(), out).map_err(|no| no.to_string())?;
    let helper = Helper {
        program: std::env::current_exe().map_err(|no| no.to_string())?,
        words: vec![RUNS_PLAYERS.into()],
    };
    let mut open = OpenSong::new(song, Moves::Speakers(speakers)).runs_players_by(helper);
    for _ in 0..5 {
        device.ask(4_800, 2);
    }
    open.play()?;
    let ask = Ask::agent(by()).at(When::Now);
    let asked = open.cue("start", starts(&players), ask);
    asked.map_err(|no| no.to_string())?;
    // The device asks on a thread of its own, as a real one does.
    let asks = thread::spawn(move || {
        let (began, mut asked) = (Instant::now(), 0);
        while began.elapsed() < Duration::from_secs(SECONDS as u64) {
            let due = (began.elapsed().as_secs_f64() * f64::from(RATE)) as usize;
            while asked < due {
                device.ask_if_open(480, 2);
                asked += 480;
            }
            thread::sleep(Duration::from_millis(2));
        }
    });
    let (mut wakes, mut looks, mut not_given) = (Took::default(), 0, 0);
    while !asks.is_finished() {
        wakes.of(|| open.wake());
        // Without its plans, what's measured says nothing.
        if let Some(why) = open.how_are_you().refused {
            return Err(format!("the engine refused a plan: {why}"));
        }
        for player in &players {
            if let PlayerIs::Running {
                in_loop: Some(one), ..
            } = open.stage().player(*player)
            {
                looks += 1;
                not_given += usize::from(!matches!(one.plays, LoopPlays::Given(_)));
            }
        }
        thread::sleep(Duration::from_millis(2));
    }
    asks.join().map_err(|_| "the device stopped")?;
    wakes.says("each wake of the song's thread");
    let late = open.how_are_you().late;
    println!(
        "  {} plans came late, the latest by {:.1} ms. What's written played in {not_given} of {looks} looks",
        late.plans,
        late.most.as_secs_f64() * 1_000.0
    );
    println!(
        "  players have {} settings at the end",
        open.stage().settings().len()
    );
    for player in &players {
        let is = open.stage().player(*player);
        if !matches!(is, PlayerIs::Running { .. }) {
            println!("  one doesn't run any more: {is:?}");
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    if std::env::args()
        .nth(1)
        .is_some_and(|word| word == RUNS_PLAYERS)
    {
        players::help();
    }
    let mut asked_for = vec![BEAT; 10];
    asked_for.push(SHORTEST);
    let all = [
        ("nobody plays by code", On::Clips(vec![])),
        ("ten on loops of one beat", On::Clips(vec![BEAT; 10])),
        (
            "ten that also move a setting",
            On::ClipsAndLevels(vec![BEAT; 10]),
        ),
        ("and one on the shortest loop", On::Clips(asked_for)),
        ("ten on the shortest loop", On::Clips(vec![SHORTEST; 10])),
        ("ten on loops of 256 beats", On::Clips(vec![256 * BEAT; 10])),
        ("ten on settings", On::Levels),
        ("ten on the song", On::Song),
    ];
    // Only those whose names have this in them.
    let only = std::env::args().nth(1).unwrap_or_default();
    for (what, on) in all {
        if !what.contains(&only) {
            continue;
        }
        println!("{what}, the stage by itself:");
        by_itself(&on)?;
        println!("{what}, in the whole program:");
        in_the_program(&on)?;
    }
    Ok(())
}
