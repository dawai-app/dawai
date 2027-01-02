//! The one thread that has the song. Whoever wants something of it asks here, and is answered in turn. So there's one
//! order for everything, and nothing to lock. When nobody asks anything, it works out what held edits wait for.
use crate::{OpenSong, for_a_person};
use link::{Fault, Heard, SaveAsIsAt, Saving, SongsAnswer, Windows};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};
use tools::Bell;

/// What everyone is told once a fault in dawai has stopped it. What plays can go on without it.
const GONE: &str = "the song can't be changed any more, because of a fault in dawai";
const FAULT: Fault = Fault {
    wrong: GONE,
    fix: "Any music goes on until you stop it or quit dawai. Then open dawai again",
    quiet: false,
};
/// And once a person has stopped it.
const QUIET: Fault = Fault {
    wrong: GONE,
    fix: "It's quiet now. Quit dawai and open it again",
    quiet: true,
};
/// The answer if that went wrong too.
const STILL: Fault = Fault {
    wrong: "dawai couldn't stop it, because of another fault",
    fix: "Quit dawai to stop it",
    quiet: false,
};

/// How long windows have to hear that dawai is stopping.
const GOODBYE: Duration = Duration::from_millis(500);

/// How often it looks how far the sound has got, while a song plays. And what has been read, while recordings load.
const WAKES: Duration = Duration::from_millis(10);

/// How long the song's thread has to let go of the sound when dawai stops. Then it's cut from here.
const HANGS: Duration = Duration::from_secs(1);

/// How long stopping waits for the song's thread at most, if the song is kept nowhere.
const STOPS: Duration = Duration::from_secs(2);

/// The same for a song that's kept in a folder: to finish what it's doing, and then for the disk to take what's left.
const LAST_SAVE: Duration = Duration::from_secs(20);

/// Saving can begin to fail with nobody doing anything, and an agent grows quiet by doing nothing. So both are looked at this
/// often too.
const LOOKS: Duration = Duration::from_secs(1);

type Job = Box<dyn FnOnce(&mut OpenSong) + Send>;

enum Work {
    Job(Job),
    Window(Heard),
    /// What a window asked about other songs.
    Songs(SongsAnswer),
    /// How far a "Save as" is that one of them asked for.
    Far(SaveAsIsAt),
    Stop(Sender<Result<(), String>>),
}

/// What was asked next, or `Some(None)` if that's nothing and there's `more` to do meanwhile. `None` once nobody is left to
/// ask.
///
/// It waits no longer than `long`.
fn next(asked: &Receiver<Work>, more: bool, long: Duration) -> Option<Option<Work>> {
    if !more {
        return match asked.recv_timeout(long) {
            Ok(work) => Some(Some(work)),
            Err(RecvTimeoutError::Timeout) => Some(None),
            Err(RecvTimeoutError::Disconnected) => None,
        };
    }
    match asked.try_recv() {
        Ok(work) => Some(Some(work)),
        Err(TryRecvError::Empty) => Some(None),
        Err(TryRecvError::Disconnected) => None,
    }
}

/// Asks the thread that has the song. A clone asks the same one. The song is closed when the last of them is gone.
#[derive(Clone)]
pub struct Owner {
    ask: Arc<Sender<Work>>,
    bell: Bell,
    /// The song is kept in a folder, so there's something to lose.
    is_kept: Arc<AtomicBool>,
    /// Once there's a song. Nothing if it has no sound device.
    cut: Arc<OnceLock<Option<speakers::Cut>>>,
}

impl Owner {
    /// The song is put together on the thread that keeps it. `windows` is there too, and hears of everything that's done.
    pub fn start(
        mut windows: Windows,
        make: impl FnOnce() -> OpenSong + Send + 'static,
    ) -> Result<Owner, String> {
        let (ask, asked) = channel::<Work>();
        let ask = Arc::new(ask);
        let back = Back(Arc::downgrade(&ask));
        let bell = Bell::default();
        let rings = bell.clone();
        let is_kept = Arc::new(AtomicBool::new(false));
        let kept = is_kept.clone();
        let cut = Arc::new(OnceLock::new());
        let its_cut = cut.clone();
        let own = move || {
            let mut song = make();
            song.has_back(back.clone());
            kept.store(song.saving() != Saving::Never, Ordering::Release);
            // Another song that's opened later has the same device.
            let _ = its_cut.set(song.cut_from_anywhere());
            let went = catch_unwind(AssertUnwindSafe(|| {
                keep(&mut song, &mut windows, &asked, &rings, &back);
            }));
            if went.is_err() {
                // Whoever waits for a change asks again, and is told.
                rings.rings(u64::MAX);
                // What's left of the song may be half changed, so only its speakers are used again, to
                // close them. It's kept until then, because what plays belongs to it, and the music goes on.
                windows.fault(&FAULT);
                song.save_no_more();
                after_a_fault(&mut song, &mut windows, &asked, OpenSong::cut);
            }
        };
        let thread = thread::Builder::new().name("song".into());
        let started = thread.spawn(own);
        started.map_err(|e| format!("it couldn't start the thread for the song: {e}"))?;
        Ok(Owner {
            ask,
            bell,
            is_kept,
            cut,
        })
    }

