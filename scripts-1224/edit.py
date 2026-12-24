import re
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
m='crates/mac/'
sub(m+'src/callback.rs',[
("""const FALLS: Duration = Duration::from_millis(50);
""","""const FALLS: Duration = Duration::from_millis(50);
/// On the Mac, a device that's just been opened can miss some sound in its first half second (#318). So it gets silence,
/// and the song waits, until it has run this long without a fault. The faults seen were up to 0.1 s apart.
const EVEN: Duration = Duration::from_millis(250);
/// A device that never runs evenly gets the song anyway, after this much silence.
const LONGEST: Duration = Duration::from_secs(2);
"""),
("""/// Gives a device its sound, each time it asks.
""","""/// A device that hasn't run evenly for long enough yet. Both are in samples.
#[derive(Default)]
struct Settling {
    /// What it has been given since the last fault, and since it was opened.
    even: u64,
    given: u64,
    /// How many overloads there had been.
    overloads: u64,
}

impl Settling {
    /// Whether the song can begin with the samples it asks for now. `dropout` is nothing if the device has no clock.
    fn is_over(&mut self, samples: usize, rate: u32, dropout: Option<bool>, counts: &Counts) -> bool {
        let overloads = counts.overloads();
        if dropout == Some(true) || overloads != self.overloads {
            (self.even, self.overloads) = (0, overloads);
        }
        let long = |x: Duration| x.as_millis() as u64 * rate as u64 / 1_000;
        let known = dropout.is_some() || counts.is_told_of_overloads();
        let over = !known || self.even >= long(EVEN) || self.given >= long(LONGEST);
        self.even += samples as u64;
        self.given += samples as u64;
        over
    }
}

/// Gives a device its sound, each time it asks.
"""),
("""    due: Option<f64>,
}
""","""    due: Option<f64>,
    /// Nothing once the song has begun.
    settling: Option<Settling>,
}
"""),
("""        let each = |long""","""        counts.waits();
        let settling = Settling {
            overloads: counts.overloads(),
            ..Settling::default()
        };
        let each = |long"""),
("""            due: None,
""","""            due: None,
            settling: Some(settling),
"""),
("""    /// With one channel, both""","""    /// It's silence at first, until the device runs evenly. The song begins after that, and loses nothing.
    ///
    /// With one channel, both"""),
("""        let most = self.out.level();
        let mut song = 0.0;
        for piece in to.chunks_mut(PIECE * channels) {
""","""        let dropout = clock.map(|now| self.due.is_some_and(|due| (now - due).abs() >= 1.0));
        self.due = clock.map(|now| now + samples as f64);
        // A fault seen now came before these samples.
        let early = self.settling.is_some();
        if let Some(settling) = &mut self.settling
            && settling.is_over(samples, self.rate, dropout, &self.counts)
            && !hush
        {
            self.settling = None;
            self.counts.begins();
        }
        let song_plays = self.settling.is_none();
        let most = self.out.level();
        let mut song = 0.0;
        for piece in to.chunks_mut(PIECE * channels).filter(|_| song_plays) {
"""),
("""        let dropout = match (clock, self.due) {
            (Some(now), Some(due)) => (now - due).abs() >= 1.0,
            _ => false,
        };
        self.due = clock.map(|now| now + samples as f64);
""",""),
("""            dropout,
            song,""","""            dropout: dropout == Some(true),
            early,
            song,"""),
])
sub(m+'src/counts.rs',[
("""    dropouts: AtomicU64,
    /// Whether""","""    dropouts: AtomicU64,
    /// A device is open, and the song waits for it to run evenly.
    waiting: AtomicBool,
    /// Those of the dropouts and overloads that came while it waited.
    early_dropouts: AtomicU64,
    early_overloads: AtomicU64,
    /// Whether"""),
("""    /// How much sound it has been given.
""","""    /// How much sound it has been given, with the silence before the song begins.
"""),
("""    pub overloads: Option<u64>,
""","""    pub overloads: Option<u64>,
    /// Those of the dropouts and overloads that came before the song began. Nobody can hear them, because the device
    /// was only getting silence.
    pub early_dropouts: u64,
    pub early_overloads: Option<u64>,
"""),
("""    pub dropout: bool,
    pub memory""","""    pub dropout: bool,
    /// The song hadn't begun when it came.
    pub early: bool,
    pub memory"""),
("""    pub fn overload(&self) {
        self.overloads.fetch_add(1, Relaxed);
    }
""","""    pub fn overload(&self) {
        let early = self.waiting.load(Relaxed);
        self.early_overloads.fetch_add(early as u64, Relaxed);
        self.overloads.fetch_add(1, Relaxed);
    }

    pub(crate) fn overloads(&self) -> u64 {
        self.overloads.load(Relaxed)
    }

    pub(crate) fn is_told_of_overloads(&self) -> bool {
        self.tells.load(Relaxed)
    }

    /// A device is about to be opened, and the song waits for it.
    pub(crate) fn waits(&self) {
        self.waiting.store(true, Relaxed);
    }

    pub(crate) fn begins(&self) {
        self.waiting.store(false, Relaxed);
    }

    pub(crate) fn is_waiting(&self) -> bool {
        self.waiting.load(Relaxed)
    }
"""),
("""        let over = done.took""","""        let early = done.dropout && done.early;
        self.early_dropouts.fetch_add(early as u64, Relaxed);
        let over = done.took"""),
("""        let loud = |x: &AtomicU32|""","""        let told = |x: &AtomicU64| self.is_told_of_overloads().then(|| x.load(Relaxed));
        let loud = |x: &AtomicU32|"""),
("""            overloads: (self.tells.load(Relaxed)).then(|| self.overloads.load(Relaxed)),
""","""            overloads: told(&self.overloads),
            early_dropouts: self.early_dropouts.load(Relaxed),
            early_overloads: told(&self.early_overloads),
"""),
("""            dropout: false,
""","""            dropout: false,
            early: false,
"""),
])
sub(m+'src/keeper.rs',[
("""    /// It's open, and hasn't asked for sound yet.
""","""    /// It's open, and the song hasn't begun: it hasn't asked for sound yet, or doesn't run evenly yet.
"""),
("""            let (state, patience) = if open.began {
                (State::Playing(open.device), STOPPED)
            } else {
                let longer = self.in_vain.min(DOUBLED);
                (State::Starting(open.device), NEVER_BEGAN << longer)
            };
""","""            let patience = match open.began {
                true => STOPPED,
                false => NEVER_BEGAN << self.in_vain.min(DOUBLED),
            };
            let state = match open.began && !self.counts.is_waiting() {
                true => State::Playing(open.device),
                false => State::Starting(open.device),
            };
"""),
])
sub(m+'examples/speakers.rs',[
("""//! there. `--louder`""","""//! there. The song waits until the device has run evenly for a quarter of a second. `--louder`"""),
("""    println!("over time:""","""    println!(
        "before the song:    {} of those dropouts and {} of those overloads, in silence",
        n.early_dropouts,
        known(n.early_overloads)
    );
    println!("over time:"""),
("""        _ if n.song == 0.0 =>""","""        _ if n.song == 0.0 && matches!(state, Some(State::Starting(_))) => {
            Err("the song hadn't begun yet: the device wasn't running evenly".into())
        }
        _ if n.song == 0.0 =>"""),
])
sub(m+'tests/common/mod.rs',[
("""    /// Every device that was opened, or""","""    /// It gives its clock from the first time it asks, so the song waits until it runs evenly. Otherwise it gives none
    /// that first time, and then nothing says how it runs, so the song begins at once.
    pub settles: bool,
    /// Every device that was opened, or"""),
("""        world.playing = Some((callback, 0.0));""","""        world.asked = false;
        world.playing = Some((callback, 0.0));"""),
("""    playing: Option<(Callback, f64)>,
""","""    playing: Option<(Callback, f64)>,
    /// It has asked since it was opened.
    asked: bool,
"""),
("""        let mut world = self.world();
        let (callback, clock) = world.playing.as_mut()""","""        let mut world = self.world();
        let tells = world.settles || world.asked;
        world.asked = true;
        let (callback, clock) = world.playing.as_mut()"""),
("""channels, Some(*clock));
        *clock +=""","""channels, tells.then_some(*clock));
        *clock +="""),
])
sub('plan/core.md',[
("""With no device, it waits for one.
""","""With no device, it waits for one.
- **A device that's just been opened gets silence first,** and the song waits, until it has run for a quarter of a second without a fault, or for 2 seconds at most. On the Mac, sound sometimes came late in the first half second (#318). The song then begins whole. Faults before it are counted apart. A device that can't say how it runs gets the song at once.
"""),
])
