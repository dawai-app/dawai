//! What a node is given while it runs.
use crate::engine::{Row, SHOWS, Shown, mix};
use crate::{BLOCK, Clock, SampleRate, Sound, Stereo, Which, Wide};
use std::array::from_fn;
use std::marker::PhantomData;
use std::sync::Arc;

/// The code of a node. `State` is what it remembers, and `V` is how many voices it runs at once.
pub trait Node<const V: usize>: Send + 'static {
    /// Made by `node!`. Always `type Settings<'a> = Settings<'a, V>;`.
    type Settings<'a>;

    /// The only place memory may be reserved.
    fn new(rate: SampleRate) -> Self
    where
        Self: Sized;

    /// Handles one block.
    fn run(&mut self, set: &Self::Settings<'_>, io: &mut Io<V>);

    /// Puts these voices back as `new` made them. It's called before every new note inside a Notes box, and never when
    /// the song jumps or outside a box. A node that remembers nothing leaves it out.
    fn clear(&mut self, _which: Which<V>) {}
}

/// A setting that's a number. It slides smoothly from where it was to where it's going.
#[derive(Clone, Copy, Debug)]
pub struct Value<const V: usize> {
    from: Wide<V>,
    each: Wide<V>,
    to: Wide<V>,
}

impl<const V: usize> Value<V> {
    /// For the engine, which gives a note's `pitch` this way.
    pub fn sliding(from: Wide<V>, to: Wide<V>) -> Self {
        Value {
            from,
            each: (to - from) * (1.0 / BLOCK as f32),
            to,
        }
    }

    /// At one sample of the block.
    pub fn at(&self, i: usize) -> Wide<V> {
        self.from + self.each * (i + 1) as f32
    }

    /// At the end of the block.
    pub fn end(&self) -> Wide<V> {
        self.to
    }
}

/// A `fast` setting: right for every sample, even when a sound moves it.
#[derive(Clone, Copy, Debug)]
pub struct Fast<const V: usize>(pub(crate) [Wide<V>; BLOCK]);

impl<const V: usize> Fast<V> {
    /// At one sample of the block.
    pub fn at(&self, i: usize) -> Wide<V> {
        self.0[i]
    }

    /// At the end of the block.
    pub fn end(&self) -> Wide<V> {
        self.0[BLOCK - 1]
    }
}

/// A choice. It's the same for every voice, and changes on the exact sample. Inside a Notes box it changes at the start of
/// the block.
#[derive(Clone, Copy, Debug)]
pub struct Steps<T: Copy> {
    pub(crate) from: T,
    pub(crate) to: T,
    pub(crate) step: usize,
}

impl<T: Copy> Steps<T> {
    /// At one sample of the block.
    pub fn at(&self, i: usize) -> T {
        if i < self.step { self.from } else { self.to }
    }

    /// At the end of the block.
    pub fn end(&self) -> T {
        self.to
    }
}

/// A switch. It's the same for every voice, and changes on the exact sample. Inside a Notes box it changes at the start of
/// the block.
#[derive(Clone, Copy, Debug)]
pub struct Switch<const V: usize> {
    pub(crate) on: Steps<bool>,
    pub(crate) fade: Value<V>,
}

impl<const V: usize> Switch<V> {
    /// At one sample of the block.
    pub fn at(&self, i: usize) -> bool {
        self.on.at(i)
    }

    /// At the end of the block.
    pub fn end(&self) -> bool {
        self.on.end()
    }

    /// The same as a number for each voice, for what would click if it changed at once: 0 while it's off, 1 while it's on,
    /// and 5 ms from one to the other. A change that can be seen coming is over by the start of the block it falls in, so
    /// what starts right on it is whole. One that can't begins when it comes.
    pub fn fade(&self, i: usize) -> Wide<V> {
        self.fade.at(i)
    }
}

/// A setting that's a list. `E` is the `Entry` that `node!` makes from the list's own values.
#[derive(Clone, Copy)]
pub struct Entries<'a, E> {
    pub(crate) rows: &'a [Row<'a>],
    pub(crate) entry: PhantomData<E>,
}