    /// Has something done to the song, once everything asked before is done, and waits for the answer.
    pub fn ask<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut OpenSong) -> T + Send + 'static,
    ) -> Result<T, String> {
        ask(&self.ask, job)
    }

    /// To ask the same, without keeping the song open.
    pub(crate) fn back(&self) -> Back {
        Back(Arc::downgrade(&self.ask))
    }

    /// It rings for each new change in the song.
    pub fn bell(&self) -> Bell {
        self.bell.clone()
    }

    fn cut(&self) -> Option<&speakers::Cut> {
        self.cut.get()?.as_ref()
    }

    /// Passes on what a window says, and doesn't wait.
    pub fn window(&self, heard: Heard) {
        let _ = self.ask.send(Work::Window(heard)); // without the thread, dawai is stopping
    }

    /// After everything asked before, saves the song and lets go of it, fades out what plays, and tells the windows that
    /// dawai is stopping. If something couldn't be saved, this says what and why.
    pub fn stop(&self) -> Result<(), String> {
        // Agents that wait go first, while the song still answers.
        self.bell.closes();
        let (tell, told) = channel();
        if self.ask.send(Work::Stop(tell)).is_err() {
            return Ok(()); // it has stopped already
        }
        // Something that hangs, or a disk that never answers, mustn't keep dawai from stopping.
        let is_kept = self.is_kept.load(Ordering::Acquire);
        let most = if is_kept { LAST_SAVE } else { STOPS };
        let mut went = told.recv_timeout(HANGS);
        if went == Err(RecvTimeoutError::Timeout) {
            // Nobody who has quit dawai should have to hear it for as long as that takes.
            if let Some(cut) = self.cut() {
                cut.for_good();
            }
            went = told.recv_timeout(most.saturating_sub(HANGS));
        }
        match went {
            Ok(went) => went,
            Err(RecvTimeoutError::Disconnected) => Ok(()),
            Err(RecvTimeoutError::Timeout) if !is_kept => Ok(()),
            Err(RecvTimeoutError::Timeout) => Err(format!(
                "dawai or the disk was still busy after {} seconds, so the last changes may not be saved",
                LAST_SAVE.as_secs()
            )),
        }
    }
}

fn ask<T: Send + 'static>(
    to: &Sender<Work>,
    job: impl FnOnce(&mut OpenSong) -> T + Send + 'static,
) -> Result<T, String> {
    let (tell, told) = channel();
    let job: Job = Box::new(move |song| {
        let _ = tell.send(job(song)); // whoever asked can be gone
    });
    to.send(Work::Job(job)).map_err(|_| GONE)?;
    Ok(told.recv().map_err(|_| GONE)?)
}

/// The way back to the song's thread for work that it has begun elsewhere. It doesn't keep the song open.
#[derive(Clone)]
pub(crate) struct Back(Weak<Sender<Work>>);

impl Back {
    /// Nobody has a song.
    pub(crate) fn to_nobody() -> Back {
        Back(Weak::new())
    }

    /// As [`Owner::ask`].
    pub fn ask<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut OpenSong) -> T + Send + 'static,
    ) -> Result<T, String> {
        ask(&*self.0.upgrade().ok_or(GONE)?, job)
    }

    /// The same for how far a "Save as" is.
    pub fn tells_far(&self, far: SaveAsIsAt) {
        if let Some(to) = self.0.upgrade() {
            let _ = to.send(Work::Far(far));
        }
    }

    /// Tells the window that asked, and doesn't wait.
    pub fn answers(&self, answer: SongsAnswer) {
        if let Some(to) = self.0.upgrade() {
            let _ = to.send(Work::Songs(answer)); // without the thread, dawai is stopping
        }
    }
}

