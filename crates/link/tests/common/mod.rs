//! A small dawai with a stage and nothing that plays, on a thread of its own, and windows that connect to it.
#![allow(dead_code)] // each test file uses some of it
use link::{
    Address, Dawai, Door, Fault, Heard, Playback, SaveAsIsAt, Saving, Someone, SongsAnswer,
    SongsAsked, SongsWent, Volume, Windows,
};
use song::{By, Id, Song, Step, Who};
use stage::{
    Act, Ask, Asked, Cancelled, CantKeep, First, Keep, KeepPress, NotKept, RecordingOver, Refused,
    Stage, StoppedAgents, When,
};
use std::collections::BTreeSet;
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;
use time::Ticks;

pub mod window;
pub use window::Window;

#[path = "../../../song/tests/common/mod.rs"]
pub mod song_tests;

pub const SECRET: &str = "a secret";
pub const PAGE: &str = "dawai://window";
pub const FAULT: Fault = Fault {
    wrong: "it has stopped",
    fix: "Open it again",
    quiet: false,
};

/// One of the messages in `messages/`.
pub fn example(name: &str) -> serde_json::Value {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
    let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
    serde_json::from_str(&text.expect(name)).expect(name)
}

pub struct Program {
    pub stage: Stage,
    pub playback: Playback,
    pub people: Vec<Someone>,
    pub saving: Saving,
    pub troubles: Vec<song::saving::Trouble>,
    pub volume: Volume,
    /// The last change that's on its disk.
    pub saved: u64,
    pub address: Result<Address, String>,
    pub agents_can_edit: bool,
    pub levels: Vec<(Id, [f32; 2])>,
    pub clipped: u64,
    /// What the windows watch, and what that has shown.
    pub watched: BTreeSet<Id>,
    pub readings: Vec<link::Reading>,
    /// Where cables have settings of those. It stays, as while the song stands still.
    pub swings: Vec<link::Reading>,
    pub moving: Vec<stage::Moving>,
    /// The notes that are held, each by its connection and the window's number for it.
    pub held: Vec<((u64, u64), link::TryNote)>,
    /// And those on sounds that aren't in the song: which sound, its pitch and velocity.
    pub held_sounds: Vec<((u64, u64), (String, Option<u8>, u8))>,
    /// Those that are tried from a folder, and what came of them.
    pub in_folders: Vec<((u64, u64), link::TryInFolder)>,
    pub tried_racks: Vec<((u64, u64), link::TryInFolder)>,
    pub read: Vec<link::TriedInFolder>,
    pub waveforms: Vec<((u64, u64), link::Waveform)>,
    /// What's said of a note that's tried.
    pub silent: Result<Option<link::Silent>, String>,
    pub run: u64,
    /// What windows asked about other songs.
    pub songs: Vec<SongsAsked>,
    pub exports: Vec<link::Export>,
    pub not_loaded: Vec<(Id, link::NotHere)>,
    pub failed: Vec<link::Failed>,
    pub measurement: Option<link::Measurement>,
    /// The saved racks, by how often they have changed.
    pub racks: (u64, link::RacksNow),
    /// The song's versions, in the same way. Nothing until they're known.
    pub versions: Option<(u64, link::VersionsNow)>,
    pub your_name: String,
    pub beside: song::saving::Beside,
    /// What takes in the next file that a window brings.
    pub takes: Option<Box<dyn link::TakesFile>>,
    /// The next times that an old sound is to be measured.
    pub measures: Vec<stage::levels::Measuring>,
    /// How many of those are over.
    pub over: usize,
    /// How often the person was at a window.
    pub here: usize,
}

pub fn someone(id: &str, name: &str, is_person: bool) -> Someone {
    Someone {
        id: id.into(),
        name: name.into(),
        is_person,
        is: None,
        has_old_key: false,
    }
}

