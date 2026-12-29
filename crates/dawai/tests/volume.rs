//! Volume, from a window's request to what the device is given, with the real song and a pretend device.
use common::Pretend;
use dawai::{Moves, OpenSong, Owner, test_song};
use mac::{Out, Speakers};
use serde_json::{Value, json};
use song::{By, Id, Step, Who};
use stage::Ask;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use time::Ticks;
use window::Window;

#[path = "../../mac/tests/common/mod.rs"]
mod common;
#[path = "common/echo.rs"]
mod echo;
#[path = "../../link/tests/common/window.rs"]
mod window;

const RATE: u32 = 48_000;
const SECRET: &str = "secret";

/// A dawai that was started as a person starts it, on a pretend device.
struct Running {
    device: Pretend,
    owner: Owner,
    port: u16,
}

fn usual() -> Out {
    let words = "--data /a --agents-port 0 --window-port 0 --songs /b --aloud".split(' ');
    dawai::launch::read(words.map(Into::into)).unwrap().out()
}

fn started(out: Out) -> Running {
    let device = Pretend::with(1, RATE);
    let moves = Moves::Speakers(Speakers::open(device.clone(), out).unwrap());
    let make = || OpenSong::new(test_song(1).unwrap(), moves);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let door = link::Door {
        secret: SECRET.into(),
        pages: vec![],
    };
    let hears = owner.clone();
    link::open(listener, door, move |heard| hears.window(heard)).unwrap();
    Running {
        device,
        owner,
        port,
    }
}

impl Running {
    /// A window, and what it's told of Volume first.
    fn window(&self) -> (Window, Value) {
        let mut window = Window::at(self.port, None).unwrap();
        let (_, whole) = window.greet(SECRET, None);
        (window, whole["volume"].clone())
    }

    fn ask(&self, samples: usize) -> Vec<f32> {
        let mut sound = vec![];
        while sound.len() < samples * 2 {
            let left = samples - sound.len() / 2;
            sound.extend(self.device.ask(left.min(480), 2));
        }
        sound
    }

    /// What the device plays at, in dB.
    fn level(&self) -> f32 {
        let now = |song: &mut OpenSong| song.how_are_you().sound.unwrap().level;
        self.owner.ask(now).unwrap()
    }
}

/// Asks, and waits until it's done.
fn asks(window: &mut Window, what: Value) {
    let ask = window.asks(what);
    let answer = window.until(ask).pop().unwrap();
    assert_ne!(answer["is"], "refused", "{answer}");
}

fn turns(window: &mut Window, to: Value) {
    asks(window, json!({"is": "volume", "to": to}));
}

fn rendered() -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let open = OpenSong::new(test_song(1).unwrap(), Moves::Nothing);
    let render = open.to_render();
    render.run(|piece| sound.extend_from_slice(piece)).unwrap();
    sound
}

/// Whatever is heard is the song times one number, and that never rises faster than 30 dB a second. `was`: what it was at
/// before, and `gives` where it is after.
#[track_caller]
fn never_rises_faster(heard: &[f32], song: &[f32], was: f32) -> f32 {
    let up = 10_f32.powf(30.0 / 20.0 / RATE as f32);
    let mut most = was;
    for (i, (heard, song)) in heard.iter().zip(song).enumerate() {
        if i % 2 == 0 {
            most = (most * up).min(1.0);
        }
        let loudest = song.abs() * most * 1.002 + 0.000_01;
        assert!(heard.abs() <= loudest, "{heard} at {i}, and not {loudest}");
    }
    most
}

#[test]
fn it_starts_at_24_below_and_a_hand_in_a_window_turns_it_up_slowly() {
    let song = rendered();
    let song = song.as_flattened();
    let it = started(Out {
        eases: Duration::ZERO,
        ..usual()
    });
    let (mut window, first) = it.window();
    assert_eq!(first, json!({"db": -24.0}));
    it.ask(4_800);
    asks(&mut window, json!({"is": "play"}));
    let quiet = it.ask(24_000);
    let start = 10_f32.powf(-24.0 / 20.0);
    let was = never_rises_faster(&quiet, song, start);
    assert!(was > start, "that's the most it could be by now");
    for (heard, song) in quiet.iter().zip(song) {
        assert!((heard - song * start).abs() < 0.000_01);
    }
    turns(&mut window, json!(0));
    let loud = it.ask(60_000);
    never_rises_faster(&loud, &song[48_000..], start);
    // From then on it's the song itself.
    assert!(loud[80_000..] == song[128_000..168_000]);
    assert!(loud[80_000..].iter().any(|x| x.abs() > 0.01));
}

