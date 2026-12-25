//! Playing a song with many tracks doesn't get slower unseen (#840): once a saw took half as long again, and no check failed.
//!
//! How long it takes is compared with a sum of our own that never changes, done in turns with it, because the time by itself
//! differs by a third with whatever else the computer does.
//!
//! It doesn't notice work on an edit or a plan, nor a node that's in neither First song nor the tracks made here.
use dawai::{FIRST, Moves, OpenSong, first_song};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use std::io::Write;
use std::process::Command;
use time::Ticks;

const TRACKS: usize = 120;
const RATE: usize = 48_000;
/// Every track of First song but the pad plays from here.
const BAR: f64 = 25.0;
/// So many times this program is started at most, and so often the song is played in each: so many pieces, each so many samples long.
const STARTS: usize = 12;
const TIMES: usize = 3;
const PIECES: usize = 16;
const LONG: usize = 256;
/// Tells a start of this program that it's one of those.
const ONE: &str = "DAWAI_STAYS_FAST_ONE";

/// A quarter of a second of the song may take this many of our sums, and no more. On 24 December 2026, in Docker on an M4 Pro,
/// it took 47.0 to 47.9, and up to 48.9 with builds beside it. With the saw's short way for one copy taken out it took 55.7 or
/// more. So there's over 5 % on both sides.
/// Only the chief architect raises it, with a reason here. Lower it when something got faster.
const MOST: f64 = 52.0;

/// First song and more tracks, each with one saw through a filter and two notes a bar that leave no gap, as the Tester has
/// them on the Mac. They're too quiet to hear, which costs the same.
fn many_tracks() -> Song {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, FIRST).unwrap();
    let there = song.records().of(Kind::Track).count();
    for n in there..TRACKS {
        let (track, mut steps) = song.new_track(&format!("Track {n}"), 1, n as f64);
        edit(&mut song, std::mem::take(&mut steps));
        let mute = song.records().own_node(track, Part::Mute).unwrap();
        let mut make = |kind, fields: &[(&'static str, Value)]| -> Id {
            let id = song.new_id(kind);
            steps.push(Step::make(id, fields.to_vec()));
            id
        };
        let mut node = |holder: Id, is: &'static str, more: &[(&'static str, Value)]| {
            let mut fields = vec![
                ("in", holder.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            fields.extend_from_slice(more);
            make(Kind::Node, &fields)
        };
        let notes = node(track, "notes", &[]);
        let saw = node(notes, "saw", &[("set.level", (-60.0).into())]);
        let filter = node(notes, "filter", &[]);
        for (from, to, into) in [
            (saw, filter, "sound"),
            (filter, notes, "out"),
            (notes, mute, "sound"),
        ] {
            let ends = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            make(Kind::Cable, &ends);
        }
        let beats = Ticks::from_quarters;
        let clip = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("at", beats(0.0).into()),
            ("for", beats(256.0).into()),
            ("loop", beats(4.0).into()),
            ("from", beats(0.0).into()),
        ];
        let clip = make(Kind::Clip, &clip);
        for (at, pitch) in [(0.0, 45i64), (2.0, 52)] {
            let note = [
                ("in", clip.into()),
                ("at", beats(at).into()),
                ("len", beats(2.0).into()),
                ("pitch", pitch.into()),
                ("vel", 90i64.into()),
            ];
            make(Kind::Note, &note);
        }
        edit(&mut song, steps);
    }
    song
}

fn edit(song: &mut Song, steps: Vec<Step>) {
    let by = By::new(&Who::new("p1"), 0, 1);
    song.edit(steps, by).unwrap();
}

/// The sum it's compared with. **Never change it:** the number above counts in it. It goes through as much memory as such a
/// song does, because what else runs takes that from both, and works something out from it.
struct Sum {
    lists: Vec<Vec<f32>>,
    last: f32,
}

impl Sum {
    /// 8 MB, in as many lists as there are tracks.
    fn new() -> Sum {
        let list = |n| (0..17_476).map(move |i| ((n * 31 + i) % 97) as f32 * 0.01);
        Sum {
            lists: (0..TRACKS).map(|n| list(n).collect()).collect(),
            last: 0.0,
        }
    }

    fn run(&mut self) {
        for turn in 0..4 {
            for n in 0..TRACKS {
                let mut list = std::mem::take(&mut self.lists[n]);
                list.copy_from_slice(&self.lists[(n + 1 + turn) % TRACKS]);
                for x in list.iter_mut().step_by(16) {
                    self.last += (*x - self.last) * 0.1;
                    *x = self.last * 0.5 + 0.25;
                }
                self.lists[n] = list;
            }
        }
        std::hint::black_box(self.last);
    }
}