impl<'a, E: From<&'a Row<'a>>> Entries<'a, E> {
    /// Each entry, in the list's order. An entry's `id` stays the same while others come and go.
    pub fn iter(&self) -> impl Iterator<Item = E> + use<'a, E> {
        self.rows.iter().map(E::from)
    }
}

/// A recording, or one slice of one. A node needn't know which: a slice is just a shorter sound.
#[derive(Clone, Debug)]
pub struct Audio {
    /// Samples in a second.
    pub rate: f32,
    /// The note it was recorded at.
    pub root: f32,
    /// How many beats long it is, if it's known. For a slice it's from its cut to the next one, but its `sound` goes on for
    /// up to 1 ms more, to fade out. So don't work out a speed as one divided by the other: a slice of 125 ms would play
    /// 0.8 % too fast, which is 14 cents.
    pub beats: Option<f32>,
    /// Which sample to go back to, and from which, to hold it for longer. A slice has none.
    pub loops: Option<(usize, usize)>,
    /// Left and right. It's shared, so that a recording with another root or loop needn't be copied.
    pub sound: Arc<[[f32; 2]]>,
}

/// The note each voice is playing. Outside a Notes box, the newest one.
#[derive(Clone, Copy, Debug)]
pub struct Note<const V: usize> {
    /// The key that was played, whatever glides do. Choose a recording by this.
    pub number: Wide<V>,
    /// In semitones, with glides already in it. 69 is the A at 440 Hz.
    pub pitch: Value<V>,
    /// How hard it was played, from 0 to 1.
    pub velocity: Wide<V>,
    /// Whether the key is still down. It changes between blocks.
    pub held: Which<V>,
    /// A random number from 0 to 1 that stays the same for the whole note.
    pub luck: Wide<V>,
    /// How many seconds of the note had gone by when it began to sound. It's 0 for nearly every note, and more when the
    /// song starts partway through a held one, or goes back there. It stays the same for the whole note. A node that
    /// plays something from its beginning starts this far into it instead, when `started` says so.
    pub since: [f64; V],
}

/// Sound that comes round to a node that's `late_on_purpose` from after it. It comes too late for this block, so it says where
/// it belongs: add it to what went in that many samples ago, before you read any of that.
pub struct Came<const V: usize> {
    /// The first `count` of these are what came. Each belongs right after the one before it.
    pub sound: [Stereo<V>; 2 * BLOCK],
    pub count: usize,
    /// How many samples before this block's first one the first of them belongs.
    pub back: usize,
    /// How many samples back is the nearest that can be read: what belongs nearer hasn't come yet.
    pub nearest: f32,
}

/// What comes in and what goes out, for one block.
pub struct Io<'a, const V: usize> {
    /// The sound that came in, and then what goes out. A node that takes no sound starts with silence.
    pub sound: Sound<V>,
    /// Empty when nothing is connected.
    pub trigger: Option<&'a Sound<V>>,
    /// What comes round to a node that's `late_on_purpose`. Empty when nothing does.
    pub came: Option<&'a Came<V>>,
    /// What a control gives, from -1 to 1, at the end of the block.
    pub control: Wide<V>,
    /// The same for a `Control(fast)`: one for every sample.
    pub controls: [Wide<V>; BLOCK],
    pub note: Note<V>,
    /// Voices whose note begins in this block. Not set when a legato note slides on, or when the song jumps.
    pub started: Which<V>,
    /// The place in `age` jumped just before this block: the song started, someone moved it, or a loop over part of it
    /// went round. A clip looping isn't a jump. Never set inside a Notes box, because a note's age never jumps.
    pub jumped: bool,
    /// How many beats this block lasts.
    pub beats: f32,
    /// How long since the note began. Outside a Notes box, the same as `song`.
    pub age: Clock<V>,
    /// Where the song is.
    pub song: Clock<V>,
    /// How many beats a sample lasts at the song's tempo here, also while it stands still. 0 if nobody has said. It's for
    /// [`Passed`](crate::Passed).
    #[doc(hidden)]
    pub pace: f64,
    /// Set by a node that has nothing left to play, such as a sampler at the end of its recording.
    pub finished: Which<V>,
    /// Set by a node that makes sound, in every block, for the voices whose sound will end by itself: a recording that
    /// doesn't loop, but no saw. A Notes box that plays to the end of the sound asks for it.
    pub will_finish: Which<V>,
    #[doc(hidden)]
    pub shown: [Wide<V>; SHOWS],
    /// The node's own, with the note's. It's the same wherever the song is.
    own: [u32; V],
    /// The same for this block alone.
    seed: [u32; V],
    drawn: [u32; V],
    /// What makes noise as strong at every pitch as it is at 48,000 samples a second.
    noise: f32,
}

