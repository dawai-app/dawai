//! The helper's end. Each ask is two lines, and it answers with one.

use std::cell::Cell;
use std::ffi::{c_int, c_long};
use std::io::{BufRead, Write, stdin, stdout};
use std::sync::atomic::{AtomicI64, Ordering};
use std::thread;
use std::time::Duration;

use rquickjs::context::{EvalOptions, intrinsic};
use rquickjs::function::Rest;
use rquickjs::{Context, Ctx, Exception, Function, Persistent, Runtime, Value};
use serde_json::json;

use crate::given::{MAKE_GIVEN, pitch};
use crate::{
    ENDS_ITSELF_MS, HELPER_TOO_LONG, HELPERS_OWN_MS, MEMORY, MOST_GIVEN, PLAYER_TOO_LONG, READY,
    STACK, TIME_MS, finished_late, too_long, too_much_given,
};

// From C, which every program here already has.
unsafe extern "C" {
    /// The processor time this process has used, in millionths of a second on Mac and Linux.
    safe fn clock() -> c_long;
    /// Ends the process at once. The usual way out tidies up first, which could wait for the stuck thread.
    safe fn _exit(code: c_int) -> !;
}

/// Everything JavaScript has here. What's left out is `Date`, `performance`, and what tells when memory is cleared.
/// Nothing in the engine reaches files or the network.
type Allowed = (
    intrinsic::Eval,
    intrinsic::RegExpCompiler,
    intrinsic::RegExp,
    intrinsic::Json,
    intrinsic::Proxy,
    intrinsic::MapSet,
    intrinsic::TypedArrays,
    intrinsic::Promise,
);

/// The processor time at which the helper ends itself, or 0 while it has nothing to do. It's below 0 while the player's
/// own code runs. Both are in one number, so the wrong one is never blamed.
static ENDS_AT: AtomicI64 = AtomicI64::new(0);

/// How many times as long as usual a player may take. Only [`help_patiently`] changes it.
static TIMES: AtomicI64 = AtomicI64::new(1);

/// Whose time it is that's running.
enum Doing {
    Players,
    Helpers,
}

/// Starts a new count. Returns when it began.
fn begin(doing: Doing) -> c_long {
    let now = clock();
    let ends_at = match doing {
        Doing::Players => -(now + ENDS_ITSELF_MS * TIMES.load(Ordering::SeqCst) * 1000),
        Doing::Helpers => now + HELPERS_OWN_MS * 1000,
    };
    ENDS_AT.store(ends_at, Ordering::SeqCst);
    now
}

/// The same as [`help`], but a player may take 40 times as long. It's for tests that aren't about time, so that they pass
/// however slow the computer is. dawai itself never does this.
pub fn help_patiently() -> ! {
    TIMES.store(40, Ordering::SeqCst);
    help()
}

/// Runs players until there's nobody left to ask. The program that's handed to a [`crate::Runner`] calls this before
/// it does anything else.
pub fn help() -> ! {
    let watch = thread::spawn(|| {
        loop {
            let ends_at = ENDS_AT.load(Ordering::SeqCst);
            if ends_at == 0 {
                thread::park();
            } else if clock() > ends_at.abs() && ENDS_AT.load(Ordering::SeqCst) == ends_at {
                // Asked twice, because a busy computer can pause this thread while the other goes on to another count.
                _exit(if ends_at < 0 {
                    PLAYER_TOO_LONG
                } else {
                    HELPER_TOO_LONG
                });
            } else {
                thread::sleep(Duration::from_millis(5));
            }
        }
    });
    say(READY);
    let mut lines = stdin().lock().lines();
    while let (Some(Ok(player)), Some(Ok(given))) = (lines.next(), lines.next()) {
        begin(Doing::Helpers);
        watch.thread().unpark();
        let went = play(&player, given);
        ENDS_AT.store(0, Ordering::SeqCst);
        match went {
            Ok(gave) if gave == NOTHING => say("{}"),
            Ok(gave) => say(&format!("{{\"gave\":{gave}}}")),
            Err(wrong) => {
                let Wrong {
                    message,
                    line,
                    out_of_time,
                } = wrong;
                let wrong = json!({ "wrong": message, "line": line, "out_of_time": out_of_time });
                say(&wrong.to_string());
                break;
            }
        }
    }
    _exit(0)
}

/// If this can't be said, dawai is gone.
fn say(line: &str) {
    let mut out = stdout().lock();
    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
        _exit(0)
    }
}

/// What stands for a `loop` that gave nothing back. It's never what a value looks like as JSON.
const NOTHING: &str = "";

