//! Nothing a player does gets past its limits, and the next player always runs.

mod attempts;
mod common;

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::{scope, sleep};
use std::time::{Duration, Instant};

use attempts::ATTEMPTS;
use common::{HELPER, LONG, ask, helper, number, out_of_time, run, text, went, why};
use players::{Ask, Helper, Runner, Stopped};
use serde_json::json;

/// A helper started by the shell, which can do something first.
fn shell(script: &str) -> Helper {
    let words = ["-c", script, "sh", HELPER].map(OsString::from);
    Helper {
        program: "/bin/sh".into(),
        words: words.into(),
    }
}

/// A file only this test uses.
fn file(name: &str) -> PathBuf {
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
fn process_in(file: &Path) -> String {
    let mut process = String::new();
    soon("the helper says which process it is", || {
        process = std::fs::read_to_string(file).unwrap_or_default();
        process.ends_with('\n')
    });
    process.trim().into()
}

/// One attempt for each way of being stopped, so that ./check quick stays quick.
const TELLING: &[&str] = &[
    "sort_callback",
    "regex",
    "recursion",
    "memory_catch",
    "proxy_recursion",
    "reverse_len",
    "gives_huge_text",
    "message_never_ends",
];

#[test]
fn one_attempt_of_each_kind_fails_and_the_next_player_runs() {
    let telling: Vec<_> = ATTEMPTS
        .iter()
        .filter(|(name, _)| TELLING.contains(name))
        .collect();
    assert_eq!(telling.len(), TELLING.len());
    all_fail(&telling);
}

/// It uses over 4 s of processor time, so ./check full runs it, in checks/full/players-are-stopped.
#[test]
#[ignore = "./check full runs it"]
fn every_attempt_fails_and_the_next_player_runs() {
    all_fail(&ATTEMPTS.iter().collect::<Vec<_>>());
}

fn all_fail(attempts: &[&(&str, &str)]) {
    let at_once = 4;
    scope(|s| {
        for part in 0..at_once {
            s.spawn(move || {
                let runner = Runner::new(helper(), LONG);
                for (name, code) in attempts.iter().skip(part).step_by(at_once) {
                    let message = match went(&runner, code) {
                        Err(stopped @ (Stopped::Failed { .. } | Stopped::OutOfTime { .. })) => {
                            stopped.to_string()
                        }
                        other => panic!("{name} wasn't stopped: {other:?}"),
                    };
                    // One that finished by itself shows nothing about stopping.
                    let stopped = !message.is_empty() && !message.contains("gave nothing back");
                    assert!(stopped, "{name}: {message}");
                    assert_eq!(went(&runner, "return n"), number(7.0), "after {name}");
                }
            });
        }
    });
}

#[test]
fn one_thats_let_go_before_its_turn_never_runs() {
    let runner = Runner::new(helper(), LONG);
    // It takes a while, so the others are still waiting.
    runner.play(0, ask("while (true);"));
    runner.play(1, ask("return 1"));
    runner.play(2, ask("return 2"));
    runner.let_go(1);
    // That one isn't there, and this one has never been.
    runner.let_go(7);
    let mut all: Vec<_> = (0..3).map(|_| runner.wait(LONG).unwrap()).collect();
    all.sort_by_key(|answer| answer.id);
    let went: Vec<_> = all.into_iter().map(|answer| answer.went).collect();
    assert!(
        matches!(went[0], Err(Stopped::OutOfTime { .. })),
        "{went:?}"
    );
    assert_eq!(went[1], Err(Stopped::LetGo));
    assert_eq!(went[2], number(2.0));
}

#[test]
fn only_the_player_that_failed_is_stopped() {
    let runner = Runner::new(helper(), LONG);
    // All asked before any has run, with a good one just before each bad one.
    let stuck = "[].reverse.call({length: 2**53-1})";
    for (id, code) in ["return 0", stuck, "return 2", "null.x", "return 4"]
        .into_iter()
        .enumerate()
    {
        runner.play(id as u64, ask(code));
    }
    for id in 0..5 {
        let answer = runner.wait(LONG).expect("an answer");
        assert_eq!(answer.id, id);
        match id {
            1 => drop(out_of_time(answer.went)),
            3 => drop(why(answer.went)),
            _ => assert_eq!(answer.went, number(id as f64)),
        }
    }
}

#[test]
fn what_plays_goes_before_what_is_only_tried() {
    // The first helper says it's ready, then does nothing until this file is there. The next ones are real.
    let file = file("asked");
    let wait =
        "[ -e \"$2\" ] && exec \"$1\"; echo ready; while [ ! -e \"$2\" ]; do sleep 0.01; done";
    let mut first = shell(wait);
    first.words.push(file.clone().into());
    let runner = Runner::new(first, LONG);
    runner.play(0, ask("return n"));
    (1..4).for_each(|id| runner.try_out(id, ask("return n")));
    (4..7).for_each(|id| runner.play(id, ask("return n")));
    std::fs::write(&file, "").expect("it's written");
    let order: Vec<_> = (0..7)
        .map(|_| runner.wait(LONG).expect("an answer").id)
        .collect();
    assert_eq!(order, [0, 4, 5, 6, 1, 2, 3]);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_failure_says_which_line() {
    let runner = Runner::new(helper(), LONG);
    for (code, says) in [
        ("\nnotes.x.y", "undefined"),
        ("\nlet let = ;", "let"),
        ("\nthrow new Error('no')", "no"),
    ] {
        let (message, line) = why(went(&runner, code));
        assert!(message.contains(says), "{code}: {message}");
        assert_eq!(line, Some(3), "{code}: {message}");
    }
    // One that never ends gives the last place the engine knew, which is in the loop or before it.
    let (message, line) = out_of_time(went(&runner, "\nwhile (true) {\n[].slice()\n}\nn"));
    let line = line.expect("a line");
    assert!((1..=5).contains(&line), "{line}");
    let says = "It used 50 ms without finishing, so it was stopped. The last place known is line";
    assert_eq!(message, format!("{says} {line}."));
    // And none when the helper had to end itself.
    let stuck = out_of_time(went(&runner, "[].reverse.call({length: 2**53-1})"));
    assert_eq!(
        stuck,
        (
            "It used 50 ms without finishing, so it was stopped.".into(),
            None
        )
    );
    for unsaid in ["throw new Error()", "throw new Error('\\ud800')"] {
        let (message, line) = why(went(&runner, unsaid));
        assert!(
            message.starts_with("It failed without saying why."),
            "{unsaid}: {message}"
        );
        assert_eq!(line, Some(2), "{unsaid}");
    }
    // When there's no memory left to make an error with, the engine throws null.
    assert!(
        why(went(&runner, "throw null"))
            .0
            .ends_with("needed more than 16 MB of memory.")
    );
}

/// In big blocks that are never filled, which take next to no time. Filling the memory bit by bit can use up the time first
/// on a busy computer, where the same work takes more processor time.
#[test]
fn a_player_can_use_16_mb_and_no_more() {
    let runner = Runner::new(helper(), LONG);
    let block = |mb: usize| format!("return new ArrayBuffer({mb} * 2 ** 20).byteLength / 2 ** 20");
    assert_eq!(went(&runner, &block(15)), number(15.0));
    let adding_up = "const all = []; while (true) all.push(new ArrayBuffer(2 ** 20))";
    for code in [&block(16), adding_up] {
        let (message, line) = why(went(&runner, code));
        assert!(
            message.ends_with("needed more than 16 MB of memory."),
            "{code}: {message}"
        );
        assert_eq!(line, Some(2), "{code}");
    }
}

/// One of the engine's own functions, which nothing interrupts, that ends by itself between the two limits.
#[test]
fn finishing_after_the_limit_is_too_long_too() {
    let runner = Runner::new(helper(), LONG);
    // How many letters take that long depends on the computer, so it looks for a number between too few and too many.
    // How busy it is changes that on the way, so when there's nothing left between them it starts again.
    let all = (0, 8_000_000);
    let (mut few, mut many) = all;
    for _ in 0..200 {
        if many - few < 1000 {
            (few, many) = all;
        }
        let letters = (few + many) / 2;
        let went = went(
            &runner,
            &format!("return 'a'.repeat({letters}).replaceAll('a', '').length"),
        );
        if went == number(0.0) {
            few = letters;
            continue;
        }
        let (message, _) = out_of_time(went);
        if message == "It used more than 50 ms, which is the most a loop may use." {
            return;
        }
        // This many took over 100 ms, and the helper ended itself.
        assert_eq!(
            message, "It used 50 ms without finishing, so it was stopped.",
            "{letters} letters"
        );
        many = letters;
    }
    panic!(
        "nothing that finished late was refused: {few} letters were fine, and {many} ended the helper"
    );
}

/// The helper is paused, which is what a very busy computer does to it, only longer.
#[test]
fn a_busy_computer_never_fails_a_good_player() {
    let file = file("busy");
    let script = format!("echo $$ > '{}'; exec \"$1\"", file.display());
    let runner = Runner::new(shell(&script), LONG);
    assert_eq!(went(&runner, "return n"), number(7.0));
    let process = process_in(&file);
    assert!(signal("-STOP", &process));
    runner.play(0, ask("return n"));
    // Longer than both limits on processor time.
    assert!(
        runner.wait(Duration::from_millis(250)).is_none(),
        "it answered while paused"
    );
    assert!(signal("-CONT", &process));
    assert_eq!(runner.wait(LONG).expect("an answer").went, number(7.0));

    // And with less patience it's late, which isn't a failure.
    let _ = std::fs::remove_file(&file);
    let runner = Runner::new(shell(&script), Duration::from_millis(100));
    runner.play(0, ask("return n"));
    let process = process_in(&file);
    let first = runner.wait(LONG).expect("an answer").went;
    assert!(matches!(first, Ok(_) | Err(Stopped::Late(_))), "{first:?}");
    if first.is_ok() {
        assert!(signal("-STOP", &process));
        assert!(matches!(went(&runner, "return n"), Err(Stopped::Late(_))));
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
        runner.play(id, ask(&long));
        assert!(runner.answer().is_none());
    }
    drop(runner);
    assert!(since.elapsed() < LONG / 4, "took {:?}", since.elapsed());
}

#[test]
fn a_helper_that_says_too_much_is_ended() {
    // One never stops, and one says 2 MB and then nothing, so only counting what's read ends that.
    let endless = "echo ready; exec tr '\\0' x < /dev/zero";
    let two = "echo ready; head -c 2000000 /dev/zero | tr '\\0' x; exec sleep 60";
    for script in [endless, two] {
        let (message, _) = why(went(&Runner::new(shell(script), LONG), "return n"));
        assert_eq!(message, "It gave back more than 1 MB.", "{script}");
    }
}

/// It took too long to get ready, or something else killed it. The player is late, and isn't stopped for it.
#[test]
fn a_helper_that_ends_for_another_reason_only_makes_the_player_late() {
    for ends in ["exit 76", "kill -9 $$"] {
        let went = went(
            &Runner::new(shell(&format!("echo ready; read a; read b; {ends}")), LONG),
            "return n",
        );
        assert!(matches!(went, Err(Stopped::Late(_))), "{ends}: {went:?}");
    }
    // A crash is the player's doing.
    let (message, _) = why(went(
        &Runner::new(shell("echo ready; read a; read b; kill -SEGV $$"), LONG),
        "return n",
    ));
    assert_eq!(message, "It crashed its helper.");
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

/// Losing dawai closes both of its pipes, which is all a helper can notice. This one is stuck by then, inside one of the
/// engine's own functions, and nobody is left to kill it.
#[test]
fn a_stuck_helper_ends_itself_when_dawai_is_gone() {
    let mut command = Command::new(HELPER);
    let mut helper = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("it starts");
    let code = "function loop() { [].reverse.call({length: 2**53-1}) }";
    let player = json!({ "code": code, "seed": 1, "n": 1 });
    writeln!(
        helper.stdin.take().expect("a pipe"),
        "{player}
{{\"tracks\": []}}"
    )
    .expect("it's sent");
    // It has to have started first: one that can't say it's ready goes straight away.
    let mut ready = String::new();
    BufReader::new(helper.stdout.take().expect("a pipe"))
        .read_line(&mut ready)
        .expect("it's read");
    assert_eq!(
        ready,
        "ready
"
    );
    let mut ended = None;
    soon("the helper goes", || {
        ended = helper.try_wait().expect("it can be asked");
        ended.is_some()
    });
    // What it ends with when it has ended itself.
    assert_eq!(ended.and_then(|how| how.code()), Some(75));
}

#[test]
fn a_helper_with_nothing_to_do_goes_when_dawai_is_killed() {
    let file = file("idle");
    // This one is a small dawai, whose helper writes down which process it is.
    let mut dawai = Command::new(HELPER)
        .arg("ask")
        .arg(&file)
        .spawn()
        .expect("it starts");
    let helper = process_in(&file);
    dawai.kill().expect("it's killed");
    dawai.wait().expect("it's gone");
    soon("the helper goes too", || !signal("-0", &helper));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn nothing_is_remembered_and_the_same_seed_repeats() {
    let mut counts = ask(
        "return [++count, globalThis.kept = (globalThis.kept || 0) + 1, random(), Math.random()].join(' ')",
    );
    counts.code.insert_str(0, "let count = 0; ");
    let runner = Runner::new(helper(), LONG);
    let with = |seed, n| {
        text(run(
            &runner,
            Ask {
                seed,
                n,
                ..counts.clone()
            },
        ))
    };
    let first = with(1, 1);
    assert!(first.starts_with("1 1 0."), "{first}");
    assert_eq!(with(1, 1), first);
    // Another seed or loop has other chances, and two of the same loop differ.
    let chances: Vec<String> = [first.clone(), with(2, 1), with(1, 2)]
        .iter()
        .flat_map(|x| x.split(' ').skip(2).map(String::from).collect::<Vec<_>>())
        .collect();
    let different: std::collections::HashSet<_> = chances.iter().collect();
    assert_eq!(different.len(), 6, "{chances:?}");
    // A new helper gives the same.
    assert_eq!(
        text(run(
            &Runner::new(helper(), LONG),
            Ask {
                seed: 1,
                n: 1,
                ..counts.clone()
            }
        )),
        first
    );
}

#[test]
fn random_of_the_same_thing_is_the_same_in_every_loop() {
    let runner = Runner::new(helper(), LONG);
    let with = |seed, n, inside: &str| {
        let ask = ask(&format!("return [{inside}].join(' ')"));
        text(run(&runner, Ask { seed, n, ..ask }))
    };
    let keys = "random(1), random(2), random(1, 2), random(2, 1), random('1'), random('1', 2), random('12'), \
                random(0), random(''), random('a', 'b'), random('ab'), random(0.5), random(-1)";
    let first = with(1, 1, keys);
    let different: std::collections::HashSet<_> = first.split(' ').collect();
    assert_eq!(different.len(), 13, "{first}");
    for chance in &different {
        let chance: f64 = chance.parse().expect("a number");
        assert!((0.0..1.0).contains(&chance), "{first}");
    }
    assert_eq!(with(1, 9, keys), first);
    let other = with(2, 1, keys);
    assert!(other.split(' ').all(|chance| !different.contains(chance)));
    // Asked again it's the same, also as -0 or by the other name.
    let again = with(
        1,
        3,
        "random(0) == random(-0), random(5) == Math.random(5), random(5) == random(5)",
    );
    assert_eq!(again, "true true true");
    // It takes none of the loop's own.
    let own = with(1, 1, "random(), random()");
    assert_eq!(
        with(1, 1, "(random(3), random()), (random('x'), random())"),
        own
    );
}

#[test]
fn random_takes_numbers_and_text_and_nothing_else() {
    let runner = Runner::new(helper(), LONG);
    for (key, what) in [
        ("undefined", "undefined"),
        ("1, notes", "undefined"),
        ("null", "null"),
        ("0 / 0", "NaN"),
        ("1 / 0", "Infinity"),
        ("-1 / 0", "Infinity"),
        ("[1]", "a list"),
        ("{}", "an object"),
        ("true", "true or false"),
        ("x => x", "a function"),
    ] {
        let (message, line) = why(went(&runner, &format!("return random({key})")));
        let says = "It takes numbers or text, such as random(part, i)";
        assert_eq!(message, format!("random was given {what}. {says}"), "{key}");
        assert_eq!(line, Some(2), "{key}");
    }
}

/// Every name there is, so that one added by a new version of the engine is looked at first.
#[test]
fn it_can_reach_nothing_else() {
    let runner = Runner::new(helper(), LONG);
    let names = text(went(
        &runner,
        "return Object.getOwnPropertyNames(globalThis).sort().join(' ')",
    ));
    assert_eq!(names, REACHES);
    for attempt in [
        "new Date()",
        "Date.now()",
        "performance.now()",
        "require('fs')",
        "fetch('http://localhost')",
        "setTimeout(() => {}, 1)",
        "import.meta.url",
        "std.open('/etc/passwd')",
    ] {
        why(went(&runner, attempt));
    }
    // This one gives a promise, and nothing ever keeps it.
    let imported =
        "import('/etc/passwd').then(() => { throw 1 }, () => { throw 2 }); return 'nothing'";
    assert_eq!(text(went(&runner, imported)), "nothing");
}

const REACHES: &str = "AggregateError Array ArrayBuffer AsyncDisposableStack Atomics BigInt BigInt64Array \
    BigUint64Array Boolean DataView DisposableStack Error EvalError Float16Array Float32Array \
    Float64Array Function Infinity Int16Array Int32Array Int8Array InternalError Iterator JSON \
    Map Math NaN Number Object Promise Proxy RangeError ReferenceError Reflect RegExp Set \
    SharedArrayBuffer String SuppressedError Symbol SyntaxError TypeError URIError Uint16Array \
    Uint32Array Uint8Array Uint8ClampedArray WeakMap WeakSet decodeURI decodeURIComponent \
    encodeURI encodeURIComponent escape eval globalThis isFinite isNaN loop parseFloat \
    parseInt queueMicrotask undefined unescape";

/// Songs that are saved go by these, so a change to the sums would make every player play something else.
#[test]
fn chance_gives_exactly_these_numbers() {
    let runner = Runner::new(helper(), LONG);
    let own = text(went(&runner, "return [random(), random()].join(' ')"));
    assert_eq!(own, "0.6336157205615396 0.46492582560740736");
    let kept = text(went(
        &runner,
        "return [random(3), random('hat', 2)].join(' ')",
    ));
    assert_eq!(kept, "0.6773052359636378 0.31633753367335415");
}
