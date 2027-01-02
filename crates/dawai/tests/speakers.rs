//! The song through a sound device: a pretend one, which asks for sound when the test says so.
use common::Pretend;
use dawai::songs::{self, Asked};
use dawai::{FIRST, Moves, OpenSong, Owner, first_song, test_song};
use link::{Dawai, Silent, TryNote};
use serde_json::json;
use song::{By, Id, Kind, Part, Song, Step, Who};
use speakers::{Out, Speakers, State};
use stage::{Act, Ask, Loops, When};
use std::time::{Duration, Instant};
use time::Ticks;

#[path = "../../speakers/tests/common/mod.rs"]
mod common;
#[path = "common/echo.rs"]
mod echo;
#[path = "common/mod.rs"]
mod place;
#[path = "../../link/tests/common/window.rs"]
mod window;

const RATE: u32 = 48_000;
/// The test song has 91 beats a minute.
const TICKS_A_SECOND: i64 = 1_456;
/// The stage says where the next tick is, so it can be this many samples further.
const TICK: i64 = 33;
/// How far the stage is ahead of what the device was given: its longest piece in these tests, 30 ms, a block, what the
/// limiter on the final mix delays, and how much earlier a plan is taken than its moment.
const AHEAD: i64 = 4_800 + 1_440 + 32 + 144 + 288;
const LOUD: Out = Out {
    db: 0.0,
    rises: Duration::ZERO,
    eases: Duration::ZERO,
    muted: false,
};

/// By the real clock, so it only asks for what comes sooner or later on a busy computer too.
#[track_caller]
fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(20), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn speakers(device: &Pretend, out: Out) -> Moves {
    Moves::Speakers(Speakers::open(device.clone(), out).unwrap())
}

/// A test song on a device that has run evenly on silence for half a second.
fn open(out: Out) -> (Pretend, OpenSong) {
    open_asked(out, ask)
}

/// The same with a device that asks in this way.
fn open_asked(out: Out, ask: impl Fn(&Pretend, usize) -> Vec<[f32; 2]>) -> (Pretend, OpenSong) {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let open = OpenSong::new(test_song(1).unwrap(), speakers(&device, out));
    for _ in 0..2 {
        assert!(silent(&ask(&device, 12_000)));
    }
    (device, open)
}

/// In pieces of a tenth of a second. A device that's quiet for a second counts as stopped, and on a busy computer working out
/// a long piece takes longer than that.
fn ask(device: &Pretend, samples: usize) -> Vec<[f32; 2]> {
    ask_in(4_800, device, samples)
}

/// In pieces of a hundredth of a second, as a real device does. For how soon something is heard: that takes longer with
/// longer pieces.
fn ask_often(device: &Pretend, samples: usize) -> Vec<[f32; 2]> {
    ask_in(480, device, samples)
}

fn ask_in(most: usize, device: &Pretend, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    while sound.len() < samples {
        let piece = device.ask((samples - sound.len()).min(most), 2);
        sound.extend(piece.chunks(2).map(|x| [x[0], x[1]]));
    }
    sound
}

fn silent(sound: &[[f32; 2]]) -> bool {
    sound.iter().all(|x| *x == [0.0; 2])
}

/// The whole test song. It takes a while, so it's done before a device is opened: that would count as stopped meanwhile.
fn rendered() -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let open = OpenSong::new(test_song(1).unwrap(), Moves::Nothing);
    let render = open.to_render();
    render.run(|piece| sound.extend_from_slice(piece)).unwrap();
    sound
}

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

/// Its end is far behind its clips, so that it plays on after them.
fn ends_far(open: &mut OpenSong) {
    let end = Step::set(Id::SONG, "end", Ticks::from_quarters(4_000.0));
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(vec![end], Ask::person(by)).unwrap();
}

fn agent() -> By {
    By::new(&Who::new("agent"), 0, 1)
}

/// At once, while it plays or stands still.
fn agent_cues(open: &mut OpenSong, act: Act) {
    let ask = Ask::agent(agent()).at(When::Now);
    open.cue("cue", vec![act], ask).unwrap();
}

/// What an agent reads when it asks for this.
fn agent_reads(open: &mut OpenSong, asked: serde_json::Value) -> String {
    let mut call = tools::Call {
        by: &Who::new("agent"),
        name: "Juniper",
        is_new: false,
        fields: asked.as_object().unwrap(),
        here: &[],
        dawai: open,
    };
    tools::cue(&mut call).unwrap_or_else(|no| panic!("{no}"))
}

/// Through a device the stage runs ahead of what's heard, and has done so by the time the reply is written.
#[test]
fn an_agents_play_names_the_place_it_begins_at_on_a_sound_device() {
    let (_device, mut open) = open(LOUD);
    let said = agent_reads(&mut open, json!({"do": [{"play": true}]}));
    // The space after it: "1|1.125" begins with "1|1." too.
    assert!(said.contains("It plays from 1|1. "), "{said}");
    assert!(open.stage().now().song > Ticks(0), "it didn't run ahead");
}

/// The device has gone to another one, and what plays has noticed.
fn switch(device: &Pretend, open: &mut OpenSong, id: u32, rate: u32) {
    let tried = device.tried();
    device.switch(id, rate);
    until("it opened the other one", || {
        open.wake();
        device.tried() > tried && device.is_playing()
    });
    let is_there = |open: &mut OpenSong| {
        open.wake();
        let now = open.how_are_you().device.and_then(|state| state.device());
        now.is_some_and(|now| (now.id, now.rate) == (id, rate))
    };
    until("it knows which one it is", || is_there(open));
    open.wake();
}

#[test]
fn a_persons_play_is_heard_at_once_and_is_the_song() {
    let song = rendered();
    let (device, mut open) = open(LOUD);
    open.play().unwrap();
    assert!(open.sounding().is_heard);
    let mut heard = vec![];
    while heard.len() < 60_000 {
        heard.extend(ask(&device, 128));
        open.wake();
    }
    assert!(!silent(&song[..2_000]), "it begins with a note");
    assert!(heard[..] == song[..heard.len()]);
}

#[test]
fn a_tempo_an_agent_adds_ahead_is_played_from_its_bar() {
    let (device, mut open) = open(LOUD);
    ends_far(&mut open);
    open.play().unwrap();
    ask(&device, 4_800);
    let add = json!({"steps": [{"add": "tempo", "at": "2|1", "bpm": 182}]});
    for (tool, fields) in [
        (tools::look as fn(&mut tools::Call) -> _, json!({})),
        (tools::edit, add),
    ] {
        let mut call = tools::Call {
            by: &Who::new("agent"),
            name: "Juniper",
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: &mut open,
        };
        tool(&mut call).unwrap_or_else(|no| panic!("{no}"));
    }
    // The stage only hears how far the device has got when it's woken.
    let plays = |open: &mut OpenSong, seconds: usize| {
        let mut heard = false;
        for _ in 0..seconds * 10 {
            heard |= !silent(&ask(&device, 4_800));
            open.wake();
        }
        assert!(heard);
        open.stage().now().song.0
    };
    // At 91 beats a minute bar 2 begins 2.6 seconds in, and from there a second is twice as much of the song.
    let from = plays(&mut open, 3);
    assert!(from > 4 * 960, "{from}");
    let ran = plays(&mut open, 1) - from;
    assert!(ran.abs_diff(2 * TICKS_A_SECOND) < 5 * TICK as u64, "{ran}");
}

/// The bars that were played since this change, as an agent's `look` has them.
fn played_since(open: &OpenSong, number: u64) -> Vec<i64> {
    let now = tools::Dawai::heard_up_to(open);
    open.stage().played_since(number, now).unwrap().bars
}

/// Whoever started it, and also while it's muted: whether anybody listened, nobody knows.
#[test]
fn every_whole_bar_that_plays_counts_as_played_for_an_agent() {
    for out in [LOUD, Out::MUTED] {
        let (device, mut open) = open(out);
        // The test song has four beats in a bar.
        let bar = (f64::from(RATE) * 4.0 * 60.0 / 91.0) as usize;
        let plays = |open: &mut OpenSong, bars: f64| {
            for _ in 0..(bars * 10.0).round() as usize {
                ask(&device, bar / 10);
                open.wake();
            }
        };
        // Or it would stop by itself, two seconds after its two bars.
        let end = Step::set(song::Id::SONG, "end", Ticks::from_quarters(400.0));
        open.edit(vec![end], Ask::person(agent())).unwrap();
        let name = Step::set(song::Id::SONG, "name", "Later");
        let asked = open.edit(vec![name], Ask::person(agent())).unwrap();
        let number = asked.unwrap().number;
        agent_cues(&mut open, Act::Play { from: None });
        plays(&mut open, 0.5);
        assert!(played_since(&open, number).is_empty());
        // Their Play while it plays starts nothing anew.
        link::Dawai::play(&mut open, true, by()).unwrap();
        plays(&mut open, 3.0);
        assert_eq!(played_since(&open, number), [1, 2, 3]);
        // A pause in the middle of bar 4 doesn't break it.
        link::Dawai::pause(&mut open, by()).unwrap();
        ask(&device, RATE as usize);
        link::Dawai::play(&mut open, true, by()).unwrap();
        plays(&mut open, 1.0);
        assert_eq!(played_since(&open, number), [1, 2, 3, 4]);
        link::Dawai::pause(&mut open, by()).unwrap();
        link::Dawai::play(&mut open, true, by()).unwrap();
        plays(&mut open, 2.0);
        assert_eq!(played_since(&open, number), [1, 2, 3, 4, 5, 6]);
    }
}

