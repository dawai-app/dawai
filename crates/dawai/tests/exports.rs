//! Files made of a song, in the folder `Exports`. They're people's files, so this is mostly about what's never touched.
mod common;

use common::{Place, until};
use dawai::picked::Picked;
use dawai::{
    Export, Exported, Exports, Goes, HowItIs, Moves, OpenSong, RATE, Render, Rendered, Renders,
    ToExport, What, test_song,
};
use link::PickFor;
use song::{By, Id, Kind, Part, Step, Value, Who};
use sound_files::{Format, SoundFile};
use stage::Ask;
use std::collections::BTreeMap;
use std::fs;
use std::ops::ControlFlow;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::sleep;
use std::time::Duration;
use time::Ticks;
use tools::{Call, Finished, edit, look};

const BAR: i64 = 4 * 960;

fn open() -> OpenSong {
    OpenSong::new(test_song(1).unwrap(), Moves::Steps)
}

fn bars(from: i64, to: i64) -> What {
    What::Bars {
        from: Ticks((from - 1) * BAR),
        to: Ticks(to * BAR),
        tracks: vec![],
        only_these: false,
        launched: vec![],
        given: None,
    }
}

/// Where each of these bars ends, in seconds from where the first begins.
fn ends(open: &OpenSong, from: i64, to: i64) -> Vec<f64> {
    let time = open.stage().time_map();
    let at = |bar: i64| time.seconds(Ticks((bar - 1) * BAR)).0;
    (from..=to).map(|bar| at(bar + 1) - at(from)).collect()
}

struct Desk {
    open: OpenSong,
    place: Place,
    /// Where someone's renders go. Exports wait for these.
    first: Renders,
    exports: Exports,
}

/// What became of one, if it was made.
type Made = Receiver<Exported>;

impl Desk {
    fn new() -> Desk {
        let first = Renders::start("renders").unwrap();
        let place = Place::new();
        fs::create_dir(place.at("Songs")).unwrap();
        Desk {
            open: open(),
            place,
            exports: Exports::start(first.clone()).unwrap(),
            first,
        }
    }

    /// The real place, as `folders::ours` gives it.
    fn songs(&self) -> PathBuf {
        self.place.at("Songs").canonicalize().unwrap()
    }

    fn folder(&self) -> PathBuf {
        self.songs().join("Exports")
    }

    fn begin(
        &self,
        name: &str,
        render: Render,
        format: Format,
        bars: Vec<f64>,
    ) -> Result<(Export, Made), String> {
        self.goes(Goes::InExports(self.songs()), name, render, format, bars)
    }

    fn goes(
        &self,
        goes: Goes,
        name: &str,
        render: Render,
        format: Format,
        bars: Vec<f64>,
    ) -> Result<(Export, Made), String> {
        let (tell, told) = channel();
        let export = self.exports.begin(ToExport {
            render,
            goes,
            name: name.into(),
            stems: None,
            format,
            bars,
            some: None,
            apart: Default::default(),
            by: Who::new("a1"),
            by_name: "Juniper".into(),
            says: Box::new(move |made| {
                let _ = tell.send(made.clone());
                says("made")
            }),
        })?;
        Ok((export, told))
    }

    /// The first bar, which is quickly made.
    fn short(&self, name: &str) -> (Export, Made) {
        let render = self.open.to_hear(bars(1, 1));
        let ends = ends(&self.open, 1, 1);
        self.begin(name, render, Format::Float32, ends).unwrap()
    }

    /// So many bars that it's still going when the test does something.
    fn long(&self, name: &str) -> (Export, Made) {
        let render = self.open.to_hear(bars(1, 200));
        let ends = ends(&self.open, 1, 200);
        self.begin(name, render, Format::Float32, ends).unwrap()
    }

    /// A render that someone waits for, which goes on until it's let go.
    fn hold(&self) -> Sender<()> {
        let (go, wait) = channel();
        self.first.ask(move || {
            let _ = wait.recv();
        });
        go
    }

    /// Every file in `Exports`, hidden ones too.
    fn files(&self) -> Vec<String> {
        let all = fs::read_dir(self.folder()).unwrap();
        let mut all: Vec<String> = all
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }
}

fn says(said: &str) -> Finished {
    Finished {
        said: said.into(),
        ..Finished::default()
    }
}

fn ended(export: &Export) -> HowItIs {
    until("it ended", || {
        !matches!(export.how(), HowItIs::Waiting | HowItIs::Going { .. })
    });
    export.how()
}

fn is_under_way(export: &Export) {
    until(
        "some of it is made",
        || matches!(export.how(), HowItIs::Going { done } if done > 0.0),
    );
}

fn done(export: &Export, made: &Made) -> Exported {
    assert_eq!(ended(export), HowItIs::Done(says("made")));
    let made = made.recv().unwrap();
    assert_eq!(made.file, export.file());
    assert_eq!(made.off, []);
    made
}

fn read(path: &Path) -> Vec<[f32; 2]> {
    let found = SoundFile::open(path).unwrap();
    assert_eq!(found.rate, RATE);
    found
        .read(|_| ControlFlow::Continue(()))
        .unwrap()
        .into_vec()
}

fn to_hear(open: &OpenSong, what: What) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let went = open
        .to_hear(what)
        .run(|piece| sound.extend_from_slice(piece));
    assert_eq!(went.unwrap().off, []);
    sound
}