fn keep(
    song: &mut OpenSong,
    windows: &mut Windows,
    asked: &Receiver<Work>,
    bell: &Bell,
    back: &Back,
) {
    let mut more = true;
    let how = |song: &OpenSong| (song.saving(), song.troubles(), song.versions_edition());
    let mut saving = how(song);
    let mut told_where = Instant::now();
    let mut looked_who = Instant::now();
    let long = |song: &OpenSong, windows: &Windows| {
        let wakes = song.needs_waking()
            || song.is_reading()
            || song.is_drawing()
            || windows.may_ring()
            || windows.owes_places()
            || windows.wait_for_the_disk()
            || (windows.is_anyone_there() && song.versions_are_behind());
        match wakes {
            true => WAKES,
            false if windows.may_swing() => Windows::EVERY,
            // None of these needs anything of the song. Only the windows want to know how far it is.
            false if windows.watch_far() || windows.owes_loading() => Windows::WATCHES,
            false => LOOKS,
        }
    };
    while let Some(work) = next(asked, more, long(song, windows)) {
        // Whatever is due on the song's clock goes first, here and before the piece below. Each of the two can take some
        // 20 ms.
        let mut news = song.wake() || work.is_some();
        match work {
            None => {}
            Some(Work::Job(job)) => job(song),
            Some(Work::Window(heard)) => {
                windows.heard(heard, song);
                song.has_window(windows.is_anyone_there());
                for asked in windows.wants_songs() {
                    for_a_person::begin(asked, song, back.clone());
                }
            }
            Some(Work::Songs(answer)) => windows.answers(&answer, song),
            Some(Work::Far(far)) => windows.save_as_is_at(far, song),
            Some(Work::Stop(told)) => return stop(song, windows, &told),
        }
        news |= song.wake();
        news |= song.writes_what_is_recorded();
        news |= song.looks_how_busy(Instant::now());
        news |= song.looks_what_failed();
        news |= song.follows_finder();
        news |= windows.does_what_was_measured(song);
        news |= windows.starts_what_waited(song);
        if looked_who.elapsed() >= LOOKS {
            looked_who = Instant::now();
            news |= song.looks_who_is_here(looked_who);
        }
        // Whatever that was, this is the one place to look at what's new in the song. So nobody has to say what they did,
        // to have it saved or to have the windows told. Mostly it only woke up and nothing is new, and then it doesn't look
        // for the windows: with many edits waiting, that takes a while.
        song.save_soon();
        song.read_soon();
        let before = std::mem::replace(&mut saving, how(song));
        news |= saving != before;
        if news {
            windows.look(song);
            let newest = song.stage().song().since(0).next_back();
            // Another song can have changes with the same numbers.
            bell.rings(song.run() << 40 | newest.map_or(0, |change| change.number));
        }
        // After what's new was handed to the disk, and never waiting for it.
        windows.tell_who_waits(song);
        // A clock that's moved by hand only moves when it's asked to, so then every time counts.
        let is_time = song.moves_by_hand()
            || windows.owes_places_at_once()
            || told_where.elapsed() >= Windows::EVERY;
        // After a pause something can still ring, and a jump or an edit can put a setting elsewhere.
        let changes = song.stage().is_playing() || windows.may_ring() || windows.owes_places();
        let changes = changes || windows.may_swing();
        if is_time && windows.want_places() && changes {
            windows.tell_place(song);
            told_where = Instant::now();
        }
        windows.tell_far(song);
        windows.tell_loading(song);
        // One piece after every request, even if the next is there already. Or while they never stop, there would never
        // be a whole list.
        let had_more = std::mem::replace(&mut more, song.work_on_the_list());
        // What has been read is taken after that, because it's quick once the list is whole.
        let took = song.take_what_was_read(more);
        if took || had_more && !more {
            windows.look(song);
        }
        // What has come with it can leave more to do.
        more |= took;
    }
}

/// The disk gets the last changes first, and writes them while what plays fades out. Only then this waits for it, so a slow
/// disk doesn't keep the music going. Windows hear how it went before they hear that dawai stops, because after that they
/// only have what they were told to go by.
fn stop(song: &mut OpenSong, windows: &mut Windows, told: &Sender<Result<(), String>>) {
    song.all_let_go();
    song.save_soon();
    song.close_speakers();
    windows.no_more_files();
    let went = song.close();
    song.stop_long_work();
    windows.look(song);
    windows.tell_who_waits(song);
    windows.stop(GOODBYE);
    let _ = told.send(went); // whoever asked can have given up
}

