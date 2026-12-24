//! Notes and Notes boxes for the tests, and nodes that say what a voice is told.
use super::*;

/// One sample of 1, ten samples after its note begins. By then a box's shortest attack is over.
mod ping {
    use kit::*;
    node! {
        id: "test_ping", name: "Ping", about: "One click for each note.", takes: [notes], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound[10] = Stereo::both(io.started.pick(1.0, 0.0));
        }
    }
}

/// What it's told of its note. On the left its age in beats, and on the right 1 while it's held, 2 more as it starts, and
/// 4 more if it's told of a jump.
mod told {
    use kit::*;
    node! {
        id: "test_told", name: "Told", about: "Says what it's told.", takes: [notes, sound], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            let told = io.note.held.pick(1.0, 0.0) + io.started.pick(2.0, 0.0);
            let right = told + if io.jumped { 4.0 } else { 0.0 };
            for i in 0..BLOCK {
                let left = io.age.turn_at(i, Wide::all(1024.0)) * 1024.0;
                io.sound[i] = Stereo { left, right };
            }
        }
    }
}

/// Its luck on the left, and a random number for each block on the right.
mod lucky {
    use kit::*;
    node! {
        id: "test_lucky", name: "Lucky", about: "Says its random numbers.", takes: [notes], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            let (left, right) = (io.note.luck, io.random());
            io.sound = [Stereo { left, right }; BLOCK];
        }
    }
}

/// A random number for each eighth of a beat: counted by the song on the left, and by the note's age on the right.
mod counts {
    use kit::*;
    node! {
        id: "test_counts", name: "Counts", about: "Random numbers by the beat.", takes: [notes], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                let at = |clock: Clock<V>, v: usize| {
                    let beat = clock.beat[v] + clock.each * i as f64;
                    io.random_at(v, (beat * 8.0).floor() as i64)
                };
                io.sound[i] = Stereo {
                    left: Wide(std::array::from_fn(|v| at(io.song, v))),
                    right: Wide(std::array::from_fn(|v| at(io.age, v))),
                };
            }
        }
    }
}

/// 1 over the note's velocity. A voice that has never played has none, so there it's endless.
mod upset {
    use kit::*;
    node! {
        id: "test_upset", name: "Upset", about: "Endless without a note.", takes: [notes], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            let over = Wide(io.note.velocity.0.map(|x| 1.0 / x));
            io.sound = [Stereo::both(over); BLOCK];
        }
    }
}

/// Its pitch on the left. On the right how many samples it has played since it was cleared.
mod key {
    use kit::*;
    node! {
        id: "test_key", name: "Key", about: "Says its pitch.", takes: [notes], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>(Wide<V>);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State(Wide::ZERO)
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                self.0 += 1.0;
                io.sound[i] = Stereo {
                    left: io.note.pitch.at(i),
                    right: self.0,
                };
            }
        }
        fn clear(&mut self, which: Which<V>) {
            self.0.clear(which);
        }
    }
}

/// Its key on the left. On the right the pitch of every block since it was cleared, added up: so also of those before its
/// note begins, when it's late.
mod sums {
    use kit::*;
    node! {
        id: "test_sums", name: "Sums", about: "Adds up its pitch.", takes: [notes, sound], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>(Wide<V>);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State(Wide::ZERO)
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            self.0 += io.note.pitch.end();
            let (left, right) = (io.note.number, self.0);
            io.sound = [Stereo { left, right }; BLOCK];
        }
        fn clear(&mut self, which: Which<V>) {
            self.0.clear(which);
        }
    }
}

