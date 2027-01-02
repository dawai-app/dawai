//! What the log says, held against what was really there: each moment is written down here as it comes, in a simple way.
use nodes as _;
use song::random::{Dice, allowed};
use song::{By, Hold, Id, Kind, Records, Scale, Song, Step, Value, Who};
use stage::{Act, Ask, Did, Entry, Long, Loops, Noted, OnTrack, Press, SetBy, Stage, What, When};
use std::collections::BTreeMap;
use time::{Next, Ticks};

mod common;

const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

/// One stretch in which nothing happened, from a running tick on.
struct Stretch {
    from: Ticks,
    tracks: BTreeMap<Id, OnTrack>,
    soloed: BTreeMap<Id, Who>,
    sets: common::Sets,
    sound: Records,
}

/// A song that's edited and performed at random, with all that was ever there.
struct Jam {
    dice: Dice,
    stage: Stage,
    was: Vec<Stretch>,
    /// Where the song was on some running ticks.
    places: BTreeMap<Ticks, Ticks>,
}

impl Jam {
    fn new(seed: u64) -> Jam {
        let song = Song::new(translator::nodes());
        let mut jam = Jam {
            dice: Dice::new(seed.wrapping_mul(0xd1342543de82ef95)),
            stage: Stage::new(song, 48_000.0),
            was: vec![],
            places: BTreeMap::new(),
        };
        jam.looks();
        jam
    }

    /// From this tick on it's like this. What was written down for it and after it wasn't heard, or not for a whole tick.
    fn looks(&mut self) {
        let now = self.stage.now();
        self.was.retain(|one| one.from < now.running);
        self.places.retain(|at, _| *at < now.running);
        self.places.insert(now.running, now.song);
        let tracks = self.stage.tracks().into_iter();
        let away = tracks.filter(|one| one.plays != OnTrack::Timeline);
        self.was.push(Stretch {
            from: now.running,
            tracks: away.map(|one| (one.track, one.plays)).collect(),
            soloed: self.stage.soloed().into_iter().collect(),
            sets: common::set_now(&self.stage),
            sound: self.stage.sound().clone(),
        });
    }

    fn plays_on(&mut self, samples: i64) {
        let to = self.stage.played() + samples;
        self.stage.coming(to + SAMPLES);
        while self.stage.play_to_next(to).is_some() {
            self.looks();
        }
        let now = self.stage.now();
        self.places.insert(now.running, now.song);
    }

    /// The song goes back a little, to where it was heard to: someone pauses, or another player goes on from there.
    fn goes_back(&mut self) {
        let now = self.stage.now();
        let heard = self.was.last().map_or(0, |one| one.from.0);
        // Often right over what has just landed.
        let back = self.dice.whole(0, 40).min(now.running.0).min(now.song.0);
        let far = now.running.0 - heard;
        let back = if far < 200 {
            back.max((far + 3).min(now.song.0).min(now.running.0))
        } else {
            back
        };
        let next = Next {
            tick: Ticks(now.song.0 - back),
            running: Ticks(now.running.0 - back),
        };
        if self.dice.one_in(3) {
            self.stage.was_heard_to(next);
        } else {
            self.stage.is_pressed(by("p1"), Press::Pause);
            self.stage.pause();
            self.stage.was_heard_to(next);
            self.stage.press_is_over();
        }
        self.looks();
    }

