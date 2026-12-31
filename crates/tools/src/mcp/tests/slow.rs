//! An edit that needs something slow first: what others can do meanwhile, and what may have changed once it's there. The
//! slow part is held up until the test lets it go on.
use super::*;
use song::{Kind, Records, Song};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};

const RATE: u32 = 48_000;

/// A sample called Break of a second, with a hit at a quarter and at a half of it.
struct Held {
    desk: Desk,
    stand: Arc<Mutex<Stand>>,
    slow: Mutex<Receiver<Slow>>,
    sample: Id,
}

fn burst(at: &[usize]) -> crate::Recording {
    let mut sound = vec![[0.0; 2]; RATE as usize];
    for start in at {
        for i in 0..2_400 {
            let x = 0.5 * (-(i as f32) / 400.0).exp() * (i as f32 * 0.9).cos();
            sound[start + i] = [x; 2];
        }
    }
    let sound = sound.into();
    crate::Recording { rate: RATE, sound }
}

fn fern() -> Ask {
    Ask::person(song::By::new(&Who::new("fern"), 0, 1))
}

impl Held {
    fn new() -> Held {
        let (desk, stand) = desk();
        let (tell, slow) = channel();
        let sample = {
            let mut stand = stand.lock().unwrap();
            stand.slow = Some(tell);
            stand
                .recordings
                .insert("break.wav", burst(&[12_000, 24_000]));
            stand.recordings.insert("other.wav", burst(&[30_000]));
            stand.recordings.insert("silent.wav", burst(&[]));
            let mut sample = None;
            stand
                .stage
                .make_steps(&mut |song: &mut Song| sample = Some(song.new_id(Kind::Sample)));
            let sample = sample.unwrap();
            let fields = [
                ("name", "Break".into()),
                ("file", "break.wav".into()),
                ("rate", 48_000i64.into()),
                ("frames", 48_000i64.into()),
                ("channels", 1i64.into()),
            ];
            let made = stand.stage.edit(vec![Step::make(sample, fields)], fern());
            made.unwrap();
            sample
        };
        look(&desk, json!({"me": "Juniper"}));
        let held = Held {
            desk,
            stand,
            slow: Mutex::new(slow),
            sample,
        };
        // The first look gives a name.
        held.edit(json!([{"set": {"song.aim": "-9 LUFS"}}]), &|| true);
        held
    }