impl Dawai for Program {
    fn stage(&self) -> &Stage {
        &self.stage
    }
    fn run(&self) -> u64 {
        self.run
    }
    fn opened(&self) -> link::Opened<'_> {
        link::Opened {
            by: (self.run > 0).then_some("Moss"),
            before: (self.run > 0).then_some("First song"),
            song: None,
            notes: &[],
            at_version: None,
        }
    }
    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.stage.make_steps(make)
    }
    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.playback.unheard |= self.stage.is_playing();
        self.stage.edit(steps, ask)
    }
    fn turns(&mut self, all: Vec<Step>, ask: Ask) -> Result<(), Refused> {
        for step in all {
            if let Step::Set { id, field, to } = step {
                let setting = field.strip_prefix("set.").unwrap();
                assert!(self.stage.turns(id, setting, to.unwrap(), &ask.by.who));
            }
        }
        Ok(())
    }
    fn lets_go(&mut self, all: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.stage.edit(all, ask)
    }
    fn gives_up(&mut self, all: Vec<(Id, String)>, _: Ask) {
        for (node, field) in all {
            let setting = field.strip_prefix("set.").unwrap();
            self.stage.gives_up(node, setting);
        }
    }
    fn turns_the_tempo(&mut self, to: f64, who: &Who) {
        self.stage.turns_the_tempo(to, who);
    }
    fn lets_go_of_the_tempo(&mut self, who: &Who) {
        self.stage.lets_go_of_the_tempo(who);
    }
    fn gives_the_tempo_back(&mut self, who: &Who) -> bool {
        self.stage.gives_the_tempo_back(who)
    }
    fn try_note(
        &mut self,
        by: (u64, u64),
        note: link::TryNote,
    ) -> Result<Option<link::Silent>, String> {
        let silent = self.silent.clone()?;
        self.held.push((by, note));
        Ok(silent)
    }
    fn try_sound(
        &mut self,
        by: (u64, u64),
        sound: link::TrySound,
    ) -> Result<Option<link::Silent>, String> {
        let silent = self.silent.clone()?;
        let of = match sound.of {
            link::Of::Sound(id) => id.to_string(),
            link::Of::Recording(id) => id.to_string(),
        };
        self.held_sounds
            .push((by, (of, sound.pitch, sound.velocity)));
        Ok(silent)
    }
    fn try_in_folder(&mut self, by: (u64, u64), sound: link::TryInFolder) -> Result<(), String> {
        self.silent.clone()?;
        self.in_folders.push((by, sound));
        Ok(())
    }
    fn try_rack(&mut self, by: (u64, u64), rack: link::TryInFolder) -> Result<(), String> {
        self.silent.clone()?;
        self.tried_racks.push((by, rack));
        Ok(())
    }
    fn fits(
        &mut self,
        _: stage::levels::ToFit,
        _: std::time::Instant,
    ) -> Option<stage::levels::Measuring> {
        (!self.measures.is_empty()).then(|| self.measures.remove(0))
    }
    fn tried_in_folder(&mut self) -> Vec<link::TriedInFolder> {
        std::mem::take(&mut self.read)
    }
    fn waveforms(&mut self) -> Vec<((u64, u64), link::Waveform)> {
        std::mem::take(&mut self.waveforms)
    }
    fn let_go_note(&mut self, by: (u64, u64)) {
        self.held.retain(|(its, _)| *its != by);
        self.held_sounds.retain(|(its, _)| *its != by);
    }
    fn lets_go_of_notes(&mut self, line: u64) {
        self.held.retain(|((its, _), _)| *its != line);
        self.held_sounds.retain(|((its, _), _)| *its != line);
    }
    fn records(&mut self, on: bool, by: By) -> Result<RecordingOver, Refused> {
        if on {
            self.stage.starts_recording(&by.who);
            return Ok(RecordingOver::default());
        }
        self.stage.stops_recording(&by)
    }
    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.stage.undo(number, ask)
    }
    fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        self.stage.cancel(number, by)
    }
    fn stop_agents(&mut self, by: By) -> Result<StoppedAgents, Refused> {
        self.stage.stop_agents(by)
    }
    fn would_press(&mut self, press: &KeepPress) -> Result<Keep, CantKeep> {
        self.stage.would_press(press)
    }
    fn keep(&mut self, press: &KeepPress, ask: Ask) -> Result<(Keep, Asked), NotKept> {
        let keep = self.stage.would_press(press)?;
        let (steps, cuts) = self.stage.steps_to_keep(&keep, ask.person)?;
        let ask = ask.at(When::Now);
        if let Some(First::Goes(first)) = keep.first {
            // Without the keep's own title: that's not what this change is.
            let mut undoes = ask.clone();
            undoes.by.title = None;
            self.stage.undo(first, undoes)?;
        }
        let asked = self.stage.edit(steps, ask.cutting(&cuts))?.unwrap();
        self.stage.has_kept(asked.number, &keep);
        Ok((keep, asked))
    }
    fn moves_the_play_marker(&mut self, to: Ticks) -> Result<(), String> {
        self.stage.moves_the_play_marker(to);
        Ok(())
    }
    fn play(&mut self, goes_on: bool, _: By) -> Result<(), String> {
        if self.stage.is_playing() {
            return Err("it plays already".into());
        }
        if !goes_on {
            self.stage.jump(self.stage.play_marker());
        }
        self.stage.play();
        self.playback.unheard = false;
        self.playback.turn += 1;
        Ok(())
    }
    fn pause(&mut self, _: By) -> Result<(), String> {
        self.stage.pause();
        self.playback.turn += 1;
        Ok(())
    }
    fn jump(&mut self, to: Ticks, _: By) -> Result<(), String> {
        self.stage.jump(to);
        self.playback.turn += 1;
        Ok(())
    }
    fn performs(
        &mut self,
        title: &str,
        acts: Vec<Act>,
        when: Option<When>,
        by: By,
    ) -> Result<Asked, Refused> {
        let usual = match self.stage.is_playing() {
            true => When::Bar,
            false => When::Now,
        };
        let ask = Ask::person(by).at(when.unwrap_or(usual));
        self.stage.cue(title, acts, ask)
    }
    fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        self.stage.cue(title, acts, ask)
    }
    fn playback(&self) -> Playback {
        let now = self.stage.now();
        Playback {
            is_playing: self.stage.is_playing(),
            at: now.song,
            running: now.running,
            tempo: (self.playback.tempo)
                .or_else(|| (self.stage.course().is_moved()).then(|| self.stage.tempo())),
            ..self.playback.clone()
        }
    }
    fn levels(&mut self) -> Vec<(Id, [f32; 2])> {
        std::mem::take(&mut self.levels)
    }
    fn watches(&mut self, nodes: &BTreeSet<Id>) {
        self.watched = nodes.clone();
    }
    fn readings(&mut self) -> link::Readings {
        link::Readings {
            shown: std::mem::take(&mut self.readings),
            swings: self.swings.clone(),
        }
    }
    fn clipped(&self) -> u64 {
        self.clipped
    }
    fn moving(&mut self) -> Vec<stage::Moving> {
        self.moving.clone() // crates/dawai tries that, with nodes that sound
    }
    fn waits(&self) -> Vec<stage::Waits> {
        self.stage.waits()
    }
    fn a_person_is_here(&mut self) {
        self.here += 1;
    }
    fn volume(&self) -> Volume {
        self.volume
    }
    fn turns_the_volume(&mut self, to: Option<f32>) {
        (self.volume.db, self.volume.was_moved) = (to, true);
    }
    fn saving(&self) -> Saving {
        self.saving.clone()
    }
    fn troubles(&self) -> Vec<song::saving::Trouble> {
        self.troubles.clone()
    }
    fn saved(&self) -> u64 {
        self.saved
    }
    fn people(&self) -> &[Someone] {
        &self.people
    }
    fn exports(&self) -> Vec<link::Export> {
        self.exports.clone()
    }
    fn cancel_export(&mut self, number: u64, _: &Who) -> bool {
        let one = self.exports.iter_mut().find(|one| one.number == number);
        one.map(|one| one.how = link::ExportIs::Cancelled).is_some()
    }
    fn not_loaded(&self) -> Vec<(Id, link::NotHere)> {
        self.not_loaded.clone()
    }
    fn failed(&self) -> Vec<link::Failed> {
        self.failed.clone()
    }
    fn measurement(&self) -> Option<link::Measurement> {
        self.measurement.clone()
    }
    fn measure(&mut self, what: link::ToMeasure) -> Result<u64, String> {
        let number = self.measurement.as_ref().map_or(1, |one| one.number + 1);
        self.measurement = Some(link::Measurement {
            number,
            what,
            aim: None,
            bars: (1, 4),
            after: 0,
            not_landed: vec![],
            missing: vec![],
            how: link::MeasurementIs::Waiting,
        });
        Ok(number)
    }
    fn cancel_measure(&mut self, number: u64) -> bool {
        let one = self.measurement.as_mut();
        let one = one.filter(|one| one.number == number);
        one.map(|one| one.how = link::MeasurementIs::Cancelled)
            .is_some()
    }
    fn beside(&self) -> &song::saving::Beside {
        &self.beside
    }
    fn your_name(&self) -> &str {
        &self.your_name
    }
    fn racks(&self, known: u64) -> Option<(u64, link::RacksNow)> {
        (self.racks.0 != known).then(|| self.racks.clone())
    }
    fn versions(&self, known: u64) -> Option<(u64, link::VersionsNow)> {
        self.versions
            .clone()
            .filter(|(edition, _)| *edition != known)
    }
    fn takes_file(&mut self, _: u64, _: &str) -> Result<Box<dyn link::TakesFile>, link::NotTaken> {
        let no = || link::NotTaken::new(link::Cant::NoFolder, "It can't", "Don't");
        self.takes.take().ok_or_else(no)
    }
    fn file_goes(&mut self, _: u64) {
        self.over += 1;
    }
    fn agents_can_edit(&self) -> bool {
        self.agents_can_edit
    }
    fn address(&self) -> Result<&Address, &str> {
        self.address.as_ref().map_err(String::as_str)
    }
}

