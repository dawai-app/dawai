//! The helper's end. It reads one ask a line, and answers each with one line.

use std::cell::Cell;
use std::ffi::{c_int, c_long};
use std::io::{BufRead, Write, stdin, stdout};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::thread;
use std::time::Duration;

use rquickjs::context::{EvalOptions, intrinsic};
use rquickjs::{Context, Ctx, Exception, Function, Runtime, Value};
use serde_json::json;

use crate::given::{MAKE_GIVEN, pitch};
use crate::{
    ENDED_ITSELF, ENDS_ITSELF_MS, MEMORY, MOST_GIVEN, READY, STACK, TIME_MS, too_long,
    too_much_given,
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

/// The processor time at which the helper ends itself, or 0 while it has nothing to do.
static ENDS_AT: AtomicI64 = AtomicI64::new(0);

/// Runs players until there's nobody left to ask. The program that's handed to a [`crate::Runner`] calls this before
/// it does anything else.
pub fn help() -> ! {
    let watch = thread::spawn(|| {
        loop {
            let ends_at = ENDS_AT.load(Ordering::Relaxed);
            if ends_at == 0 {
                thread::park();
            } else if clock() > ends_at {
                _exit(ENDED_ITSELF);
            } else {
                thread::sleep(Duration::from_millis(5));
            }
        }
    });
    say(READY);
    for line in stdin().lock().lines() {
        let Ok(line) = line else { break };
        let started = clock();
        ENDS_AT.store(started + ENDS_ITSELF_MS * 1000, Ordering::Relaxed);
        watch.thread().unpark();
        let went = play(&line, started);
        ENDS_AT.store(0, Ordering::Relaxed);
        match went {
            Ok(gave) if gave == NOTHING => say("{}"),
            Ok(gave) => say(&format!("{{\"gave\":{gave}}}")),
            Err(wrong) => {
                say(&json!({ "wrong": wrong.message, "line": wrong.line }).to_string());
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
}

impl From<String> for Wrong {
    fn from(message: String) -> Wrong {
        Wrong {
            message,
            line: None,
        }
    }
}

/// Runs one loop, in an engine of its own, so nothing is left for the next one.
fn play(ask: &str, started: c_long) -> Result<String, Wrong> {
    let ask: serde_json::Value =
        serde_json::from_str(ask).map_err(|e| format!("The helper couldn't read this: {e}"))?;
    let engine = Runtime::new().map_err(|e| e.to_string())?;
    engine.set_memory_limit(MEMORY);
    engine.set_max_stack_size(STACK);
    let context = Context::custom::<Allowed>(&engine).map_err(|e| e.to_string())?;
    let out_of_time = Rc::new(Cell::new(false));
    let told = out_of_time.clone();
    engine.set_interrupt_handler(Some(Box::new(move || {
        told.set(clock() - started > TIME_MS * 1000);
        told.get()
    })));
    let went = context.with(|js| {
        run(&js, &ask).map_err(|e| {
            let mut wrong = explain(&js, e);
            // Looked at last, because explaining can run the player's code too.
            if out_of_time.get() {
                wrong.message = too_long();
                // The engine keeps the places of calls, not of plain loops, so the loop itself can be further on.
                if let Some(line) = wrong.line {
                    wrong.message += &format!(" The last place known is line {line}.");
                }
            }
            wrong
        })
    });
    // Some of the engine's own functions never ask whether to stop, so a loop can get here having used too much.
    let went = went.and_then(|gave| match clock() - started > TIME_MS * 1000 {
        true => Err(too_long().into()),
        false => Ok(gave),
    });
    if went.is_err() {
        // The helper is about to end. Clearing up after a player that failed could go wrong too.
        std::mem::forget((context, engine));
    }
    went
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

fn run<'js>(js: &Ctx<'js>, ask: &serde_json::Value) -> Result<String, Failed> {
    let said = |message: &str| Err(Failed::Said(message.into()));
    let given: Value = js.json_parse(ask["given"].to_string())?;
    let random = Function::new(
        js.clone(),
        random(ask["seed"].as_u64(), ask["given"]["n"].as_u64()),
    )?;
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
    let given: Value = make.call((given, random, pitch))?;

    evaluate(js, ask["code"].as_str().unwrap_or_default())?;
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
            message => shortened(message.unwrap_or_default()),
        };
        return Wrong { message, line };
    }
    match thrown.as_string().and_then(|text| text.to_string().ok()) {
        Some(text) => shortened(text).into(),
        None => "It failed without saying why. Running out of memory can do that."
            .to_string()
            .into(),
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

/// Chance that's the same each time for the same seed and loop. It's SplitMix64.
fn random(seed: Option<u64>, n: Option<u64>) -> impl Fn() -> f64 {
    let step = 0x9E37_79B9_7F4A_7C15_u64;
    let mix = |mut x: u64| {
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    };
    let start = mix(mix(seed.unwrap_or(0).wrapping_add(step)).wrapping_add(n.unwrap_or(0)));
    let at = Cell::new(start);
    move || {
        at.set(at.get().wrapping_add(step));
        (mix(at.get()) >> 11) as f64 / (1_u64 << 53) as f64
    }
}