    fn does_something(&mut self) {
        let who = ["p1", "a1", "a2"][self.dice.whole(0, 2) as usize];
        let when = [When::Now, When::Beat, When::Bar][self.dice.whole(0, 2) as usize];
        let ask = match who {
            "p1" => Ask::person(by(who)),
            _ => Ask::agent(by(who)).at(when),
        };
        match self.dice.whole(1, 20) {
            1..=4 => {
                let dice = &mut self.dice;
                let steps = self.stage.make_steps(|song| allowed(song, dice));
                let _ = self.stage.edit(steps, ask);
            }
            5 => {
                let all: Vec<u64> = self.stage.song().since(0).map(|c| c.number).collect();
                if let Some(one) = self.dice.pick(all) {
                    let _ = self.stage.undo(one, ask);
                }
            }
            6 | 7 => {
                let sound = self.stage.sound();
                let clips: Vec<Id> = sound.of(Kind::Clip).map(|(id, _)| id).collect();
                if let Some(clip) = self.dice.pick(clips) {
                    let _ = self.stage.cue("it", vec![Act::Launch { clip }], ask);
                }
            }
            8 => {
                let _ = self.stage.cue("it", vec![Act::Back { track: None }], ask);
            }
            9 => {
                let from = Ticks(self.dice.whole(0, 8) * BAR);
                let to = Ticks(from.0 + self.dice.whole(1, 2) * BAR);
                let loops = match self.dice.one_in(3) {
                    true => Loops::Off,
                    false => Loops::These { from, to },
                };
                let _ = self.stage.cue("it", vec![Act::Loop(loops)], ask);
            }
            12 | 13 => {
                let act = match self.dice.whole(0, 2) {
                    0 => Act::Stop,
                    1 => Act::Play { from: None },
                    _ => Act::Play {
                        from: Some(Ticks(self.dice.whole(0, 30) * 960)),
                    },
                };
                let mut acts = vec![act];
                if self.dice.one_in(2) {
                    acts.push(Act::Loop(Loops::These {
                        from: Ticks(BAR),
                        to: Ticks(3 * BAR),
                    }));
                }
                let _ = self.stage.cue("it", acts, ask);
            }
            15 | 16 => {
                let sound = self.stage.sound();
                let tracks: Vec<Id> = sound.of(Kind::Track).map(|(id, _)| id).collect();
                let track = self.dice.pick(tracks).filter(|_| !self.dice.one_in(5));
                let act = match (track, self.dice.one_in(3)) {
                    (Some(track), false) => Act::Solo { track },
                    (track, _) => Act::Unsolo { track },
                };
                let _ = self.stage.cue("it", vec![act], ask);
            }
            17 | 18 => return self.turns_a_knob(),
            19 | 20 => {
                let Some((node, setting, to)) = self.some_setting() else {
                    return;
                };
                // Looked at ahead, so that the sessions there were stay as they are for the rest.
                let mut ahead = self.dice.clone();
                let over = Long::Ticks(Ticks(ahead.whole(0, 9_000)));
                let act = match self.dice.whole(0, 3) {
                    _ if ahead.one_in(4) => match ahead.whole(0, 3) {
                        0 => Act::GiveTempoBack,
                        1 => Act::EndTempoRamp,
                        _ => Act::RampTempo {
                            to: ahead.whole(20, 400) as f64,
                            over,
                        },
                    },
                    0 => Act::GiveBack { node, setting },
                    1 => Act::EndRamp { node, setting },
                    _ => Act::Ramp {
                        node,
                        setting,
                        to,
                        over: Long::Ticks(Ticks(self.dice.whole(1, 9_000))),
                    },
                };
                let _ = self.stage.cue("it", vec![act], ask);
            }
            10 => {
                let to = Ticks(self.dice.whole(0, 30) * 960);
                self.stage.is_pressed(by("p1"), Press::Jump);
                self.stage.jump(to);
                self.stage.press_is_over();
            }
            11 => {
                let kind = [Kind::Tempo, Kind::Signature][self.dice.whole(0, 1) as usize];
                let id = self.stage.song().records().of(kind).next().unwrap().0;
                let step = match kind {
                    Kind::Tempo => Step::set(id, "bpm", self.dice.whole(60, 200) as f64),
                    _ => Step::set(id, "top", Value::Whole(self.dice.whole(2, 5))),
                };
                let _ = self.stage.edit(vec![step], ask);
            }
            _ => {
                let waiting = self.stage.waiting();
                if let Some(one) = self.dice.pick(waiting) {
                    let _ = self.stage.cancel(one.number, by(who));
                }
            }
        }
        self.looks();
    }

    /// One that a hand and a ramp can move, and a value for it.
    fn some_setting(&mut self) -> Option<(Id, String, f64)> {
        let sound = self.stage.sound();
        let nodes = sound.of(Kind::Node).filter_map(|(id, node)| {
            let is = sound.nodes().get(node.get("is")?.text()?)?;
            Some((id, is))
        });
        let settings = nodes.flat_map(|(id, is)| {
            let all = is.settings.iter().filter_map(move |one| match one.holds {
                Hold::Number { low, high } if one.scale != Scale::Never => {
                    Some((id, one.id.to_string(), low, high))
                }
                _ => None,
            });
            all.collect::<Vec<_>>()
        });
        let all: Vec<_> = settings.collect();
        let (node, setting, low, high) = self.dice.pick(all)?;
        let part = self.dice.whole(0, 100) as f64 / 100.0;
        Some((node, setting, low + (high - low) * part))
    }