    /// The slow part, as soon as it's asked for.
    fn job(&self) -> Slow {
        let slow = self.slow.lock().unwrap();
        slow.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    /// As if the refusal had been two seconds earlier.
    fn a_while_passes(&self) {
        let who = self.stand.lock().unwrap().people[0].who.clone();
        self.desk.agents.a_while_passes(&who);
    }

    fn me(&self) -> String {
        self.stand.lock().unwrap().people[0].name.clone()
    }

    fn edit(&self, steps: Value, is_there: &dyn Fn() -> bool) -> (String, bool) {
        self.edit_at(steps, None, is_there)
    }

    fn edit_at(
        &self,
        steps: Value,
        when: Option<&str>,
        is_there: &dyn Fn() -> bool,
    ) -> (String, bool) {
        let mut fields = json!({"me": self.me(), "steps": steps});
        if let Some(when) = when {
            fields["when"] = when.into();
        }
        let params = json!({"name": "edit", "arguments": fields});
        let message = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": params});
        let bytes = message.to_string();
        let answer = self
            .desk
            .answer(&Head::default(), bytes.as_bytes(), is_there);
        let result = answer.body.unwrap()["result"].clone();
        let text = result["content"][0]["text"].as_str().unwrap();
        (text.into(), result["isError"].as_bool().unwrap())
    }

    /// A `hear` of this agent's, with something done before what it plays is there.
    fn hears(&self, me: &str, do_this: impl FnOnce(&Held)) -> (String, bool) {
        thread::scope(|scope| {
            let call = scope.spawn(|| call(&self.desk, "hear", json!({"me": me, "bars": "1"})));
            let job = self.job();
            do_this(self);
            job();
            call.join().unwrap()
        })
    }

    fn records(&self) -> Records {
        let stand = self.stand.lock().unwrap();
        stand.stage.song().records().clone()
    }

    fn theirs(&self, step: Step) {
        let mut stand = self.stand.lock().unwrap();
        stand.stage.edit(vec![step], fern()).unwrap();
    }

    /// Cuts it at its hits, and does something else before they're found. Gives the reply, and the song from just before
    /// that reply.
    fn meanwhile(
        &self,
        steps: Value,
        when: Option<&str>,
        do_this: impl FnOnce(&Held),
    ) -> (String, bool, Records) {
        thread::scope(|scope| {
            let call = scope.spawn(|| self.edit_at(steps, when, &|| true));
            let job = self.job();
            do_this(self);
            let before = self.records();
            job();
            let (text, is_error) = call.join().unwrap();
            (text, is_error, before)
        })
    }

    fn slices(&self) -> usize {
        self.records().naming_of(self.sample, Kind::Entry).count()
    }
}

fn hits() -> Value {
    json!([{"set": {"break.slices": "hits"}}])
}

#[test]
fn others_go_on_while_hits_are_found_and_then_it_is_cut() {
    let held = Held::new();
    let (says, is_error, _) = held.meanwhile(hits(), None, |held| {
        let (says, is_error) = held.edit(json!([{"set": {"song.aim": "-10 LUFS"}}]), &|| true);
        assert!(!is_error, "{says}");
        held.theirs(Step::set(held.sample, "channels", 2i64));
    });
    assert!(!is_error, "{says}");
    assert!(
        says.contains("\nBreak has 2 slices, one at each hit: "),
        "{says}"
    );
    assert_eq!(held.slices(), 2);
}

#[test]
fn what_changed_meanwhile_is_refused_and_nothing_is_left() {
    let changed =
        "Break was changed while its hits were being found. Try again. Nothing was changed.";
    let removed = "Break was removed while its hits were being found. look shows what's there. \
                   Nothing was changed.";
    for (is_removed, expected) in [(false, changed), (true, removed)] {
        let held = Held::new();
        let steps = json!([{"set": {"song.aim": "-11 LUFS"}}, {"set": {"break.slices": "hits"}}]);
        let (says, is_error, before) = held.meanwhile(steps, None, |held| {
            held.theirs(match is_removed {
                true => Step::Remove(held.sample),
                false => Step::set(held.sample, "file", "other.wav"),
            });
        });
        assert_eq!((says, is_error), (format!("Step 2: {expected}"), true));
        assert!(before == held.records());
    }
}

#[test]
fn a_bar_that_goes_by_meanwhile_is_refused() {
    let held = Held::new();
    held.stand.lock().unwrap().stage.play();
    let (says, is_error, before) = held.meanwhile(hits(), Some("bar 3"), |held| {
        held.stand.lock().unwrap().stage.play_to(5 * 4 * 24_000);
    });
    let expected = "Bar 3 went by while the hits of Break were being found. Ask for a later bar, or leave `when` out. \
                    Nothing was changed.";
    assert_eq!((says.as_str(), is_error), (expected, true));
    assert!(before == held.records());
    // One that had gone by before isn't looked for at all.
    let (says, is_error) = held.edit_at(hits(), Some("bar 3"), &|| true);
    assert!(
        is_error && says.starts_with("Bar 3 has already gone by. "),
        "{says}"
    );
    assert!(held.slow.lock().unwrap().try_recv().is_err());
}

#[test]
fn nothing_changes_for_an_agent_that_has_left() {
    let held = Held::new();
    let before = held.records();
    // It leaves while the hits are being found, and their finding isn't begun after that.
    let (says, is_error) = held.edit(hits(), &|| false);
    assert!(
        is_error && says.starts_with("Nobody is there any more. "),
        "{says}"
    );
    held.slow.lock().unwrap().try_recv().unwrap()();
    assert!(before == held.records());
    // Its call isn't running any more.
    let calls = held.stand.lock().unwrap().calls.clone();
    let begun = calls.iter().filter(|begins| **begins).count();
    assert_eq!((calls.last(), calls.len()), (Some(&false), 2 * begun));
}

#[test]
fn closing_doesnt_wait_until_they_are_found() {
    let held = Held::new();
    let before = held.records();
    thread::scope(|scope| {
        let call = scope.spawn(|| held.edit(hits(), &|| true));
        let _job = held.job();
        held.desk.bell.closes();
        let (says, is_error) = call.join().unwrap();
        assert!(is_error && says.starts_with("dawai is closing. "), "{says}");
    });
    assert!(before == held.records());
}

/// The first run did that step already when it came to the hits.
#[test]
fn a_step_before_hits_leaves_no_trace_when_there_are_none() {
    let held = Held::new();
    held.theirs(Step::set(held.sample, "file", "silent.wav"));
    held.theirs(Step::set(Id::SONG, "aim", -12.0));
    let mine = json!({"set": {"song.aim": "-11 LUFS"}});
    let steps = json!([mine, {"set": {"break.slices": "hits"}}]);
    let (says, is_error, before) = held.meanwhile(steps, None, |_| {});
    let none = "Step 2: There are no clear hits in Break. Cut it in equal parts: \"8 equal\". Nothing was changed.";
    assert_eq!((says.as_str(), is_error), (none, true));
    assert!(before == held.records());
    // Nor does it count as having seen what someone else did.
    let (says, is_error) = held.edit(json!([mine]), &|| true);
    assert!(
        is_error && says.starts_with("Someone else changed this"),
        "{says}"
    );
}

#[test]
fn hear_refuses_to_try_what_takes_work_of_its_own() {
    let held = Held::new();
    let before = held.records();
    let hears = |steps: Value| {
        let fields = json!({"me": held.me(), "bars": "1", "steps": steps});
        let params = json!({"name": "hear", "arguments": fields});
        let message = json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": params});
        let bytes = message.to_string();
        let answer = held
            .desk
            .answer(&Head::default(), bytes.as_bytes(), &|| true);
        let result = answer.body.unwrap()["result"].clone();
        assert_eq!(result["isError"], true, "{result}");
        result["content"][0]["text"].as_str().unwrap().to_string()
    };
    let says = "ear can't try that yet, because it takes work of its own first. Leave it out, or make it with edit.";
    let cut = json!({"set": {"break.slices": "hits"}});
    let one = hears(json!([cut]));
    assert!(one[1..] == *says, "{one}");
    let second = hears(json!([{"set": {"song.aim": "-10 LUFS"}}, cut]));
    assert_eq!(second, format!("Step 2: h{says}"));
    // Recording some bars takes work of its own too.
    assert_eq!(hears(recorded()), format!("Step 1: h{says}"));
    assert!(held.slow.lock().unwrap().try_recv().is_err());
    assert!(before == held.records());
}

/// The song says it's a second long, and the file is 11 minutes.
#[test]
fn a_recording_longer_than_the_song_says_is_refused_before_it_is_looked_through() {
    let held = Held::new();
    let long = crate::Recording {
        rate: 10,
        sound: vec![[0.0; 2]; 6_050].into(),
    };
    let mut stand = held.stand.lock().unwrap();
    stand.recordings.insert("break.wav", long);
    drop(stand);
    let (says, is_error) = held.edit(json!([{"set": {"break.slices": "hits"}}]), &|| true);
    assert!(
        is_error && says.starts_with("Break is 11 minutes long, "),
        "{says}"
    );
    assert!(held.slow.lock().unwrap().try_recv().is_err());
}

/// Counts the recordings it makes, until each is let go of.
pub struct Counts(pub Arc<AtomicUsize>);

struct Counted(Arc<AtomicUsize>);

impl crate::Recorder for Counts {
    fn has_room(&self, _: usize) -> Result<(), String> {
        Ok(())
    }

