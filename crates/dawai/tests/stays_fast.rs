//! Playing a song with many tracks doesn't get slower unseen (#840): once a saw took half as long again, and no check failed.
//!
//! How long it takes is compared with a sum of our own that never changes, done in turns with it, because the time by itself
//! differs by a third with whatever else the computer does.
//!
//! It doesn't notice work on an edit or a plan, nor a node that's in neither First song nor the tracks made here.
use dawai::{FIRST, Moves, OpenSong, first_song};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use stage::Ask;
use std::io::Write;
use time::Ticks;

const TRACKS: usize = 120;
const RATE: usize = 48_000;
/// Every track of First song but the pad plays from here.
const BAR: f64 = 25.0;
const TURNS: usize = 10;

/// The song may take this many of our sums, and no more. NOT MEASURED YET.
/// Only the chief architect raises it. Lower it when something got faster.
const MOST: f64 = f64::INFINITY;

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
        let list = |n| (0..17_476).map(|i| ((n * 31 + i) % 97) as f32 * 0.01);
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

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn many_tracks_take_no_longer_to_play_in_full() {
    let mut open = OpenSong::new(many_tracks(), Moves::Steps);
    let to = Ticks::from_quarters((BAR - 1.0) * 4.0);
    open.jump(to).unwrap();
    open.play().unwrap();
    let mut loudest = 0.0f32;
    let mut play = |samples| {
        let heard = |piece: &[[f32; 2]]| {
            let all = piece.as_flattened().iter();
            loudest = all.fold(loudest, |most, x| x.abs().max(most));
        };
        open.go_on(samples, heard).unwrap();
    };
    play(RATE / 4); // until every voice has begun

    let mut sum = Sum::new();
    sum.run(); // so its memory is there
    let (mut song, mut sums) = (f64::INFINITY, f64::INFINITY);
    for _ in 0..TURNS {
        song = song.min(takes(|| play(RATE / 10)));
        sums = sums.min(takes(|| sum.run()));
    }
    assert!(loudest > 0.01, "nothing played");
    let how = open.how_are_you();
    assert!(how.refused.is_none(), "{:?}", how.refused);

    let is = song / sums;
    let said = format!(
        "{TRACKS} tracks: a tenth of a second takes {:.1} ms, our sum {:.1} ms: {is:.3} sums, at most {MOST}",
        song * 1e3,
        sums * 1e3
    );
    // Not by println, which a test that passes keeps to itself: checks/full/tests-in-full shows it.
    writeln!(std::io::stdout(), "\nNote: {said}").unwrap();
    // Those computers are of another kind, and the number is for the Mac's.
    if std::env::var("GITHUB_ACTIONS").is_ok_and(|on| on == "true") {
        return;
    }
    assert!(
        is <= MOST,
        "First song with {TRACKS} tracks takes {:.0} % longer to play than it may. A node or the engine got slower: look at \
         what changed in crates/nodes, crates/kit and crates/engine, and measure the nodes that did. {said}",
        (is / MOST - 1.0) * 100.0
    );
}
