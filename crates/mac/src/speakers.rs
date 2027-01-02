//! Keeps the Mac's sound device open from a thread of its own, and plays what it's handed.
use crate::callback::Out;
use crate::counts::{Counts, Numbers};
use crate::keep::Kept;
use crate::keeper::{Devices, Keeper, State};
use crate::voice::{Cut, Hands, Heard};
use engine::Player;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle, sleep};
use std::time::{Duration, Instant};

/// How often it looks whether the device or its rate has changed, and whether it still plays.
const LOOK: Duration = Duration::from_millis(100);

/// The first look opens the device, and whoever starts this waits so long for it at most.
const OPENS: Duration = Duration::from_secs(2);

/// Stopping waits this long at most for the sound to fade out. A device that has stopped asking never does.
const FADES: Duration = Duration::from_millis(500);
/// And then this long for the device to play what it was given last.
const LAST: Duration = Duration::from_millis(50);

/// The sound device, open on silence until something is played. Dropping this closes it, with a short fade.
pub struct Speakers {
    counts: Arc<Counts>,
    hands: Hands,
    out: Out,
    /// A person has moved Volume since it was opened.
    was_turned: bool,
    /// Nothing before the first look.
    state: Arc<Mutex<Option<State>>>,
    /// Saying something makes it look at once.
    look: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Speakers {
    /// Having no sound device isn't a mistake: [`state`](Speakers::state) says so. If `out` is muted nothing is ever
    /// heard, whatever is played.
    pub fn open<D: Devices + Send + 'static>(devices: D, out: Out) -> Result<Speakers, String> {
        Speakers::open_until(devices, out, None)
    }

    /// The same, and for a test it's closed this long after the last sound of a paused song, and not after a minute.
    pub fn open_until<D: Devices + Send + 'static>(
        devices: D,
        out: Out,
        rests: Option<Duration>,
    ) -> Result<Speakers, String> {
        Speakers::open_within(devices, out, rests, OPENS)
    }

    /// The same, and for a test with a slow device it waits this long for the first look.
    pub fn open_within<D: Devices + Send + 'static>(
        devices: D,
        out: Out,
        rests: Option<Duration>,
        opens: Duration,
    ) -> Result<Speakers, String> {
        let counts = Arc::new(Counts::default());
        let state = Arc::new(Mutex::new(None));
        let (look, asked) = channel();
        let (looked, first) = channel();
        let (gives, given) = channel();
        let (its_state, its_counts) = (state.clone(), counts.clone());
        let run = move || {
            // An open device can't move between threads, so what keeps it is made here.
            let (mut keeper, hands) = Keeper::new(devices, out, its_counts);
            keeper.rests = rests.unwrap_or(keeper.rests);
            let _ = gives.send(hands);
            let mut next = Instant::now();
            loop {
                // Each Play asks for a look at once. Many of them can come together, and that's not a second without sound.
                let now = if Instant::now() < next {
                    keeper.look_early()
                } else {
                    next = Instant::now() + LOOK;
                    keeper.look()
                };
                *lock(&its_state) = Some(now);
                let _ = looked.send(()); // only the first is waited for
                let left = next.saturating_duration_since(Instant::now());
                if asked.recv_timeout(left) == Err(RecvTimeoutError::Disconnected) {
                    break;
                }
            }
            if !keeper.hush() {
                let began = Instant::now();
                while !keeper.hush() && began.elapsed() < FADES {
                    sleep(Duration::from_millis(5));
                }
                sleep(LAST);
            }
        };
        let thread = Builder::new().name("speakers".into()).spawn(run);
        let thread = thread.map_err(|e| format!("The sound couldn't be started: {e}"))?;
        let hands = given.recv();
        let hands = hands.map_err(|_| "The sound stopped as it started.".to_string())?;
        // If it takes longer, it goes on by itself.
        let _ = first.recv_timeout(opens);
        Ok(Speakers {
            counts,
            hands,
            out,
            was_turned: false,
            state,
            look: Some(look),
            thread: Some(thread),
        })
    }

    /// See [`Hands::play`]. If the device was closed for a while, it's opened again.
    pub fn play(&mut self, player: Player, rate: u32) -> Result<Heard, String> {
        let heard = self.hands.play(player, rate)?;
        if let Some(look) = &self.look {
            let _ = look.send(()); // the thread is only gone after a mistake of its own
        }
        Ok(heard)
    }

    /// Whether nothing is ever heard, whatever is played.
    pub fn is_muted(&self) -> bool {
        self.out.muted
    }

    /// Volume: how loud it plays, in dB from the song's own level, or would play if it weren't muted. Endlessly low if it's off.
    pub fn level(&self) -> f32 {
        self.hands.volume()
    }

    /// Only for a person's own hand on Volume. See [`Hands::turn`].
    pub fn turn(&mut self, db: f32) {
        self.was_turned = true;
        self.hands.turn(db);
    }

    /// Whether Volume has been moved since it was opened, also if it's back where it began.
    pub fn was_turned(&self) -> bool {
        self.was_turned
    }

    /// The song stands still. See [`Hands::rest`].
    pub fn rest(&self) {
        self.hands.rest();
    }

    /// The song stands still, and something may soon be heard: see [`Hands::wake`]. It doesn't wait for the device.
    pub fn wake(&self) {
        self.hands.wake();
        if let Some(look) = &self.look {
            let _ = look.send(()); // as for another player
        }
    }

    /// See [`Hands::let_go`].
    pub fn let_go(&mut self) -> bool {
        self.hands.let_go()
    }

    /// See [`Hands::is_let_go`].
    pub fn is_let_go(&self) -> bool {
        self.hands.is_let_go()
    }

    /// See [`Hands::cut`].
    pub fn cut(&self) -> Cut {
        self.hands.cut()
    }

    /// The song goes on with the player that's there already. If the device was closed for a while, it's opened again.
    pub fn go_on(&self) {
        self.hands.go_on();
        if let Some(look) = &self.look {
            let _ = look.send(()); // as for another player
        }
    }

    /// See [`Hands::keep`].
    pub fn keep(&mut self, seconds: u32, rate: u32, plays: bool) -> Result<Kept, String> {
        self.hands.keep(seconds, rate, plays)
    }

    /// See [`Hands::copied`].
    pub fn copied(&mut self, of: Option<&Heard>, to: impl FnMut(Option<&[[f32; 2]]>)) {
        self.hands.copied(of, to);
    }

    /// Frees the players that are done with. Call it now and then.
    pub fn tidy(&mut self) {
        self.hands.tidy();
    }

    /// How it was at the last look. Nothing before the first one.
    pub fn state(&self) -> Option<State> {
        lock(&self.state).clone()
    }

    /// Before the first look is over, something that says whether it still isn't, for whoever waits without these.
    pub fn still_opens(&self) -> Option<Box<dyn Fn() -> bool + Send>> {
        let state = self.state.clone();
        let still = move || lock(&state).is_none();
        match still() {
            true => Some(Box::new(still)),
            false => None,
        }
    }

    /// See [`Counts::warns_as_if`].
    pub fn warns_as_if(&self, part: f64) {
        self.counts.warns_as_if(part);
    }

    pub fn numbers(&self) -> Numbers {
        self.counts.numbers()
    }
}

impl Drop for Speakers {
    fn drop(&mut self) {
        self.look = None;
        if let Some(thread) = self.thread.take() {
            // If it stopped with a mistake, there's nothing left to stop.
            let _ = thread.join();
        }
    }
}

/// The audio thread never takes this.
fn lock(state: &Mutex<Option<State>>) -> MutexGuard<'_, Option<State>> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}
