//! Small nodes for the tests, and quick ways to write a plan. Each node gives something the maths can say exactly.
#![allow(dead_code)] // each test program uses some of this
#![allow(clippy::needless_range_loop)] // as nodes are written
use engine::*;
use kit::describe::find;
use nodes as _;
use time::*;

pub mod notes;

/// Fails a test that reserves memory where it may not.
#[global_allocator]
static MEMORY: kit::CountMemory = kit::CountMemory;

pub const RATE: u32 = 48_000;

/// A click of 1 on the exact sample its switch changes.
mod click {
    use kit::*;
    node! {
        id: "test_click", name: "Click", about: "Clicks.", takes: [], gives: Sound,
        settings: { hit: Switch = false, "Each change is a click."; }
    }
    pub struct State<const V: usize>(Option<bool>);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State(None)
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                let now = set.hit.at(i);
                if self.0.is_some_and(|was| was != now) {
                    io.sound[i] = Stereo::both(Wide::ONE);
                }
                self.0 = Some(now);
            }
        }
    }
}

/// A low drum that starts at its loudest, on the exact sample its switch changes. Before the first it's silent.
mod kick {
    use kit::*;
    node! {
        id: "test_kick", name: "Kick", about: "A drum.", takes: [], gives: Sound,
        settings: { hit: Switch = false, "Each change is a hit."; }
    }
    pub struct State<const V: usize> {
        was: Option<bool>,
        /// Samples since the hit.
        age: f32,
        rate: f32,
    }
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State {
                was: None,
                age: f32::INFINITY,
                rate: rate.0,
            }
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                let now = set.hit.at(i);
                if self.was.is_some_and(|was| was != now) {
                    self.age = 0.0;
                }
                self.was = Some(now);
                if self.age.is_finite() {
                    let t = self.age / self.rate;
                    let x = (t * 60.0 * TAU).cos() * (-t * 12.0).exp();
                    io.sound[i] = Stereo::both(Wide::all(x));
                    self.age += 1.0;
                }
            }
        }
    }
}

/// A switch's fade on the left, and the switch itself on the right.
mod fade {
    use kit::*;
    node! {
        id: "test_fade", name: "Fade", about: "Gives its switch.", takes: [], gives: Sound,
        settings: { on: Switch = false, "What it gives."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                io.sound[i] = Stereo {
                    left: set.on.fade(i),
                    right: Wide::all(set.on.at(i) as u8 as f32),
                };
            }
        }
    }
}

/// A steady tone that never stops.
mod tone {
    use kit::*;
    node! {
        id: "test_tone", name: "Tone", about: "A sine.", takes: [], gives: Sound,
        settings: { pitch: Hz(1.0..20000.0) = 440.0, "How high it is."; }
    }
    pub struct State<const V: usize>(f64, f64);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State(0.0, rate.0 as f64)
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                io.sound[i] =
                    Stereo::both(Wide::all((self.0 * std::f64::consts::TAU).sin() as f32));
                self.0 = (self.0 + set.pitch.at(i).0[0] as f64 / self.1).fract();
            }
        }
    }
}

/// Another tone that never stops, an octave above 50 Hz. It starts from silence, and shares nothing with the first.
mod octave {
    use kit::*;
    node! {
        id: "test_octave", name: "Octave", about: "A sine at 100 Hz.", takes: [], gives: Sound, settings: {}
    }
    pub struct State<const V: usize>(f64, f64);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State(0.0, 100.0 / rate.0 as f64)
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                io.sound[i] =
                    Stereo::both(Wide::all((self.0 * std::f64::consts::TAU).sin() as f32));
                self.0 += self.1;
            }
        }
    }
}

