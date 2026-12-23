//! Nothing a player does gets past its limits, and the next player always runs.

mod attempts;

use std::ffi::OsString;
use std::process::{Command, Stdio};
use std::thread::{scope, sleep};
use std::time::{Duration, Instant};

use attempts::ATTEMPTS;
use players::{Ask, Helper, Runner, Stopped};
use serde_json::json;

const HELPER: &str = env!("CARGO_BIN_EXE_player-helper");
/// Far longer than anything here takes, so a busy computer changes nothing. It isn't waited for.
const LONG: Duration = Duration::from_secs(60);

fn helper() -> Helper {
    Helper {
        program: HELPER.into(),
        words: vec![],
    }
}

/// A helper started by the shell, which can do something first.
fn shell(script: &str) -> Helper {
    let words = ["-c", script, "sh", HELPER].map(OsString::from);
    Helper {
        program: "/bin/sh".into(),
        words: words.into(),
    }
}

fn ask(inside: &str) -> Ask {
    let code = format!("function loop({{n, random, notes, tracks}}) {{\n{inside}\n}}");
    Ask {
        code,
        seed: 1,
        n: 7,
        beats: 4.0,
        key: "C major".into(),
        notes: vec![],
        tracks: vec![],
    }
}

fn went(runner: &Runner, inside: &str) -> Result<serde_json::Value, Stopped> {
    runner.ask(0, ask(inside));
    runner.wait(LONG).expect("an answer").went
}

/// A folder for this test, and a file in it.
fn file(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("dawai-players-{}-{name}", std::process::id()))
}

fn signal(name: &str, process: &str) -> bool {
    let kill = Command::new("kill")
        .args([name, process])
        .stderr(Stdio::null())
        .status();
    kill.expect("kill runs").success()
}

fn soon(what: &str, mut happened: impl FnMut() -> bool) {
    let since = Instant::now();
    while !happened() {
        assert!(since.elapsed() < LONG, "{what}");
        sleep(Duration::from_millis(5));
    }
}

/// The process id a shell helper wrote in this file.
fn process_in(file: &std::path::Path) -> String {
    let mut process = String::new();
    soon("the helper says which process it is", || {
        process = std::fs::read_to_string(file).unwrap_or_default();
        process.ends_with('\n')
    });
    process.trim().into()
}

#[test]
fn every_attempt_fails_and_the_next_player_runs() {
    let at_once = 4;
    scope(|s| {
        for part in 0..at_once {
            s.spawn(move || {
                let runner = Runner::new(helper(), LONG);
                for (name, code) in ATTEMPTS.iter().skip(part).step_by(at_once) {
                    let attempt = went(&runner, code);
                    assert!(
                        matches!(attempt, Err(Stopped::Failed { .. })),
                        "{name}: {attempt:?}"
                    );
                    assert_eq!(went(&runner, "return [n]"), Ok(json!([7])), "after {name}");
                }
            });
        }
    });
}

#[test]
fn only_the_player_that_failed_is_stopped() {
    let runner = Runner::new(helper(), LONG);
    // All asked before any has run, with a good one just before each bad one.
    let stuck = "[].reverse.call({length: 2**53-1})";
    for (id, code) in ["return [1]", stuck, "return [3]", "null.x", "return [5]"]
        .into_iter()
        .enumerate()
    {
        runner.ask(id as u64, ask(code));
    }
    for id in 0..5 {
        let answer = runner.wait(LONG).expect("an answer");
        assert_eq!(answer.id, id);
        match id {
            1 | 3 => assert!(
                matches!(answer.went, Err(Stopped::Failed { .. })),
                "{id}: {:?}",
                answer.went
            ),
            _ => assert_eq!(answer.went, Ok(json!([id + 1]))),
        }
    }
}

#[test]
fn a_failure_says_which_line() {
    let runner = Runner::new(helper(), LONG);
    let failure = |code: &str| {
        let Err(Stopped::Failed { message, line }) = went(&runner, code) else {
            panic!("{code} didn't fail")
        };
        (message, line)
    };
    // The function's first line is 1, so these are on line 3.
    for (code, says) in [("\nnotes.x.y", "undefined"), ("\nlet let = ;", "let")] {
        let (message, line) = failure(code);
        assert!(message.contains(says), "{code}: {message}");
        assert_eq!(line, Some(3), "{code}: {message}");
    }
    // One that never ends gives the last place the engine knew, which is in the loop or before it.
    let (message, line) = failure("\nwhile (true) {\n[].slice()\n}\nn");
    let line = line.expect("a line");
    assert!((1..=5).contains(&line), "{line}");
    assert!(
        message.ends_with(&format!("The last place known is line {line}.")),
        "{message}"
    );
}