    /// Some places, one after the other, and then it's let go of, or given up, or it stays on the knob.
    fn turns_a_knob(&mut self) {
        let Some((node, setting, last)) = self.some_setting() else {
            return;
        };
        for _ in 0..self.dice.whole(1, 4) {
            let to = Value::Number(last * self.dice.whole(1, 100) as f64 / 100.0);
            self.stage.turns(node, &setting, to, &Who::new("p1"));
            self.looks();
            let samples = self.dice.whole(0, 4_000);
            self.plays_on(samples);
            if self.dice.one_in(4) {
                self.goes_back(); // over where the hand was
            }
        }
        match self.dice.whole(0, 3) {
            0 => self.stage.gives_up(node, &setting),
            1 | 2 => {
                let step = Step::set(node, format!("set.{setting}"), last);
                let _ = self.stage.edit(vec![step], Ask::person(by("p1")));
            }
            _ => {}
        }
        self.looks();
    }

    /// Everything that can still be known is found again, going back from now.
    fn compares(&self) {
        let mut then = self.stage.then();
        let mut ticks: Vec<Ticks> = self.places.keys().copied().collect();
        ticks.extend(self.was.iter().map(|one| Ticks(one.from.0 + 1)));
        ticks.retain(|at| *at <= then.at);
        ticks.sort();
        for (n, at) in ticks.into_iter().rev().enumerate() {
            then = then.back_to(&self.stage, at).expect("it's ten minutes");
            // Now and then all the way from now, so that much is undone in one go.
            if n % 16 == 15 {
                then = self.stage.then().back_to(&self.stage, at).unwrap();
            }
            assert_eq!(then.refused, 0, "at {at:?}");
            let one = self.was.iter().rev().find(|one| one.from <= at).unwrap();
            // The stage also remembers what a track played that's gone, for when it's brought back.
            let mut tracks = then.tracks.clone();
            tracks.retain(|track, _| one.sound.get(*track).is_some());
            assert_eq!(tracks, one.tracks, "at {at:?}");
            let mut soloed = then.soloed.clone();
            soloed.retain(|track, _| one.sound.get(*track).is_some());
            assert_eq!(soloed, one.soloed, "at {at:?}");
            assert!(then.sound == one.sound, "at {at:?} another song sounded");
            assert_eq!(common::was_set_at(&self.stage, at), one.sets, "at {at:?}");
            if let Some(place) = self.places.get(&at) {
                assert_eq!(then.song(), *place, "at {at:?}");
            }
        }
    }
}

fn jams(seeds: impl Iterator<Item = u64>) {
    let mut had = [0; 2];
    for seed in seeds {
        println!("LOG_SEED={seed}");
        let mut jam = Jam::new(seed);
        for _ in 0..15 {
            jam.does_something();
        }
        for _ in 0..60 {
            if !jam.stage.is_playing() {
                jam.stage.is_pressed(by("p1"), Press::Play);
                // Often at the play marker, which is where a person's newest loop begins.
                if jam.stage.played() % 3 > 0 {
                    jam.stage.goes_to_the_marker(&by("p1").who);
                }
                jam.stage.play();
                jam.stage.press_is_over();
                while jam.stage.land_whats_due_here().is_some() {
                    jam.looks();
                }
                jam.looks();
            }
            for _ in 0..jam.dice.whole(0, 3) {
                jam.does_something();
            }
            let samples = jam.dice.whole(100, SAMPLES);
            jam.plays_on(samples);
            if jam.dice.one_in(4) {
                jam.goes_back();
            }
        }
        jam.compares();
        let sets = jam.was.iter().flat_map(|one| one.sets.values());
        for (by, ..) in sets {
            had[usize::from(*by == SetBy::Ramp)] += 1;
        }
    }
    assert!(had.iter().all(|n| *n > 50), "hands and ramps: {had:?}");
}

fn first_seed() -> u64 {
    let given = std::env::var("LOG_SEED").ok();
    given.and_then(|seed| seed.parse().ok()).unwrap_or(1)
}

#[test]
fn any_moment_is_found_again_as_it_was() {
    let first = first_seed();
    jams(first..first + 5);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn any_moment_is_found_again_as_it_was_in_full() {
    let first = first_seed();
    jams(first..first + 300);
}

/// A song with two clips for the grid, on tracks of their own.
fn with_clips() -> (Stage, [Id; 2]) {
    let mut song = Song::new(common::all_nodes());
    let clips = ["Bass", "Drums"].map(|name| {
        let (track, mut steps) = song.new_track(name, 1, 1.0);
        let (row, clip) = (song.new_id(Kind::Row), song.new_id(Kind::Clip));
        let named = [("name", name.into()), ("order", 1.0.into())];
        steps.push(Step::make(row, named));
        let fields: [(&str, Value); 5] = [
            ("in", track.into()),
            ("name", name.into()),
            ("row", row.into()),
            ("loop", Value::Time(Ticks(BAR))),
            ("from", Value::Time(Ticks(0))),
        ];
        steps.push(Step::make(clip, fields));
        song.edit(steps, by("p1")).unwrap();
        clip
    });
    (Stage::new(song, 48_000.0), clips)
}

fn newest(stage: &Stage) -> Entry<'_> {
    stage.log_since(0).last().unwrap()
}