#[test]
fn a_file_with_the_name_is_left_as_it_is() {
    let desk = Desk::new();
    fs::create_dir(desk.folder()).unwrap();
    // To a Mac it's the same name, whatever the capitals.
    fs::write(desk.folder().join("song.WAV"), "someone's").unwrap();
    let (export, made) = desk.short("Song");
    let made = done(&export, &made);
    assert_eq!(made.file, desk.folder().join("Song 2.wav"));
    assert_eq!(made.silent, Vec::<usize>::new());
    assert_eq!(
        fs::read(desk.folder().join("song.WAV")).unwrap(),
        b"someone's"
    );
    assert_eq!(desk.files(), ["Song 2.wav", "song.WAV"]);
}

/// What the Mac is asked to show for this export, by a stand-in for Finder, and what the person is told.
fn shows(export: &Export) -> (Option<PathBuf>, Result<(), String>) {
    let mut asked = None;
    let said = export.show(|file| {
        asked = Some(file.to_path_buf());
        Ok(())
    });
    (asked, said)
}

#[test]
fn finder_is_asked_for_the_very_file_or_the_folder_of_stems() {
    let desk = Desk::with_a_mixer();
    fs::create_dir(desk.folder()).unwrap();
    fs::write(desk.folder().join("Song.wav"), "someone's").unwrap();
    let (song, made) = desk.short("Song");
    done(&song, &made);
    let (stems, made) = desk.all_stems(1);
    done(&stems, &made);
    let at = |name: &str| Some(desk.folder().join(name));
    assert_eq!(shows(&song), (at("Song 2.wav"), Ok(())));
    assert_eq!(shows(&stems), (at("Night stems"), Ok(())));

    // And what goes wrong there gets to the person.
    let why = song.show(|_| Err("no Finder".into()));
    assert_eq!(why, Err("no Finder".into()));

    fs::remove_dir_all(desk.folder().join("Night stems")).unwrap();
    let gone =
        "“Night stems” isn't in Exports any more. It may have been moved, renamed or deleted.";
    assert_eq!(shows(&stems), (None, Err(gone.into())));
    // The other is still there.
    assert_eq!(shows(&song), (at("Song 2.wav"), Ok(())));
}

#[test]
fn finder_is_not_asked_for_what_is_not_in_the_folder() {
    let desk = Desk::new();
    let held = desk.hold();
    let (export, made) = desk.short("Song");
    let not_done = "“Song.wav” isn't done.";
    assert_eq!(shows(&export), (None, Err(not_done.into())));
    drop(held);
    let file = done(&export, &made).file;
    assert_eq!(shows(&export), (Some(file.clone()), Ok(())));

    // Then the whole folder is moved, and a link put there or in place of the file.
    let gone = "“Song.wav” isn't in Exports any more. It may have been moved, renamed or deleted.";
    let gone = (None, Err(gone.to_string()));
    let elsewhere = desk.place.at("Elsewhere");
    fs::rename(desk.folder(), &elsewhere).unwrap();
    assert_eq!(shows(&export), gone);
    symlink(&elsewhere, desk.folder()).unwrap();
    assert!(file.exists());
    assert_eq!(shows(&export), gone);
    fs::remove_file(desk.folder()).unwrap();
    fs::create_dir(desk.folder()).unwrap();
    symlink(elsewhere.join("Song.wav"), &file).unwrap();
    assert_eq!(shows(&export), gone);
}

impl Desk {
    /// The first bar, into a folder in the test's own place that's picked for it.
    fn short_in(&self, folder: &str, name: &str) -> (Export, Made) {
        let picked = Picked::new(Some(self.place.at("")));
        let picks = picked.takes(PickFor::Exports, &self.place.at(folder));
        let (number, called) = picks.unwrap();
        assert_eq!(called, folder);
        let goes = Goes::Picked(picked.for_exports(number).unwrap());
        let (render, ends) = (self.open.to_hear(bars(1, 1)), ends(&self.open, 1, 1));
        self.goes(goes, name, render, Format::Float32, ends)
            .unwrap()
    }

    /// What's in a folder in the test's own place.
    fn inside(&self, folder: &str) -> Vec<String> {
        let all = fs::read_dir(self.place.at(folder)).unwrap();
        let all = all.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut all: Vec<String> = all.collect();
        all.sort();
        all
    }
}

#[test]
fn in_a_picked_folder_nothing_is_written_over_and_where_it_is_stays_unsaid() {
    let desk = Desk::new();
    fs::create_dir(desk.place.at("Bounces")).unwrap();
    fs::write(desk.place.at("Bounces/song.wav"), "someone's").unwrap();
    let held = desk.hold();
    // One name in two folders is no reason for a number.
    let (ours, ours_made) = desk.short("Song");
    let (first, one) = desk.short_in("Bounces", "Song");
    let (second, two) = desk.short_in("Bounces", "Song");
    fs::write(desk.place.at("Bounces/Song 2.wav"), "someone's too").unwrap();
    drop(held);
    assert_eq!(done(&ours, &ours_made).file, desk.folder().join("Song.wav"));
    let folder = desk.place.at("Bounces").canonicalize().unwrap();
    for (export, made, name) in [(first, one, "Song 3.wav"), (second, two, "Song 4.wav")] {
        assert_eq!(ended(&export), HowItIs::Done(says("made")));
        assert_eq!(export.file(), folder.join(name));
        // Whoever puts it into words can't say more.
        assert_eq!(made.recv().unwrap().file, PathBuf::from(name));
        assert_eq!(export.picked(), Some("Bounces"));
        assert_eq!(shows(&export), (Some(folder.join(name)), Ok(())));
    }
    let all = ["Song 2.wav", "Song 3.wav", "Song 4.wav", "song.wav"];
    assert_eq!(desk.inside("Bounces"), all);
    let theirs = |name| fs::read(folder.join(name)).unwrap();
    assert_eq!(theirs("song.wav"), b"someone's");
    assert_eq!(theirs("Song 2.wav"), b"someone's too");
}

