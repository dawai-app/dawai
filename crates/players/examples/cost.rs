//! What players cost, and how fast one that never ends is stopped. Takes under a minute:
//!
//! cargo run --release -p players --example cost
//!
//! With `-- busy` it does something else: it keeps every processor busy for a second or two, and shows that ordinary
//! players still run. Ask before you do that on a computer others are using.

#[path = "../tests/attempts/mod.rs"]
mod attempts;

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{available_parallelism, scope};
use std::time::{Duration, Instant};

use attempts::ATTEMPTS;
use players::{Ask, Gave, Helper, Note, Runner, Stopped, To, help};

const LONG: Duration = Duration::from_secs(20);
const GOOD: &str = "return {}";
/// From plan/evidence/experiments/seven-tools/jobs.md: an ordinary player for a whole song.
const RESTLESS: &str = "function loop({n, random, tracks}) { const busy = n % 4 == 0; return { \
    Drums: tracks.Drums.filter(x => x.pitch != 42 || random() > 0.25), \
    Bass: tracks.Bass.map(x => ({...x, pitch: x.pitch + (busy && random() > 0.5 ? 12 : 0), velocity: x.velocity - Math.floor(random() * 15)})), \
    Chords: tracks.Chords.map(x => ({...x, at: x.at + (n % 2) * 0.5, length: x.length - 0.5})) } }";

fn runner() -> Runner {
    let program = std::env::current_exe().expect("this program has a path");
    Runner::new(
        Helper {
            program,
            words: vec!["helper".into()],
        },
        LONG,
    )
}

fn ask(inside: &str) -> Ask {
    let code = format!("function loop({{n}}) {{ {inside} }}");
    Ask {
        to: To::Song,
        code,
        seed: 1,
        n: 1,
        bar: 1,
        beats: 16.0,
        key: "C".into(),
        tracks: Default::default(),
    }
}

/// Four bars of three tracks: 208 notes.
fn ordinary(id: u64) -> Ask {
    let notes = |count: u32, pitch: f64| -> Vec<Note> {
        let apart = 16.0 / count as f64;
        (0..count)
            .map(|i| Note {
                at: i as f64 * apart,
                pitch,
                length: apart,
                velocity: 96.0,
            })
            .collect()
    };
    let tracks = vec![
        ("Drums".into(), notes(128, 42.0)),
        ("Bass".into(), notes(64, 36.0)),
        ("Chords".into(), notes(16, 60.0)),
    ];
    Ask {
        to: To::Song,
        code: RESTLESS.into(),
        seed: id,
        n: id,
        bar: 1,
        beats: 16.0,
        key: "F minor".into(),
        tracks: tracks.into(),
    }
}

fn timed(runner: &Runner, ask: Ask) -> (Duration, Result<Gave, Stopped>) {
    let since = Instant::now();
    runner.play(0, ask);
    let answer = runner.wait(LONG).expect("an answer");
    (since.elapsed(), answer.went)
}

fn show(what: &str, mut times: Vec<Duration>) {
    times.sort();
    let ms = |x: Duration| x.as_secs_f64() * 1000.0;
    let (middle, most) = (times[times.len() / 2], times[times.len() - 1]);
    println!(
        "{what:<58} {:8.2} ms, at most {:8.2} ms, of {}",
        ms(middle),
        ms(most),
        times.len()
    );
}

/// The memory this program's helper has now, and the most it had where that's known (Linux), in KB.
fn memory() -> String {
    let run = |program: &str, words: &[&str]| {
        let out = Command::new(program).args(words).output().expect("it runs");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let children = run(
        "pgrep",
        &["-P", &std::process::id().to_string(), "-f", "helper"],
    );
    let helper = children.lines().next().unwrap_or_default();
    let most = std::fs::read_to_string(format!("/proc/{helper}/status")).unwrap_or_default();
    let most = most
        .lines()
        .find(|x| x.starts_with("VmHWM"))
        .unwrap_or("the most isn't known here")
        .to_string();
    format!(
        "{} KB now, {most}",
        run("ps", &["-o", "rss=", "-p", helper])
    )
}

fn ten(runner: &Runner) -> Duration {
    let since = Instant::now();
    (0..10).for_each(|id| runner.play(id, ordinary(id)));
    for _ in 0..10 {
        let answer = runner.wait(LONG).expect("an answer");
        assert!(
            answer.went.is_ok(),
            "an ordinary player failed: {:?}",
            answer.went
        );
    }
    since.elapsed()
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => cost(),
        Some("busy") => busy(),
        Some(_) => help(),
    }
}

fn cost() {
    show(
        "Starting a helper, and one tiny loop",
        (0..30).map(|_| timed(&runner(), ask(GOOD)).0).collect(),
    );
    let one = runner();
    timed(&one, ask(GOOD)).1.expect("a good player runs");
    show(
        "One tiny loop, already started",
        (0..300).map(|_| timed(&one, ask(GOOD)).0).collect(),
    );
    println!("Its memory: {}", memory());
    show(
        "Ten ordinary players, 208 notes in for each",
        (0..100).map(|_| ten(&one)).collect(),
    );
    println!("Its memory: {}", memory());
    timed(
        &one,
        ask("const a = []; while (a.length < 700) a.push(new Array(1000).fill(1)); return {}"),
    )
    .1
    .expect("it stays within the limit");
    println!("Its memory, after one that took about 11 MB: {}", memory());

    println!("\nEach attempt, and how long until it was stopped:");
    let (mut stopped, mut next, mut wrong) = (vec![], vec![], 0);
    for (name, code) in ATTEMPTS {
        let (took, went) = timed(&one, ask(code));
        stopped.push(took);
        let (after, good) = timed(&one, ask(GOOD));
        next.push(after);
        let bad = good.is_err() || matches!(went, Ok(_) | Err(Stopped::Late(_)));
        wrong += bad as u32;
        println!(
            "{name:<24} {:7.1} ms  {}{went:?}",
            took.as_secs_f64() * 1000.0,
            if bad { "NOT STOPPED " } else { "" }
        );
    }
    println!("{} attempts, {wrong} not as they should be", ATTEMPTS.len());
    show("Until it's stopped", stopped);
    show("The next player, in a new helper", next);
}

/// Twice as many busy threads as the computer has processors.
fn busy() {
    let one = runner();
    timed(&one, ask(GOOD)).1.expect("a good player runs");
    let busy = AtomicBool::new(true);
    let threads = 2 * available_parallelism().map_or(8, |n| n.get());
    scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while busy.load(Ordering::Relaxed) {
                    std::hint::spin_loop()
                }
            });
        }
        println!("With {threads} busy threads beside it:");
        show("Ten ordinary players", (0..20).map(|_| ten(&one)).collect());
        let stuck = || timed(&one, ask("[].reverse.call({length: 2**53-1})")).0;
        show(
            "Until a stuck one is stopped",
            (0..3).map(|_| stuck()).collect(),
        );
        busy.store(false, Ordering::Relaxed);
    });
}