struct Wrong {
    message: String,
    line: Option<u32>,
    out_of_time: bool,
}

impl From<String> for Wrong {
    fn from(message: String) -> Wrong {
        Wrong {
            message,
            line: None,
            out_of_time: false,
        }
    }
}

/// Runs one loop, in an engine of its own, so nothing is left for the next one.
fn play(player: &str, given: String) -> Result<String, Wrong> {
    let player: serde_json::Value =
        serde_json::from_str(player).map_err(|e| format!("The helper couldn't read this: {e}"))?;
    let engine = Runtime::new().map_err(|e| e.to_string())?;
    engine.set_max_stack_size(STACK);
    let context = Context::custom::<Allowed>(&engine).map_err(|e| e.to_string())?;
    let given = context.with(|js| match make_given(&js, &player, given) {
        Ok(given) => Ok(Persistent::save(&js, given)),
        Err(e) => Err(explain(&js, e.into())),
    })?;
    // Everything up to here is as big as the song. From here on it's the player's own doing.
    engine.set_memory_limit(engine.memory_usage().malloc_size as usize + MEMORY);
    let began = begin(Doing::Players);
    let most = TIME_MS * TIMES.load(Ordering::SeqCst) * 1000;
    let used_up = move || clock() - began > most;
    engine.set_interrupt_handler(Some(Box::new(used_up)));
    let went = context.with(|js| {
        let went = given.restore(&js).map_err(Failed::from);
        let went =
            went.and_then(|given| run(&js, player["code"].as_str().unwrap_or_default(), given));
        let went = went.map_err(|e| {
            let mut wrong = explain(&js, e);
            // Looked at last, because explaining can run the player's code too.
            if used_up() {
                (wrong.message, wrong.out_of_time) = (too_long(), true);
                // The engine keeps the places of calls, not of plain loops, so the loop itself can be further on.
                if let Some(line) = wrong.line {
                    wrong.message += &format!(" The last place known is line {line}.");
                }
            }
            wrong
        });
        // Some of the engine's own functions never ask whether to stop, so it can get here having used too much.
        let went = went.and_then(|gave| {
            if used_up() {
                Err(Wrong {
                    out_of_time: true,
                    ..finished_late().into()
                })
            } else {
                Ok(gave)
            }
        });
        begin(Doing::Helpers);
        went
    });
    if went.is_err() {
        // The helper is about to end. Clearing up after a player that failed could go wrong too.
        std::mem::forget((context, engine));
    }
    went
}

/// What `loop` is called with.
fn make_given<'js>(
    js: &Ctx<'js>,
    player: &serde_json::Value,
    given: String,
) -> rquickjs::Result<Value<'js>> {
    let given: Value = js.json_parse(given)?;
    let seed = player["seed"].as_u64().unwrap_or(0);
    let next = random(seed, player["n"].as_u64().unwrap_or(0));
    let random = Function::new(js.clone(), move |js: Ctx<'js>, keys: Rest<Value<'js>>| {
        if keys.is_empty() {
            return Ok(next());
        }
        let keys: Result<Vec<Key>, _> = keys.iter().map(|key| Key::new(&js, key)).collect();
        rquickjs::Result::Ok(chance(seed, &keys?))
    })?;
    let pitch = Function::new(js.clone(), |js: Ctx<'js>, name: Value<'js>| {
        let text = name.as_string().and_then(|name| name.to_string().ok());
        let number = text.as_deref().and_then(pitch);
        number.ok_or_else(|| {
            let shown = text
                .map(|text| format!(" {}", shortened(text)))
                .unwrap_or_default();
            Exception::throw_type(
                &js,
                &format!("pitch() takes a name such as \"Ab1\", from C-1 to G9, not this:{shown}"),
            )
        })
    })?;
    let make: Function = js.eval(MAKE_GIVEN)?;
    make.call((given, random, pitch))
}

enum Failed {
    Threw(rquickjs::Error),
    Said(String),
}

impl From<rquickjs::Error> for Failed {
    fn from(e: rquickjs::Error) -> Failed {
        Failed::Threw(e)
    }
}

fn run<'js>(js: &Ctx<'js>, code: &str, given: Value<'js>) -> Result<String, Failed> {
    let said = |message: &str| Err(Failed::Said(message.into()));
    evaluate(js, code)?;
    // Asked for by name, because `const loop = ...` isn't kept with the globals.
    let Some(play) = evaluate(js, "typeof loop == 'function' ? loop : undefined")?.into_function()
    else {
        return said("There's no function called loop.");
    };
    let gave: Value = play.call((given,))?;
    if gave.is_promise() {
        return said("loop can't be async: there's nothing here to wait for.");
    }
    let Some(gave) = js.json_stringify(gave)? else {
        return Ok(NOTHING.into());
    };
    let gave = gave.to_string()?;
    if gave.len() > MOST_GIVEN {
        return Err(Failed::Said(too_much_given()));
    }
    Ok(gave)
}