/// Where a USB disk was, a new folder would be on the Mac's own.
#[test]
fn a_picked_folder_that_is_gone_is_never_made_again() {
    let desk = Desk::new();
    fs::create_dir(desk.place.at("Bounces")).unwrap();
    let held = desk.hold();
    let (export, _) = desk.short_in("Bounces", "Song");
    fs::remove_dir(desk.place.at("Bounces")).unwrap();
    drop(held);
    let why = "the chosen folder isn't there any more";
    assert_eq!(ended(&export), HowItIs::Failed(why.into()));
    assert!(!desk.place.at("Bounces").exists());
}

#[test]
fn nothing_goes_through_a_link_where_a_picked_folder_was() {
    let desk = Desk::new();
    fs::create_dir(desk.place.at("Bounces")).unwrap();
    let held = desk.hold();
    let (waits, _) = desk.short_in("Bounces", "Song");
    fs::rename(desk.place.at("Bounces"), desk.place.at("Elsewhere")).unwrap();
    symlink(desk.place.at("Elsewhere"), desk.place.at("Bounces")).unwrap();
    drop(held);
    let why = "something else is where the chosen folder was";
    assert_eq!(ended(&waits), HowItIs::Failed(why.into()));
    assert_eq!(desk.inside("Elsewhere"), Vec::<String>::new());

    // Nor is Finder sent through one.
    fs::remove_file(desk.place.at("Bounces")).unwrap();
    fs::rename(desk.place.at("Elsewhere"), desk.place.at("Bounces")).unwrap();
    let (export, _made) = desk.short_in("Bounces", "Song");
    assert_eq!(ended(&export), HowItIs::Done(says("made")));
    fs::rename(desk.place.at("Bounces"), desk.place.at("Elsewhere")).unwrap();
    symlink(desk.place.at("Elsewhere"), desk.place.at("Bounces")).unwrap();
    let gone = "“Song.wav” isn't in Bounces any more. It may have been moved, renamed or deleted.";
    assert_eq!(shows(&export), (None, Err(gone.into())));
}

#[test]
fn two_that_ask_for_one_name_get_one_each() {
    let desk = Desk::new();
    let held = desk.hold();
    let (first, one) = desk.short("Song");
    let (second, two) = desk.short("Song");
    drop(held);
    assert_eq!(done(&first, &one).file, desk.folder().join("Song.wav"));
    assert_eq!(done(&second, &two).file, desk.folder().join("Song 2.wav"));
    assert_eq!(desk.files(), ["Song 2.wav", "Song.wav"]);
}

#[test]
fn a_file_that_turns_up_before_it_starts_is_left_as_it_is() {
    let desk = Desk::new();
    let held = desk.hold();
    let (export, made) = desk.short("Song");
    fs::write(desk.folder().join("Song.wav"), "someone's").unwrap();
    drop(held);
    assert_eq!(done(&export, &made).file, desk.folder().join("Song 2.wav"));
    assert_eq!(
        fs::read(desk.folder().join("Song.wav")).unwrap(),
        b"someone's"
    );
}

#[test]
fn a_file_that_turns_up_while_it_is_made_is_left_as_it_is() {
    let desk = Desk::new();
    let render = desk.open.to_hear(bars(1, 8));
    let ends = ends(&desk.open, 1, 8);
    let (export, made) = desk.begin("Song", render, Format::Float32, ends).unwrap();
    is_under_way(&export);
    let held = desk.hold();
    assert!(matches!(export.how(), HowItIs::Going { .. }), "too late");
    fs::write(desk.folder().join("Song.wav"), "someone's").unwrap();
    drop(held);
    assert_eq!(done(&export, &made).file, desk.folder().join("Song 2.wav"));
    assert_eq!(
        fs::read(desk.folder().join("Song.wav")).unwrap(),
        b"someone's"
    );
    assert_eq!(desk.files(), ["Song 2.wav", "Song.wav"]);
}

#[test]
fn a_name_that_leads_out_of_the_folder_is_refused() {
    let desk = Desk::new();
    let outside = desk.place.at("x").display().to_string();
    for name in ["../x", &outside, "a/b", ".x", ""] {
        let render = desk.open.to_hear(bars(1, 1));
        let why = desk.begin(name, render, Format::Int24, vec![]).err();
        let why = why.expect("it's refused");
        assert!(why.contains("isn't a name for a file"), "{why}");
    }
    assert_eq!(fs::read_dir(desk.songs()).unwrap().count(), 0);
    assert_eq!(fs::read_dir(desk.place.at("")).unwrap().count(), 1);
}

