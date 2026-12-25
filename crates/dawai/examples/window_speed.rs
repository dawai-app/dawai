//! How long a window waits for a large song, and for one change: 30 tracks and 6,000 notes, and 20 steps in each of 300 drags
//! before, over a real connection.
//! `cargo run --release -p dawai --example window_speed`
use dawai::{Moves, OpenSong, Owner};
use link::Door;
use serde_json::json;
use song::{By, Id, Kind, Song, Step, Value, Who};
use stage::{Ask, When};
use std::net::{Ipv4Addr, TcpListener};
use std::time::{Duration, Instant};
use time::Ticks;

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

const TRACKS: usize = 30;
const CLIPS: usize = 10;
const NOTES: usize = 20; // in each clip
const DRAGS: usize = 300;

fn large() -> Song {
    let mut song = Song::new(translator::nodes());
    let by = || By::new(&Who::new("p1"), 0, 1);
    for n in 0..TRACKS {
        let (track, mut steps) =
            song.new_track(&format!("Track {n}"), 1 + n as i64 % 12, n as f64 + 1.0);
        for (is, name) in [("filter", "Filter"), ("compressor", "Compressor")] {
            let own: [(&str, Value); 4] = [
                ("in", track.into()),
                ("is", is.into()),
                ("name", name.into()),
                ("on", true.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Node), own));
        }
        for at in 0..CLIPS {
            let clip = song.new_id(Kind::Clip);
            let bars = Ticks::from_quarters(16.0);
            let own: [(&str, Value); 6] = [
                ("in", track.into()),
                ("name", format!("Clip {at}").into()),
                ("at", Ticks(bars.0 * at as i64).into()),
                ("for", bars.into()),
                ("loop", bars.into()),
                ("from", Ticks(0).into()),
            ];
            steps.push(Step::make(clip, own));
            for i in 0..NOTES {
                let own: [(&str, Value); 5] = [
                    ("in", clip.into()),
                    ("at", Ticks::from_quarters(i as f64 * 0.75).into()),
                    ("len", Ticks::from_quarters(0.5).into()),
                    ("pitch", (40 + (i * 7 % 40) as i64).into()),
                    ("vel", (60 + i as i64).into()),
                ];
                steps.push(Step::make(song.new_id(Kind::Note), own));
            }
        }
        song.edit(steps, by()).unwrap();
    }
    let all: Vec<Id> = song.records().of(Kind::Note).map(|(id, _)| id).collect();
    for n in 0..DRAGS {
        // Each note is dragged more than once, so most drags aren't the last to set theirs.
        let note = all[n * 7 % 100];
        for step in 0..20 {
            let louder = Step::set(note, "vel", 1 + (n * 31 + step) as i64 % 120);
            song.edit_group(&format!("drag {n}"), vec![louder], by())
                .unwrap();
        }
    }
    song
}

fn say(what: &str, mut all: Vec<Duration>) {
    all.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let (middle, slowest) = (all[all.len() / 2], all[all.len() - 1]);
    println!(
        "{what}: {:.2} ms, the slowest of {} {:.2} ms",
        ms(middle),
        all.len(),
        ms(slowest)
    );
}

fn main() {
    let song = large();
    println!("{} records", song.records().iter().count());
    let note: Id = song.records().of(Kind::Note).next().unwrap().0;
    let windows = dawai::windows("run".into(), &dawai::You::nobody());
    let owner = Owner::start(windows, move || OpenSong::new(song, Moves::Steps)).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let door = Door {
        secret: "secret".into(),
        pages: vec![],
    };
    let hears = owner.clone();
    link::open(listener, door, move |heard| hears.window(heard)).unwrap();

    // What the song's thread does for each new window, with the connection left out: nobody is there to read it.
    let (mut made, mut whole, mut first) = (vec![], vec![], vec![]);
    for n in 0..20 {
        // Another change each time, so that the text of the whole song isn't the one from before.
        let louder = Step::set(note, "vel", 1 + n as i64);
        let by = By::new(&Who::new("p1"), 0, 1);
        owner
            .ask(move |song| song.edit(vec![louder], Ask::person(by)).map(drop))
            .unwrap()
            .unwrap();
        made.push(
            owner
                .ask(|song| {
                    let started = Instant::now();
                    let mut out = vec![];
                    for (id, record) in song.stage().song().records().iter() {
                        song::saving::text::put_record(&mut out, id, record);
                    }
                    std::hint::black_box(out);
                    started.elapsed()
                })
                .unwrap(),
        );
        let started = Instant::now();
        let mut window = Window::at(port, None).unwrap();
        window.say(&json!({"is": "hello", "version": 1, "secret": "secret"}));
        window.hears("hello");
        window.hears("nodes");
        first.push(started.elapsed());
        let text = window.text().unwrap();
        whole.push(started.elapsed());
        assert!(text.starts_with(r#"{"is":"whole""#));
        if n == 0 {
            println!("the whole song is {} KB", text.len() / 1024);
        }
    }
    say("writing the records, on the song's thread", made);
    say("from connecting to hello and the nodes", first);
    say("from connecting to the whole song", whole);

    let mut window = Window::at(port, None).unwrap();
    window.greet("secret", None);
    let mut one = vec![];
    for n in 0..200 {
        let started = Instant::now();
        let steps = json!([{"set": note.to_string(), "field": "vel", "now": 30 + n % 90}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        let all = window.until(ask);
        one.push(started.elapsed());
        assert_eq!(all.last().unwrap()["is"], "change", "{all:?}");
    }
    say("one change, from asking to hearing it", one);

    // With more and more waiting to land, each change to the list sends all of it.
    owner.ask(|song| song.play()).unwrap().unwrap();
    for many in [100, 400] {
        let mut spent = vec![];
        let mut waiting = owner.ask(|song| song.stage().waiting().len()).unwrap();
        while waiting < many {
            let by = By::new(&Who::new("a2"), 0, 1);
            let ask = Ask::agent(by).at(When::AtBar(50));
            let louder = Step::set(note, "vel", 1 + waiting as i64 % 120);
            owner
                .ask(move |song| song.edit(vec![louder], ask).map(drop))
                .unwrap()
                .unwrap();
            // It's answered once the look after that edit is over.
            let started = Instant::now();
            waiting = owner.ask(|song| song.stage().waiting().len()).unwrap();
            spent.push(started.elapsed());
        }
        spent.drain(..spent.len() / 2);
        say(
            &format!("telling the windows of one more, with {many} waiting"),
            spent,
        );
        let mut late = Window::at(port, None).unwrap();
        let whole = late.greet("secret", None).1;
        println!(
            "the waiting list is {} KB",
            whole["waiting"].to_string().len() / 1024
        );
    }
}