    fn keep(&self, recording: crate::Recording) -> Result<crate::BroughtIn, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let held = Arc::new(Counted(self.0.clone()));
        Ok(crate::BroughtIn {
            file: "new.wav".into(),
            recording,
            held,
        })
    }
}

/// A second of sound, whatever the file.
impl crate::Importer for Counts {
    fn bring_in(
        &self,
        file: &str,
        is_wanted: &dyn Fn() -> bool,
    ) -> Result<crate::Imported, crate::NotImported> {
        assert!(is_wanted());
        let new = crate::Recorder::keep(self, burst(&[12_000])).unwrap();
        Ok(crate::Imported {
            new,
            source: file.rsplit('/').next().unwrap().into(),
            channels: 2,
            note: None,
            loops: None,
        })
    }
}

impl crate::Holds for Counted {
    fn stays(&self, _: bool) {}
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// What the stand-in renders: one track, and what arrives at Master.
pub struct Steady {
    song: Records,
    left: usize,
    pieces: Vec<Vec<[f32; 2]>>,
}

impl Steady {
    pub fn new(song: Records) -> Steady {
        Steady {
            song,
            left: 50,
            pieces: vec![vec![[0.25; 2]; 480]; 3],
        }
    }
}

impl crate::Sound for Steady {
    fn starts(&self) -> Vec<(song::Id, Vec<(time::Ticks, i64)>)> {
        vec![]
    }

    fn rate(&self) -> u32 {
        RATE
    }

    fn samples(&self) -> usize {
        self.left * 480
    }

    fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]> {
        self.left = self.left.checked_sub(1)?;
        Some(&self.pieces)
    }

    fn still_sounding(&self) -> bool {
        false
    }

    fn broken(&mut self) -> Vec<Id> {
        vec![]
    }

    fn song(&self) -> &Records {
        &self.song
    }

    fn pitches(&self) -> Vec<Vec<i64>> {
        vec![vec![60]]
    }
}

fn recorded() -> Value {
    let main = json!({"add": "sample", "name": "Chop", "render": "main", "bars": "1"});
    json!([main, {"set": {"song.aim": "-11 LUFS"}}])
}

impl Held {
    fn held(&self) -> usize {
        self.stand.lock().unwrap().holds.load(Ordering::SeqCst)
    }
}

#[test]
fn others_go_on_while_bars_are_recorded() {
    let held = Held::new();
    let (says, is_error, _) = held.meanwhile(recorded(), None, |held| {
        let steps = json!([{"set": {"song.tempo": 124}}]);
        let (says, is_error) = held.edit(steps, &|| true);
        assert!(!is_error, "{says}");
    });
    assert!(!is_error, "{says}");
    let line = "\nRecorded Chop: bar 1 of the song, 4 beats long\n";
    assert!(says.contains(line), "{says}");
}

/// Each time the recording was finished, or nearly, and nothing holds it any more.
#[test]
fn a_recording_that_no_edit_uses_is_let_go_of() {
    // Someone else changed what the edit changes.
    let held = Held::new();
    let (says, is_error, before) = held.meanwhile(recorded(), None, |held| {
        held.theirs(Step::set(Id::SONG, "aim", -12.0));
    });
    let ends = "Nothing was changed. The recording wasn't kept, because the edit wasn't made.";
    assert!(is_error && says.ends_with(ends), "{says}");
    assert!(before == held.records());
    assert_eq!(held.held(), 0);

    // The bar went by.
    let held = Held::new();
    held.stand.lock().unwrap().stage.play();
    let (says, is_error, _) = held.meanwhile(recorded(), Some("bar 3"), |held| {
        held.stand.lock().unwrap().stage.play_to(5 * 4 * 24_000);
    });
    let late = "Bar 3 went by while Chop was being recorded. ";
    assert!(is_error && says.starts_with(late), "{says}");
    assert_eq!(held.held(), 0);

    // The agent left.
    let held = Held::new();
    let before = held.records();
    let (says, is_error) = held.edit(recorded(), &|| false);
    assert!(is_error && says.starts_with("Nobody is there "), "{says}");
    held.slow.lock().unwrap().try_recv().unwrap()();
    assert_eq!(held.held(), 0);
    assert!(before == held.records());

    // dawai closes.
    let held = Held::new();
    thread::scope(|scope| {
        let call = scope.spawn(|| held.edit(recorded(), &|| true));
        let job = held.job();
        held.desk.bell.closes();
        let (says, is_error) = call.join().unwrap();
        assert!(is_error && says.starts_with("dawai is closing. "), "{says}");
        job();
    });
    assert_eq!(held.held(), 0);
}

fn brought_in() -> Value {
    let file = |name: &str| json!({"add": "sample", "file": format!("/Loops/{name}")});
    json!([file("kick.wav"), file("snare.wav"), {"set": {"song.aim": "-11 LUFS"}}])
}

/// Both files are read in one go, so there's one wait.
#[test]
fn others_go_on_while_files_are_read() {
    let held = Held::new();
    let (says, is_error, _) = held.meanwhile(brought_in(), None, |held| {
        let steps = json!([{"set": {"song.tempo": 124}}]);
        let (says, is_error) = held.edit(steps, &|| true);
        assert!(!is_error, "{says}");
    });
    assert!(!is_error, "{says}");
    for name in ["kick", "snare"] {
        assert!(says.contains(&format!("\nAdded {name} (")), "{says}");
    }
}

#[test]
fn a_bar_that_goes_by_while_files_are_read_leaves_none_of_them() {
    let held = Held::new();
    held.stand.lock().unwrap().stage.play();
    let (says, is_error, before) = held.meanwhile(brought_in(), Some("bar 3"), |held| {
        held.stand.lock().unwrap().stage.play_to(5 * 4 * 24_000);
    });
    let expected = "Bar 3 went by while 2 sound files were being read. Ask for a later bar, or leave `when` out. Nothing was changed.";
    assert_eq!((says.as_str(), is_error), (expected, true));
    assert!(before == held.records());
    assert_eq!(held.held(), 0);
}