#[test]
fn nothing_is_written_if_exports_is_a_link_or_a_file() {
    let desk = Desk::new();
    let elsewhere = desk.place.at("Elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    for (is_link, leads_to) in [(true, elsewhere.clone()), (true, desk.place.at("Nowhere"))]
        .into_iter()
        .chain([(false, PathBuf::new())])
    {
        let folder = desk.folder();
        if is_link {
            symlink(&leads_to, &folder).unwrap();
        } else {
            fs::write(&folder, "someone's").unwrap();
        }
        let render = desk.open.to_hear(bars(1, 1));
        let why = desk.begin("Song", render, Format::Int24, vec![]);
        let why = why.err().expect("it's refused");
        assert!(why.contains("isn't a folder"), "{why}");
        if is_link {
            assert_eq!(fs::read_link(&folder).unwrap(), leads_to);
        } else {
            assert_eq!(fs::read(&folder).unwrap(), b"someone's");
        }
        fs::remove_file(&folder).unwrap();
    }
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
    assert!(!desk.place.at("Nowhere").exists());
    assert!(desk.exports.list().is_empty());
}

#[test]
fn one_that_is_cancelled_halfway_leaves_nothing() {
    for stops in [false, true] {
        let desk = Desk::new();
        fs::create_dir(desk.folder()).unwrap();
        fs::write(desk.folder().join("Old.wav"), "someone's").unwrap();
        let (export, _made) = desk.long("Song");
        is_under_way(&export);
        // It stands still from here, so it can't be over before it's cancelled.
        let held = desk.hold();
        assert_eq!(desk.files().len(), 2, "half of it is there");
        if stops {
            desk.exports.stop();
            // By now it's gone.
            assert_eq!(desk.files(), ["Old.wav"]);
            let render = desk.open.to_hear(bars(1, 1));
            assert!(desk.begin("More", render, Format::Int24, vec![]).is_err());
        } else {
            export.cancel(None);
        }
        assert_eq!(ended(&export), HowItIs::Cancelled { by: None });
        assert_eq!(desk.files(), ["Old.wav"]);
        assert_eq!(
            fs::read(desk.folder().join("Old.wav")).unwrap(),
            b"someone's"
        );
        drop(held);
    }
}

/// Only time shows that something stands still.
#[test]
#[ignore = "it waits for time to pass"]
fn it_waits_for_a_render_that_someone_waits_for_in_full() {
    let desk = Desk::new();
    let (alone, made) = desk.short("Alone");
    let alone = done(&alone, &made).file;

    let held = desk.hold();
    let (export, made) = desk.short("Song");
    sleep(Duration::from_millis(100));
    assert_eq!(desk.files(), ["Alone.wav"], "it hasn't begun");
    drop(held);
    let file = done(&export, &made).file;
    assert!(fs::read(&file).unwrap() == fs::read(&alone).unwrap());

    // And one that has begun stands still.
    let (export, _made) = desk.long("Long");
    is_under_way(&export);
    let held = desk.hold();
    // At most the piece it's at is still made.
    sleep(Duration::from_millis(50));
    let before = export.how();
    sleep(Duration::from_millis(100));
    assert_eq!(export.how(), before);
    export.cancel(None);
    drop(held);
    assert_eq!(ended(&export), HowItIs::Cancelled { by: None });
}

#[test]
fn only_ten_can_be_unfinished() {
    let desk = Desk::new();
    let held = desk.hold();
    let all: Vec<(Export, Made)> = (0..10).map(|_| desk.short("Song")).collect();
    let render = desk.open.to_hear(bars(1, 1));
    let why = desk.begin("Song", render, Format::Int24, vec![]).err();
    assert_eq!(
        why.unwrap(),
        "10 files are being exported already. Wait until one is done, or cancel one"
    );
    all[3].0.cancel(None);
    assert_eq!(all[3].0.how(), HowItIs::Cancelled { by: None });
    let (more, _made) = desk.short("Song");
    // The cancelled one's name is free again.
    assert_eq!(more.file(), desk.folder().join("Song 4.wav"));
    for (export, _) in &all {
        export.cancel(None);
    }
    more.cancel(None);
    drop(held);
    until("only the newest are kept", || {
        desk.exports.list().len() == 5
    });
    assert_eq!(desk.files(), Vec::<String>::new());
}

#[test]
fn the_whole_song_is_what_is_heard_of_it() {
    let desk = Desk::new();
    let heard = to_hear(&desk.open, What::Song);
    let render = desk.open.to_hear(What::Song);
    let ends = ends(&desk.open, 1, 2);
    let (export, made) = desk.begin("Song", render, Format::Float32, ends).unwrap();
    let made = done(&export, &made);
    assert_eq!(made.seconds, heard.len() as f64 / f64::from(RATE));
    assert_eq!((made.over, made.silent), (0, vec![]));
    assert!(read(&made.file) == heard);
}

/// The tempo glides from the start to 200 at bar 3.
fn glides(desk: &mut Desk) {
    let tempo = desk.open.stage().song().records().of(Kind::Tempo).next();
    let tempo = tempo.unwrap().0;
    let faster = desk.open.make_steps(|song| song.new_id(Kind::Tempo));
    let fields: [(&str, Value); 3] = [
        ("at", Ticks(2 * BAR).into()),
        ("bpm", 200.0.into()),
        ("then", "hold".into()),
    ];
    let steps = vec![Step::set(tempo, "then", "line"), Step::make(faster, fields)];
    let by = By::new(&Who::new("p1"), 0, 1);
    desk.open.edit(steps, Ask::person(by)).unwrap();
}

#[test]
fn bars_over_a_gliding_tempo_last_from_their_first_line_to_their_last() {
    let mut desk = Desk::new();
    glides(&mut desk);
    let time = desk.open.stage().time_map();
    let sample = |bar: i64| {
        let at = time.seconds(Ticks((bar - 1) * BAR));
        at.nearest_sample(RATE.into()) as usize
    };
    let long = sample(4) - sample(2);
    let render = desk.open.to_hear(bars(2, 3));
    let bar_ends = ends(&desk.open, 2, 3);
    let (export, made) = desk
        .begin("Bars", render, Format::Float32, bar_ends)
        .unwrap();
    let made = done(&export, &made);
    assert_eq!(read(&made.file).len(), long);
    assert_eq!(made.seconds, long as f64 / f64::from(RATE));

    // Long after the last note there's nothing.
    let render = desk.open.to_hear(bars(40, 40));
    let bar_ends = ends(&desk.open, 40, 40);
    let (export, made) = desk
        .begin("Far", render, Format::Float32, bar_ends)
        .unwrap();
    assert_eq!(done(&export, &made).silent, [0]);
}

#[test]
fn in_24_bits_it_says_how_many_moments_were_over() {
    let mut desk = Desk::new();
    let records = desk.open.stage().song().records();
    let named = records.of(Kind::Track).map(|(id, _)| id).chain([Id::MAIN]);
    let steps: Vec<Step> = named
        .map(|at| records.own_node(at, Part::Level).expect("it has a level"))
        .map(|level| Step::set(level, "set.level", 6.0))
        .collect();
    let by = By::new(&Who::new("p1"), 0, 1);
    desk.open.edit(steps, Ask::person(by)).unwrap();
    // Master has a limiter, so nothing goes over through it. This adds a way round it, and turns up the saws, which are
    // at -14 dB.
    let records = desk.open.stage().song().records();
    let is_saw = |id: &Id| records.value(*id, "is") == Some("saw".into());
    let saws = records.of(Kind::Node).map(|(id, _)| id).filter(is_saw);
    let steps: Vec<Step> = saws.map(|saw| Step::set(saw, "set.level", 6.0)).collect();
    assert_eq!(steps.len(), 2);
    let by = By::new(&Who::new("p1"), 0, 1);
    desk.open.edit(steps, Ask::person(by)).unwrap();
    let records = desk.open.stage().song().records();
    let own = |part| records.own_node(Id::MAIN, part).expect("Master has it");
    let (level, out) = (own(Part::Level), own(Part::Out));
    let cable = desk.open.make_steps(|song| song.new_id(Kind::Cable));
    let ends: [(&str, Value); 3] = [
        ("from", level.into()),
        ("to", out.into()),
        ("into", "sound".into()),
    ];
    let by = By::new(&Who::new("p1"), 0, 1);
    let round = vec![Step::make(cable, ends)];
    desk.open.edit(round, Ask::person(by)).unwrap();

    let heard = to_hear(&desk.open, bars(1, 1));
    let over = heard.iter().filter(|x| x.iter().any(|x| x.abs() > 1.0));
    let over = over.count() as u64;
    assert!(over > 0, "it isn't loud enough to try this");
    let render = desk.open.to_hear(bars(1, 1));
    let (export, made) = desk.begin("Loud", render, Format::Int24, vec![]).unwrap();
    let made = done(&export, &made);
    assert_eq!(made.over, over);
    assert_eq!(read(&made.file).len(), heard.len());
}

#[test]
fn at_44_1_khz_bars_and_the_ring_out_last_as_long_as_at_48() {
    let mut desk = Desk::new();
    glides(&mut desk);
    let time = desk.open.stage().time_map();
    let sample = |bar: i64| {
        let at = time.seconds(Ticks((bar - 1) * BAR));
        at.nearest_sample(44_100.0) as usize
    };
    let long = sample(4) - sample(2);
    let render = desk.open.to_hear(bars(2, 3)).at_rate(44_100);
    let bar_ends = ends(&desk.open, 2, 3);
    let (export, made) = desk.begin("Bars", render, Format::Int16, bar_ends).unwrap();
    let made = done(&export, &made);
    let found = SoundFile::open(&made.file).unwrap();
    assert_eq!(found.rate, 44_100);
    let read = found.read(|_| ControlFlow::Continue(())).unwrap();
    assert_eq!(read.into_vec().len(), long);
    assert_eq!(made.seconds, long as f64 / 44_100.0);

    // The whole song is as long as its two bars at both.
    for rate in [RATE, 44_100] {
        let render = desk.open.to_hear(What::Song).at_rate(rate);
        let (export, made) = desk.begin("Song", render, Format::Float32, vec![]).unwrap();
        let end = time.seconds(Ticks(2 * BAR)).nearest_sample(rate.into());
        assert_eq!(done(&export, &made).seconds, end as f64 / f64::from(rate));
    }
}

/// Makes these steps as an agent would.
fn agent_edits(open: &mut OpenSong, steps: serde_json::Value) {
    for (tool, fields) in [
        (look as fn(&mut Call) -> _, serde_json::json!({})),
        (edit, steps),
    ] {
        let mut call = Call {
            by: &Who::new("Juniper"),
            name: "Juniper",
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: &mut *open,
        };
        tool(&mut call).unwrap_or_else(|no| panic!("{no}"));
    }
}

/// A bass that ducks under a kick, sends to a reverb, and also goes to Master from before its mute. A tune that goes to a
/// group, and to Master at -6 dB. Drums that only go to the group. The tempo changes at bar 2.
fn a_mixer() -> OpenSong {
    let mut open = open();
    let steps = serde_json::json!({"steps": [
        {"add": "track", "name": "Drums"},
        {"add": "node", "is": "notes", "name": "Hits", "to": "drums", "inside": [{"is": "kick"}]},
        {"add": "clip", "to": "drums", "name": "Beat", "at": "1|1", "loop": "1 bar", "for": "8 bars",
         "notes": "1|1 C2 .25 v100\n1|3 C2 .25 v100"},
        {"add": "node", "is": "compressor", "to": "bass"},
        {"connect": "drums/hits", "to": "bass/compressor.trigger"},
        {"add": "track", "name": "Space"},
        {"add": "node", "is": "room", "to": "space", "set": {"mix": "100 %"}},
        {"connect": "bass", "to": "space", "by": "-6 dB"},
        {"add": "track", "name": "Group"},
        {"connect": "tune", "to": "group"},
        {"disconnect": "tune", "from": "main"},
        {"connect": "tune", "to": "main", "by": "-6 dB"},
        {"connect": "drums", "to": "group"},
        {"disconnect": "drums", "from": "main"},
        {"set": {"bass.pan": -30}}
    ]});
    agent_edits(&mut open, steps);
    let bass = track(&open, "Bass");
    let faster = open.make_steps(|song| song.new_id(Kind::Tempo));
    let twice = open.make_steps(|song| song.new_id(Kind::Cable));
    let tempo: [(&str, Value); 3] = [
        ("at", Ticks(BAR).into()),
        ("bpm", 150.0.into()),
        ("then", "hold".into()),
    ];
    let cable: [(&str, Value); 3] = [
        ("from", bass.into()),
        ("tap", "raw".into()),
        ("to", Id::MAIN.into()),
    ];
    let steps = vec![Step::make(faster, tempo), Step::make(twice, cable)];
    let by = By::new(&Who::new("p1"), 0, 1);
    open.edit(steps, Ask::person(by)).unwrap();
    open
}

fn track(open: &OpenSong, name: &str) -> Id {
    let records = open.stage().song().records();
    let mut all = records.of(Kind::Track).map(|(id, _)| id);
    all.find(|id| records.name(*id) == Some(name)).unwrap()
}

/// So the files together are the song before Master, and what's sent somewhere in part is in its file in that part only.
#[test]
fn the_stems_add_up_to_what_arrives_at_master() {
    let open = a_mixer();
    let (from, to) = (Ticks(0), Ticks(3 * BAR));
    let records = open.stage().song().records();
    let tracks = records.of(Kind::Track).map(|(id, _)| id);
    let tracks = tracks.filter(|id| *id != Id::MAIN).collect();
    let arriving = What::Arriving {
        from,
        to,
        tracks,
        launched: vec![],
    };
    let mut rendering = open.to_hear(arriving).begin().unwrap();
    let mut arrives: Vec<[f32; 2]> = vec![];
    while let Some(pieces) = rendering.next() {
        arrives.extend_from_slice(pieces.last().unwrap());
    }

    let (stems, went) = stems(&open, Some((from, to)));
    assert_eq!(went.off, []);
    let named = |name| stems[&track(&open, name)].as_slice();
    // Drums only go to Group.
    assert_eq!(stems.len(), 4);
    for name in ["Bass", "Tune", "Space", "Group"] {
        let is_loud = |sample: &[f32; 2]| sample.iter().any(|x| x.abs() > 0.01);
        assert!(named(name).iter().any(is_loud), "{name} is silent");
        assert_eq!(
            (named(name).len(), went.samples),
            (arrives.len(), arrives.len())
        );
    }
    for (at, arrives) in arrives.iter().enumerate() {
        for side in 0..2 {
            let sum: f32 = stems.values().map(|stem| stem[at][side]).sum();
            let off = (sum - arrives[side]).abs();
            assert!(off <= 1e-6, "{off} at {at}"); // -120 dB
        }
    }
}

/// The sample on which the song ends, where that's known.
fn sample_of(open: &OpenSong, at: Ticks) -> usize {
    let at = open.stage().time_map().seconds(at);
    at.nearest_sample(RATE.into()) as usize
}

/// Whether that's a clip's end, one that's set in the middle of a note, or an empty clip's. The last 5 ms fade out, and before that
/// not one sample is different from the same bars by themselves, which aren't faded. Stems fade as the mix does, so they still add up.
#[test]
fn the_whole_song_and_its_stems_end_exactly_where_the_song_does() {
    const FADE: usize = 240;
    let with = |step: fn(&mut OpenSong) -> Vec<Step>| {
        let mut open = a_mixer();
        let steps = step(&mut open);
        if !steps.is_empty() {
            let by = By::new(&Who::new("p1"), 0, 1);
            open.edit(steps, Ask::person(by)).unwrap();
        }
        open
    };
    let set = |_: &mut OpenSong| vec![Step::set(Id::SONG, "end", Ticks(2 * BAR + 1_000))];
    let empty = |open: &mut OpenSong| {
        let drums = track(open, "Drums");
        let clip = open.make_steps(|song| song.new_id(Kind::Clip));
        let fields: [(&str, Value); 6] = [
            ("in", drums.into()),
            ("name", "Empty".into()),
            ("loop", Ticks(BAR).into()),
            ("from", Ticks(0).into()),
            ("at", Ticks(9 * BAR).into()),
            ("for", Ticks(BAR + 480).into()),
        ];
        vec![Step::make(clip, fields)]
    };
    let ends = [
        (with(|_| vec![]), Ticks(8 * BAR)),
        (with(set), Ticks(2 * BAR + 1_000)),
        (with(empty), Ticks(10 * BAR + 480)),
    ];
    for (open, end) in ends {
        let long = sample_of(&open, end);
        let whole = to_hear(&open, What::Song);
        assert_eq!(whole.len(), long);
        let some = What::Bars {
            from: Ticks(0),
            to: end,
            tracks: vec![],
            only_these: false,
            launched: vec![],
            given: None,
        };
        let some = to_hear(&open, some);
        let left = |at: usize| (long - 1 - at).min(FADE) as f32;
        assert!(whole[..long - FADE] == some[..long - FADE]);
        for at in long - FADE..long {
            assert_eq!(whole[at], some[at].map(|x| x * left(at) / FADE as f32));
        }

        let records = open.stage().song().records();
        let tracks = records.of(Kind::Track).map(|(id, _)| id);
        let arriving = What::Arriving {
            from: Ticks(0),
            to: end,
            tracks: tracks.filter(|id| *id != Id::MAIN).collect(),
            launched: vec![],
        };
        let mut rendering = open.to_hear(arriving).begin().unwrap();
        let mut arrives: Vec<[f32; 2]> = vec![];
        while let Some(pieces) = rendering.next() {
            arrives.extend_from_slice(pieces.last().unwrap());
        }
        let (stems, went) = stems(&open, None);
        assert_eq!((went.samples, stems.len()), (long, 4));
        assert!(stems.values().all(|stem| stem.len() == long));
        for (at, arrives) in arrives.iter().enumerate() {
            for side in 0..2 {
                let sum: f32 = stems.values().map(|stem| stem[at][side]).sum();
                let off = (sum - arrives[side] * left(at) / FADE as f32).abs();
                assert!(off <= 1e-6, "{off} at {at} of {long}"); // -120 dB
            }
        }
    }
}

/// Every stem whole, by its track.
fn stems(open: &OpenSong, bars: Option<(Ticks, Ticks)>) -> (BTreeMap<Id, Vec<[f32; 2]>>, Rendered) {
    let mut stems: BTreeMap<Id, Vec<[f32; 2]>> = BTreeMap::new();
    let went = open
        .to_hear(What::Stems { bars })
        .begin()
        .unwrap()
        .run_stems(|pieces, _| {
            for (track, piece) in pieces {
                stems.entry(*track).or_default().extend_from_slice(piece);
            }
            ControlFlow::Continue(())
        });
    (stems, went.unwrap())
}

/// Every track of [`a_mixer`] that goes to Master, and its file's name.
fn named(open: &OpenSong) -> Vec<(Id, String)> {
    let names = ["Bass", "Tune", "Space", "Group"];
    names.map(|name| (track(open, name), name.into())).into()
}

impl Desk {
    fn with_a_mixer() -> Desk {
        let mut desk = Desk::new();
        desk.open = a_mixer();
        desk
    }

    /// Stems of so many bars, for whoever says what came of it in these words.
    fn stems(
        &self,
        bars: i64,
        stems: Vec<(Id, String)>,
        says: impl FnOnce(&Exported) -> Finished + Send + 'static,
    ) -> Result<Export, String> {
        let bars = Some((Ticks(0), Ticks(bars * BAR)));
        self.exports.begin(ToExport {
            render: self.open.to_hear(What::Stems { bars }),
            goes: Goes::InExports(self.songs()),
            name: "Night stems".into(),
            stems: Some(stems),
            format: Format::Float32,
            bars: vec![],
            some: None,
            apart: Default::default(),
            by: Who::new("a1"),
            by_name: "Juniper".into(),
            says: Box::new(says),
        })
    }

    fn all_stems(&self, bars: i64) -> (Export, Made) {
        let (tell, told) = channel();
        let says = move |made: &Exported| {
            let _ = tell.send(made.clone());
            says("made")
        };
        (self.stems(bars, named(&self.open), says).unwrap(), told)
    }

    /// Every file in this folder in `Exports`.
    fn files_in(&self, folder: &str) -> Vec<String> {
        let all = fs::read_dir(self.folder().join(folder)).unwrap();
        let mut all: Vec<String> = all
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }
}

const FILES: [&str; 4] = ["Bass.wav", "Group.wav", "Space.wav", "Tune.wav"];

#[test]
fn each_track_has_its_own_sound_in_its_own_file() {
    let desk = Desk::with_a_mixer();
    let (export, made) = desk.all_stems(2);
    let made = done(&export, &made);
    assert_eq!(made.file, desk.folder().join("Night stems"));
    assert_eq!(desk.files(), ["Night stems"]);
    assert_eq!(desk.files_in("Night stems"), FILES);
    let (heard, went) = stems(&desk.open, Some((Ticks(0), Ticks(2 * BAR))));
    assert_eq!(made.seconds, went.samples as f64 / f64::from(RATE));
    for (id, name) in named(&desk.open) {
        let file = made.file.join(format!("{name}.wav"));
        assert!(read(&file) == heard[&id], "{name}");
    }
    let all = named(&desk.open).into_iter().map(|(id, _)| (id, 0));
    assert_eq!(made.stems, all.collect::<Vec<_>>());
}

/// An empty folder is someone's too, and a rename alone would replace it without a word.
#[test]
fn stems_leave_everything_with_their_name_as_it_is() {
    let desk = Desk::with_a_mixer();
    let at = |name: &str| desk.folder().join(name);
    fs::create_dir(desk.folder()).unwrap();
    fs::create_dir(at("night Stems")).unwrap();
    fs::write(at("Night stems 2"), "someone's").unwrap();
    fs::create_dir(at("Night stems 3")).unwrap();
    fs::write(at("Night stems 3").join("Bass.wav"), "someone's").unwrap();
    let (export, made) = desk.all_stems(8);
    assert_eq!(export.file(), at("Night stems 4"));
    is_under_way(&export);
    let held = desk.hold();
    assert!(matches!(export.how(), HowItIs::Going { .. }), "too late");
    // Until it's whole nothing is seen of it.
    assert!(!at("Night stems 4").exists());
    fs::create_dir(at("Night stems 4")).unwrap();
    drop(held);
    assert_eq!(done(&export, &made).file, at("Night stems 5"));
    assert_eq!(desk.files_in("Night stems 5"), FILES);

    for empty in ["night Stems", "Night stems 4"] {
        assert_eq!(desk.files_in(empty), Vec::<String>::new());
    }
    assert_eq!(fs::read(at("Night stems 2")).unwrap(), b"someone's");
    assert_eq!(desk.files_in("Night stems 3"), ["Bass.wav"]);
    let theirs = at("Night stems 3").join("Bass.wav");
    assert_eq!(fs::read(theirs).unwrap(), b"someone's");
    assert_eq!(desk.files().len(), 5);
}

#[test]
fn stems_that_are_cancelled_or_fail_halfway_leave_nothing() {
    for fails in [false, true] {
        let desk = Desk::with_a_mixer();
        fs::create_dir(desk.folder()).unwrap();
        fs::write(desk.folder().join("Old.wav"), "someone's").unwrap();
        let (export, _made) = desk.all_stems(if fails { 8 } else { 200 });
        is_under_way(&export);
        let held = desk.hold();
        let hidden = ".Night stems.0.part";
        assert_eq!(desk.files(), [hidden, "Old.wav"], "half of it is there");
        assert_eq!(desk.files_in(hidden).len(), 4);
        if fails {
            // So one of them can't be finished, when others are already.
            let gone = desk.folder().join(hidden).join(".Group.wav.0.part");
            fs::remove_file(gone).unwrap();
            drop(held);
            let how = ended(&export);
            assert!(matches!(how, HowItIs::Failed(_)), "{how:?}");
        } else {
            export.cancel(None);
            assert_eq!(ended(&export), HowItIs::Cancelled { by: None });
        }
        assert_eq!(desk.files(), ["Old.wav"]);
        let old = fs::read(desk.folder().join("Old.wav")).unwrap();
        assert_eq!(old, b"someone's");
    }
}

/// Such as while it's put into words. It's whole by then, and someone may be using it already.
#[test]
fn a_fault_once_an_export_has_its_name_still_says_where_it_is() {
    let desk = Desk::with_a_mixer();
    let stems = desk.stems(1, named(&desk.open), |_| panic!("a fault, on purpose"));
    let mix = desk.exports.begin(ToExport {
        render: desk.open.to_hear(bars(1, 1)),
        goes: Goes::InExports(desk.songs()),
        name: "Night".into(),
        stems: None,
        format: Format::Float32,
        bars: vec![],
        some: None,
        apart: Default::default(),
        by: Who::new("a1"),
        by_name: "Juniper".into(),
        says: Box::new(|_| panic!("a fault, on purpose")),
    });
    for (export, name, whole, files) in [
        (stems, "Night stems", "The files are whole", Some(4)),
        (mix, "Night.wav", "The file is whole", None),
    ] {
        let export = export.unwrap();
        let HowItIs::Done(done) = ended(&export) else {
            panic!("{:?}", export.how());
        };
        let at = desk.folder().join(name);
        assert_eq!(export.file(), at);
        let said = format!(
            "Exported {name}.\n{}\n{whole}, but a fault in dawai kept it from saying more about \
                 the export. Tell the person.",
            at.display()
        );
        assert_eq!(done.said, said);
        assert_eq!(done.files, files);
        assert!(done.seconds > 0.0);
    }
    assert_eq!(desk.files(), ["Night stems", "Night.wav"]);
    assert_eq!(desk.files_in("Night stems"), FILES);
}

#[test]
fn a_stem_that_is_silent_all_through_has_no_file() {
    let mut desk = Desk::with_a_mixer();
    let silence = |desk: &mut Desk, names: &[&str]| {
        let records = desk.open.stage().song().records();
        let mute = |name: &&str| {
            records
                .own_node(track(&desk.open, name), Part::Mute)
                .unwrap()
        };
        let steps: Vec<Step> = names
            .iter()
            .map(|name| Step::set(mute(name), "set.mute", true))
            .collect();
        let by = By::new(&Who::new("p1"), 0, 1);
        desk.open.edit(steps, Ask::person(by)).unwrap();
    };
    // Bass goes to Master from before its mute too, so it's still heard.
    silence(&mut desk, &["Bass", "Tune", "Group"]);
    let (export, made) = desk.all_stems(1);
    let made = done(&export, &made);
    assert_eq!(desk.files_in("Night stems"), ["Bass.wav"]);
    assert_eq!(made.stems, [(track(&desk.open, "Bass"), 0)]);

    let tune = vec![(track(&desk.open, "Tune"), "Tune".to_string())];
    let export = desk.stems(1, tune, |_| says("made")).unwrap();
    let why = "every track that goes to Master is silent";
    assert_eq!(ended(&export), HowItIs::Failed(why.into()));
    assert_eq!(desk.files(), ["Night stems"]);
}

/// `project` sees to this first, but these are people's files.
#[test]
fn stems_with_names_that_do_not_fit_a_folder_are_refused() {
    let desk = Desk::with_a_mixer();
    let id = track(&desk.open, "Bass");
    let many = (0..65).map(|n| format!("Bass {n}")).collect();
    let twice = vec!["Bass".into(), "bass".into()];
    let wrong = ["../Bass", "", ".Bass", "a/b"].map(|name| vec![name.to_string()]);
    for names in wrong.into_iter().chain([many, twice]) {
        let stems = names.iter().map(|name| (id, name.clone())).collect();
        let refused = desk.stems(1, stems, |_| says("made"));
        assert!(refused.is_err(), "{names:?}");
    }
    assert_eq!(fs::read_dir(desk.songs()).unwrap().count(), 0);
}