fn evaluate<'js>(js: &Ctx<'js>, code: &str) -> rquickjs::Result<Value<'js>> {
    let mut options = EvalOptions::default();
    options.strict = false;
    options.filename = Some("player".into());
    js.eval_with_options(code, options)
}

const UNSAID: &str = "It failed without saying why. Running out of memory can do that.";

/// What went wrong, in the engine's own words, and the line it was on.
fn explain(js: &Ctx, failed: Failed) -> Wrong {
    let e = match failed {
        Failed::Said(message) => return message.into(),
        Failed::Threw(e) => e,
    };
    if !e.is_exception() {
        return e.to_string().into();
    }
    let thrown = js.catch();
    if let Some(error) = thrown.as_exception() {
        let line = error.stack().and_then(|stack| line_in(&stack));
        let message = match error.message() {
            Some(message) if message == "out of memory" => {
                format!("It needed more than {} MB of memory.", MEMORY >> 20)
            }
            Some(message) if !message.is_empty() => shortened(message),
            _ => UNSAID.into(),
        };
        return Wrong {
            message,
            line,
            out_of_time: false,
        };
    }
    // With no memory left to make an error with, the engine throws null. Nobody writes that themselves.
    if thrown.is_null() {
        let most = MEMORY >> 20;
        return format!("It failed without saying why, most likely because it needed more than {most} MB of memory.").into();
    }
    match thrown.as_string().and_then(|text| text.to_string().ok()) {
        Some(text) if !text.is_empty() => shortened(text).into(),
        _ => UNSAID.to_string().into(),
    }
}

/// The first line of the player's own code in a stack, which has places such as `at loop (player:3:5)`.
fn line_in(stack: &str) -> Option<u32> {
    let after = stack.split("player:").nth(1)?;
    after
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

fn shortened(text: String) -> String {
    text.chars().take(500).collect()
}

const STEP: u64 = 0x9E37_79B9_7F4A_7C15;

/// From SplitMix64.
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// From 0 to 1, without 1.
fn part(x: u64) -> f64 {
    (x >> 11) as f64 / (1_u64 << 53) as f64
}

/// Chance that's the same each time for the same seed and loop. It's SplitMix64.
fn random(seed: u64, n: u64) -> impl Fn() -> f64 {
    let at = Cell::new(mix(mix(seed.wrapping_add(STEP)).wrapping_add(n)));
    move || {
        at.set(at.get().wrapping_add(STEP));
        part(mix(at.get()))
    }
}

/// One of the things that `random(k)` is asked for.
enum Key {
    Number(f64),
    Text(String),
}

impl Key {
    /// Anything else is refused: a name that's spelled wrong would give the same chance for ever, and nobody would notice.
    fn new<'js>(js: &Ctx<'js>, key: &Value<'js>) -> rquickjs::Result<Key> {
        let number = key.as_number().filter(|number| number.is_finite());
        if let Some(number) = number {
            // Adding 0 makes -0 into 0.
            return Ok(Key::Number(number + 0.0));
        }
        if let Some(text) = key.as_string() {
            return Ok(Key::Text(text.to_string()?));
        }
        let what = if key.is_undefined() {
            "undefined"
        } else if key.is_null() {
            "null"
        } else if key.as_number().is_some_and(f64::is_infinite) {
            "Infinity"
        } else if key.is_number() {
            "NaN"
        } else if key.is_bool() {
            "true or false"
        } else if key.is_function() {
            "a function"
        } else if key.is_array() {
            "a list"
        } else {
            "an object"
        };
        let says =
            format!("random was given {what}. It takes numbers or text, such as random(part, i)");
        Err(Exception::throw_type(js, &says))
    }
}

/// Chance that's the same in every loop for the same seed and keys. `random(1, 2)` isn't `random(2, 1)`, nor `random("1", 2)`.
fn chance(seed: u64, keys: &[Key]) -> f64 {
    // It begins somewhere else than a loop's own chances do.
    let mut x = mix(!seed);
    let mut add = |more: u64| x = mix((x ^ more).wrapping_add(STEP));
    for key in keys {
        match key {
            Key::Number(number) => {
                add(1);
                add(number.to_bits());
            }
            Key::Text(text) => {
                add(2);
                add(text.len() as u64);
                text.bytes().for_each(|byte| add(byte.into()));
            }
        }
    }
    part(x)
}
