//! What `--muted` promises: whatever anybody does, the sound device gets nothing but silence.
//!
//! The same session runs twice on a pretend device, muted and not. What the second one gave says that there was something to
//! hear each time, so the first is silent because it's muted and for no other reason.
//!
//! And what's heard is never louder because an agent started it: it's what a person's Play gives, sample for sample.
use common::Pretend;
use dawai::memory::Memory;
use dawai::recordings::{Reader, find_in};
use dawai::songs::{self, Asked, Found};
use dawai::{FIRST, Moves, OpenSong, Owner, Shelf, folder};
use link::Door;
use mac::{Out, Speakers};
use place::Place;
use serde_json::{Value, json};
use song::{By, Id, Kind, Step, Who};
use stage::Ask;
use std::net::TcpListener;
use std::time::{Duration, Instant};
use window::Window;

#[path = "../../mac/tests/common/mod.rs"]
mod common;
#[path = "common/mod.rs"]
mod place;
#[path = "../../link/tests/common/window.rs"]
mod window;

const RATE: u32 = 48_000;
const SECRET: &str = "secret";
const MOST: u64 = 1 << 28;

/// What the program gives the device when it's started with this word.
fn started_with(word: &str) -> Out {
    let words = format!("--data /a --agents-port 0 --window-port 0 --songs /b {word}");
    let launch = dawai::launch::read(words.split(' ').map(Into::into));
    launch.expect("it's right").out()
}

struct Session {
    device: Pretend,
    owner: Owner,
    port: u16,
    window: Window,
    /// What was done, and whether the device got anything but exact silence after it.
    heard: Vec<(&'static str, bool)>,
    /// The loudest the device was given since the start.
    loudest: f32,
}

impl Session {
    /// dawai as the program starts it, with our own first song and a window.
    fn start(place: &Place, out: Out) -> Session {
        let device = Pretend::with(1, RATE);
        device.world().settles = true;
        let moves = Moves::Speakers(Speakers::open(device.clone(), out).unwrap());
        let own = folder::open(&place.at("data")).unwrap();
        let asked = Asked::First(place.at("songs"));
        let found = songs::open(&asked, &own).ok().expect("it opens");
        let Found {
            opened,
            folder: its,
        } = found;
        let shelf = Shelf::new(asked.songs().unwrap(), its, &own, MOST);
        let reader = Reader::start(Memory::new(MOST), find_in(opened.samples.clone())).unwrap();
        let you = dawai::You::nobody();
        let windows = dawai::windows("run".into(), &you);
        let owner = Owner::start(windows, move || {
            let mut song = OpenSong::opened(opened, moves, you).read_by(reader);
            song.has_shelf(shelf);
            song
        });
        let owner = owner.unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let door = Door {
            secret: SECRET.into(),
            pages: vec![],
        };
        let hears = owner.clone();
        link::open(listener, door, move |heard| hears.window(heard)).unwrap();
        Session {
            device,
            owner,
            port,
            window: connects(port),
            heard: vec![],
            loudest: 0.0,
        }
    }

    /// The device asks for so many hundredths of a second. Says whether it got anything but exact silence.
    fn asks(&mut self, pieces: usize) -> bool {
        let mut heard = false;
        for _ in 0..pieces {
            for x in self.device.ask(480, 2) {
                heard |= x.to_bits() != 0;
                self.loudest = self.loudest.max(x.abs());
            }
        }
        heard
    }

    /// A second of sound after this was done.
    #[track_caller]
    fn after(&mut self, what: &'static str) {
        let heard = self.asks(100);
        self.heard.push((what, heard));
        // It's the loudest since the start, over every device and song, and never set back.
        let given = self.owner.ask(|song| song.how_are_you().sound).unwrap();
        let given = given.expect("it has a device").given;
        let was = (self.loudest > 0.0).then(|| 20.0 * self.loudest.log10());
        match (given, was) {
            (Some(given), Some(was)) => assert!((given - was).abs() < 0.01, "{what}: {given}"),
            _ => assert_eq!(given, was, "{what}"),
        }
    }