/// What plays is heard, and dawai only knows who started it, or which agent stopped it. A walk through every order of three of
/// these.
#[test]
fn what_plays_is_heard_and_it_says_who_started_or_stopped_it() {
    let (device, mut open) = open(LOUD);
    open.has_window(true);
    let (mut started, mut stopped) = (None, None);
    for walk in 0..5 * 5 * 5 {
        for what in [walk / 25, walk / 5 % 5, walk % 5] {
            let was_playing = open.sounding().is_playing;
            match what {
                0 => link::Dawai::play(&mut open, true, by()).unwrap(),
                1 => link::Dawai::pause(&mut open, by()).unwrap(),
                2 => agent_cues(&mut open, Act::Play { from: None }),
                3 => agent_cues(&mut open, Act::Stop),
                _ => link::Dawai::jump(&mut open, Ticks(960), by()).unwrap(),
            }
            match what {
                0 | 2 if !was_playing => {
                    started = Some(if what == 0 { "p1" } else { "agent" });
                    stopped = None;
                }
                1 => stopped = None,
                3 if was_playing => stopped = Some("agent"),
                _ => {}
            }
            let now = link::Dawai::playback(&open);
            let is_playing = now.is_playing;
            assert_eq!(
                is_playing,
                matches!(what, 0 | 2) || was_playing && what == 4
            );
            assert_eq!(now.is_heard, is_playing, "{walk}: {what}");
            // What the window's notice goes by.
            let says = now.by.as_ref().map(Who::id);
            assert_eq!(says, started.filter(|_| is_playing), "{walk}: {what}");
            let says = now.stopped_by.as_ref().map(Who::id);
            assert_eq!(says, stopped, "{walk}: {what}");
        }
        ask(&device, 128);
    }
}

/// Until the bar line it's the same sound, sample for sample, and right there it's another. At each rate, and however much the
/// device asks for at once.
#[test]
fn an_agents_stop_and_jump_are_heard_right_on_the_bar_line() {
    let play = |act: Option<Act>, most: usize| {
        let (device, mut open) = open_asked(LOUD, |device, samples| ask_in(most, device, samples));
        link::Dawai::play(&mut open, true, by()).unwrap();
        let mut sound = ask_in(most, &device, 4_800);
        open.wake();
        if let Some(act) = act {
            open.cue("cue", vec![act], Ask::agent(agent()).at(When::Bar))
                .unwrap();
        }
        while sound.len() < 3 * RATE as usize {
            sound.extend(ask_in(most, &device, most));
            open.wake();
        }
        let map = open.stage().time_map();
        let bar = time::BarBeat { bar: 2, beat: 1.0 };
        let bar = map.seconds(map.ticks_at_bar_beat(bar).unwrap());
        (sound, bar.nearest_sample(RATE.into()) as usize, open)
    };
    for most in [128, 1_024] {
        let (left, bar, _) = play(None, most);
        let to = Ticks(5 * 960);
        for act in [Act::Stop, Act::Play { from: Some(to) }] {
            let (heard, _, open) = play(Some(act.clone()), most);
            let first = heard.iter().zip(&left).position(|(a, b)| a != b).unwrap();
            assert!((bar..bar + 100).contains(&first), "{act:?}: {first}, {bar}");
            let playback = link::Dawai::playback(&open);
            if act == Act::Stop {
                assert!(!playback.is_playing);
                assert_eq!(open.stage().now().song, Ticks(3_840));
            } else {
                // Still heard, and as far past the place as the device has got.
                assert!(playback.is_heard);
                let map = open.stage().time_map();
                let gone = map.seconds(playback.at).0 - map.seconds(to).0;
                let should = (heard.len() - bar) as f64 / f64::from(RATE);
                assert!((gone - should).abs() < 0.002, "{gone} {should}");
            }
        }
    }
}

/// The person's Pause takes out what agents have waiting, and an agent's play after it is heard too.
#[test]
fn a_persons_pause_takes_out_what_waits_and_an_agents_play_after_it_is_heard() {
    let (device, mut open) = open(LOUD);
    open.has_window(true);
    let to_the_start = || Act::Play {
        from: Some(Ticks(0)),
    };
    agent_cues(&mut open, to_the_start());
    assert!(!silent(&ask(&device, 5_000)));
    let bar = Ask::agent(agent()).at(When::Bar);
    open.cue("cue", vec![to_the_start()], bar).unwrap();
    agent_cues(&mut open, Act::Stop);
    link::Dawai::pause(&mut open, by()).unwrap();
    ask(&device, RATE as usize * 10); // what still rings
    open.wake();
    assert!(!open.sounding().is_playing && open.has_everything_landed());
    assert!(silent(&ask(&device, 5_000)));
    agent_cues(&mut open, to_the_start());
    assert!(!silent(&ask(&device, 20_000)));
}

/// The window can close without stopping the sound, and nobody has to press anything for what's played after that.
#[test]
fn without_a_window_its_heard_all_the_same() {
    let (device, mut open) = open(LOUD);
    open.has_window(true);
    link::Dawai::play(&mut open, true, by()).unwrap();
    ask(&device, 5_000);
    open.has_window(false);
    assert!(!silent(&ask(&device, 5_000)), "it goes on");
    agent_cues(&mut open, Act::Stop);
    ask(&device, RATE as usize * 10); // what still rings
    agent_cues(&mut open, Act::Play { from: None });
    assert!(!silent(&ask(&device, 20_000)));
}

/// A Play lets the echo ring on, on the device too, whoever's it is.
#[test]
fn a_play_after_a_pause_is_the_same_player() {
    for is_agent in [false, true] {
        play_after_a_pause_is_the_same_player(is_agent);
    }
}

fn play_after_a_pause_is_the_same_player(is_agent: bool) {
    let (device, mut open) = open(LOUD);
    open.play().unwrap();
    ask_often(&device, 20_000); // in the middle of a note
    open.wake();
    open.pause().unwrap();
    // An agent's begins at the play marker, and a person can go on from where it stands.
    let before = match is_agent {
        true => Ticks(0),
        false => open.sounding().at,
    };
    ask_often(&device, 480);
    match is_agent {
        true => agent_cues(&mut open, Act::Play { from: None }),
        false => link::Dawai::play(&mut open, true, by()).unwrap(),
    }
    // Another player would have begun by now, and it would have cut this in 5 ms.
    let rings = ask_often(&device, 960);
    open.wake();
    assert_eq!(open.sounding().at, before);
    assert!(!silent(&rings[480..]));
    for _ in 0..20 {
        ask_often(&device, 480);
        open.wake();
    }
    assert!(open.sounding().is_heard && open.sounding().at > before);
    assert_eq!(open.how_are_you().late.plans, 0);
}

#[test]
fn started_muted_even_a_persons_play_is_silent_and_it_says_so() {
    let (device, mut open) = open(Out::MUTED);
    open.play().unwrap();
    assert!(!open.sounding().is_heard);
    assert!(silent(&ask(&device, 20_000)));
    open.wake();
    assert!(open.stage().now().song > Ticks(0), "it plays all the same");
}

#[test]
fn the_songs_clock_is_what_the_device_was_given() {
    let (device, mut open) = open(LOUD);
    open.play().unwrap();
    let mut given = 0;
    for samples in [1, 100, 128, 5_000, 48_000] {
        ask(&device, samples);
        given += samples as i64;
        open.wake();
        let ahead = open.stage().now().sample - given;
        let more = ahead - AHEAD;
        assert!((0..TICK).contains(&more), "{ahead} ahead at {given}");
    }
    // Where it was paused is where it goes on.
    open.pause().unwrap();
    let paused = open.sounding().at;
    ask(&device, 5_000);
    open.wake();
    assert_eq!(open.sounding().at, paused);
    open.play().unwrap();
    assert_eq!(open.sounding().at, paused);
    open.pause().unwrap();
    assert_eq!(open.sounding().at, paused, "nothing was heard in between");
}

/// However late the thread is, everything lands on its own moment.
#[test]
fn what_is_due_lands_even_if_it_is_looked_at_late() {
    let (device, mut open) = open(LOUD);
    ends_far(&mut open);
    open.play().unwrap();
    let note = open.stage().song().records().of(Kind::Note).next();
    let note = note.unwrap().0;
    for (bar, vel) in [(2, 3), (3, 4)] {
        let ask = Ask::agent(agent()).at(When::AtBar(bar));
        open.edit(vec![Step::set(note, "vel", vel)], ask).unwrap();
    }
    assert!(!open.has_everything_landed());
    ask(&device, 8 * RATE as usize);
    // Whatever is asked of the owner's thread, this comes first.
    open.wake();
    assert!(open.has_everything_landed());
    let ahead = open.stage().now().sample - 8 * i64::from(RATE);
    assert!((AHEAD..AHEAD + TICK).contains(&ahead), "{ahead}");
}

fn loudest(sound: &[[f32; 2]]) -> f32 {
    let all = sound.as_flattened().iter();
    all.fold(0.0, |most, x| x.abs().max(most))
}

/// The made-up device only asks for sound when the test does. If a swamped computer keeps the test from that for a second, dawai
/// takes the device for stopped and opens it again. Such a run shows nothing, so it's left and tried again.
fn steadily(mut run: impl FnMut() -> Option<()>) {
    let told = (0..10).any(|_| run().is_some());
    assert!(told, "this computer is too busy to tell");
}

/// Each of these devices was opened just as often as the test changed it.
fn stayed_open(all: &[(&Pretend, usize)]) -> Option<()> {
    let mut all = all.iter();
    all.all(|(device, opened)| device.tried() == *opened)
        .then_some(())
}

/// A long echo rings, because the person has paused. And how loud it was at the most until then.
fn an_echo_after_a_pause() -> Option<(Pretend, OpenSong, f32)> {
    let (device, mut open) = open(LOUD);
    echo::add(&mut open, 95.0);
    open.play().unwrap();
    let mut before = vec![];
    for _ in 0..25 {
        before.extend(ask(&device, 4_800));
        open.wake();
    }
    open.pause().unwrap();
    ask(&device, 4_800);
    open.wake();
    let rings = loudest(&ask(&device, 24_000));
    stayed_open(&[(&device, 1)])?;
    assert!(rings > 0.001, "nothing rings: {rings}");
    Some((device, open, loudest(&before)))
}

/// A person's hand goes to this and lets go, while the song is stopped.
fn turns_the_level(open: &mut OpenSong, to: f64) {
    let records = open.stage().song().records();
    let level = records.own_node(Id::MAIN, Part::Level).unwrap();
    let step = Step::set(level, "set.level", to);
    let drag = || Ask::person(by()).in_group("drag");
    Dawai::turns(open, vec![step.clone()], drag()).unwrap();
    Dawai::lets_go(open, vec![step], drag()).unwrap();
}