type Job = Box<dyn FnOnce(&mut Program) + Send>;

enum Work {
    Heard(Heard),
    Job(Job),
    Songs(SongsAnswer, Job),
    Far(SaveAsIsAt),
    /// Tells windows where it is and how loud, and then whether it goes on asking.
    Place(Sender<bool>),
    Fault,
    Stop,
}

pub struct Desk {
    work: Sender<Work>,
    pub port: u16,
}

impl Desk {
    pub fn new() -> Desk {
        Desk::with(Song::new(song_tests::nodes()))
    }

    pub fn with(song: Song) -> Desk {
        Desk::waiting(song, Duration::from_secs(30))
    }

    /// `waits`: how long a window waits for what it asked about other songs.
    pub fn waiting(song: Song, waits: Duration) -> Desk {
        let (work, asked) = channel();
        thread::spawn(move || {
            let nodes = link::node_list(song.records().nodes(), &[]);
            let windows = Windows::new("run 1".into(), song::Who::new("p1"), nodes);
            let mut windows = windows.waits_for_songs(waits);
            let mut program = Program {
                stage: Stage::new(song, 48_000.0),
                playback: Playback::default(),
                people: vec![someone("p1", "Anna", true)],
                saving: Saving::Yes,
                troubles: vec![],
                volume: Volume {
                    db: Some(-24.0),
                    ..Volume::default()
                },
                saved: u64::MAX,
                address: Err("no agents can connect here".into()),
                agents_can_edit: true,
                levels: vec![],
                watched: BTreeSet::new(),
                readings: vec![],
                swings: vec![],
                clipped: 0,
                moving: vec![],
                held: vec![],
                in_folders: vec![],
                tried_racks: vec![],
                read: vec![],
                waveforms: vec![],
                held_sounds: vec![],
                silent: Ok(None),
                run: 0,
                songs: vec![],
                exports: vec![],
                not_loaded: vec![],
                failed: vec![],
                measurement: None,
                racks: (1, link::RacksNow::Reading),
                versions: None,
                your_name: "Sam".into(),
                beside: song::saving::Beside::default(),
                takes: None,
                measures: vec![],
                over: 0,
                here: 0,
            };
            let mut is_right = true;
            loop {
                // As the program, it wakes up by itself while windows still have something to hear.
                let work = match windows.owes_loading() {
                    true => match asked.recv_timeout(Duration::from_millis(5)) {
                        Err(RecvTimeoutError::Timeout) => {
                            windows.tell_loading(&program);
                            continue;
                        }
                        work => work.ok(),
                    },
                    false => asked.recv().ok(),
                };
                let Some(work) = work else { break };
                match work {
                    Work::Heard(heard) if is_right => windows.heard(heard, &mut program),
                    Work::Heard(heard) => windows.heard_after_fault(heard, &FAULT),
                    Work::Job(job) => job(&mut program),
                    Work::Songs(answer, first) => {
                        first(&mut program);
                        windows.answers(&answer, &program);
                    }
                    Work::Far(far) => windows.save_as_is_at(far, &program),
                    Work::Place(told) => {
                        windows.tell_place(&mut program);
                        told.send(windows.may_ring()).unwrap();
                    }
                    Work::Fault => {
                        is_right = false;
                        windows.fault(&FAULT);
                    }
                    Work::Stop => windows.stop(Duration::from_secs(5)),
                }
                if is_right {
                    windows.does_what_was_measured(&mut program);
                    windows.starts_what_waited(&mut program);
                    windows.look(&program);
                    windows.tell_who_waits(&mut program);
                    program.songs.extend(windows.wants_songs());
                }
            }
        });
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let door = Door {
            secret: SECRET.into(),
            pages: vec![PAGE.into()],
        };
        let tell = work.clone();
        let hears = move |heard| drop(tell.send(Work::Heard(heard)));
        link::open(listener, door, hears).unwrap();
        Desk { work, port }
    }