fn presses(stage: &mut Stage, press: Press, does: impl FnOnce(&mut Stage)) {
    stage.is_pressed(by("p1"), press);
    does(stage);
    stage.press_is_over();
}

#[test]
fn a_press_is_one_entry_and_none_if_it_changes_nothing() {
    let (mut stage, _) = with_clips();
    let count = |stage: &Stage| stage.log_since(0).count();
    let before = count(&stage);
    presses(&mut stage, Press::Pause, Stage::pause);
    // It couldn't be played, so all of it was put back.
    presses(&mut stage, Press::Play, |stage| {
        stage.play();
        stage.pause();
        stage.jump(Ticks(0));
    });
    assert_eq!(count(&stage), before);

    presses(&mut stage, Press::Play, Stage::play);
    stage.play_to(SAMPLES);
    presses(&mut stage, Press::Pause, |stage| {
        stage.pause();
        let (tick, running) = (Ticks(BAR - 40), Ticks(BAR - 40));
        stage.was_heard_to(Next { tick, running });
    });
    assert_eq!(count(&stage), before + 2);
    let entry = newest(&stage);
    assert_eq!(entry.by().unwrap().who, Who::new("p1"));
    let noted = entry.noted.unwrap();
    assert_eq!(noted.what, What::Press(Press::Pause));
    assert_eq!(noted.at.running, Ticks(BAR - 40));
    let [Did::Course { was, now }] = noted.did[..] else {
        panic!("{noted:?}");
    };
    assert_eq!((was.is_playing, now.is_playing), (true, false));

    // The song and the running clock go back together, so it's as if nothing had moved. That only has an entry if something
    // landed where nobody has heard it yet, because that stays landed.
    presses(&mut stage, Press::Play, Stage::play);
    for has_landed in [false, true] {
        stage.play_to(stage.played() + SAMPLES);
        if has_landed {
            let name = Step::set(Id::SONG, "name", "Later");
            let ask = Ask::person(by("p1"));
            assert!(
                stage
                    .edit(vec![name], ask)
                    .unwrap()
                    .unwrap()
                    .landed
                    .is_some()
            );
        }
        let (before, now) = (count(&stage), stage.now());
        presses(&mut stage, Press::Jump, |stage| {
            let (tick, running) = (Ticks(now.song.0 - 10), Ticks(now.running.0 - 10));
            stage.was_heard_to(Next { tick, running });
        });
        assert_eq!(count(&stage), before + usize::from(has_landed));
    }
}

#[test]
fn a_launch_says_when_it_was_asked_for_and_when_it_landed() {
    let (mut stage, [bass, drums]) = with_clips();
    presses(&mut stage, Press::Play, Stage::play);
    stage.play_to(100);
    let launch = |stage: &mut Stage, clip| {
        let acts = vec![Act::Launch { clip }];
        stage.cue("launch it", acts, Ask::agent(by("a1"))).unwrap()
    };
    let asked = launch(&mut stage, bass).number;
    let noted = newest(&stage).noted.unwrap();
    assert_eq!((noted.number, &noted.did[..]), (asked, &[][..]));
    // Looking ahead leaves nothing behind.
    let count = stage.log_since(0).count();
    assert_eq!(stage.coming(2 * SAMPLES).len(), 1);
    assert_eq!(stage.log_since(0).count(), count);

    stage.play_to(SAMPLES + 1);
    let noted = newest(&stage).noted.unwrap();
    assert!(noted.number > asked && noted.by.is_none());
    assert_eq!(
        (&noted.what, &noted.cues[..]),
        (&What::Landing, &[asked][..])
    );
    assert_eq!(noted.at.running, Ticks(BAR));
    let [Did::Track { was, now, .. }] = &noted.did[..] else {
        panic!("{noted:?}");
    };
    assert_eq!(*was, OnTrack::Timeline);
    assert!(matches!(now, OnTrack::Clip { clip, .. } if *clip == bass));
    assert_eq!(stage.log_since(noted.number).count(), 0);

    // One that a person's press takes out is named there.
    let stop = stage.cue("stop", vec![Act::Stop], Ask::agent(by("a1")));
    let stop = stop.unwrap().number;
    let waits = launch(&mut stage, drums).number;
    presses(&mut stage, Press::Pause, |stage| {
        stage.a_person_went_first();
        stage.pause();
    });
    assert_eq!(newest(&stage).noted.unwrap().took_out, [stop]);
    stage.cancel(waits, by("a1")).unwrap();
    let noted = newest(&stage).noted.unwrap();
    assert_eq!(
        (&noted.what, &noted.took_out[..]),
        (&What::TookBack, &[waits][..])
    );
}