#[test]
fn a_hand_after_a_pause_is_heard_at_once() {
    steadily(|| {
        let (device, mut open, _) = an_echo_after_a_pause()?;
        let before = loudest(&ask_often(&device, 48_000));
        turns_the_level(&mut open, -40.0);
        // The device asks for so much at once, and the slide is over soon after.
        ask_often(&device, 1_440);
        let after = loudest(&ask_often(&device, 48_000));
        stayed_open(&[(&device, 1)])?;
        assert!(after < before / 50.0, "{after}, and {before} before");
        assert!(after > 0.0);
        Some(())
    });
}

/// What's heard in the next second and a half, while the song plays or stands still.
fn goes_on(device: &Pretend, open: &mut OpenSong) -> Vec<[f32; 2]> {
    let mut heard = vec![];
    for _ in 0..150 {
        heard.extend(ask_often(device, 480));
        open.wake();
    }
    heard
}

/// For as long as only the echo rings.
#[track_caller]
fn is_no_louder(heard: &[[f32; 2]], before: f32) {
    let most = loudest(heard);
    assert!(most <= before * 1.01, "{most}, and it was {before}");
}

/// The echo and the song add up, so together they can be louder than before the pause. But at no moment is there more than what
/// rings without a Play, and the song as it begins there with nothing ringing.
#[track_caller]
fn is_only_the_two(heard: &[[f32; 2]], rings: &[[f32; 2]], song: &[[f32; 2]]) {
    let each = |sound: &[[f32; 2]]| sound.chunks(4_800).map(loudest).collect::<Vec<_>>();
    let [heard, rings, song] = [heard, rings, song].map(each);
    for i in 0..heard.len() {
        // It begins a moment later than the new one, so what's next to it counts too.
        let near = |all: &[f32]| {
            let near = &all[i.saturating_sub(1)..(i + 2).min(all.len())];
            near.iter().fold(0.0, |most: f32, x| most.max(*x))
        };
        let (is, most) = (heard[i], near(&rings) + near(&song));
        assert!(is <= 1.01 * most, "{i}: {is}, and the two are {most}");
    }
}

/// The same to the sample: take away what rings without a Play, and what's left is the song as it begins there. Both are lined
/// up by their first sound.
#[track_caller]
fn is_their_sum(heard: &[[f32; 2]], rings: &[[f32; 2]], song: &[[f32; 2]]) {
    let over: Vec<f32> = heard.iter().zip(rings).map(|(a, b)| a[0] - b[0]).collect();
    let begins = over.iter().position(|x| x.abs() > 0.001);
    let begins = begins.expect("Play is heard");
    let first = song.iter().position(|x| x[0].abs() > 0.001);
    let first = first.expect("the song is heard");
    let pairs = over[begins..].iter().zip(&song[first..]);
    let apart = pairs.fold(0.0, |most: f32, (a, b)| most.max((a - b[0]).abs()));
    assert!(apart < 0.02, "{apart}, of {}", loudest(song));
}

/// The song with its echo as it begins there, on a device that has run on silence.
fn begun_at(at: Ticks) -> Option<Vec<[f32; 2]>> {
    let (device, mut open) = open(LOUD);
    echo::add(&mut open, 95.0);
    open.jump(at).unwrap();
    open.play().unwrap();
    let song = goes_on(&device, &mut open);
    stayed_open(&[(&device, 1)])?;
    Some(song)
}

/// From here on Play goes on with the player that's there. While the device is still starting it makes another one.
fn until_it_plays(open: &mut OpenSong) {
    until("it says that it plays", || {
        open.wake();
        matches!(open.how_are_you().device, Some(State::Playing(_)))
    });
}

type Rings = (Pretend, OpenSong, f32);

fn an_echo_on_another_device() -> Option<()> {
    // One where somebody presses Play, and one where nobody does.
    let mut both = vec![];
    for _ in 0..2 {
        let (device, mut open, before) = an_echo_after_a_pause()?;
        switch(&device, &mut open, 2, RATE);
        let rings = goes_on(&device, &mut open);
        until_it_plays(&mut open);
        // In the middle of one of its repeats.
        let sounds = (0..100).any(|_| loudest(&ask_often(&device, 480)) > 0.01);
        stayed_open(&[(&device, 2)])?;
        is_no_louder(&rings, before);
        assert!(loudest(&rings[48_000..]) > 0.001, "the echo is gone");
        assert!(sounds, "it's too quiet to tell");
        both.push((device, open, before));
    }
    let both: [Rings; 2] = both.try_into().ok()?;
    let [(device, mut open, before), (other, mut rings, _)] = both;
    let at = open.sounding().at;
    open.play().unwrap();
    // Another player would have begun by now, and it would have cut the echo in 5 ms.
    let next = ask_often(&device, 960);
    open.wake();
    let stands = open.sounding().at;
    ask_often(&other, 960);
    let [heard, alone] = [(&device, &mut open), (&other, &mut rings)].map(|(d, o)| goes_on(d, o));
    let song = begun_at(at)?;
    stayed_open(&[(&device, 2), (&other, 2)])?;
    assert_eq!(stands, at);
    assert!(loudest(&next[480..]) > 0.001, "Play cut the echo");
    is_no_louder(&next, before);
    is_only_the_two(&heard, &alone, &song);
    is_their_sum(&heard, &alone, &song);
    assert!(open.sounding().is_heard && open.sounding().at > at);
    Some(())
}

/// Headphones are plugged in, say, while an echo rings after a pause.
#[test]
fn an_echo_goes_on_on_another_device_and_so_does_the_player() {
    steadily(an_echo_on_another_device);
}

fn an_echo_at_another_rate() -> Option<()> {
    let (device, mut open, _) = an_echo_after_a_pause()?;
    let at = open.sounding().at;
    switch(&device, &mut open, 2, 44_100);
    let quiet = goes_on(&device, &mut open);
    let stands = open.sounding().at;
    open.play().unwrap();
    let heard = goes_on(&device, &mut open);

    // The same song, which never played before, started there on such a device.
    let other = Pretend::with(2, 44_100);
    other.world().settles = true;
    let mut new = OpenSong::new(test_song(1).unwrap(), speakers(&other, LOUD));
    echo::add(&mut new, 95.0);
    let waits = ask(&other, 24_000);
    new.jump(at).unwrap();
    new.play().unwrap();
    let should = goes_on(&other, &mut new);
    stayed_open(&[(&device, 2), (&other, 1)])?;
    assert!(silent(&quiet) && silent(&waits));
    assert_eq!(stands, at);
    // The one before waited here in silence, so the device still fades in what comes: 5 ms, which are softer and never louder.
    let fades = 44_100 / 200 + 1;
    let softer = |(is, new): (&[f32; 2], &[f32; 2])| is[0].abs() <= new[0].abs();
    assert!(heard[..fades].iter().zip(&should).all(softer));
    let first = (fades..heard.len()).find(|&i| heard[i] != should[i]);
    assert_eq!(first, None, "it isn't what a new one plays");
    assert_eq!(open.sounding().at, new.sounding().at);
    assert!(!silent(&heard[..4_800]), "it begins at once");
    Some(())
}

#[test]
fn an_echo_is_over_at_another_rate_and_play_begins_whole() {
    steadily(an_echo_at_another_rate);
}

/// The device goes away while an echo rings after a pause, and then there's one again. It hasn't run evenly yet.
fn an_echo_without_a_device_for_a_while() -> Option<Rings> {
    let (device, mut open, before) = an_echo_after_a_pause()?;
    let at = open.sounding().at;
    device.world().device = None;
    until("it says so", || {
        open.wake();
        open.how_are_you().device == Some(State::NoDevice)
    });
    let why = open.play().unwrap_err();
    assert!(why.contains("no sound device"), "{why}");
    assert!(!open.sounding().is_playing);
    switch(&device, &mut open, 3, RATE);
    assert_eq!(open.sounding().at, at, "nobody has pressed Play since");
    Some((device, open, before))
}

fn play_once_there_is_a_device_again() -> Option<()> {
    // One where somebody presses Play once there's a device again, and one where nobody does.
    let mut both = vec![];
    for _ in 0..2 {
        let (device, mut open, before) = an_echo_without_a_device_for_a_while()?;
        let rings = goes_on(&device, &mut open);
        until_it_plays(&mut open);
        stayed_open(&[(&device, 2)])?;
        is_no_louder(&rings, before);
        both.push((device, open, before));
    }
    let both: [Rings; 2] = both.try_into().ok()?;
    let [(device, mut open, _), (other, mut rings, _)] = both;
    let at = open.sounding().at;
    open.play().unwrap();
    let [heard, alone] = [(&device, &mut open), (&other, &mut rings)].map(|(d, o)| goes_on(d, o));
    let song = begun_at(at)?;
    stayed_open(&[(&device, 2), (&other, 2)])?;
    is_only_the_two(&heard, &alone, &song);
    is_their_sum(&heard, &alone, &song);
    assert!(open.sounding().is_heard && open.sounding().at > at);
    Some(())
}

#[test]
fn without_a_device_play_is_refused_after_a_pause_until_there_is_one_again() {
    steadily(play_once_there_is_a_device_again);
}

fn play_while_the_device_is_still_starting() -> Option<()> {
    let (device, mut open, _) = an_echo_without_a_device_for_a_while()?;
    let at = open.sounding().at;
    let quiet = ask(&device, 4_800);
    open.wake();
    let state = open.how_are_you().device;
    open.play().unwrap();
    let waits = ask(&device, 7_200);
    let heard = goes_on(&device, &mut open);
    let song = begun_at(at)?;
    stayed_open(&[(&device, 2)])?;
    assert!(silent(&quiet) && silent(&waits));
    assert!(matches!(state, Some(State::Starting(_))), "{state:?}");
    assert!(!silent(&heard[..4_800]), "it begins at once");
    let nothing = vec![[0.0; 2]; heard.len()];
    is_only_the_two(&heard, &nothing, &song);
    assert!(open.sounding().is_heard && open.sounding().at > at);
    Some(())
}