impl<const V: usize> Io<'_, V> {
    /// A random number from -1 to 1 for each voice. The same node, note and place always give the same ones. It's for
    /// choices and movement: for noise that's heard, use [`noise`](Self::noise).
    pub fn random(&mut self) -> Wide<V> {
        Wide(from_fn(|v| self.random_for(v)))
    }

    /// Noise, for each voice: ask at least once for every sample. It's `random`, made as much stronger as it takes to be equally
    /// loud at every pitch whatever the sample rate. At 48,000 they're the same number, and at a higher rate it goes past
    /// 1.
    pub fn noise(&mut self) -> Wide<V> {
        self.random() * self.noise
    }

    /// `random` for one voice. It never changes what the others get.
    pub fn random_for(&mut self, v: usize) -> f32 {
        self.drawn[v] += 1;
        either_way(mix(self.seed[v], self.drawn[v]))
    }

    /// A random number from -1 to 1 for one voice, that belongs to this count. The same node, note and count always
    /// give the same one, wherever the song was started and at any sample rate. It's for whatever counts by the song or
    /// the note, such as a new value on each beat. [`random_for`](Self::random_for) goes by the block, and is for
    /// everything else. For a second number at the same count, use twice the count, and twice the count and one more.
    ///
    /// ```
    /// # use kit::*;
    /// # let io = Io::<1>::quiet();
    /// let beat = io.age.beat[0].floor() as i64;
    /// let value = io.random_at(0, beat);
    /// ```
    pub fn random_at(&self, v: usize, count: i64) -> f32 {
        let (low, high) = (count as u32, (count >> 32) as u32);
        either_way(mix(mix(self.own[v], low), high))
    }

    /// Sends a number to the panel. It may be dropped, and never goes in the song.
    pub fn show(&mut self, what: impl Shown, x: Wide<V>) {
        self.shown[what.index()] = x;
    }

    /// For the engine: silence, with nothing connected, no note, and the song standing at its start.
    pub fn quiet() -> Self {
        let clock = Clock {
            beat: [0.0; V],
            each: 0.0,
        };
        Io {
            sound: [Stereo::SILENCE; BLOCK],
            trigger: None,
            came: None,
            control: Wide::ZERO,
            controls: [Wide::ZERO; BLOCK],
            note: Note {
                number: Wide::all(60.0),
                pitch: Value::sliding(Wide::all(60.0), Wide::all(60.0)),
                velocity: Wide::ZERO,
                held: Which::NONE,
                luck: Wide::ZERO,
                since: [0.0; V],
            },
            started: Which::NONE,
            jumped: false,
            beats: 0.0,
            age: clock,
            song: clock,
            pace: 0.0,
            finished: Which::NONE,
            will_finish: Which::NONE,
            shown: [Wide::ZERO; SHOWS],
            own: [0; V],
            seed: [0; V],
            drawn: [0; V],
            noise: 1.0,
        }
    }

    /// For the engine, before every block: where this block's random numbers come from. Work them out with [`mix`], so
    /// a render is the same every time: `own` from the node and the note, and `seed` from those and the place. The rate
    /// is for `noise`.
    pub fn seed(&mut self, own: [u32; V], seed: [u32; V], rate: SampleRate) {
        (self.own, self.seed, self.drawn) = (own, seed, [0; V]);
        self.noise = (rate.0 / 48_000.0).sqrt();
    }
}

/// A number from -1 to 1, out of any there is.
fn either_way(x: u32) -> f32 {
    x as f32 / u32::MAX as f32 * 2.0 - 1.0
}