/// Its setting on the left, and the sound that came in on the right. So what it was set to can be read off the sound.
mod probes {
    macro_rules! probe {
        ($module:ident $id:literal $($unit:tt)*) => {
            mod $module {
                use kit::*;
                node! {
                    id: $id, name: "Probe", about: "Gives what it's set to.", takes: [sound], gives: Sound,
                    settings: { x: $($unit)*, "What it gives."; }
                }
                pub struct State<const V: usize>;
                impl<const V: usize> Node<V> for State<V> {
                    type Settings<'a> = Settings<'a, V>;
                    fn new(_: SampleRate) -> Self { State }
                    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
                        for i in 0..BLOCK {
                            io.sound[i].left = ToWide::wide(set.x.at(i));
                        }
                    }
                }
            }
        };
    }
    probe!(hz "test_hz" Hz(20.0..20000.0) = 800.0);
    probe!(hz_fast "test_hz_fast" Hz(20.0..20000.0) fast = 800.0);
    probe!(semitones "test_semitones" Semitones(-48.0..48.0) = 0.0);
    probe!(db "test_db" Db(-60.0..24.0) = 0.0);
    probe!(level "test_level" Level(-60.0..6.0) = 0.0);
    probe!(level_fast "test_level_fast" Level(-60.0..6.0) fast = 0.0);
    probe!(percent "test_percent" Percent(0.0..100.0) = 0.0);
    probe!(ms "test_ms" Ms(0.1..2000.0) = 120.0);
    probe!(beats "test_beats" Beats(0.0625..64.0) = 1.0);
    probe!(ratio "test_ratio" Ratio(1.0..20.0) = 4.0);
    probe!(count "test_count" Count(1.0..16.0) = 3.0);
    probe!(note "test_note" Pitch(0.0..127.0) = 60.0);
}

/// Lets its sound through late, as a limiter that looks ahead does.
mod late {
    macro_rules! late {
        ($module:ident $id:literal $ms:literal) => {
            mod $module {
                use kit::*;
                node! {
                    id: $id, name: "Late", about: "Makes the sound late.", takes: [sound], gives: Sound, delays: $ms ms,
                    settings: {}
                }
                pub struct State<const V: usize>(Vec<Stereo<V>>, usize);
                impl<const V: usize> Node<V> for State<V> {
                    type Settings<'a> = Settings<'a, V>;
                    fn new(rate: SampleRate) -> Self {
                        State(vec![Stereo::SILENCE; rate.samples($ms)], 0)
                    }
                    fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
                        for x in &mut io.sound {
                            std::mem::swap(x, &mut self.0[self.1]);
                            self.1 = (self.1 + 1) % self.0.len();
                        }
                    }
                    fn clear(&mut self, which: Which<V>) {
                        let silent = |_, side| which.pick(0.0, side);
                        self.0.iter_mut().for_each(|x| *x = x.each(silent));
                    }
                }
            }
        };
    }
    late!(three "test_late" 3.0); // 144 samples: 4 blocks and a half
    late!(odd "test_later" 7.77); // 373
    late!(long "test_latest" 80.0); // 3,840
}

/// How far through a cycle the song is at every sample on the left, and 10 on the right where it's told of a jump.
mod place {
    use kit::*;
    node! {
        id: "test_place", name: "Place", about: "Says where the song is.", takes: [sound], gives: Sound,
        settings: { cycle: Beats(0.0625..1024.0) = 4.0, "How long it counts for."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                io.sound[i].left = io.song.turn_at(i, set.cycle.end());
            }
            io.sound[0].right += if io.jumped { 10.0 } else { 0.0 };
        }
    }
}

/// The same click, beside sound that comes in.
mod hits {
    use kit::*;
    node! {
        id: "test_hits", name: "Hits", about: "Clicks on top of a sound.", takes: [sound], gives: Sound,
        settings: { hit: Switch = false, "Each change is a click."; }
    }
    pub struct State<const V: usize>(Option<bool>);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State(None)
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                let now = set.hit.at(i);
                if self.0.is_some_and(|was| was != now) {
                    io.sound[i].left += 1.0;
                }
                self.0 = Some(now);
            }
        }
    }
}