    /// Something that nobody asked for through a window. Everything asked before is done first.
    pub fn does<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Program) -> T + Send + 'static,
    ) -> T {
        let (tell, told) = channel();
        let job: Job = Box::new(move |program| drop(tell.send(job(program))));
        assert!(self.work.send(Work::Job(job)).is_ok());
        told.recv().unwrap()
    }

    /// What windows asked about other songs since the last time.
    pub fn songs(&self) -> Vec<SongsAsked> {
        self.does(|program| std::mem::take(&mut program.songs))
    }

    pub fn answers(&self, asked: SongsAsked, went: SongsWent) {
        self.answers_with(asked, went, |_| {});
    }

    /// So much of a "Save as" is done.
    pub fn is_at(&self, asked: &SongsAsked, done: f64) {
        assert!(self.work.send(Work::Far(asked.is_at()(done))).is_ok());
    }

    /// The same, right after something else has become different that windows are told of.
    pub fn answers_with(
        &self,
        asked: SongsAsked,
        went: SongsWent,
        first: impl FnOnce(&mut Program) + Send + 'static,
    ) {
        let answer = Work::Songs(asked.went(went), Box::new(first));
        assert!(self.work.send(answer).is_ok());
    }

    /// This is how loud it has been, and the windows are told.
    pub fn sounds(&self, levels: &[(Id, [f32; 2])]) -> bool {
        let levels = levels.to_vec();
        self.does(|program| program.levels = levels);
        let (tell, told) = channel();
        assert!(self.work.send(Work::Place(tell)).is_ok());
        told.recv().unwrap()
    }

    pub fn fault(&self) {
        assert!(self.work.send(Work::Fault).is_ok());
    }

    pub fn stop(&self) {
        assert!(self.work.send(Work::Stop).is_ok());
    }

    pub fn window(&self) -> Window {
        let window = Window::at(self.port, Some(PAGE));
        window.expect("it's let in")
    }
}

pub fn agent() -> By {
    By::new(&Who::new("a2"), 0, 1)
}