/// How long this thread has worked, in seconds: not how long it waited for others.
#[cfg(target_os = "linux")]
fn worked() -> f64 {
    // The system only counts up to now when the thread gives way.
    std::thread::yield_now();
    let said = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
    let ns: f64 = said.split(' ').next().unwrap().parse().unwrap();
    ns * 1e-9
}

/// Elsewhere it's the clock. The fastest of several turns seldom waited.
#[cfg(not(target_os = "linux"))]
fn worked() -> f64 {
    static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let began = BEGAN.get_or_init(std::time::Instant::now);
    began.elapsed().as_secs_f64()
}

fn takes(what: impl FnOnce()) -> f64 {
    let from = worked();
    what();
    worked() - from
}

/// Does this further down the stack, by some hundred bytes each time.
fn deeper(times: usize, what: fn() -> f64) -> f64 {
    let room = std::hint::black_box([times; 8]);
    match room[7] {
        0 => what(),
        _ => deeper(times - 1, what),
    }
}

/// How many of our sums the song takes, in this start of the program.
fn sums_it_takes() -> f64 {
    let many = many_tracks();
    let mut sum = Sum::new();
    let mut took = [const { vec![] }; PIECES];
    for _ in 0..TIMES {
        let mut open = OpenSong::new(many.clone(), Moves::Steps);
        open.jump(Ticks::from_quarters((BAR - 1.0) * 4.0)).unwrap();
        open.play().unwrap();
        let mut loudest = 0.0f32;
        let mut play = |samples| {
            let heard = |piece: &[[f32; 2]]| {
                let all = piece.as_flattened().iter();
                loudest = all.fold(loudest, |most, x| x.abs().max(most));
            };
            open.go_on(samples, heard).unwrap();
        };
        play(LONG * 8); // until every voice has begun
        // Each piece is as short as our sum and right beside it, so whatever else runs slows both.
        for took in &mut took {
            let piece = takes(|| play(LONG));
            took.push(piece / takes(|| sum.run()));
        }
        assert!(loudest > 0.01, "nothing played");
        let how = open.how_are_you();
        assert!(how.refused.is_none(), "{:?}", how.refused);
    }
    // The middle one of each piece, for a quarter of a second of the song.
    let middles = took.iter_mut().map(|took| {
        took.sort_by(f64::total_cmp);
        took[TIMES / 2]
    });
    middles.sum::<f64>() * (RATE / 4) as f64 / (PIECES * LONG) as f64
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn many_tracks_take_no_longer_to_play_in_full() {
    if let Ok(start) = std::env::var(ONE) {
        let sums = deeper(start.parse().unwrap(), sums_it_takes);
        return writeln!(std::io::stdout(), "\nSums: {sums}").unwrap();
    }
    // About one start in three is slow from beginning to end, by up to a third, and the next one isn't: it's chance, and
    // nobody knows of what yet. So the best start counts.
    //
    // Where the song lies on the stack does 10 % too, and that's the same in every start of one build: 64 bytes more in
    // `OpenSong` that nothing used made it that much faster (#140). So each start begins at another depth.
    let start = |deep: usize| -> f64 {
        let mut one = Command::new(std::env::current_exe().unwrap());
        let one = one.args([
            "--ignored",
            "--exact",
            "many_tracks_take_no_longer_to_play_in_full",
        ]);
        let went = one.env(ONE, deep.to_string()).output().unwrap();
        let said = String::from_utf8_lossy(&went.stdout);
        let sums = said.lines().find_map(|line| line.strip_prefix("Sums: "));
        sums.unwrap_or_else(|| panic!("{said}")).parse().unwrap()
    };
    let mut best = f64::INFINITY;
    let mut starts = 0;
    // One that's clearly good enough will do, so it only takes long before it fails.
    while starts < STARTS && best > 0.95 * MOST {
        best = best.min(start(starts));
        starts += 1;
    }
    let said = format!(
        "a quarter of a second of {TRACKS} tracks takes {best:.1} of our sums, at most {MOST}: the best of {starts} starts."
    );
    // Not by println, which a test that passes keeps to itself: checks/full/tests-in-full shows it.
    writeln!(std::io::stdout(), "\nNote: {said}").unwrap();
    // Those computers are of another kind, and the number is for the Mac's.
    if std::env::var("GITHUB_ACTIONS").is_ok_and(|on| on == "true") {
        return;
    }
    assert!(
        best <= MOST,
        "First song with {TRACKS} tracks takes {:.0} % longer to play than it may. A node or the engine got slower: look at \
         what changed in crates/nodes, crates/kit and crates/engine, and measure the nodes that did. Now {said}",
        (best / MOST - 1.0) * 100.0
    );
}