/// Until a device has run evenly for a quarter of a second, Play makes another player. So the echo is over, and the song waits
/// and then begins whole.
#[test]
fn play_on_a_device_that_is_still_starting_begins_without_the_echo() {
    steadily(play_while_the_device_is_still_starting);
}

#[test]
fn at_another_rate_it_goes_on_from_the_same_place_at_the_same_speed() {
    let (device, mut open) = open(LOUD);
    open.play().unwrap();
    ask(&device, 48_000);
    open.wake();
    for (id, rate) in [(1, 44_100), (2, 96_000), (2, 48_000)] {
        let before = open.sounding().at;
        let clock = open.stage().now().sample;
        switch(&device, &mut open, id, rate);
        assert_eq!(open.sounding().at, before, "it waits, at {rate}");
        ask(&device, rate as usize / 4); // until it runs evenly
        assert!(!silent(&ask(&device, rate as usize)));
        open.wake();
        let went = open.sounding().at.0 - before.0;
        assert!((went - TICKS_A_SECOND).abs() <= 1, "{went} ticks at {rate}");
        // It was ahead of what was heard, and that's added again with each player.
        let went = open.stage().now().sample - clock;
        assert!(went >= 48_000, "{went} samples at {rate}");
        let ahead = open.stage().now().song.0 - open.sounding().at.0;
        assert!((40..400).contains(&ahead), "{ahead} ticks ahead at {rate}");
        assert!(open.sounding().is_heard);
    }
}

#[test]
fn without_a_device_it_refuses_to_start_but_a_song_that_plays_waits_for_one() {
    let device = Pretend::default();
    device.world().settles = true;
    let mut open = OpenSong::new(test_song(1).unwrap(), speakers(&device, LOUD));
    let why = open.play().unwrap_err();
    assert!(why.contains("no sound device"), "{why}");
    assert!(!open.sounding().is_playing);

    switch(&device, &mut open, 1, RATE);
    open.play().unwrap();
    ask(&device, 12_000);
    assert!(!silent(&ask(&device, 10_000)));
    device.world().device = None;
    until("it says so", || {
        open.how_are_you().device == Some(State::NoDevice)
    });
    open.wake();
    let clock = open.stage().now().sample;
    // It can still be moved about.
    open.jump(Ticks(960)).unwrap();
    open.wake();
    assert_eq!(open.sounding().at, Ticks(960));
    assert!(open.sounding().is_playing);
    switch(&device, &mut open, 2, 44_100);
    ask(&device, 11_025);
    assert!(!silent(&ask(&device, 10_000)));
    open.wake();
    assert!(open.stage().now().sample > clock);
}

#[test]
fn a_rate_the_engine_cant_play_keeps_the_song_waiting() {
    let (device, mut open) = open(LOUD);
    open.play().unwrap();
    ask(&device, 5_000);
    switch(&device, &mut open, 1, 768_000);
    let at = open.sounding().at;
    assert!(silent(&ask(&device, 400_000)));
    open.wake();
    assert_eq!(open.sounding().at, at);
    switch(&device, &mut open, 1, RATE);
    ask(&device, 12_000);
    assert!(!silent(&ask(&device, 5_000)));
}

#[test]
fn how_it_goes_can_be_read_while_it_plays() {
    let (device, mut open) = open(LOUD);
    open.play().unwrap();
    device.skip(128.0); // before anything was heard
    ask(&device, 128);
    device.skip(128.0);
    ask(&device, 128);
    let health = open.how_are_you();
    assert_eq!(health.dropouts, Some(1));
    assert_eq!(health.overloads, None, "this device doesn't tell");
    assert!(health.longest_wait.is_some_and(|part| part > 0.0));
    assert_eq!(health.memory_reserved, Some(0));
    let sound = health.sound.unwrap();
    assert_eq!((sound.level, sound.is_muted), (0.0, false));
    assert!(sound.song.is_some_and(|db| db < 0.0));
    assert!(sound.given.is_some_and(|db| db < 0.0));
    assert_eq!(sound.given, sound.would_be, "it isn't muted");
    assert!(sound.after_play[0].is_some());
    assert_eq!(sound.after_play[1..], [None; 19]);
    assert!(matches!(
        health.device,
        Some(State::Playing(_) | State::Starting(_))
    ));
}

/// Only the song's thread makes a player for another rate, and every request wakes it. So here nobody asks for anything, and
/// still the song goes on.
#[test]
fn the_songs_thread_wakes_by_itself_while_it_plays() {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let moves = speakers(&device, LOUD);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), || {
        OpenSong::new(test_song(1).unwrap(), moves)
    })
    .unwrap();
    ask(&device, 24_000);
    owner.ask(OpenSong::play).unwrap().unwrap();
    assert!(!silent(&ask(&device, 5_000)));
    device.switch(1, 44_100);
    until("the song goes on at the new rate", || {
        let is_new = device.world().tried.last().map(|device| device.rate) == Some(44_100);
        is_new && device.is_playing() && !silent(&ask(&device, 4_410))
    });
}

/// How much silence the device is given before it's closed. It's only looked at now and then, so that can be more than it was
/// left open for, and never less.
fn until_its_closed(device: &Pretend) -> usize {
    let (began, mut silence) = (Instant::now(), 0);
    while let Some(sound) = device.ask_if_open(4_800, 2) {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "it's never closed"
        );
        silence += sound.len() / 2;
    }
    silence
}

/// The device would otherwise be kept awake for as long as dawai is open.
#[test]
fn a_minute_after_the_last_sound_the_device_is_closed() {
    let (device, mut open) = open(LOUD);
    // Half a second has gone by already.
    let silence = until_its_closed(&device);
    assert!(silence > 59 * RATE as usize, "after {silence} samples");
    until("it says so", || {
        matches!(open.how_are_you().device, Some(State::Resting(_)))
    });
}

/// With two seconds here, because a minute of a song takes a while to work out.
#[test]
fn some_time_after_a_pause_the_device_is_closed_and_play_opens_it_again() {
    let song = rendered();
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let two = Some(Duration::from_secs(2));
    let moves = Speakers::open_until(device.clone(), LOUD, two).unwrap();
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Speakers(moves));
    open.play().unwrap();
    ask(&device, 17_000);
    open.pause().unwrap();
    let silence = until_its_closed(&device);
    assert!(silence >= 2 * RATE as usize, "after {silence} samples");
    open.jump(Ticks(0)).unwrap();
    open.play().unwrap();
    until("it's open again", || device.is_playing());
    assert!(silent(&ask(&device, 12_000)), "until it runs evenly");
    assert!(ask(&device, 5_000)[..] == song[..5_000]);
}

/// dawai with a window, on a device that's closed this long after the last sound.
fn with_a_window(rests: Duration) -> (Pretend, Owner, window::Window) {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let speakers = Speakers::open_until(device.clone(), LOUD, Some(rests)).unwrap();
    let make = || OpenSong::new(test_song(1).unwrap(), Moves::Speakers(speakers));
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    let (window, _) = window_to(&owner);
    (device, owner, window)
}

/// Asks, and waits until it's done.
fn does(window: &mut window::Window, what: serde_json::Value) {
    let ask = window.asks(what);
    let answer = window.until(ask).pop().unwrap();
    assert_ne!(answer["is"], "refused", "{answer}");
}

/// The person is at the window. That gets no answer, so something that does comes after it.
fn is_here(window: &mut window::Window) {
    window.say(&json!({"is": "here"}));
    does(window, json!({"is": "find", "for": "filter"}));
}

#[test]
fn a_person_at_the_window_opens_a_resting_device_on_silence_and_play_is_instant() {
    let song = rendered();
    steadily(|| {
        let (device, owner, mut window) = with_a_window(Duration::from_secs(2));
        until_its_closed(&device);
        // Nothing else that's asked opens it, also not an agent that works on the song.
        does(&mut window, json!({"is": "find", "for": "filter"}));
        owner.ask(|open| open.jump(Ticks(0))).unwrap().unwrap();
        assert_eq!(device.tried(), 1);
        is_here(&mut window);
        until("it's open", || device.is_playing());
        let silence = ask(&device, 24_000);
        stayed_open(&[(&device, 2)])?;
        assert!(silence.as_flattened().iter().all(|x| x.to_bits() == 0));

        // A Play from anywhere begins whole, and one from the window after that too.
        owner.ask(OpenSong::play).unwrap().unwrap();
        let theirs = ask(&device, 20_000);
        does(&mut window, json!({"is": "pause"}));
        owner.ask(OpenSong::drops_its_player).unwrap();
        does(&mut window, json!({"is": "jump", "at": 0}));
        ask(&device, 480);
        does(&mut window, json!({"is": "play"}));
        let heard = ask(&device, 5_000);
        stayed_open(&[(&device, 2)])?;
        assert!(theirs[..5_000] == song[..5_000]);
        assert!(heard[..] == song[..5_000], "the very next samples");
        Some(())
    });
}

#[test]
fn a_window_that_nobody_is_at_doesnt_keep_the_device_open() {
    let (device, owner, mut window) = with_a_window(Duration::from_secs(1));
    until_its_closed(&device);
    is_here(&mut window);
    until("it's open", || device.is_playing());
    let silence = until_its_closed(&device);
    assert!(silence >= RATE as usize, "after {silence} samples");
    let closed = |open: &mut OpenSong| open.how_are_you().device;
    until("it says so", || {
        matches!(owner.ask(closed).unwrap(), Some(State::Resting(_)))
    });
    let tried = device.tried();
    does(&mut window, json!({"is": "find", "for": "filter"}));
    assert_eq!((device.tried(), device.is_playing()), (tried, false));
}

/// Such as a song with a long rest in it. That it's played keeps the device open, and somebody at the window doesn't end that.
#[test]
fn a_person_at_the_window_changes_nothing_while_the_song_plays() {
    steadily(|| {
        let (device, owner, mut window) = with_a_window(Duration::from_secs(1));
        let after_its_clips = Ticks::from_quarters(400.0);
        owner
            .ask(move |open| {
                ends_far(open);
                open.jump(after_its_clips)
            })
            .unwrap()
            .unwrap();
        does(&mut window, json!({"is": "play", "going_on": true}));
        ask(&device, 24_000);
        is_here(&mut window);
        for _ in 0..30 {
            // Long enough for a look at the device, which comes ten times a second.
            let Some(sound) = device.ask_if_open(4_800, 2) else {
                panic!("it was closed while the song plays");
            };
            assert!(sound.iter().all(|x| *x == 0.0), "it's a rest");
            std::thread::sleep(Duration::from_millis(8));
        }
        stayed_open(&[(&device, 1)])
    });
}