/// Counts samples from 1 on the left, and three times as fast below 0 on the right.
mod sides {
    use kit::*;
    node! { id: "test_sides", name: "Sides", about: "Left and right differ.", takes: [], gives: Sound, settings: {} }
    pub struct State<const V: usize>(f32);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State(0.0)
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                self.0 += 1.0;
                io.sound[i] = Stereo {
                    left: Wide::all(self.0),
                    right: Wide::all(-3.0 * self.0),
                };
            }
        }
    }
}

mod beats {
    use kit::*;
    node! { id: "test_beats_in_a_block", name: "Beats", about: "How long a block is.", takes: [], gives: Sound, settings: {} }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(io.beats)); BLOCK];
        }
    }
}

mod pace {
    use kit::*;
    node! { id: "test_pace", name: "Pace", about: "The tempo that an echo in beats goes by, whatever comes in.", takes: [sound], gives: Sound, settings: {} }
    pub struct State<const V: usize>(f64);
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(rate: SampleRate) -> Self {
            State(f64::from(rate.0) * 60.0)
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all((io.pace * self.0) as f32)); BLOCK];
        }
    }
}

mod random {
    use kit::*;
    node! {
        id: "test_random", name: "Random", about: "Noise.", takes: [], gives: Sound,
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
                io.sound[i] = Stereo::both(io.noise());
            }
        }
    }
}

/// Gives the sound that comes in as a control, once a block.
mod follow {
    use kit::*;
    node! {
        id: "test_follow", name: "Follow", about: "Turns a sound into a control.", takes: [sound],
        gives: Control,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.control = io.sound[BLOCK - 1].left;
        }
    }
}

/// The same for every sample.
mod follow_fast {
    use kit::*;
    node! {
        id: "test_follow_fast", name: "Follow fast", about: "Turns a sound into a control.", takes: [sound],
        gives: Control(fast),
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.controls = io.sound.map(|x| x.left);
        }
    }
}

/// Adds up its list on the left, and says how loud its trigger is on the right.
mod list {
    use kit::*;
    node! {
        id: "test_list", name: "List", about: "Adds up its list.", takes: [trigger], gives: Sound,
        settings: { one: Sample = (), "A recording."; },
        list all: "What it adds up." {
            level: Percent(0.0..100.0) = 0.0, "A number.";
            sound: Sample = (), "A recording.";
            name: Text = "", "Some words.";
        }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let first = |a: Option<&Audio>| a.map_or(0.0, |a| a.sound.get(0).unwrap()[0]);
            let each = set
                .all
                .iter()
                .map(|e| e.level * e.id as f32 + first(e.sound) + e.name.len() as f32 * 1000.0);
            let all = each.sum::<f32>() + first(set.one);
            for i in 0..BLOCK {
                io.sound[i].left = Wide::all(all);
                io.sound[i].right = io.trigger.map_or(Wide::all(-1.0), |t| t[i].left);
            }
        }
    }
}