/// The helper is paused, which is what a very busy computer does to it, only longer.
#[test]
fn a_busy_computer_never_fails_a_good_player() {
    let file = file("busy");
    let script = format!("echo $$ > '{}'; exec \"$1\"", file.display());
    let runner = Runner::new(shell(&script), LONG);
    assert_eq!(went(&runner, "return [n]"), Ok(json!([7])));
    let process = process_in(&file);
    assert!(signal("-STOP", &process));
    runner.ask(0, ask("return [n]"));
    // Longer than both limits on processor time.
    assert!(
        runner.wait(Duration::from_millis(250)).is_none(),
        "it answered while paused"
    );
    assert!(signal("-CONT", &process));
    assert_eq!(runner.wait(LONG).expect("an answer").went, Ok(json!([7])));

    // And with less patience it's late, which isn't a failure.
    let _ = std::fs::remove_file(&file);
    let runner = Runner::new(shell(&script), Duration::from_millis(100));
    runner.ask(0, ask("return [n]"));
    let process = process_in(&file);
    let first = runner.wait(LONG).expect("an answer").went;
    assert!(!matches!(first, Err(Stopped::Failed { .. })), "{first:?}");
    if first.is_ok() {
        assert!(signal("-STOP", &process));
        assert!(matches!(went(&runner, "return [n]"), Err(Stopped::Late(_))));
    }
    let _ = std::fs::remove_file(&file);
}

#[test]
fn asking_never_waits_for_a_helper() {
    // It says it's ready, then never reads. So what's sent fills the pipe, and stays there.
    let runner = Runner::new(shell("echo ready; exec sleep 60"), LONG);
    let since = Instant::now();
    let long = format!("return [1] /* {} */", "x".repeat(1 << 20));
    for id in 0..20 {
        runner.ask(id, ask(&long));
        assert!(runner.answer().is_none());
    }
    drop(runner);
    assert!(since.elapsed() < LONG / 4, "took {:?}", since.elapsed());
}

#[test]
fn a_helper_that_says_too_much_is_ended() {
    let runner = Runner::new(shell("echo ready; exec tr '\\0' x < /dev/zero"), LONG);
    let Err(Stopped::Failed { message, .. }) = went(&runner, "return []") else {
        panic!("it didn't fail")
    };
    assert!(message.contains("more than 1 MB"), "{message}");
}

#[test]
fn a_helper_that_cant_start_makes_players_late_and_says_why() {
    let missing = Helper {
        program: "/no/such/program".into(),
        words: vec![],
    };
    for helper in [missing, shell("exit 1"), shell("echo hello; exec sleep 60")] {
        let went = went(&Runner::new(helper, LONG), "return []");
        let Err(Stopped::Late(why)) = went else {
            panic!("{went:?}")
        };
        assert!(
            why.starts_with("The helper that runs players can't be started: "),
            "{why}"
        );
    }
}

/// The helper is stuck inside one of the engine's own functions, or has nothing to do.
#[test]
fn a_helper_goes_when_dawai_is_killed() {
    for code in ["[].reverse.call({length: 2**53-1})", "return []"] {
        let code = format!("function loop() {{ {code} }}");
        // The small dawai's helper is the only child it has.
        let mut dawai = Command::new(HELPER)
            .args(["ask", &code])
            .spawn()
            .expect("it starts");
        let mut helper = String::new();
        soon("it has a helper", || {
            let children = Command::new("pgrep")
                .args(["-P", &dawai.id().to_string()])
                .output()
                .expect("pgrep runs");
            helper = String::from_utf8_lossy(&children.stdout).trim().into();
            !helper.is_empty()
        });
        dawai.kill().expect("it's killed");
        dawai.wait().expect("it's gone");
        soon("the helper goes too", || !signal("-0", &helper));
    }
}

#[test]
fn nothing_is_remembered_and_the_same_seed_repeats() {
    let runner = Runner::new(helper(), LONG);
    let mut counts = ask(
        "return [++count, globalThis.kept = (globalThis.kept || 0) + 1, random(), Math.random()]",
    );
    counts.code.insert_str(0, "let count = 0;");
    let mut answers = vec![];
    for (seed, n) in [(1, 1), (1, 1), (2, 1), (1, 2)] {
        runner.ask(
            0,
            Ask {
                seed,
                n,
                ..counts.clone()
            },
        );
        answers.push(runner.wait(LONG).expect("an answer").went.expect("it runs"));
    }
    assert_eq!(answers[0], answers[1]);
    assert!(
        answers.iter().all(|x| x[0] == 1 && x[1] == 1),
        "{answers:?}"
    );
    assert_ne!(answers[0][2], answers[2][2]);
    assert_ne!(answers[0][2], answers[3][2]);
}

#[test]
fn there_is_no_clock() {
    let runner = Runner::new(helper(), LONG);
    let there = "return ['Date', 'performance', 'WeakRef', 'FinalizationRegistry', 'setTimeout', 'require', 'process', \
                 'fetch', 'std', 'os'].filter(x => x in globalThis)";
    assert_eq!(went(&runner, there), Ok(json!([])));
}