    /// The person does this in the window.
    #[track_caller]
    fn does(&mut self, what: Value) {
        let ask = self.window.asks(what);
        let answer = self.window.until(ask).pop().unwrap();
        assert_ne!(answer["is"], "refused", "{answer}");
    }

    /// The next seconds as the device gets them. After each piece dawai has done what there was to do, however busy the
    /// computer is, so the same session gives the same samples.
    fn hears(&mut self, seconds: usize) -> Vec<f32> {
        let mut all = vec![];
        for _ in 0..seconds * 100 {
            all.extend(self.device.ask(480, 2));
            self.owner.ask(|song| song.wake()).unwrap();
        }
        all
    }

    fn agent_plays(&self) {
        let plays = |song: &mut OpenSong| {
            let who = Who::new("agent");
            for (tool, fields) in [
                (tools::look as fn(&mut tools::Call) -> _, json!({})),
                (tools::cue, json!({"do": [{"play": true}]})),
            ] {
                let mut call = tools::Call {
                    by: &who,
                    name: "Juniper",
                    is_new: false,
                    fields: fields.as_object().unwrap(),
                    here: &[],
                    dawai: song,
                };
                tool(&mut call).unwrap_or_else(|no| panic!("the agent was refused: {no}"));
            }
            assert!(song.sounding().is_playing, "the agent's play did nothing");
        };
        self.owner.ask(plays).unwrap();
    }

    /// The song pauses and nothing rings on, so what's heard next is new.
    fn quiet(&mut self) {
        self.does(json!({"is": "pause"}));
        self.owner.ask(OpenSong::drops_its_player).unwrap();
        self.asks(10);
    }