/// Goes wrong in one of three ways, once it's told to. Until then it lets its sound through.
mod breaks {
    macro_rules! breaks {
        ($module:ident $id:literal $ms:literal) => {
            pub mod $module {
                use kit::*;
                choices!(How: No, NotANumber = "Not a number", Huge, Stops, Right = "Right side", TooLoud = "Too loud", Loud);
                node! {
                    id: $id, name: "Breaks", about: "Goes wrong.", takes: [sound], gives: Sound, delays: $ms ms,
                    settings: { how: Choice(How) = How::No, "How it goes wrong."; }
                }
                pub struct State<const V: usize>(Vec<Stereo<V>>, usize);
                impl<const V: usize> Node<V> for State<V> {
                    type Settings<'a> = Settings<'a, V>;
                    fn new(rate: SampleRate) -> Self {
                        State(vec![Stereo::SILENCE; rate.samples($ms) + 1], 0)
                    }
                    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
                        let long = self.0.len();
                        for i in 0..BLOCK {
                            self.0[self.1] = io.sound[i];
                            self.1 = (self.1 + 1) % long;
                            io.sound[i] = match set.how.at(i) {
                                How::No => self.0[self.1],
                                How::NotANumber => Stereo::both(Wide::all(f32::NAN)),
                                How::Huge => Stereo::both(Wide::all(1e30)),
                                How::Stops => self.0[long], // there's no such place
                                How::Right => Stereo { right: Wide::all(f32::NAN), ..self.0[self.1] },
                                How::TooLoud => Stereo::both(Wide::all(1.1e6)),
                                How::Loud => Stereo::both(Wide::all(0.9e6)),
                            };
                        }
                    }
                }
            }
        };
    }
    breaks!(on_time "test_breaks" 0.0);
    breaks!(late "test_breaks_late" 7.77);
}

/// A loud low tone of its own on the left, and the same as a control. From some moment on, neither is a number.
mod breaks_own {
    macro_rules! breaks_own {
        ($module:ident $id:literal $gives:ident $(($fast:ident))?) => {
            mod $module {
                use super::super::breaks::on_time::How;
                use kit::*;
                node! {
                    id: $id, name: "Breaks", about: "Goes wrong.", takes: [], gives: $gives $(($fast))?,
                    settings: { how: Choice(How) = How::No, "Whether it has gone wrong."; }
                }
                pub struct State<const V: usize>(u32, f32);
                impl<const V: usize> Node<V> for State<V> {
                    type Settings<'a> = Settings<'a, V>;
                    fn new(rate: SampleRate) -> Self {
                        State(0, rate.0)
                    }
                    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
                        for i in 0..BLOCK {
                            let well = set.how.at(i) == How::No;
                            let turn = (self.0 as f32 * 50.0 / self.1).fract();
                            let x = if well { (turn * TAU).sin() } else { f32::NAN };
                            self.0 += 1;
                            if stringify!($gives) == "Sound" {
                                io.sound[i] = Stereo::both(Wide::all(x));
                            } else if stringify!($($fast)?) == "fast" {
                                io.controls[i] = Wide::all(x);
                            } else {
                                io.control = Wide::all(x);
                            }
                        }
                    }
                }
            }
        };
    }
    breaks_own!(sound "test_breaks_sound" Sound);
    breaks_own!(control "test_breaks_control" Control);
    breaks_own!(fast "test_breaks_fast" Control(fast));
}

pub const NOT_A_NUMBER: f32 = 1.0;
pub const HUGE: f32 = 2.0;
pub const STOPS: f32 = 3.0;
pub const RIGHT_SIDE: f32 = 4.0;
pub const OVER_120_DB: f32 = 5.0;
pub const UNDER_120_DB: f32 = 6.0;

/// Goes wrong in this way at this tick.
pub fn breaks_at(tick: i64, how: f32) -> Set {
    curve(&[(-1_000_000, 0.0), (tick, how)], Then::Hold)
}

/// Random numbers that are the same each time.
pub struct Luck(u64);

impl Luck {
    /// Each seed from 1 on gives others.
    pub fn of(seed: u64) -> Luck {
        Luck(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed))
    }

    pub fn below(&mut self, n: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % n as u64) as i64
    }
}

/// A plan being written.
#[derive(Clone, Default)]
pub struct Write {
    tracks: Vec<Track>,
    cables: Vec<Cable>,
    next: u64,
}

impl Write {
    pub fn track(&mut self) -> &mut Self {
        self.tracks.push(Track::default());
        self
    }