/// Nobody is left waiting for an answer. A job that's dropped tells whoever asked for it. Nothing is saved here any more,
/// and nobody looks at the song. A person can still stop what plays and rings: nothing can be turned down any more. `cut` does it. The first fault can have come from there, so another is caught.
fn after_a_fault(
    song: &mut OpenSong,
    windows: &mut Windows,
    asked: &Receiver<Work>,
    cut: impl Fn(&mut OpenSong),
) {
    let (mut now, mut fails) = (FAULT, false);
    for work in asked {
        match work {
            Work::Job(_) | Work::Songs(_) | Work::Far(_) => {}
            Work::Window(heard) if heard.wants_quiet() && !now.quiet => {
                // It's tried each time, but once it has failed nobody can say any more that it's quiet.
                fails |= catch_unwind(AssertUnwindSafe(|| cut(song))).is_err();
                if fails {
                    windows.heard_after_fault(heard, &STILL);
                    continue;
                }
                now = QUIET;
                windows.heard_after_fault(heard, &now);
                windows.fault(&now); // after the answer, because this ends all that's open
            }
            Work::Window(heard) => windows.heard_after_fault(heard, &now),
            Work::Stop(told) => {
                song.close_speakers();
                song.stop_long_work();
                windows.stop(GOODBYE);
                let _ = told.send(Ok(())); // whoever asked can have given up
                return;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../link/tests/common/window.rs"]
pub(crate) mod window;

#[cfg(test)]
mod tests {
    use super::window::Window;
    use super::*;
    use crate::{Moves, test_song};
    use link::Door;
    use serde_json::json;
    use song::{By, Id, Step, Who};
    use stage::Ask;
    use std::net::{Ipv4Addr, TcpListener};

    #[test]
    fn windows_hear_of_a_fault_and_are_still_answered() {
        let song = test_song(1).unwrap();
        let make = || OpenSong::new(song, Moves::Steps);
        let owner =
            Owner::start(crate::windows("run".into(), &crate::You::nobody()), make).unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (secret, pages) = ("secret".to_string(), vec![]);
        let hears = owner.clone();
        link::open(listener, Door { secret, pages }, move |heard| {
            hears.window(heard)
        })
        .unwrap();
        let mut window = Window::at(port, None).unwrap();
        window.greet("secret", None);
        // It hears of what others do, although it asked for nothing.
        let title = Step::set(Id::SONG, "name", "Rain");
        let agent = Ask::agent(By::new(&Who::new("a1"), 0, 1));
        let edit = move |song: &mut OpenSong| song.edit(vec![title], agent).is_ok();
        assert_eq!(owner.ask(edit), Ok(true));
        assert_eq!(window.hears("change")["change"]["who"], "a1");

        let fault = owner.ask(|_| -> () { panic!("a fault, for a test") });
        assert_eq!(fault, Err(GONE.into()));
        let example = include_str!("../../link/messages/dawai-fault.json");
        let example: serde_json::Value = serde_json::from_str(example).unwrap();
        assert_eq!(window.hears("fault"), example);
        let ask = window.asks(json!({"is": "play"}));
        assert_eq!(window.hears("refused")["ask"], ask);
        // Pausing is all that's still done, and from then on everyone hears that it's quiet.
        let example = include_str!("../../link/messages/dawai-fault-quiet.json");
        let example: serde_json::Value = serde_json::from_str(example).unwrap();
        let ask = window.asks(json!({"is": "pause"}));
        assert_eq!(window.hears("answer")["ask"], ask);
        assert_eq!(window.hears("fault"), example);
        let ask = window.asks(json!({"is": "pause"}));
        assert_eq!(window.hears("answer")["ask"], ask);
        let ask = window.asks(json!({"is": "play"}));
        assert_eq!(window.hears("refused")["ask"], ask);
        let mut later = Window::at(port, None).unwrap();
        later.say(&json!({"is": "hello", "version": 1, "secret": "secret"}));
        later.hears("hello");
        assert_eq!(later.hears("fault"), example);
        assert_eq!(owner.stop(), Ok(()));
        window.hears("stopping");
    }

    #[test]
    fn a_second_fault_while_stopping_is_said_and_everyone_is_still_answered() {
        let (ask, asked) = channel::<Work>();
        let thread = thread::spawn(move || {
            let mut song = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
            let mut windows = crate::windows("run".into(), &crate::You::nobody());
            let cut = |_: &mut OpenSong| -> () { panic!("another fault, for a test") };
            after_a_fault(&mut song, &mut windows, &asked, cut);
        });
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (secret, pages, hears) = ("secret".to_string(), vec![], ask.clone());
        link::open(listener, Door { secret, pages }, move |heard| {
            let _ = hears.send(Work::Window(heard));
        })
        .unwrap();
        let mut window = Window::at(port, None).unwrap();
        window.say(&json!({"is": "hello", "version": 1, "secret": "secret"}));
        window.hears("hello");
        window.hears("fault");
        for _ in 0..3 {
            let ask = window.asks(json!({"is": "pause"}));
            let refused = window.hears("refused");
            assert_eq!(refused["ask"], ask);
            assert_eq!(refused["fix"], STILL.fix);
        }
        let (tell, told) = channel();
        ask.send(Work::Stop(tell)).unwrap();
        assert_eq!(told.recv(), Ok(Ok(())));
        window.hears("stopping");
        thread.join().unwrap();
    }
}

#[cfg(test)]
mod in_turn {
    use super::*;
    use crate::{Moves, RATE, test_song};
    use song::{By, Kind, Step, Value, Who};
    use stage::{Ask, When};

    const HELD: usize = 5;

    /// The song's thread, right after the bar came for some edits whose recordings aren't loaded.
    fn with_held_edits() -> Owner {
        let owner = Owner::start(crate::windows("run".into(), &crate::You::nobody()), || {
            OpenSong::new(test_song(1).unwrap(), Moves::Steps)
        })
        .unwrap();
        let hold = |open: &mut OpenSong| {
            open.play().unwrap();
            open.go_on(100, |_| {}).unwrap();
            // A recording that nobody hears yet wouldn't wait for the bar, so each changes the tempo too.
            let tempo = open
                .stage()
                .song()
                .records()
                .of(Kind::Tempo)
                .next()
                .unwrap()
                .0;
            for n in 0..HELD {
                let sample = open.make_steps(|song| song.new_id(Kind::Sample));
                let fields: [(&str, Value); 5] = [
                    ("name", "Kick".into()),
                    ("file", format!("{n}.wav").as_str().into()),
                    ("rate", 48_000i64.into()),
                    ("frames", 100i64.into()),
                    ("channels", 1i64.into()),
                ];
                let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::AtBar(2));
                let faster = Step::set(tempo, "bpm", 130.0 + n as f64);
                open.edit(vec![Step::make(sample, fields), faster], ask)
                    .unwrap();
            }
            assert_eq!(open.stage().lists(), 0);
            open.go_on(4 * RATE as usize, |_| {}).unwrap();
            let waiting = open.stage().waiting();
            assert_eq!(waiting.len(), HELD);
            assert!(
                waiting.iter().all(|line| line.held && !line.worked_out),
                "{waiting:?}"
            );
        };
        owner.ask(hold).unwrap();
        owner
    }

    /// Whether every held edit now says what it waits for.
    fn has_a_whole_list(open: &mut OpenSong) -> bool {
        let waiting = open.stage().waiting();
        waiting
            .iter()
            .all(|line| line.worked_out && !line.loading.is_empty())
    }

    #[test]
    fn it_works_out_what_edits_wait_for_while_nobody_asks() {
        // A busy Mac can need longer than the first time, but it's only asked once each time.
        let waits = [30, 300, 3_000].map(Duration::from_millis);
        let whole = waits.into_iter().any(|wait| {
            let owner = with_held_edits();
            thread::sleep(wait);
            owner.ask(has_a_whole_list).unwrap()
        });
        assert!(whole, "nobody asked, and still there's no list");
    }

    #[test]
    fn requests_that_never_stop_dont_hold_the_list_up() {
        let owner = with_held_edits();
        // All of them are there before the first is looked at, so it's never idle in between.
        let (go, wait) = channel::<()>();
        let first: Job = Box::new(move |_| wait.recv().unwrap());
        owner.ask.send(Work::Job(first)).unwrap();
        let (tell, told) = channel();
        for _ in 0..HELD + 4 {
            let tell = tell.clone();
            let look: Job = Box::new(move |song| tell.send(has_a_whole_list(song)).unwrap());
            owner.ask.send(Work::Job(look)).unwrap();
        }
        go.send(()).unwrap();
        drop(tell);
        assert_eq!(told.iter().last(), Some(true));
    }

    #[test]
    fn it_ends_when_nobody_is_left_even_with_more_to_do() {
        let (ask, asked) = channel::<Work>();
        assert!(matches!(next(&asked, true, LOOKS), Some(None)));
        drop(ask);
        assert!(next(&asked, true, LOOKS).is_none());
        assert!(next(&asked, false, LOOKS).is_none());
        assert!(next(&asked, false, WAKES).is_none());
    }
}
