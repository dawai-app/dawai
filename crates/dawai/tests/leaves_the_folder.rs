//! A helper that's left behind when dawai is killed doesn't keep the folder from the next dawai.

mod common;

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use common::{DAWAI, Dawai, Place, both, refused, send};
use dawai::folder;
use players::{Ask, Helper, Runner, To};

const LONG: Duration = Duration::from_secs(60);
/// Set for the copy of this test that stands in for dawai, to the folder it's to use.
const STANDS_IN: &str = "DAWAI_TEST_STANDS_IN";
const RAN: &str = "a player has run";

/// dawai itself runs no players yet. So a copy of this test takes the folder with dawai's own code, runs a player in
/// dawai's own helper, and is killed. The helper is held still, so it's certainly there when the next dawai starts.
#[test]
fn a_helper_left_behind_doesnt_keep_the_folder() {
    if let Some(data) = std::env::var_os(STANDS_IN) {
        stand_in(Path::new(&data));
    }
    let place = Place::new();
    let copy = Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "a_helper_left_behind_doesnt_keep_the_folder"])
        .arg("--nocapture")
        .env(STANDS_IN, place.at("data"))
        .env("HOME", place.at(""))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .expect("it starts");
    let mut first = Dawai::of(copy);
    let mut said = BufReader::new(first.child.stdout.take().expect("its output")).lines();
    assert!(said.any(|line| line.expect("it's text").contains(RAN)));

    let helper = Orphan(child_of(first.child.id()));
    assert!(send("STOP", helper.0));
    let words = both(&place.at("data"), (0, 0));
    let why = refused(&place, &words);
    assert!(why.contains("another dawai is already using"), "{why}");

    first.dies();
    let mut second = Dawai::start(&place, "data", (0, 0));
    assert!(
        send("0", helper.0),
        "the helper has gone, so this showed nothing"
    );
    second.stops("TERM");
}

fn stand_in(data: &Path) -> ! {
    let folder = folder::open(data).expect("the folder");
    folder.says("a stand-in").expect("it can write");
    let helper = Helper {
        program: DAWAI.into(),
        words: vec!["run-players".into()],
    };
    let runner = Runner::new(helper, LONG);
    let ask = Ask {
        to: To::Clip(vec![]),
        code: "function loop() { return [] }".into(),
        seed: 1,
        n: 1,
        bar: 1,
        beats: 4.0,
        key: "C".into(),
        tracks: Default::default(),
    };
    runner.play(1, ask);
    assert!(runner.wait(LONG).expect("an answer").went.is_ok());
    println!("{RAN}");
    loop {
        std::thread::park();
    }
}

/// A process someone else started, by its number. It's killed when this is dropped.
struct Orphan(u32);

impl Drop for Orphan {
    fn drop(&mut self) {
        send("KILL", self.0);
    }
}

fn child_of(parent: u32) -> u32 {
    let all = Command::new("ps")
        .args(["-A", "-o", "pid=,ppid="])
        .output()
        .expect("ps runs");
    String::from_utf8_lossy(&all.stdout)
        .lines()
        .find_map(|line| {
            let mut ids = line.split_whitespace().map(|id| id.parse().ok());
            let (id, its) = (ids.next()??, ids.next()??);
            (its == parent).then_some(id)
        })
        .expect("a helper")
}