    /// A node in the last track.
    pub fn node(&mut self, is: &str, set: &[(&'static str, Set)]) -> NodeId {
        if self.tracks.is_empty() {
            self.track();
        }
        self.next += 1;
        let id = NodeId(self.next);
        let is = find(is).unwrap_or_else(|| panic!("no node {is}"));
        let set = set.to_vec();
        let node = plan::Node {
            set,
            ..plan::Node::new(id, is)
        };
        self.tracks.last_mut().unwrap().nodes.push(node);
        id
    }

    pub fn find(&mut self, id: NodeId) -> &mut plan::Node {
        for node in self.tracks.iter_mut().flat_map(|t| &mut t.nodes) {
            if node.id == id {
                return node;
            }
            if let Some(inside) = node.holds.iter_mut().find(|n| n.id == id) {
                return inside;
            }
        }
        panic!("there's no node {}", id.0)
    }

    pub fn cable(&mut self, from: NodeId, to: NodeId, into: Goes) -> CableId {
        let id = CableId(self.cables.len() as u64 + 1);
        self.cables.push(Cable { id, from, to, into });
        id
    }

    /// Sound through each of these in turn. It gives the last cable.
    pub fn chain(&mut self, nodes: &[NodeId]) -> CableId {
        let cables = nodes.windows(2);
        let last = cables.map(|pair| self.cable(pair[0], pair[1], Goes::Sound));
        last.last().expect("a chain has at least two nodes")
    }

    pub fn plan(self, time: TimeMap, heard: NodeId) -> Plan {
        Plan {
            time,
            tracks: self.tracks,
            cables: self.cables,
            heard,
        }
    }

    pub fn hear(self, time: TimeMap, heard: NodeId, start: Start, samples: usize) -> Vec<[f32; 2]> {
        hear(self.plan(time, heard), start, samples)
    }
}

/// Something that's asked once so many samples have been played.
pub type Ask<'a> = (usize, Box<dyn Fn(&mut Remote) + 'a>);

/// Another plan, once so many samples have been played.
pub fn change<'a>(played: usize, plan: Plan, when: When) -> Ask<'a> {
    let ask = move |remote: &mut Remote| {
        remote.change(plan.clone(), when, &[]).unwrap();
    };
    (played, Box::new(ask))
}

/// Plays a plan and asks these things on the way, in order. What nodes delay is still in the sound. It fails if the player
/// reserves or frees anything.
pub fn play_on(plan: Plan, start: Start, asks: &[Ask], samples: usize) -> Vec<[f32; 2]> {
    play_on_at(RATE, plan, start, asks, samples)
}

pub fn play_on_at(
    rate: u32,
    plan: Plan,
    start: Start,
    asks: &[Ask],
    samples: usize,
) -> Vec<[f32; 2]> {
    let (mut player, mut remote) = Player::new(Ready::new(plan, rate).unwrap(), start).unwrap();
    let mut sound = vec![[0.0; 2]; samples];
    let mut played = 0;
    let fill = |player: &mut Player, sound: &mut [[f32; 2]]| {
        let before = kit::CountMemory::uses();
        player.fill(sound);
        assert_eq!(before, kit::CountMemory::uses(), "it reserves or frees");
    };
    for (at, ask) in asks {
        fill(&mut player, &mut sound[played..*at]);
        ask(&mut remote);
        played = *at;
    }
    fill(&mut player, &mut sound[played..]);
    assert_eq!(remote.failed(), None);
    sound
}

/// Renders a plan. It fails if that reserves or frees anything once it's playing.
pub fn hear(plan: Plan, start: Start, samples: usize) -> Vec<[f32; 2]> {
    hear_at(RATE, plan, start, samples)
}

pub fn hear_at(rate: u32, plan: Plan, start: Start, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = Vec::with_capacity(samples);
    let mut uses = None;
    render(Ready::new(plan, rate).unwrap(), start, samples, |piece| {
        // From the first piece on, so that what's reserved to begin with isn't counted.
        let now = kit::CountMemory::uses();
        assert_eq!(*uses.get_or_insert(now), now, "it reserves or frees memory");
        sound.extend_from_slice(piece);
    })
    .unwrap();
    sound
}

pub fn tempo(bpm: f64) -> TimeMap {
    tempos(&[(0, bpm, false)])
}

pub fn tempos(changes: &[(i64, f64, bool)]) -> TimeMap {
    let tempo = |&(at, bpm, glides): &(i64, f64, bool)| TempoChange {
        at: Ticks(at),
        bpm,
        glides,
    };
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempos: Vec<_> = changes.iter().map(tempo).collect();
    TimeMap::new(&[signature], &tempos).unwrap()
}

pub fn curve(points: &[(i64, f32)], then: Then) -> Set {
    let point = |&(at, value): &(i64, f32)| Point {
        at: Ticks(at),
        value,
        then,
    };
    Set::Curve(Curve {
        points: points.iter().map(point).collect(),
        patterns: vec![],
    })
}

/// At `still`, but for where these play: from where, to where if they end, how long a round is, how far into it they
/// begin, and their points.
pub type Around<'a> = (i64, Option<i64>, i64, i64, &'a [(i64, f32)]);