/// Bluetooth headphones can take seconds, and the Mac can say no.
#[test]
fn a_device_that_is_slow_or_gone_or_refuses_doesnt_hold_up_the_window() {
    let song = rendered();
    let (device, _owner, mut window) = with_a_window(Duration::from_secs(1));
    until_its_closed(&device);
    let (opens, hangs) = std::sync::mpsc::channel();
    device.world().hangs = Some(hangs);
    is_here(&mut window);
    until("it's being opened", || device.tried() == 2);
    // Everything is answered meanwhile, and a Play is taken.
    is_here(&mut window);
    does(&mut window, json!({"is": "play"}));
    assert!(!device.is_playing());
    drop(opens);
    until("it's open", || device.is_playing());
    assert!(silent(&ask(&device, 12_000)), "until it runs evenly");
    assert!(ask(&device, 5_000)[..] == song[..5_000]);

    let (device, _owner, mut window) = with_a_window(Duration::from_secs(1));
    until_its_closed(&device);
    device.world().refuses = Some("It's in use");
    is_here(&mut window);
    until("it has refused", || device.tried() == 2);
    is_here(&mut window);
    device.world().device = None;
    is_here(&mut window);
    assert!(!device.is_playing());
}

#[test]
fn whoever_starts_it_is_told_if_nothing_can_be_heard() {
    let device = Pretend::with(1, RATE);
    assert_eq!(speakers(&device, LOUD).silent_because(), None);
    let muted = speakers(&device, Out::MUTED).silent_because().unwrap();
    assert!(muted.contains("--muted"), "{muted}");
    device.world().refuses = Some("It's in use");
    let refused = speakers(&device, LOUD).silent_because().unwrap();
    assert!(refused.starts_with("It's in use. "), "{refused}");
    let none = speakers(&Pretend::default(), LOUD)
        .silent_because()
        .unwrap();
    assert!(none.contains("no speakers"), "{none}");
    assert_eq!(Moves::Steps.silent_because(), None);
}

/// An agent's `cue` waits for that first: see `opening.rs` in `tools`.
#[test]
fn only_a_device_that_cant_play_sends_the_person_to_the_macs_sound() {
    let plays = |open: &mut OpenSong| {
        let went = open.cue("play", vec![Act::Play { from: None }], Ask::agent(agent()));
        went.map(|_| ()).map_err(|no| no.to_string())
    };
    let device = Pretend::with(1, RATE);
    let (opens, hangs) = std::sync::mpsc::channel();
    device.world().hangs = Some(hangs);
    let slow = Speakers::open_within(device.clone(), LOUD, None, Duration::ZERO).unwrap();
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Speakers(slow));
    let wait = tools::Dawai::still_opens(&open).expect("it's still being opened");
    assert!(wait());
    assert_eq!(
        plays(&mut open).unwrap_err(),
        "It can't play yet: the sound device is still being opened. Try again in a moment."
    );
    assert!(!open.stage().is_playing());
    drop(opens);
    until("it's open", || !wait());
    assert!(tools::Dawai::still_opens(&open).is_none());
    assert_eq!(plays(&mut open), Ok(()));
    assert!(open.stage().is_playing());
    // Closing it would wait half a second for a device that nobody asks any more.
    std::mem::forget(open);

    let refuses = Pretend::with(1, RATE);
    refuses.world().refuses = Some("It's in use");
    for device in [refuses, Pretend::default()] {
        let (song, clip) = with_a_clip_to_launch();
        let mut open = OpenSong::new(song, speakers(&device, LOUD));
        let launch = open.performs("launch", vec![Act::Launch { clip }], None, by());
        let no = launch.unwrap_err().to_string();
        assert!(no.contains("Look at the Mac's sound"), "{no}");
        let no = plays(&mut open).unwrap_err();
        assert!(
            no.contains("Ask the person to look at the Mac's sound"),
            "{no}"
        );
    }
}

/// dawai with a window, a clip to launch, and a device that opens once the sender is dropped.
struct OpensSlowly {
    device: Pretend,
    opens: std::sync::mpsc::Sender<()>,
    owner: Owner,
    window: window::Window,
    clip: Id,
}

fn opens_slowly(waits: Duration) -> OpensSlowly {
    let (song, clip) = with_a_clip_to_launch();
    let device = Pretend::with(1, RATE);
    let (opens, hangs) = std::sync::mpsc::channel();
    device.world().hangs = Some(hangs);
    let slow = Speakers::open_within(device.clone(), LOUD, None, Duration::ZERO).unwrap();
    let make = move || OpenSong::new(song, Moves::Speakers(slow));
    let windows = dawai::windows("run".into(), &dawai::You::nobody());
    let windows = windows.waits_for_the_device(waits);
    let owner = Owner::start(windows, make).unwrap();
    let (window, _) = window_to(&owner);
    OpensSlowly {
        device,
        opens,
        owner,
        window,
        clip,
    }
}

/// Longer than any test takes, so only the device ends the wait.
const WAITS: Duration = Duration::from_secs(600);

/// The answer to this among what a window heard, if it has come.
fn answer_to(ask: u64, heard: &[serde_json::Value]) -> Option<&serde_json::Value> {
    heard.iter().find(|one| one["ask"] == ask)
}

#[test]
fn a_persons_play_and_launch_wait_for_a_device_thats_still_being_opened() {
    for is_launch in [false, true] {
        let mut it = opens_slowly(WAITS);
        let asked = it.window.asks(match is_launch {
            true => json!({"is": "launch", "clip": it.clip.to_string()}),
            false => json!({"is": "play"}),
        });
        // The song's thread does what others ask meanwhile.
        let other = it.window.asks(json!({"is": "find", "for": "filter"}));
        let heard = it.window.until(other);
        assert_eq!(answer_to(asked, &heard), None, "it waits");
        let is_playing = |open: &mut OpenSong| open.stage().is_playing();
        assert_eq!(it.owner.ask(is_playing), Ok(false));

        drop(it.opens);
        let answer = it.window.until(asked).pop().unwrap();
        assert_ne!(answer["is"], "refused", "{answer}");
        let now = it.owner.ask(|open| open.sounding()).unwrap();
        assert!(now.is_playing && now.is_heard, "{now:?}");
        assert_eq!(now.clips.contains(&it.clip), is_launch);
        assert!(!silent(&ask(&it.device, 20_000)));
    }
}

/// Each asked while it waits, then the device opens. `plays`: whether there's music then.
#[test]
fn what_a_person_asks_for_last_counts_while_the_device_is_opened() {
    let play = |_| json!({"is": "play"});
    let pause = |_| json!({"is": "pause"});
    let launch = |clip: Id| json!({"is": "launch", "clip": clip.to_string()});
    let stop = |_| json!({"is": "stop", "all": true});
    let jump = |_| json!({"is": "jump", "at": 4});
    let all: [(&[&dyn Fn(Id) -> serde_json::Value], bool); 5] = [
        (&[&play, &pause], false),
        (&[&launch, &pause], false),
        (&[&launch, &stop], false),
        (&[&play, &pause, &play], true),
        (&[&play, &jump], true),
    ];
    for (asks, plays) in all {
        let mut it = opens_slowly(WAITS);
        let asks: Vec<_> = asks.iter().map(|one| one(it.clip)).collect();
        let has_jumped = asks.iter().any(|one| one["is"] == "jump");
        let last = asks.len() as u64;
        for one in asks.clone() {
            it.window.asks(one);
        }
        let other = it.window.asks(json!({"is": "find", "for": "filter"}));
        let mut heard = it.window.until(other);
        drop(it.opens);
        until("it's open", || {
            let opens = |open: &mut OpenSong| tools::Dawai::still_opens(open).is_some();
            !it.owner.ask(opens).unwrap()
        });
        // What waited has begun before this is answered.
        let other = it.window.asks(json!({"is": "find", "for": "filter"}));
        heard.extend(it.window.until(other));
        for ask in 1..=last {
            let answer = answer_to(ask, &heard).expect("each is answered");
            assert_ne!(answer["is"], "refused", "{asks:?}: {answer}");
        }
        let now = it.owner.ask(|open| open.sounding()).unwrap();
        assert_eq!(now.is_playing, plays, "{asks:?}");
        if has_jumped {
            assert!(now.at >= Ticks::from_quarters(4.0), "{now:?}");
        }
    }
}

#[test]
fn a_device_that_takes_too_long_only_has_the_person_try_again() {
    let mut it = opens_slowly(Duration::ZERO);
    for what in [
        json!({"is": "play"}),
        json!({"is": "launch", "clip": it.clip.to_string()}),
    ] {
        let asked = it.window.asks(what);
        let answer = it.window.until(asked).pop().unwrap();
        assert_eq!(answer["is"], "refused", "{answer}");
        let says = answer.to_string();
        assert!(says.contains("still being opened"), "{says}");
        assert!(says.contains("Try again in a moment"), "{says}");
        assert!(!says.contains("Mac's sound"), "{says}");
    }
    // Nothing of it is left for when it opens.
    drop(it.opens);
    until("it's open", || {
        let opens = |open: &mut OpenSong| tools::Dawai::still_opens(open).is_some();
        !it.owner.ask(opens).unwrap()
    });
    does(&mut it.window, json!({"is": "find", "for": "filter"}));
    let now = it.owner.ask(|open| open.sounding()).unwrap();
    assert!(!now.is_playing && now.clips.is_empty(), "{now:?}");
}

