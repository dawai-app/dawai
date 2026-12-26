//! A node that fails while the song plays, from the player to what a window is told, and how a window has it start again.
use dawai::{Moves, OpenSong, Owner, test_song};
use serde_json::{Value as Json, json};
use song::{By, Id, Kind, Part, Step, Value, Who};
use stage::Ask;
use std::net::{Ipv4Addr, TcpListener};
use window::Window;

#[path = "../../link/tests/common/window.rs"]
mod window;

const SECRET: &str = "secret";

/// Breaks as long as its switch is on, and lets the sound through if not.
mod breaks_when_told {
    use kit::*;
    node! {
        id: "test_breaks", name: "Breaks", about: "Only for tests.", takes: [sound], gives: Sound,
        settings: { bad: Switch = true, "Whether it breaks."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            if set.bad.at(0) {
                io.sound = [Stereo::both(Wide::all(f32::NAN)); BLOCK];
            }
        }
    }
}

fn person() -> Ask {
    Ask::person(By::new(&Who::new("p1"), 0, 1))
}

/// One of those on the bass, where the sound goes through.
fn adds_one(open: &mut OpenSong) -> Id {
    let records = open.stage().song().records();
    let is_bass = |(id, _): &(Id, _)| records.name(*id) == Some("Bass");
    let (bass, _) = records.of(Kind::Track).find(is_bass).unwrap();
    let mute = records.own_node(bass, Part::Mute).unwrap();
    let (node, cable) = open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let is: [(&str, Value); 4] = [
        ("in", bass.into()),
        ("is", "test_breaks".into()),
        ("name", "Breaks".into()),
        ("on", true.into()),
    ];
    let ends: [(&str, Value); 3] = [
        ("from", node.into()),
        ("to", mute.into()),
        ("into", "sound".into()),
    ];
    let steps = vec![Step::make(node, is), Step::make(cable, ends)];
    open.edit(steps, person()).unwrap();
    node
}

fn goes_on(owner: &Owner) {
    let on = |open: &mut OpenSong| open.go_on(10_000, |_| {}).map_err(|why| why.to_string());
    owner.ask(on).unwrap().unwrap();
}

/// The next that the window is told of it, past other news.
fn told(window: &mut Window) -> Json {
    loop {
        let next = window.hear().expect("it's open");
        if next["is"] == "failed" {
            return next["failed"].clone();
        }
    }
}

#[test]
fn a_window_hears_each_time_a_node_fails_also_right_after_it_started_it_again() {
    let make = || OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let door = link::Door {
        secret: SECRET.into(),
        pages: vec![],
    };
    let hears = owner.clone();
    link::open(listener, door, move |heard| hears.window(heard)).unwrap();
    let mut window = Window::at(port, None).unwrap();
    let (_, whole) = window.greet(SECRET, None);
    assert_eq!(whole["failed"], json!([]));

    let id = owner.ask(adds_one).unwrap();
    let node = id.to_string();
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    goes_on(&owner);
    assert_eq!(told(&mut window), json!([{"node": node, "nth": 1}]));
    // One that connects later is told with the whole song.
    let (_, whole) = Window::at(port, None).unwrap().greet(SECRET, None);
    assert_eq!(whole["failed"], json!([{"node": node, "nth": 1}]));

    // It fails again at once.
    let restart = json!({"is": "restart", "node": node});
    window.asks(restart.clone());
    assert_eq!(told(&mut window), json!([]));
    goes_on(&owner);
    assert_eq!(told(&mut window), json!([{"node": node, "nth": 2}]));
    // Also if both came before anybody looked, and the list has the same node as before.
    let both = move |open: &mut OpenSong| {
        let by = By::new(&Who::new("p1"), 0, 1);
        let acts = vec![stage::Act::Restart { node: id }];
        let now = Some(stage::When::Now);
        open.performs("Start it again", acts, now, by).unwrap();
        open.go_on(10_000, |_| {}).unwrap();
    };
    owner.ask(both).unwrap();
    assert_eq!(told(&mut window), json!([{"node": node, "nth": 3}]));

    // While nothing plays that's answered and does nothing. Play makes everything begin anew, and the count goes on.
    let ask = window.asks(json!({"is": "pause"}));
    window.until(ask);
    let ask = window.asks(restart.clone());
    let all = window.until(ask);
    assert_eq!(all.last().unwrap()["is"], "answer", "{all:?}");
    assert!(all.iter().all(|one| one["is"] != "failed"), "{all:?}");
    // The new player has played a little ahead before anybody looks, so it has failed again by then: only the number says so.
    window.asks(json!({"is": "play"}));
    assert_eq!(told(&mut window), json!([{"node": node, "nth": 4}]));

    // Made well it runs, and nothing more is told.
    let well = move |open: &mut OpenSong| {
        let well = Step::set(id, "set.bad", false);
        open.edit(vec![well], person()).map(|_| ()).unwrap();
    };
    owner.ask(well).unwrap();
    goes_on(&owner);
    window.asks(restart.clone());
    assert_eq!(told(&mut window), json!([]));
    for _ in 0..3 {
        goes_on(&owner);
    }
    // One that isn't failed any more, or was never there, is no refusal.
    for node in [node.as_str(), "n9999"] {
        let ask = window.asks(json!({"is": "restart", "node": node}));
        let all = window.until(ask);
        assert_eq!(all.last().unwrap()["is"], "answer", "{all:?}");
        assert!(all.iter().all(|one| one["is"] != "failed"), "{all:?}");
    }
}