    fn switch(&mut self) {
        self.device.switch(2, RATE);
        let since = Instant::now();
        let is_there = |song: &mut OpenSong| {
            let state = song.how_are_you().device;
            state.and_then(|state| state.device()).map(|one| one.id)
        };
        while self.owner.ask(is_there).unwrap() != Some(2) {
            assert!(since.elapsed() < Duration::from_secs(20), "it never opened");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn opens(&mut self, what: Value) {
        self.window.asks(what);
        // The window is closed, and comes back to the other song.
        while self.window.hear().is_some() {}
        self.window = connects(self.port);
    }
}

fn connects(port: u16) -> Window {
    let mut window = Window::at(port, None).unwrap();
    window.greet(SECRET, None);
    window
}

/// Everything that can make a sound.
fn session(out: Out) -> (Session, Place) {
    let place = Place::new();
    let mut it = Session::start(&place, out);
    it.after("nothing");
    it.agent_plays();
    it.after("an agent's play");
    it.does(json!({"is": "play"}));
    it.after("a person's Play");
    it.quiet();
    it.agent_plays();
    it.after("an agent's play after a pause");
    it.quiet();
    let bass = |song: &mut OpenSong| {
        let records = song.stage().song().records();
        let is_bass = |id: &Id| records.name(*id) == Some("Bass");
        let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
        tracks.find(is_bass).expect("it's there").to_string()
    };
    let bass = it.owner.ask(bass).unwrap();
    it.does(json!({"is": "try_note", "track": bass, "pitch": 48, "velocity": 100, "note": 1}));
    it.after("a tried key");
    it.does(json!({"is": "let_go_note", "note": 1}));
    it.quiet();
    it.does(json!({"is": "try_sound", "sound": "saw", "velocity": 100, "note": 2}));
    it.after("a sound from the browser");
    it.does(json!({"is": "let_go_note", "note": 2}));
    it.quiet();
    it.does(json!({"is": "play"}));
    it.switch();
    it.after("another device");
    it.quiet();
    it.opens(json!({"is": "new_song", "name": "Another"}));
    it.after("a new song");
    it.opens(json!({"is": "open_song", "name": FIRST}));
    it.agent_plays();
    it.after("an agent's play in a song that was opened");
    it.does(json!({"is": "play"}));
    it.after("a person's Play there");
    (it, place)
}

#[test]
fn started_muted_every_sample_is_silence_whoever_plays_what() {
    let (muted, _place) = session(started_with("--muted"));
    let heard: Vec<_> = muted.heard.iter().filter(|(_, heard)| *heard).collect();
    assert!(heard.is_empty(), "it's heard after {heard:?}");
    let sound = muted.owner.ask(|song| song.how_are_you().sound);
    let sound = sound.unwrap().expect("it has a device");
    assert_eq!((sound.is_muted, sound.given), (true, None));
    assert!(sound.would_be.is_some(), "there was nothing to hear");
}

/// So the test above can fail: without the word, the same session is heard.
#[test]
fn the_same_without_that_word_is_heard() {
    let (aloud, _place) = session(started_with("--aloud"));
    let silent = aloud.heard.iter().filter(|(_, heard)| !heard);
    let silent: Vec<_> = silent.map(|(what, _)| *what).collect();
    assert_eq!(silent, ["nothing", "a new song"]);
}

/// Its devices are off the screen by then, so nobody could turn it down.
#[test]
fn what_rang_of_the_last_song_is_gone_once_another_is_open() {
    let place = Place::new();
    let mut it = Session::start(&place, started_with("--aloud"));
    it.hears(1);
    // So that its notes ring on for seconds.
    let long = |song: &mut OpenSong| {
        let nodes = song.stage().song().records().of(Kind::Node);
        let notes = nodes.filter(|(_, node)| node.get("is") == Some(&"notes".into()));
        let steps: Vec<Step> = notes
            .map(|(id, _)| Step::set(id, "set.release", 10_000.0))
            .collect();
        let person = Ask::person(By::new(&Who::new("p1"), 0, 1));
        song.edit(steps, person).unwrap();
    };
    it.owner.ask(long).unwrap();
    it.does(json!({"is": "play"}));
    it.hears(3);
    it.does(json!({"is": "pause"}));
    it.asks(5);
    assert!(it.asks(1), "nothing rings");
    it.opens(json!({"is": "new_song", "name": "Another"}));
    // Whatever was asked before it is over, and 5 ms.
    it.asks(2);
    assert!(!it.asks(100), "it rings on");
}

/// What's heard after each Play that starts the music: the first sound of all, one after a person's Pause, and the first in
/// another song that was opened.
fn each_play(plays: fn(&mut Session)) -> Vec<(&'static str, Vec<f32>)> {
    let place = Place::new();
    let mut it = Session::start(&place, started_with("--aloud"));
    it.hears(1);
    let mut all = vec![];
    plays(&mut it);
    all.push(("the first sound", it.hears(4)));
    it.does(json!({"is": "pause"}));
    it.hears(1);
    plays(&mut it);
    all.push(("after a person's Pause", it.hears(2)));
    it.quiet();
    it.opens(json!({"is": "new_song", "name": "Another"}));
    it.opens(json!({"is": "open_song", "name": FIRST}));
    it.hears(1);
    plays(&mut it);
    all.push(("in another song", it.hears(2)));
    all
}

/// Nothing is suddenly loud because nobody pressed Play: Volume, the quieter first second and all the rest are the same.
#[test]
fn an_agents_play_is_a_persons_sample_for_sample() {
    let persons = each_play(|it| it.does(json!({"is": "play"})));
    let agents = each_play(|it| it.agent_plays());
    let loudest = |sound: &[f32]| sound.iter().fold(0.0, |most: f32, x| most.max(x.abs()));
    for ((when, person), (_, agent)) in persons.iter().zip(&agents) {
        assert!(loudest(person) > 0.0, "{when}: there's nothing to hear");
        let differs = person.iter().zip(agent).position(|(a, b)| a != b);
        let most = (loudest(person), loudest(agent));
        assert_eq!(differs, None, "{when}: the loudest are {most:?}");
    }
    // The very first second is the quietest.
    let first = &agents[0].1;
    let (first, later) = (&first[..48_000], &first[3 * 96_000..]);
    assert!(loudest(first) < 0.5 * loudest(later));
}