/// Nothing looks at the song any more, but what plays goes on until dawai stops.
#[test]
fn the_music_goes_on_after_a_fault_on_the_songs_thread() {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let moves = speakers(&device, LOUD);
    let make = || OpenSong::new(test_song(1).unwrap(), moves);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    owner.ask(OpenSong::play).unwrap().unwrap();
    ask(&device, 12_000);
    assert!(
        owner
            .ask(|_| -> () { panic!("a fault, for a test") })
            .is_err()
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(!silent(&ask(&device, 5_000)));
}

/// A window that's connected to it, and the port it came in by.
fn window_to(owner: &Owner) -> (window::Window, u16) {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (secret, pages) = ("secret".to_string(), vec![]);
    let hears = owner.clone();
    let door = link::Door { secret, pages };
    link::open(listener, door, move |heard| hears.window(heard)).unwrap();
    let mut window = window::Window::at(port, None).unwrap();
    window.greet("secret", None);
    (window, port)
}

/// Keeps the song's thread busy until what it gives is dropped.
fn hangs(owner: &Owner) -> std::sync::mpsc::Sender<()> {
    let (go_on, waits) = std::sync::mpsc::channel::<()>();
    let (busy, begun) = std::sync::mpsc::channel();
    let its = owner.clone();
    std::thread::spawn(move || {
        its.ask(move |_| {
            busy.send(()).unwrap();
            let _ = waits.recv();
        })
    });
    begun.recv().unwrap();
    go_on
}

/// The new device has another rate, so there's another player by then, and that's the one that's let go.
#[test]
fn it_is_let_go_after_the_device_has_changed_and_plays_on_the_new_one() {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let moves = speakers(&device, LOUD);
    let make = || OpenSong::new(test_song(1).unwrap(), moves);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    let (mut window, _) = window_to(&owner);
    ask(&device, 24_000);
    owner.ask(OpenSong::play).unwrap().unwrap();
    assert!(!silent(&ask(&device, 5_000)));
    device.switch(2, 44_100);
    let is_new = || device.world().tried.last().map(|device| device.id) == Some(2);
    until("the song goes on there", || {
        is_new() && device.is_playing() && !silent(&ask(&device, 4_410))
    });
    does(&mut window, json!({"is": "pause"}));
    owner.ask(OpenSong::drops_its_player).unwrap();
    ask(&device, 441); // 10 ms, and it fades in 5
    assert!(silent(&ask(&device, 22_050)));
    let again = |open: &mut OpenSong| open.jump(Ticks(0)).and_then(|()| open.play());
    owner.ask(again).unwrap().unwrap();
    assert!(!silent(&ask(&device, 5_000)));
    assert_eq!(owner.stop(), Ok(()));
}

/// Stopping waits much longer than that for a song that's kept, but nobody has to hear it. What was done is still saved.
#[test]
fn quitting_is_quiet_after_a_second_while_the_songs_thread_hangs() {
    let place = place::Place::new();
    let own = dawai::folder::open(&place.at("data")).unwrap();
    let asked = Asked::First(place.at("songs"));
    let opened = songs::open(&asked, &own).unwrap().opened;
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let moves = speakers(&device, LOUD);
    let make = || OpenSong::opened(opened, moves, dawai::You::nobody());
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    ask(&device, 24_000);
    owner.ask(OpenSong::play).unwrap().unwrap();
    assert!(!silent(&ask(&device, 24_000)));
    let name = Step::set(song::Id::SONG, "name", "Late");
    let edit = move |open: &mut OpenSong| open.edit(vec![name], Ask::person(agent())).is_ok();
    assert_eq!(owner.ask(edit), Ok(true));

    let go_on = hangs(&owner);
    let (stops, began) = (owner.clone(), Instant::now());
    let stopping = std::thread::spawn(move || stops.stop());
    // The drums are never silent for as long as this.
    let mut silence = 0;
    while silence < RATE as usize {
        assert!(began.elapsed() < Duration::from_secs(10), "it goes on");
        silence = match silent(&ask_often(&device, 480)) {
            true => silence + 480,
            false => 0,
        };
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!stopping.is_finished(), "it still waits to save");
    drop(go_on);
    assert_eq!(stopping.join().unwrap(), Ok(()));
    let asked = Asked::Last(place.at("songs"));
    let song = songs::open(&asked, &own).unwrap().opened.song;
    assert_eq!(song.records().name(song::Id::SONG), Some("Late"));
}

/// Nothing can be turned down any more then, so this is the one time that a pause also ends what rings.
#[test]
fn after_a_fault_a_pause_cuts_the_music_in_5_ms() {
    let song = rendered();
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let moves = speakers(&device, LOUD);
    let make = || OpenSong::new(test_song(1).unwrap(), moves);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    let (mut window, port) = window_to(&owner);
    ask(&device, 24_000);
    owner.ask(OpenSong::play).unwrap().unwrap();
    let mut heard = ask(&device, 5_000);
    let fault = owner.ask(|_| -> () { panic!("a fault, for a test") });
    assert!(fault.is_err());

    // The device goes on asking until it's closed.
    window.asks(json!({"is": "pause"}));
    let began = Instant::now();
    while let Some(piece) = device.ask_if_open(48, 2) {
        assert!(began.elapsed() < Duration::from_secs(20), "it goes on");
        heard.extend(piece.chunks(2).map(|x| [x[0], x[1]]));
        std::thread::sleep(Duration::from_millis(1));
    }
    let cut = heard.iter().zip(&song).position(|(now, was)| now != was);
    let cut = cut.expect("it's cut before the song ends");
    assert!(cut >= 5_000, "it played on until then");
    let fades = RATE as usize / 200 + 1;
    assert!(silent(&heard[cut + fades..]), "quiet within 5 ms");
    for (now, was) in heard[cut..].iter().zip(&song[cut..]) {
        let louder = (0..2).any(|side| now[side].abs() > was[side].abs());
        assert!(!louder, "{now:?} where the song has {was:?}");
    }
    let mut later = window::Window::at(port, None).unwrap();
    later.say(&json!({"is": "hello", "version": 1, "secret": "secret"}));
    later.hears("hello");
    assert_eq!(later.hears("fault")["quiet"], true);
    assert_eq!(owner.stop(), Ok(()));
}

/// The windows count down to the next bars, so there's news at each bar line that's heard, and nothing else is new. Two bars go
/// round here.
#[test]
fn every_bar_line_is_news_for_the_windows() {
    let (device, mut open) = open(LOUD);
    let bar = 4 * 960;
    let (from, to) = (Ticks(0), Ticks(2 * bar));
    let loops = vec![Act::Loop(Loops::These { from, to })];
    open.cue("loop", loops, Ask::person(agent())).unwrap();
    open.play().unwrap();
    for _ in 0..5 {
        ask(&device, 4_800);
        open.wake();
    }
    let mut news = vec![];
    // Four and a half bars.
    for _ in 0..9 * bar * i64::from(RATE) / 2 / TICKS_A_SECOND / 4_800 {
        ask(&device, 4_800);
        if open.wake() {
            news.push(open.sounding().at.0);
        }
    }
    // In the first piece after each line.
    let since: Vec<i64> = news.iter().map(|at| at % bar).collect();
    let first = 4_800 * TICKS_A_SECOND / i64::from(RATE) + 1;
    assert!(
        news.len() == 4 && since.iter().all(|at| *at <= first),
        "{news:?}"
    );
}

#[test]
fn edits_are_heard_on_the_device_while_it_plays() {
    let (device, mut open) = open_asked(LOUD, ask_often);
    open.play().unwrap();
    let louder = |sound: &[[f32; 2]]| sound.iter().fold(0.0, |most: f32, x| most.max(x[0].abs()));
    let before = louder(&ask_often(&device, 24_000));
    open.wake();
    let records = open.stage().song().records();
    let levels: Vec<_> = (records.of(Kind::Node))
        .filter(|(_, node)| node.get("is") == Some(&"level".into()))
        .map(|(id, _)| id)
        .collect();
    let quiet = levels.iter().map(|id| Step::set(*id, "set.level", -60.0));
    open.edit(quiet.collect(), Ask::person(agent())).unwrap();
    // Within a tenth of a second.
    ask_often(&device, 4_800);
    assert!(open.wake(), "the player has taken it");
    assert!(!open.wake(), "nothing is new");
    assert!(louder(&ask_often(&device, 24_000)) < before / 30.0);
    // A lot of edits, as when a knob is dragged, and each is freed again on this side.
    for i in 0..200 {
        let step = Step::set(levels[0], "set.level", -60.0 + f64::from(i) / 4.0);
        open.edit(vec![step], Ask::person(agent())).unwrap();
        ask_often(&device, 256);
        open.wake();
    }
    let health = open.how_are_you();
    assert_eq!((health.memory_reserved, health.refused), (Some(0), None));
    assert!(open.sounding().is_heard);
}

/// First song on a device, from bar 25, where every track plays but the pad. `before` is set before Play. After a chord and a
/// bass note have begun, `turns` come one after another, a hundredth of a second apart. Gives a tenth of a second from the
/// first on.
fn first_song_turned(before: &[Step], turns: &[Step]) -> Vec<[f32; 2]> {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, FIRST).unwrap();
    let mut open = OpenSong::new(song, speakers(&device, LOUD));
    ask_often(&device, 24_000);
    let person = || Ask::person(By::new(&Who::new("p1"), 0, 1));
    if !before.is_empty() {
        open.edit(before.to_vec(), person()).unwrap();
    }
    open.jump(Ticks::from_quarters(24.0 * 4.0)).unwrap();
    open.play().unwrap();
    let beat = 60.0 / 126.0 * f64::from(RATE);
    ask_often(&device, (1.55 * beat) as usize);
    open.wake();
    let mut heard = vec![];
    for i in 0..10 {
        if let Some(turn) = turns.get(i) {
            open.edit(vec![turn.clone()], person()).unwrap();
        }
        heard.extend(ask_often(&device, 480));
        open.wake();
    }
    assert_eq!(open.how_are_you().refused, None);
    heard
}

/// What the owner tried first: the song plays, and someone turns Energy, or the cutoff of a synth's filter.
#[test]
fn turning_a_knob_of_first_song_is_heard_within_a_tenth_of_a_second() {
    are_heard_at_once(&["Energy, 0 to 100"]);
}

/// Tests of their own, so that they run side by side.
#[test]
fn turning_a_knob_of_first_song_by_hand_is_heard_as_soon() {
    are_heard_at_once(&["Energy by hand"]);
}