/// Gives 1 for so many blocks. Only in the last of them does it say that it has finished, and after that nothing at all.
mod ends {
    use kit::*;
    node! {
        id: "test_ends", name: "Ends", about: "Ends by itself.", takes: [notes], gives: Sound,
        settings: { blocks: Count(1.0..512.0) = 1.0, "How long it plays."; }
    }
    pub struct State<const V: usize>([u32; V]);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State([0; V])
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for v in 0..V {
                self.0[v] += 1;
                let (now, last) = (self.0[v], set.blocks.end().0[v] as u32);
                io.will_finish.0[v] = now < last;
                io.finished.0[v] = now == last;
                for x in io.sound.iter_mut().filter(|_| now <= last) {
                    (x.left.0[v], x.right.0[v]) = (1.0, 1.0);
                }
            }
        }
        fn clear(&mut self, which: Which<V>) {
            for v in 0..V {
                self.0[v] *= !which.0[v] as u32;
            }
        }
    }
}

/// How many samples it has played since it was new or cleared on the left, and its switch on the right.
mod count {
    use kit::*;
    node! {
        id: "test_count_up", name: "Count up", about: "Counts.", takes: [], gives: Sound,
        settings: { on: Switch = false, "What it gives on the right."; }
    }
    pub struct State<const V: usize>(Wide<V>);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State(Wide::ZERO)
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                self.0 += 1.0;
                io.sound[i] = Stereo {
                    left: self.0,
                    right: Wide::all(set.on.at(i) as u8 as f32),
                };
            }
        }
        fn clear(&mut self, which: Which<V>) {
            self.0.clear(which);
        }
    }
}

/// When it starts, how long it is, its key and how hard it's played.
pub fn note(at: i64, long: i64, key: u8, velocity: u8) -> Note {
    Note {
        at: Ticks(at),
        long: Ticks(long),
        key,
        velocity,
    }
}

/// These notes once, from the song's start on.
pub fn once(notes: impl IntoIterator<Item = Note>) -> Vec<Pattern> {
    let mut notes: Vec<_> = notes.into_iter().collect();
    notes.sort_by_key(|n| n.at);
    vec![Pattern {
        counts: Clock::Song,
        from: Ticks(0),
        to: None,
        round: Ticks(1 << 40),
        into: Ticks(0),
        notes: notes.into(),
    }]
}

/// The same by the running clock, as for a launched clip.
pub fn launched(mut patterns: Vec<Pattern>) -> Vec<Pattern> {
    for pattern in &mut patterns {
        pattern.counts = Clock::Running;
    }
    patterns
}

impl Write {
    /// The notes of the last track.
    pub fn plays(&mut self, patterns: Vec<Pattern>) {
        self.tracks.last_mut().unwrap().plays = patterns;
    }

    /// A box that leaves a voice just as it is, but for what's set here: full loudness after 5 samples, whatever the
    /// velocity.
    pub fn notes_box(&mut self, set: &[(&'static str, Set)]) -> NodeId {
        let mut all = vec![("attack", Set::Still(0.1)), ("velocity", Set::Still(0.0))];
        all.extend_from_slice(set);
        self.node("notes", &all)
    }

    /// A node inside a box.
    pub fn inside(&mut self, notes: NodeId, is: &str, set: &[(&'static str, Set)]) -> NodeId {
        let id = self.node(is, set);
        let node = self.tracks.last_mut().unwrap().nodes.pop().unwrap();
        self.find(notes).holds.push(node);
        id
    }
}

type Sets<'a> = &'a [(&'static str, Set)];

/// A box with these nodes in it, one after another, at 120 beats a minute: 25 samples to a tick.
pub fn play(
    set: Sets,
    nodes: &[(&str, Sets)],
    patterns: Vec<Pattern>,
    start: Start,
    samples: usize,
) -> Vec<[f32; 2]> {
    let mut w = Write::default();
    let notes = w.notes_box(set);
    let inside = nodes.iter().map(|(is, set)| w.inside(notes, is, set));
    let mut chain: Vec<_> = inside.collect();
    chain.push(notes);
    w.chain(&chain);
    w.plays(patterns);
    w.hear(tempo(120.0), notes, start, samples)
}