/// The song is stopped, and an echo grows by itself. Volume works after everything, so it's heard on that as soon as on a song that
/// plays. Then somebody switches the echo off, and it's gone, also with Volume up again.
#[test]
fn volume_is_heard_at_once_on_what_rings_after_a_stop() {
    let it = started(usual());
    let (mut window, _) = it.window();
    it.ask(4_800);
    it.owner.ask(|song| echo::add(song, 110.0)).unwrap();
    asks(&mut window, json!({"is": "play"}));
    it.ask(100_000);
    asks(&mut window, json!({"is": "pause"}));
    it.ask(250_000);
    let most = |sound: &[f32]| sound.iter().fold(0f32, |most, x| most.max(x.abs()));
    let steps = |sound: &[f32]| {
        let steps = sound.windows(3).map(|w| (w[2] - w[0]).abs());
        steps.fold(0f32, f32::max)
    };
    let before = it.ask(48_000);
    let howl = most(&before);
    assert!(howl > 0.05 * 10_f32.powf(-24.0 / 20.0), "it doesn't howl");
    // 20 dB down is a tenth, and the echo itself grows by a tenth each time round.
    for (to, least) in [(json!(-44), 0.1 * 1.2), (json!("off"), 0.0)] {
        turns(&mut window, to.clone());
        let down = it.ask(24_000);
        // 10 ms, for a slide of 5.
        let is = most(&down[2 * 480..]);
        println!("{to}: {is} of {howl}");
        assert!(is <= least * howl, "{to}: {is} of {howl}");
        assert!(
            steps(&down) <= steps(&before) + howl / 50.0,
            "{to}: a click"
        );
    }
    turns(&mut window, json!(-24));
    it.ask(48_000);
    assert!(most(&it.ask(48_000)) > 0.9 * howl, "Volume only hides it");

    // An agent does it, through the thread that has the song.
    let off = |song: &mut OpenSong| {
        let mut nodes = song.stage().song().records().of(song::Kind::Node);
        let echo = nodes.find(|(_, node)| node.get("is") == Some(&"echo".into()));
        let echo = echo.unwrap().0;
        drop(nodes);
        let agent = Ask::agent(By::new(&Who::new("a1"), 0, 1));
        song.edit(vec![Step::set(echo, "on", false)], agent)
            .unwrap();
    };
    it.owner.ask(off).unwrap();
    // Once this is answered, all that comes after the edit is done too.
    it.owner.ask(|_| ()).unwrap();
    let after = it.ask(24_000);
    assert!(steps(&after) <= steps(&before) + howl / 50.0, "a click");
    let ends = most(&after[2 * 2_400..]);
    assert!(ends < howl / 1_000.0, "50 ms later: {ends} of {howl}");
}

/// Two windows, one that goes and one that comes, pressing everything else there is: nothing of it moves Volume.
#[test]
fn nothing_but_that_request_moves_it() {
    let it = started(usual());
    let (mut one, _) = it.window();
    turns(&mut one, json!(-30));
    let now = json!({"db": -30.0, "moved": true});
    let (mut two, first) = it.window();
    assert_eq!(first, now);
    two.close();
    it.ask(960);
    let (mut two, first) = it.window();
    assert_eq!(first, now);
    for what in ["play", "pause", "play", "silence", "stop_agents"] {
        asks(&mut two, json!({"is": what}));
        it.ask(960);
        assert_eq!(it.level(), -30.0, "{what}");
    }
    // Nor does anything on standard input, or from an agent.
    for line in [
        r#"{"do":"volume","to":0}"#,
        r#"{"do":"play","volume":0}"#,
        r#"{"do":"how are you"}"#,
    ] {
        let answer = move |song: &mut OpenSong| dawai::outside::answer(song, line);
        it.owner.ask(answer).unwrap();
        assert_eq!(it.level(), -30.0, "{line}");
    }
    drop((one, two));
    it.ask(960);
    assert_eq!(it.level(), -30.0);
}

#[test]
fn the_song_and_its_render_are_the_same_before_and_after() {
    let it = started(usual());
    let (mut window, _) = it.window();
    let all = |song: &mut OpenSong| {
        let records = song.stage().song().records();
        let text: Vec<String> = records.iter().map(|one| format!("{one:?}")).collect();
        let (mut sound, changes) = (vec![], song.stage().song().since(0).count());
        let render = song.to_render();
        render.run(|piece| sound.extend_from_slice(piece)).unwrap();
        (text, changes, sound)
    };
    let before = it.owner.ask(all).unwrap();
    for to in [json!(0), json!("off"), json!(-12)] {
        turns(&mut window, to);
    }
    let after = it.owner.ask(all).unwrap();
    assert_eq!((&before.0, before.1), (&after.0, after.1));
    assert!(before.2 == after.2);
}

#[test]
fn muted_stays_silent_whatever_it_says() {
    let it = started(Out {
        muted: true,
        ..usual()
    });
    let (mut window, first) = it.window();
    assert_eq!(first, json!({"db": -24.0, "muted": true}));
    it.ask(4_800);
    asks(&mut window, json!({"is": "play"}));
    for to in [json!(0), json!(-3), json!("off"), json!(0)] {
        turns(&mut window, to);
        assert!(it.ask(20_000).iter().all(|x| x.to_bits() == 0));
    }
    let sound = |song: &mut OpenSong| song.how_are_you().sound.unwrap();
    let sound = it.owner.ask(sound).unwrap();
    assert_eq!((sound.given, sound.is_muted), (None, true));
    // It's counted as if it were heard, and by now it's louder than it ever was at the start.
    assert!(sound.would_be > Some(sound.song.unwrap() - 12.0));
}