#[test]
fn turning_a_filter_of_first_song_is_heard_as_soon() {
    are_heard_at_once(&["the chord"]);
}

#[test]
#[ignore = "checks/deep/first-song runs it"]
fn turning_a_knob_of_first_song_is_heard_all_of_it() {
    are_heard_at_once(&["Energy, 100 to 0", "the bass"]);
}

fn are_heard_at_once(which: &[&str]) {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, FIRST).unwrap();
    let records = song.records();
    let named = |name: &str, holder: Option<&str>| {
        let mut all = records.of(Kind::Node).filter(|(id, node)| {
            let within = node.get("in").and_then(song::Value::id);
            let within = within.and_then(|id| records.name(id));
            records.name(*id) == Some(name) && (holder.is_none() || within == holder)
        });
        all.next().expect("it's there").0
    };
    let energy = |to: f64| Step::set(named("Energy", None), "set.value", to);
    let cutoff = |synth, to: f64| Step::set(named("Filter", Some(synth)), "set.cutoff", to);
    // Turned at once, and by hand: ten steps, one after another.
    let by_hand: Vec<_> = (1..=10).map(|i| energy(f64::from(i) * 10.0)).collect();
    let ways: [(&str, Vec<Step>, Vec<Step>); 5] = [
        ("Energy, 0 to 100", vec![energy(0.0)], vec![energy(100.0)]),
        ("Energy by hand", vec![energy(0.0)], by_hand),
        ("Energy, 100 to 0", vec![energy(100.0)], vec![energy(0.0)]),
        ("the chord", vec![], vec![cutoff("Chord synth", 3_000.0)]),
        ("the bass", vec![], vec![cutoff("Bass synth", 1_500.0)]),
    ];
    let much = |sound: &[[f32; 2]]| {
        let all = sound.as_flattened().iter();
        let sum: f64 = all.map(|x| f64::from(*x).powi(2)).sum();
        10.0 * sum.max(1e-12).log10()
    };
    let ways = ways.into_iter().filter(|(what, ..)| which.contains(what));
    for (what, before, turns) in ways {
        let left = first_song_turned(&before, &[]);
        let heard = first_song_turned(&before, &turns);
        let apart = heard.iter().zip(&left);
        let apart: Vec<_> = apart.map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
        let differs = much(&apart) - much(&left);
        assert!(differs > -20.0, "{what} is hardly heard: {differs:.1} dB");
    }
}

#[test]
fn a_new_tempo_on_the_device_goes_on_from_the_same_place() {
    let (device, mut open) = open(LOUD);
    open.play().unwrap();
    ask(&device, 30_000);
    open.wake();
    let before = open.sounding().at;
    let tempo = open.stage().song().records().of(Kind::Tempo).next();
    let tempo = tempo.unwrap().0;
    let step = Step::set(tempo, "bpm", 182.0);
    open.edit(vec![step], Ask::person(agent())).unwrap();
    ask(&device, 48_000);
    open.wake();
    let went = open.sounding().at.0 - before.0;
    // The first of it is still at the tempo before: it lands where the stage is.
    let slower = AHEAD * TICKS_A_SECOND / i64::from(RATE);
    let should = 2 * TICKS_A_SECOND - slower;
    assert!((went - should).abs() <= 8, "{went} ticks, not {should}");
    // It's another tempo now, so as many samples are more ticks.
    let ahead = open.stage().now().song.0 - open.sounding().at.0;
    let should = AHEAD * 2 * TICKS_A_SECOND / i64::from(RATE);
    assert!(
        (ahead - should).abs() <= 8,
        "{ahead} ticks ahead, not {should}"
    );
    assert!(open.sounding().is_heard);
}

#[test]
fn stopping_while_it_plays_fades_out_and_closes_the_device() {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let moves = speakers(&device, LOUD);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), || {
        OpenSong::new(test_song(1).unwrap(), moves)
    })
    .unwrap();
    owner.ask(OpenSong::play).unwrap().unwrap();
    ask(&device, 12_000);
    let asks = device.clone();
    let (tell, played) = std::sync::mpsc::channel();
    let hears = std::thread::spawn(move || {
        let mut heard = vec![];
        while let Some(sound) = asks.ask_if_open(128, 2) {
            if sound.iter().any(|x| x.abs() > 0.01) {
                let _ = tell.send(()); // only the first is waited for
            }
            heard.extend(sound);
            std::thread::sleep(Duration::from_millis(1));
        }
        heard
    });
    let something = played.recv_timeout(Duration::from_secs(20));
    something.expect("it played");
    // Another part of dawai can still hold on to the song's thread.
    let other = owner.clone();
    assert_eq!(owner.stop(), Ok(()));
    assert!(!device.is_playing());
    let heard = hears.join().unwrap();
    let last = &heard[heard.len() - 256..];
    assert!(last.iter().all(|x| *x == 0.0), "it was cut off");
    drop(other);
}

