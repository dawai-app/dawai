//! That the Mac can't keep up with the song, from what's counted at the sound device to what a window and an agent are told.
use common::Place;
use dawai::{Moves, OpenSong, Owner, test_song};
use device::Pretend;
use mac::{Out, Speakers};
use serde_json::{Value, json};
use song::{By, Id, Step, Who};
use std::net::{Ipv4Addr, TcpListener};
use std::time::{Duration, Instant};
use window::Window;

#[path = "common/agent.rs"]
mod agent;
#[path = "common/mod.rs"]
mod common;
#[path = "../../mac/tests/common/mod.rs"]
mod device;
#[path = "../../link/tests/common/window.rs"]
mod window;

const SECRET: &str = "secret";

/// The device has been open for nearly two seconds, with nothing to play.
fn silence(device: &Pretend) {
    for _ in 0..37 {
        device.ask(2_400, 2);
    }
}

struct Running {
    device: Pretend,
    owner: Owner,
    window: Window,
    began: Instant,
    seconds: u32,
}

impl Running {
    /// What's looked at once a second, but with only a tenth of a second of sound. This many times the device went on without us in
    /// it. The clock is the test's own, so the song's thread, which goes by the real one, never looks.
    fn second(&mut self, skips: usize) -> Value {
        for _ in 0..skips {
            self.device.ask(480, 2);
            self.device.skip(480.0);
        }
        self.device.ask(4_800, 2);
        self.seconds += 1;
        let now = self.began + Duration::from_secs(60 + u64::from(self.seconds));
        let how = move |song: &mut OpenSong| {
            song.looks_how_busy(now);
            dawai::outside::answer(song, r#"{"do":"how are you"}"#)
        };
        let how: Value = serde_json::from_str(&self.owner.ask(how).unwrap()).unwrap();
        how["busy"].clone()
    }

    /// The next that the window is told of it, past other news.
    fn hears_busy(&mut self) -> Value {
        loop {
            let next = self.window.hear().expect("it's open");
            if next["is"] == "busy" {
                return next["busy"].clone();
            }
        }
    }

    fn warns_as_if(&self, part: f64) {
        let part = move |song: &mut OpenSong| song.warns_as_if(part);
        self.owner.ask(part).unwrap();
    }
}

#[test]
fn a_window_and_an_agent_are_told_that_the_mac_cant_keep_up_and_why() {
    let place = Place::new();
    let device = Pretend::with(1, 48_000);
    device.world().settles = true;
    let out = Out {
        db: 0.0,
        rises: Duration::ZERO,
        eases: Duration::ZERO,
        muted: false,
    };
    let moves = Moves::Speakers(Speakers::open(device.clone(), out).unwrap());
    let make = || OpenSong::new(test_song(1).unwrap(), moves);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    let port = |listener: &TcpListener| listener.local_addr().unwrap().port();
    let listener = || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let (windows, agents) = (listener(), listener());
    let (window_port, agents_port) = (port(&windows), port(&agents));
    let door = link::Door {
        secret: SECRET.into(),
        pages: vec![],
    };
    let hears = owner.clone();
    link::open(windows, door, move |heard| hears.window(heard)).unwrap();
    let folder = dawai::folder::open(&place.at("data")).unwrap();
    dawai::agents::open(&folder, agents, owner.clone()).unwrap();
    let key = agent::key(&place);
    let look = || {
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "look", "arguments": {}}});
        let (_, body) = agent::post(agents_port, &key, "", &call);
        let reply: Value = serde_json::from_str(&body).unwrap();
        let text = reply["result"]["content"][0]["text"].as_str().unwrap();
        let line = text.lines().find(|line| line.contains("breaking up"));
        line.map(String::from)
    };
    let mut window = Window::at(window_port, None).unwrap();
    let (_, whole) = window.greet(SECRET, None);
    assert_eq!(whole["busy"], Value::Null);
    let began = Instant::now();
    let mut it = Running {
        device,
        owner,
        window,
        began,
        seconds: 0,
    };
    silence(&it.device);
    it.owner.ask(OpenSong::play_aloud).unwrap().unwrap();

    // As if there were next to no time. The first look has nothing to compare with, the second one begins before the device has been
    // open for two seconds, and then it takes two.
    it.warns_as_if(1e-7);
    for _ in 0..3 {
        assert_eq!(it.second(0), Value::Null, "after {} s", it.seconds);
    }
    assert_eq!(look(), None);
    let busy = it.second(0);
    assert_eq!(busy["how"], "breaking", "{busy}");
    let tracks = busy["tracks"].as_array().unwrap().clone();
    assert!((1..=3).contains(&tracks.len()), "{busy}");
    let ids: Vec<&Value> = tracks.iter().map(|track| &track["id"]).collect();
    let told = it.hears_busy();
    assert_eq!(told, json!({"how": "breaking", "tracks": ids}));
    let said = look().unwrap();
    let first = tracks[0]["name"].as_str().unwrap();
    assert!(
        said.starts_with(&format!(
            "The sound is breaking up, because this Mac can't keep up with the song. {first}"
        )),
        "{said}"
    );
    // Later it names the same ones, but for one that's gone.
    let names = it.second(0);
    assert_eq!(names["tracks"], json!(tracks));

    // Now there's plenty, and it's over after five seconds of that.
    it.warns_as_if(1e9);
    for _ in 0..4 {
        assert_eq!(it.second(0)["how"], "breaking");
    }
    assert_eq!(it.second(0), Value::Null);
    assert_eq!(it.hears_busy(), Value::Null);
    assert_eq!(look(), None);

    // The device goes on without us, while the song takes hardly any time.
    assert_eq!(it.second(1), Value::Null, "once is nothing");
    assert_eq!(it.second(1), json!({"how": "not_the_song", "tracks": []}));
    assert_eq!(it.hears_busy()["how"], "not_the_song");
    let said = look().unwrap();
    assert!(said.contains("not because of the song"), "{said}");
}

/// Which track uses the most depends on the computer. So this only goes by what's named, and its order is tested with the rule.
#[test]
fn a_track_thats_removed_isnt_named_any_more() {
    let device = Pretend::with(1, 48_000);
    let out = Out {
        db: 0.0,
        rises: Duration::ZERO,
        eases: Duration::ZERO,
        muted: false,
    };
    let moves = Moves::Speakers(Speakers::open(device.clone(), out).unwrap());
    let mut open = OpenSong::new(test_song(1).unwrap(), moves);
    silence(&device);
    open.warns_as_if(1e-7);
    open.play_aloud().unwrap();
    let began = Instant::now();
    for second in 0..7 {
        device.ask(4_800, 2);
        open.wake();
        open.looks_how_busy(began + Duration::from_secs(second));
    }
    let named = open.is_busy().unwrap().tracks;
    let records = open.stage().song().records();
    let is_plain = |id: &&Id| records.name(**id) != Some("Master");
    let track = *named.iter().find(is_plain).unwrap();
    let person = stage::Ask::person(By::new(&Who::new("p1"), 0, 1));
    open.edit(vec![Step::Remove(track)], person).unwrap();
    let left: Vec<Id> = named.into_iter().filter(|id| *id != track).collect();
    assert_eq!(open.is_busy().unwrap().tracks, left);
    // Closing it would wait half a second for a device that nobody asks any more.
    std::mem::forget(open);
}