#[test]
fn what_landed_stays_landed_when_another_player_goes_on_from_before_it() {
    let (mut stage, [bass, _]) = with_clips();
    presses(&mut stage, Press::Play, Stage::play);
    stage.play_to(100);
    let acts = vec![Act::Launch { clip: bass }];
    stage.cue("it", acts, Ask::agent(by("a1"))).unwrap();
    stage.play_to(SAMPLES + 1);
    // It was heard to just before the launch, and nobody paused.
    let (tick, running) = (Ticks(BAR - 7), Ticks(BAR - 7));
    stage.was_heard_to(Next { tick, running });
    stage.play_to(2 * SAMPLES);
    let back = |at| stage.then().back_to(&stage, Ticks(at)).unwrap();
    assert_eq!(back(BAR - 3).tracks.len(), 1);
    assert!(back(BAR - 8).tracks.is_empty());
}

#[test]
fn it_goes_back_ten_minutes_and_lets_go_of_what_is_older() {
    let (mut stage, [bass, _]) = with_clips();
    let second = 48_000;
    presses(&mut stage, Press::Play, Stage::play);
    let first = newest(&stage).number;
    // More than are kept, and each goes somewhere else.
    for at in 0..12_000 {
        presses(&mut stage, Press::Jump, |stage| stage.jump(Ticks(at % 7)));
    }
    stage.play_to(100);
    let acts = vec![Act::Launch { clip: bass }];
    stage.cue("it", acts, Ask::agent(by("a1"))).unwrap();
    for at in 1..=300 {
        stage.play_to(at * second);
    }
    // Nothing is old yet, so all of it is there, however much it is.
    assert!(stage.log_reaches(first) && stage.log_since(0).count() > 12_000);
    assert_eq!(stage.log_goes_back_to(), Ticks(0));
    let begins = stage.now().running;
    for at in 301..=901 {
        stage.play_to(at * second);
    }
    for at in 0..1_000 {
        presses(&mut stage, Press::Jump, |stage| stage.jump(Ticks(at % 7)));
    }
    assert!(!stage.log_reaches(first));
    assert!(stage.log_since(0).count() < 11_100);
    let reaches = stage.log_goes_back_to();
    assert!(reaches > Ticks(0) && reaches <= Ticks(begins.0 + 2 * 1_920));
    let then = stage.then().back_to(&stage, Ticks(begins.0 + 2 * 1_920));
    assert_eq!(then.unwrap().tracks.len(), 1);
    assert!(stage.then().back_to(&stage, Ticks(0)).is_none());
}

#[test]
fn a_cue_that_stops_the_song_is_one_entry_and_so_is_one_that_starts_it() {
    let (mut stage, _) = with_clips();
    presses(&mut stage, Press::Play, Stage::play);
    stage.play_to(100);
    let stop = stage.cue("stop", vec![Act::Stop], Ask::agent(by("a1")));
    let stop = stop.unwrap().number;
    stage.play_to(2 * SAMPLES);
    let after: Vec<&Noted> = stage.log_since(stop).filter_map(|one| one.noted).collect();
    let [landing] = after[..] else {
        panic!("{after:?}");
    };
    assert_eq!(
        (&landing.what, &landing.cues[..]),
        (&What::Landing, &[stop][..])
    );
    assert!(
        matches!(landing.did[..], [Did::Course { was, now }] if was.is_playing && !now.is_playing)
    );
    let before = landing.number;

    // At once, and two things that each move the song.
    let (from, to) = (Ticks(4 * BAR), Ticks(5 * BAR));
    let acts = vec![
        Act::Play { from: Some(from) },
        Act::Loop(Loops::These { from, to }),
    ];
    let play = stage.cue("play", acts, Ask::agent(by("a1"))).unwrap();
    let after = stage.log_since(before).filter_map(|one| one.noted);
    let after: Vec<&Noted> = after.collect();
    let [asked] = after[..] else {
        panic!("{after:?}");
    };
    assert_eq!(
        (asked.number, &asked.cues[..]),
        (play.number, &[play.number][..])
    );
}