#[test]
fn an_edit_that_was_slow_never_lands_in_another_song() {
    let held = Held::new();
    let cut = json!([{"set": {"break.slices": "hits"}}]);
    let (text, is_error, _) = held.meanwhile(cut, None, |held| {
        held.stand.lock().unwrap().opens_another();
    });
    assert!(is_error && text.starts_with(OPENED), "{text}");
    let stand = held.stand.lock().unwrap();
    assert_eq!(stand.stage.song().since(0).count(), 0);
}

#[test]
fn hear_says_that_a_refused_edit_isnt_in_it() {
    let refused = "Your last edit was refused, so it isn't in this.\n\n";
    let held = Held::new();
    let me = held.me();
    look(&held.desk, json!({"me": "Marlow"}));
    let is_said = |who: &str, do_this: &dyn Fn(&Held)| {
        let (says, is_error) = held.hears(who, do_this);
        assert!(!is_error, "{says}");
        says.starts_with(refused)
    };
    let refuses = |held: &Held| {
        let (says, is_error) = held.edit(json!([{"set": {"song.tempo": "fast"}}]), &|| true);
        assert!(is_error, "{says}");
    };
    let accepts = |held: &Held| {
        let (says, is_error) = held.edit(json!([{"set": {"song.aim": "-12 LUFS"}}]), &|| true);
        assert!(!is_error, "{says}");
    };
    // Refused while it was being played, and long enough ago for the agent to have read it.
    assert!(is_said(&me, &|held| {
        refuses(held);
        held.a_while_passes();
    }));
    // It was told.
    assert!(!is_said(&me, &|_| {}));
    // A newer one is told too, but not by a `hear` that's refused.
    refuses(&held);
    held.a_while_passes();
    assert!(!is_said("Marlow", &|_| {}));
    let (says, is_error) = call(&held.desk, "hear", json!({"me": me, "bars": "one"}));
    assert!(is_error, "{says}");
    assert!(is_said(&me, &|_| {}));
    assert!(!is_said(&me, &|_| {}));
    refuses(&held);
    held.a_while_passes();
    assert!(!is_said(&me, &accepts));
    // Refused before anything looks at who's asking.
    let (says, is_error) = call(&held.desk, "edit", json!({"me": me, "stepz": []}));
    assert!(is_error, "{says}");
    held.a_while_passes();
    assert!(is_said(&me, &|_| {}));
    // Throwing a try away changes nothing that's measured, so a refused `drop` isn't told. It doesn't hide an edit
    // that still has to be.
    let drops = || {
        let (says, is_error) = call(&held.desk, "edit", json!({"me": me, "drop": "none"}));
        assert!(is_error, "{says}");
        held.a_while_passes();
    };
    drops();
    assert!(!is_said(&me, &|_| {}));
    refuses(&held);
    drops();
    assert!(is_said(&me, &|_| {}));
    // A refused `apply` is told, as any edit.
    let (says, is_error) = call(&held.desk, "edit", json!({"me": me, "apply": "none"}));
    assert!(is_error, "{says}");
    held.a_while_passes();
    assert!(is_said(&me, &|_| {}));
}

#[test]
fn a_hear_sent_with_a_refused_edit_isnt_measured() {
    let not_measured = "Not measured: your edit was refused, so it isn't in the song. To hear the song without it, \
                        call `hear` again.";
    let held = Held::new();
    let me = held.me();
    let hear = || call(&held.desk, "hear", json!({"me": me, "bars": "1"}));
    let refuses = || {
        let (says, is_error) = held.edit(json!([{"set": {"song.tempo": "fast"}}]), &|| true);
        assert!(is_error, "{says}");
    };
    // It comes after the refusal, too soon to have been read: nothing is played for it.
    refuses();
    assert_eq!(hear(), (not_measured.into(), true));
    assert!(held.slow.lock().unwrap().try_recv().is_err());
    // It comes first, and gives up what's being measured, which never arrives.
    held.a_while_passes();
    let says = thread::scope(|scope| {
        let waits = scope.spawn(hear);
        let job = held.job();
        refuses();
        let says = waits.join().unwrap();
        drop(job);
        says
    });
    assert_eq!(says, (not_measured.into(), true));
    // The next one measures.
    held.a_while_passes();
    let (says, is_error) = held.hears(&me, |_| {});
    assert!(
        !is_error && says.starts_with("Your last edit was refused"),
        "{says}"
    );
}