/// Who started it is only known if they came through a window or a tool.
#[test]
fn what_starts_from_outside_is_heard_and_a_press_after_that_doesnt_take_it_over() {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let moves = speakers(&device, LOUD);
    let make = || OpenSong::new(test_song(1).unwrap(), moves);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    let (mut window, _) = window_to(&owner);
    ask(&device, 12_000);

    let line = r#"{"do":"play"}"#;
    let said = owner
        .ask(|song| dawai::outside::answer(song, line))
        .unwrap();
    assert!(said.contains(r#""heard":true"#), "{said}");
    until("it's heard", || !silent(&ask(&device, 480)));
    let next = std::iter::from_fn(|| window.hear()).find(|one| one["is"] != "bars");
    let plays = &next.expect("it plays")["playback"];
    let whether = |playback: &serde_json::Value| {
        let is = |field: &str| playback[field] == true;
        (is("playing"), is("heard"), playback["by"].clone())
    };
    let nobody = serde_json::Value::Null;
    assert_eq!(whether(plays), (true, true, nobody.clone()));

    // It plays already, so it isn't their start.
    let asked = window.asks(json!({"is": "play"}));
    window.until(asked);
    let by = owner.ask(|song| link::Dawai::playback(song).by).unwrap();
    assert_eq!(by, None);
    does(&mut window, json!({"is": "pause"}));
    let asked = window.asks(json!({"is": "play"}));
    let plays = &window.plays(asked)["playback"];
    assert_eq!(whether(plays), (true, true, "p1".into()));
}

/// What dawai gives the device if it's started without a word about that.
fn usual() -> Out {
    let words = "--data /a --agents-port 0 --window-port 0 --songs /b --aloud".split(' ');
    dawai::launch::read(words.map(Into::into)).unwrap().out()
}

/// Nobody knows how loud the Mac is turned up at the first Play.
#[test]
fn started_without_a_word_about_it_the_song_is_heard_24_db_quieter() {
    let song = rendered();
    let (device, mut open) = open(usual());
    assert_eq!(open.how_are_you().sound.unwrap().level, -24.0);
    open.play().unwrap();
    // The first second is quieter still, and a silent moment in it doesn't count.
    let heard = ask(&device, 150_000);
    assert!(!silent(&heard[..5_000]) && !silent(&heard[100_000..]));
    for (i, (heard, song)) in heard.iter().zip(&song).enumerate() {
        for (heard, song) in heard.iter().zip(song) {
            let whole = song * 0.063_096;
            assert!(heard.abs() <= whole.abs() + 0.000_01, "{heard} at {i}");
            assert!(
                i < 100_000 || (heard - whole).abs() < 0.000_01,
                "{heard} at {i}"
            );
        }
    }
}

#[test]
fn not_even_a_node_thats_60_db_too_loud_gets_over_that() {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let mut speakers = Speakers::open(device.clone(), usual()).unwrap();
    for _ in 0..2 {
        assert!(silent(&ask(&device, 12_000)));
    }
    for _ in 0..3 {
        // Two of them sound at once for a moment.
        let ready = engine::Ready::new(common::song(common::TOO_LOUD), RATE).unwrap();
        let start = engine::Start::at(Ticks(0));
        let (player, _remote) = engine::Player::new(ready, start).unwrap();
        speakers.play(player, RATE).unwrap();
        let heard = ask(&device, 50_000);
        let loudest = heard
            .as_flattened()
            .iter()
            .fold(0f32, |most, x| most.max(x.abs()));
        assert!((0.063..=0.063_096).contains(&loudest), "{loudest}");
    }
}

#[test]
fn a_pause_in_the_first_second_goes_on_from_there_and_later_plays_are_whole() {
    let (device, mut open) = open(Out {
        muted: true,
        ..usual()
    });
    // The loudest of the first tenth, which is always the same note.
    let plays = |open: &mut OpenSong, samples: usize| {
        open.jump(Ticks(0)).unwrap();
        open.play().unwrap();
        assert!(silent(&ask(&device, samples)));
        let loudest = open.how_are_you().sound.unwrap().after_play[0].unwrap();
        open.pause().unwrap();
        ask(&device, 10 * RATE as usize); // what still rings
        loudest
    };
    // From the second on the song begins some 140 ms after Play, because the device asks for so much at once.
    let first = plays(&mut open, 14_400);
    let second = plays(&mut open, 96_000);
    let third = plays(&mut open, 14_400);
    let fourth = plays(&mut open, 14_400);
    assert!(
        first + 3.0 < second && second < third + 0.01,
        "{first}, {second}, {third}"
    );
    assert!((third - fourth).abs() < 0.01, "{third}, {fourth}");
}

/// The test song with a clip of one note for its bass in a row of the grid.
fn with_a_clip_to_launch() -> (Song, song::Id) {
    let mut song = test_song(1).unwrap();
    let records = song.records();
    let is_bass = |id: &song::Id| records.name(*id) == Some("Bass");
    let track = records.of(Kind::Track).map(|(id, _)| id).find(is_bass);
    let track = track.unwrap();
    let note = song::NewNote {
        at: Ticks(0),
        pitch: 52,
        len: Ticks(900),
        vel: 110,
    };
    let clip = song::NewClip {
        name: "Idea".into(),
        repeats: Ticks(960),
        from: Ticks(0),
        notes: vec![note],
        curves: vec![],
        signature: None,
        to: song::ClipAt::Grid {
            track,
            row: song::RowAt::New("Row 1".into()),
        },
    };
    let mut draft = song.draft();
    let clip = draft.put_clip(clip).unwrap().clip;
    let steps = draft.steps().to_vec();
    drop(draft);
    song.edit(steps, by()).unwrap();
    (song, clip)
}

fn open_to_launch() -> (Pretend, OpenSong, Vec<Act>) {
    let (song, clip) = with_a_clip_to_launch();
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let open = OpenSong::new(song, speakers(&device, LOUD));
    for _ in 0..2 {
        assert!(silent(&ask(&device, 12_000)));
    }
    (device, open, vec![Act::Launch { clip }])
}

/// The owner presses a clip in a song that stands still, and hears it.
#[test]
fn a_persons_launch_while_nothing_plays_is_heard() {
    let (device, mut open, launch) = open_to_launch();
    open.jump(Ticks(4_500)).unwrap();
    let asked = open.performs("launch Bass/Idea", launch.clone(), None, by());
    assert!(asked.unwrap().waiting.is_none());
    let now = open.sounding();
    assert!(now.is_playing && now.is_heard, "{now:?}");
    let Act::Launch { clip } = launch[0] else {
        panic!()
    };
    assert!(now.clips.contains(&clip));
    assert!(!silent(&ask(&device, 20_000)));
}

/// It plays already, so their launch is only that: a stop that an agent has waiting stays, as it does after any launch.
#[test]
fn a_persons_launch_while_an_agent_plays_changes_nothing_else() {
    let (device, mut open, launch) = open_to_launch();
    agent_cues(&mut open, Act::Play { from: None });
    assert!(!silent(&ask(&device, 20_000)));
    let stop = Ask::agent(agent()).at(When::FourBars);
    open.cue("stop", vec![Act::Stop], stop).unwrap();
    let asked = open.performs("launch Bass/Idea", launch, None, by());
    assert!(asked.unwrap().landed.is_none());
    let waiting = open.stage().waiting();
    assert_eq!(waiting.len(), 2, "the stop and the launch: {waiting:?}");
    let playback = link::Dawai::playback(&open);
    assert_eq!(playback.by.as_ref().map(Who::id), Some("agent"));
}

/// Without a sound device nothing is launched, and nothing waits to be by whoever plays next.
#[test]
fn a_persons_launch_is_refused_whole_if_the_song_cant_play() {
    let (device, mut open, launch) = open_to_launch();
    open.jump(Ticks(4_500)).unwrap();
    device.world().device = None;
    until("it says so", || {
        open.wake();
        open.how_are_you().device == Some(State::NoDevice)
    });
    let refused = open.performs("launch Bass/Idea", launch, None, by());
    let stage::Refused::Stage { wrong, .. } = refused.unwrap_err() else {
        panic!("it says why in words");
    };
    assert!(wrong.contains("no sound device"), "{wrong}");
    assert!(!open.sounding().is_playing);
    assert_eq!(open.sounding().at, Ticks(4_500));
    assert!(open.stage().waiting().is_empty());
}

/// The same song with that clip written on the bass's timeline from the second bar on, in place of what was there.
fn written_from_bar_two() -> Song {
    let (mut song, clip) = with_a_clip_to_launch();
    let records = song.records();
    let track = records.get(clip).unwrap().owner().unwrap();
    let own = records
        .naming_of(track, Kind::Clip)
        .find(|one| *one != clip);
    let mut steps = vec![Step::Remove(clip)];
    steps.extend(own.map(|own| Step::set(own, "for", song::Value::Time(Ticks(3_840)))));
    song.edit(steps, by()).unwrap();
    let note = song::NewNote {
        at: Ticks(0),
        pitch: 52,
        len: Ticks(900),
        vel: 110,
    };
    let new = song::NewClip {
        name: "Idea".into(),
        repeats: Ticks(960),
        from: Ticks(0),
        notes: vec![note],
        curves: vec![],
        signature: None,
        to: song::ClipAt::Song {
            track,
            at: Ticks(3_840),
            long: Some(Ticks(200 * 960)),
        },
    };
    let mut draft = song.draft();
    draft.put_clip(new).unwrap();
    let steps = draft.steps().to_vec();
    drop(draft);
    song.edit(steps, by()).unwrap();
    song
}

/// This song plays, someone else's cue waits for bar 2, and a person jumps to `to` while the device is changing, so the
/// player that plays can't be told in time and another is made. Gives what's heard then, and where the song says it is.
fn jumps_while_it_changes(song: Song, waits: Option<Act>, to: Ticks) -> (Vec<[f32; 2]>, Ticks) {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let mut open = OpenSong::new(song, speakers(&device, LOUD));
    for _ in 0..2 {
        assert!(silent(&ask(&device, 12_000)));
    }
    open.play().unwrap();
    ask(&device, 9_600);
    open.wake();
    if let Some(act) = waits {
        let ask = Ask::agent(agent()).at(When::AtBar(2));
        assert!(open.cue("it", vec![act], ask).unwrap().landed.is_none());
    }
    // Another device at another rate, which the song hasn't looked at yet.
    let tried = device.tried();
    device.switch(2, 44_100);
    until("the other one runs", || {
        device.tried() > tried && device.is_playing()
    });
    open.jump(to).unwrap();
    assert!(open.has_everything_landed());
    until("it plays there", || {
        open.wake();
        let now = open.how_are_you().device.and_then(|state| state.device());
        now.is_some_and(|now| now.rate == 44_100)
    });
    let mut sound = vec![];
    for _ in 0..10 {
        sound.extend(ask(&device, 4_410));
        open.wake();
    }
    assert!(!silent(&sound));
    (sound, open.sounding().at)
}

#[track_caller]
fn sound_alike(a: (Vec<[f32; 2]>, Ticks), b: (Vec<[f32; 2]>, Ticks)) {
    let differs = a.0.iter().zip(&b.0).position(|(a, b)| a != b);
    assert_eq!((differs, a.1), (None, b.1));
}

/// Nothing of what the track played before is heard: it sounds like the clip written there.
#[test]
fn a_jump_onto_a_waiting_launch_with_a_player_that_cant_follow_has_only_the_new_clip() {
    let (launched, clip) = with_a_clip_to_launch();
    let there = Ticks(3_840);
    let heard = jumps_while_it_changes(launched, Some(Act::Launch { clip }), there);
    sound_alike(
        heard,
        jumps_while_it_changes(written_from_bar_two(), None, there),
    );
}

/// What waits for that bar takes the song elsewhere, and that's where it's heard from.
#[test]
fn a_jump_onto_a_waiting_jump_with_a_player_that_cant_follow_goes_on_from_there() {
    let song = || test_song(1).unwrap();
    let there = Ticks(3_840 + 1_920);
    let plays = Act::Play { from: Some(there) };
    let heard = jumps_while_it_changes(song(), Some(plays), Ticks(3_840));
    sound_alike(heard, jumps_while_it_changes(song(), None, there));
}

/// A key in the window, on the bass.
fn press(open: &mut OpenSong, note: u64) -> Result<Option<Silent>, String> {
    let records = open.stage().song().records();
    let is_bass = |id: &Id| records.name(*id) == Some("Bass");
    let bass = records.of(Kind::Track).map(|(id, _)| id).find(is_bass);
    let tried = TryNote {
        track: bass.unwrap(),
        pitch: 48,
        velocity: 100,
    };
    Dawai::try_note(open, (1, note), tried)
}

fn presses(open: &mut OpenSong, note: u64) {
    assert_eq!(press(open, note), Ok(None));
}

/// The note goes on under whatever starts, and it's the same whoever starts it.
#[test]
fn a_play_while_a_note_is_tried_plays_beside_it() {
    let song = rendered();
    let hear = |is_agent: Option<bool>| {
        let (device, mut open) = open(LOUD);
        presses(&mut open, 1);
        assert!(!silent(&ask_often(&device, 4_800)));
        until_it_plays(&mut open);
        match is_agent {
            Some(true) => agent_cues(&mut open, Act::Play { from: None }),
            Some(false) => link::Dawai::play(&mut open, true, by()).unwrap(),
            None => {}
        }
        let heard = goes_on(&device, &mut open);
        assert_eq!(open.sounding().is_heard, is_agent.is_some());
        assert_eq!(press(&mut open, 2), Ok(None), "another key");
        heard
    };
    let (agents, persons, note) = (hear(Some(true)), hear(Some(false)), hear(None));
    assert!(agents == persons);
    // The song begins a moment after the press, and then there's exactly the two.
    is_their_sum(&agents, &note, &song);
}

/// The echo rings on under it, and a Play after that goes on with the same player.
#[test]
fn a_key_after_a_persons_pause_leaves_what_rings() {
    let (device, mut open) = open(LOUD);
    open.play().unwrap();
    ask_often(&device, 20_000); // in the middle of a note
    open.wake();
    open.pause().unwrap();
    ask_often(&device, 480);
    let before = device.tried();
    presses(&mut open, 1);
    assert!(!silent(&ask_often(&device, 9_600)));
    Dawai::let_go_note(&mut open, (1, 1));
    ask_often(&device, 9_600);
    open.wake();
    open.play().unwrap();
    for _ in 0..20 {
        ask_often(&device, 480);
        open.wake();
    }
    assert!(open.sounding().is_heard);
    assert_eq!((device.tried(), open.how_are_you().late.plans), (before, 0));
}

/// The device was closed, because nothing had been heard for a while.
#[test]
fn a_key_opens_a_device_that_was_closed() {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let two = Some(Duration::from_secs(2));
    let moves = Speakers::open_until(device.clone(), LOUD, two).unwrap();
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Speakers(moves));
    presses(&mut open, 1);
    ask(&device, 24_000);
    Dawai::let_go_note(&mut open, (1, 1));
    until_its_closed(&device);
    presses(&mut open, 2);
    until("it's open again", || device.is_playing());
    until("the note is heard", || !silent(&ask(&device, 4_800)));
    Dawai::let_go_note(&mut open, (1, 2));
    let silence = until_its_closed(&device);
    assert!(silence >= 2 * RATE as usize, "after {silence} samples");
}