/// The loudness of the last 3 seconds is the song's own, also while Volume is off, and nothing if any of it is missing.
#[test]
fn how_loud_it_has_been_is_the_song_itself_and_never_a_guess() {
    let song = rendered();
    let it = started(usual());
    let (mut window, _) = it.window();
    let goes_on = |open: &mut OpenSong| {
        // Or it would stop by itself.
        let end = Step::set(Id::SONG, "end", Ticks::from_quarters(400.0));
        let person = Ask::person(By::new(&Who::new("p1"), 0, 1));
        open.edit(vec![end], person).unwrap();
    };
    it.owner.ask(goes_on).unwrap();
    turns(&mut window, json!("off"));
    it.ask(4_800);
    asks(&mut window, json!({"is": "play"}));
    let loud = |samples| {
        it.ask(samples);
        it.owner.ask(|song| link::Dawai::loud(song)).unwrap()
    };
    // More than there's room for while nobody takes any.
    assert_eq!(loud(80_000), None);
    for _ in 0..29 {
        assert_eq!(loud(4_800), None, "less than 3 whole seconds since");
    }
    let mut meter = measure::LatelyMeter::new(RATE).unwrap();
    meter.add(&song[80_000..][..144_000]);
    let (is, wanted) = (loud(4_800).unwrap(), meter.loudness().unwrap());
    assert!((is - wanted).abs() < 0.01, "{is}, not {wanted}");
    asks(&mut window, json!({"is": "pause"}));
    assert_eq!(loud(4_800), None);
    asks(&mut window, json!({"is": "play"}));
    for _ in 0..29 {
        assert_eq!(loud(4_800), None, "less than 3 whole seconds of playing");
    }
    // It begins again a moment after Play.
    assert!(loud(9_600).is_some());
}

/// An agent reads what the person has it at, and `look` has it in a line of its own.
#[test]
fn an_agent_is_told_what_it_is_at() {
    let it = started(usual());
    let (mut window, _) = it.window();
    let told = || {
        let read = |song: &mut OpenSong| tools::Dawai::volume(song).unwrap();
        let now = it.owner.ask(read).unwrap();
        assert_eq!((now.is_muted, now.has_no_sound), (false, false));
        now.db
    };
    assert_eq!(told(), Some(-24.0));
    turns(&mut window, json!(-6.5));
    assert_eq!(told(), Some(-6.5));
    turns(&mut window, json!("off"));
    assert_eq!(told(), None);

    let it = started(Out {
        muted: true,
        ..usual()
    });
    let read = |song: &mut OpenSong| tools::Dawai::volume(song).unwrap();
    assert!(it.owner.ask(read).unwrap().is_muted);
}

#[test]
fn without_a_device_there_is_no_sound_to_turn_up() {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    link::Dawai::turns_the_volume(&mut open, Some(0.0));
    let now = link::Dawai::volume(&open);
    assert_eq!((now.has_no_sound, now.was_moved), (true, false));
}

/// Two hands at once in two windows, and a computer that's busy with something else. The answers come from two
/// connections in any order, so each window waits for its own. The last one that's answered counts, in both.
#[test]
fn of_two_windows_the_last_hand_counts_and_nothing_jumps() {
    let busy = Arc::new(AtomicBool::new(true));
    let others = (0..4).map(|_| {
        let busy = busy.clone();
        std::thread::spawn(move || {
            while busy.load(Relaxed) {
                std::hint::spin_loop()
            }
        })
    });
    let others: Vec<_> = others.collect();
    let song = rendered();
    let song = song.as_flattened();
    let it = started(Out {
        eases: Duration::ZERO,
        ..usual()
    });
    let (mut one, _) = it.window();
    let (mut two, _) = it.window();
    it.ask(4_800);
    asks(&mut one, json!({"is": "play"}));
    let (mut most, mut from) = (10_f32.powf(-24.0 / 20.0), 0);
    for round in 0..40 {
        let (up, down) = (one.asks(volume(0.0)), two.asks(volume(-40.0)));
        let heard = it.ask(480);
        most = never_rises_faster(&heard, &song[from..], most);
        from += heard.len();
        one.until(up);
        two.until(down);
        let last = json!(-f64::from(round % 7));
        turns(&mut one, last.clone());
        assert_eq!(json!(f64::from(it.level())), json!(last.as_f64().unwrap()));
        // The other one hears of it too, if not at once.
        let is_last = |now: &Value| now["volume"]["db"].as_f64() == last.as_f64();
        while !is_last(&two.hear().unwrap()) {}
    }
    busy.store(false, Relaxed);
    others.into_iter().for_each(|one| one.join().unwrap());
}

fn volume(to: f64) -> Value {
    json!({"is": "volume", "to": to})
}