pub fn around(still: f32, then: Then, patterns: &[Around]) -> Set {
    let points = |points: &[(i64, f32)], then| match curve(points, then) {
        Set::Curve(curve) => curve.points,
        _ => unreachable!(),
    };
    let pattern = |&(from, to, round, into, all): &Around| CurvePattern {
        counts: Clock::Song,
        from: Ticks(from),
        to: to.map(Ticks),
        round: Ticks(round),
        into: Ticks(into),
        points: points(all, then),
    };
    Set::Curve(Curve {
        points: points(&[(0, still)], Then::Hold),
        patterns: patterns.iter().map(pattern).collect(),
    })
}

/// A switch that changes at each of these ticks.
pub fn changes(at: impl IntoIterator<Item = i64>) -> Set {
    let mut points = vec![(-1_000_000, 0.0)];
    points.extend(
        at.into_iter()
            .enumerate()
            .map(|(i, at)| (at, ((i + 1) % 2) as f32)),
    );
    curve(&points, Then::Hold)
}

/// The samples where the sound isn't silent.
pub fn clicks(sound: &[[f32; 2]]) -> Vec<usize> {
    (0..sound.len()).filter(|&i| sound[i][0] != 0.0).collect()
}

#[track_caller]
pub fn near(a: f32, b: f32, within: f32) {
    assert!((a - b).abs() <= within, "{a} isn't within {within} of {b}");
}

/// The loudest thing above 2 kHz, in dB. Four filters that each take away what's low, one after another.
pub fn loudest_above_2_khz(rate: u32, sound: impl Iterator<Item = f32>) -> f64 {
    // A Butterworth of the 8th order. A 50 Hz tone comes out 250 dB down.
    let turn = std::f64::consts::TAU * 2_000.0 / rate as f64;
    let (cos, sin) = (turn.cos(), turn.sin());
    let filters = [0.5098, 0.6013, 0.9000, 2.5629].map(|q| {
        let a = sin / (2.0 * q);
        let (b, a0) = ((1.0 + cos) / 2.0, 1.0 + a);
        [
            b / a0,
            -2.0 * b / a0,
            b / a0,
            -2.0 * cos / a0,
            (1.0 - a) / a0,
        ]
    });
    let mut kept = [[0.0; 2]; 4];
    let mut loudest: f64 = 0.0;
    for (i, x) in sound.enumerate() {
        let mut x = x as f64;
        for (f, s) in filters.iter().zip(&mut kept) {
            let y = f[0] * x + s[0];
            *s = [f[1] * x - f[3] * y + s[1], f[2] * x - f[4] * y];
            x = y;
        }
        // The tone itself begins with a corner.
        if i > rate as usize / 4 {
            loudest = loudest.max(x.abs());
        }
    }
    20.0 * (loudest + 1e-12).log10()
}
