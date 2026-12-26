import re,sys
p='crates/stage/tests/sessions.rs'; s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
fix='fix' in sys.argv
sub("""fn from_outside(name""","""/// An ordinary session takes a tenth of a second, and a few that go on to a far bar take some seconds.
const TOO_LONG: Duration = Duration::from_secs(120);
/// The sessions that go on now: since when, and what each does.
static GOING: Mutex<BTreeMap<u64, (Instant, String)>> = Mutex::new(BTreeMap::new());
thread_local!(static SEED: Cell<u64> = const { Cell::new(0) });

/// Says where the session of this thread is, for one that doesn't end.
fn is_at(turn: usize, what: &str) {
    if let Some((_, at)) = GOING.lock().unwrap().get_mut(&SEED.get()) {
        *at = format!("turn {turn}, {what}");
    }
}

/// A thread can't be stopped from outside, so a session that doesn't end ends all of them, as a failure.
fn all_end_in_time(left: &AtomicU64) {
    while left.load(Ordering::Relaxed) > 0 {
        std::thread::sleep(Duration::from_millis(20));
        let going = GOING.lock().unwrap();
        let old = going.iter().find(|(_, (since, _))| since.elapsed() > TOO_LONG);
        if let Some((seed, (_, at))) = old {
            eprintln!("session {seed} hasn't ended after {TOO_LONG:?}. It's at {at}");
            std::process::exit(101);
        }
    }
}

fn from_outside(name""")
sub("use std::cell::RefCell;","use std::cell::{Cell, RefCell};")
sub("use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};\n","use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};\n@@".replace("@@","use std::time::{Duration, Instant};\n"))
sub("""    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut counts = Counts::new();
                while let Some(seed) = next() {
""","""    let left = AtomicU64::new(threads as u64);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let _done = Done(&left);
                let mut counts = Counts::new();
                while let Some(seed) = next() {
                    SEED.set(seed);
                    GOING.lock().unwrap().insert(seed, (Instant::now(), String::new()));
""")
sub("""                    if catch_unwind(run).is_err() {
""","""                    let went = catch_unwind(run);
                    GOING.lock().unwrap().remove(&seed);
                    if went.is_err() {
""")
sub("""            });
        }
    });
    let (total, sessions)""","""            });
        }
        all_end_in_time(&left);
    });
    let (total, sessions)""")
sub("fn run(seeds: impl","""/// Counts its thread out, also when that ends by a panic.
struct Done<'a>(&'a AtomicU64);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn run(seeds: impl""")
sub("        for turn in 0..120 {\n","        for turn in 0..120 {\n            is_at(turn, \"what somebody does\");\n")
sub("            self.has_players(counts);\n            self.moves_bars","            is_at(turn, \"players and bars\");\n            self.has_players(counts);\n            self.moves_bars")
sub("            self.the_next_bars_come(counts);\n","            is_at(turn, \"the next bars\");\n            self.the_next_bars_come(counts);\n")
sub("                self.all_agents_stop_elsewhere(counts);\n","                is_at(turn, \"all agents stop\");\n                self.all_agents_stop_elsewhere(counts);\n")
sub("                self.nothing_is_heard_of_what_is_hidden(counts);\n            }\n","                is_at(turn, \"what's hidden\");\n                self.nothing_is_heard_of_what_is_hidden(counts);\n            }\n            is_at(turn, \"what's held\");\n")
sub("        self.finish(counts);\n    }\n","        is_at(120, \"the end\");\n        self.finish(counts);\n    }\n")
if fix:
    sub("""        for _ in 0..50 {
            stage.play();
""","""        for _ in 0..50 {
            stage.play();
            // The next can be months away, with every loop of a player in between.
            for (player, is) in stage.players() {
                if matches!(is, PlayerIs::Running { .. } | PlayerIs::Starting { .. }) {
                    let ended = stage.cue("ended", vec![Act::EndPlayer { player }], by());
                    lands(ended.unwrap().landed.as_slice());
                }
            }
""")
if 'far' in sys.argv:
    sub("            lands(&stage.play_to(next.sample + 32));\n","""            let from = (Instant::now(), stage.now().sample);
            let running = stage.players().iter().filter(|(_, is)| matches!(is, PlayerIs::Running { .. })).count();
            println!("TRACE seed {} plays on for {:.0} minutes with {running} players", SEED.get(), (next.sample - from.1) as f64 / RATE / 60.0);
            lands(&stage.play_to(next.sample + 32));
            println!("TRACE that took {:?}", from.0.elapsed());
""")
open(p,'w').write(s)
