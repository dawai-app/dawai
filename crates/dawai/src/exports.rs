//! The files that are being made of songs. Each is rendered on a thread of their own, beside the song, and goes into the
//! folder `Exports` in the songs folder, or into one that the person picked. Stems are a folder in there, with a file for each
//! track.
//!
//! **Where a picked folder is stays in here:** it's in nothing that's said, to a window, an agent or the log. And dawai never makes
//! it: where a disk was that's gone, its files would land on the Mac's own.
//!
//! These are people's files, so nothing that's there is ever written over, and a file only has its name once it's whole.
use crate::browser::Browser;
use crate::picked::{Cant, ForExports};
use crate::render::{Render, Renders, What};
use folder::PartFolder;
use link::Apart;
use song::{Id, Who, folders};
use sound_files::{Format, NewWav};
use std::collections::HashSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use tools::{Depth, Exported, Exporter, Exporting, Finished, HowItIs, MOST_STEMS, NewExport};

mod folder;

/// Each that isn't done keeps a copy of its song, and may take much of the disk.
const MOST_UNDONE: usize = 10;
/// How many that have ended are still in the list.
const KEPT: usize = 5;
/// A bar with nothing louder than this is silent, as it is when it's measured.
const SILENT: f32 = 0.001;
/// How long stopping waits at most, for this and for what's being measured.
pub(crate) const STOPS: Duration = Duration::from_secs(2);
/// How much of the disk stems leave free, so that the song can still be saved.
const STAYS_FREE: u64 = 1_000_000_000;

/// The files that are being made of songs, one at a time, in the order they were asked for. It belongs to the program, not
/// to a song: one that's going goes on when another song is opened. A clone is the same one.
#[derive(Clone)]
pub struct Exports {
    all: Arc<Mutex<All>>,
    /// A thread of its own.
    thread: Renders,
    /// What goes first: the renders that someone waits for.
    first: Renders,
}

#[derive(Default)]
struct All {
    /// In the order they were asked for.
    list: Vec<Export>,
    /// How many there have been. The number of each is how many there were with it.
    begun: u64,
    /// No more are taken.
    stopped: bool,
}

/// Where a file goes.
pub enum Goes {
    /// Into `Exports` in this songs folder, which is as `folders::ours` gave it.
    InExports(PathBuf),
    /// Into a folder that the person picked for it.
    Picked(Arc<ForExports>),
}

impl Goes {
    /// The folder, looked at right now, so **ask again right before writing.** `Exports` is made if it isn't there. A picked one
    /// never is.
    fn folder(&self) -> Result<PathBuf, String> {
        match self {
            Goes::InExports(songs) => folder(songs),
            Goes::Picked(picked) => picked.may_be_written().map_err(|cant| match cant {
                Cant::Disk(e) => self.why(&e),
                Cant::May(_) => "something else is where the chosen folder was".into(),
            }),
        }
    }

    /// Why it didn't work, also for agents. So it says neither where a picked folder is nor what it's called.
    fn why(&self, e: &io::Error) -> String {
        let is_picked = matches!(self, Goes::Picked(_));
        match e.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory if is_picked => {
                "the chosen folder isn't there any more".into()
            }
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem if is_picked => {
                "dawai isn't allowed to write in the chosen folder".into()
            }
            _ => why(e),
        }
    }

    /// The file as whoever puts it into words gets it. In a picked folder that's only its name, so where it is can't be said.
    fn told(&self, file: &Path) -> PathBuf {
        match self {
            Goes::InExports(_) => file.into(),
            Goes::Picked(_) => file.file_name().unwrap_or_default().into(),
        }
    }
}

/// What's asked for.
pub struct ToExport {
    pub render: Render,
    pub goes: Goes,
    /// Without `.wav`, and checked. One that would lead out of the folder, or be hidden, is refused all the same.
    pub name: String,
    /// For stems, and then `render` is of stems too: see [`NewExport::stems`]. Their names are looked at as `name` is.
    pub stems: Option<Vec<(Id, String)>>,
    pub format: Format,
    /// Where each bar ends, in seconds from the start.
    pub bars: Vec<f64>,
    /// The numbers of the first bar and the last, if it's only some of the song.
    pub some: Option<(i64, i64)>,
    /// What sounds different now from what the file will have.
    pub apart: Apart,
    pub by: Who,
    /// What they're called.
    pub by_name: String,
    /// Says what came of it. The song it's about can be gone by then.
    pub says: Box<dyn FnOnce(&Exported) -> Finished + Send>,
}

/// One of them, for whoever asks. A clone is the same one.
#[derive(Clone)]
pub struct Export(Arc<One>);

struct One {
    number: u64,
    by: Who,
    by_name: String,
    goes: Goes,
    /// The first bar and the last, if only some are in it.
    bars: Option<(i64, i64)>,
    /// What sounded different from the file when it was asked for.
    apart: Apart,
    cancelled: AtomicBool,
    /// Who cancelled it. Nobody, if dawai did that by itself.
    cancelled_by: OnceLock<Who>,
    now: Mutex<Now>,
}

struct Now {
    /// The name it's promised, and once it's done the one it got.
    file: PathBuf,
    how: HowItIs,
    /// What it takes to make it, until it's begun or cancelled. It has a copy of the song.
    job: Option<Job>,
}

impl Export {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Its own, for as long as dawai runs.
    pub fn number(&self) -> u64 {
        self.0.number
    }

    /// Who asked for it.
    pub fn by(&self) -> &Who {
        &self.0.by
    }

    pub fn by_name(&self) -> &str {
        &self.0.by_name
    }

    /// Only for whoever shows or opens it. If it's in a picked folder, where that is goes to nobody.
    pub fn file(&self) -> PathBuf {
        self.now().file.clone()
    }

    /// What the folder is called that it goes into, if the person picked one. That's for windows, and not for agents.
    pub fn picked(&self) -> Option<&str> {
        match &self.0.goes {
            Goes::InExports(_) => None,
            Goes::Picked(picked) => Some(picked.name()),
        }
    }

    /// Has `opens` show it to a person, if it's still where dawai put it. An error is for them too. It looks at the disk, so
    /// **never on the song's thread.** `opens` is [`mac::show_in_finder`], or stands in for it in a test.
    pub fn show(&self, opens: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
        opens(&self.to_show()?)
    }

    fn to_show(&self) -> Result<PathBuf, String> {
        let (file, is_done) = {
            let now = self.now();
            (now.file.clone(), matches!(now.how, HowItIs::Done(_)))
        };
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if !is_done {
            return Err(format!("“{name}” isn't done."));
        }
        // Only what's really in its folder: a link may be where that was, or where the file was.
        let in_place = |folder: &Path| match &self.0.goes {
            Goes::InExports(_) => folders::ours(folder).is_ok_and(|real| real == folder),
            Goes::Picked(picked) => picked.may_be_written().is_ok_and(|real| real == folder),
        };
        let is_there = file.parent().is_some_and(in_place)
            && fs::symlink_metadata(&file).is_ok_and(|found| !found.is_symlink());
        if !is_there {
            return Err(format!(
                "“{name}” isn't in {} any more. It may have been moved, renamed or deleted.",
                self.picked().unwrap_or("Exports")
            ));
        }
        Ok(file)
    }

    pub fn apart(&self) -> &Apart {
        &self.0.apart
    }

    pub fn how(&self) -> HowItIs {
        self.now().how.clone()
    }

    /// One that's going is stopped within a moment. One that's done stays as it is. `by`: nobody, if it's dawai itself.
    pub fn cancel(&self, by: Option<&Who>) {
        let mut now = self.now();
        // Whoever was first did it.
        if let Some(by) = by.filter(|_| self.goes_on()) {
            let _ = self.0.cancelled_by.set(by.clone());
        }
        self.0.cancelled.store(true, Ordering::Relaxed);
        if now.how == HowItIs::Waiting {
            now.how = self.was_cancelled();
            // Or what's asked for and cancelled over and over would fill the memory until their turns.
            now.job = None;
        }
    }

    fn was_cancelled(&self) -> HowItIs {
        HowItIs::Cancelled {
            by: self.0.cancelled_by.get().cloned(),
        }
    }

    fn goes_on(&self) -> bool {
        !self.0.cancelled.load(Ordering::Relaxed)
    }
}

impl Exporting for Export {
    fn number(&self) -> u64 {
        Export::number(self)
    }

    fn name(&self) -> String {
        let file = Export::file(self);
        let name = file.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    fn by(&self) -> Who {
        Export::by(self).clone()
    }

    fn by_name(&self) -> String {
        Export::by_name(self).into()
    }

    fn how(&self) -> HowItIs {
        Export::how(self)
    }

    fn bars(&self) -> Option<(i64, i64)> {
        self.0.bars
    }

    fn is_in_a_picked_folder(&self) -> bool {
        self.picked().is_some()
    }

    fn cancel(&self, by: Option<&Who>) {
        Export::cancel(self, by);
    }
}

/// What an agent's or a person's export starts from: a copy of the song as it was asked for.
pub(crate) struct FromSong {
    pub render: Render,
    pub songs: PathBuf,
    pub exports: Exports,
    pub apart: Apart,
    /// Has the folders that the person picked, each by its number.
    pub folders: Option<Arc<Browser>>,
}

impl Exporter for FromSong {
    fn begin(self: Box<Self>, asked: NewExport) -> Result<Box<dyn Exporting>, String> {
        let FromSong {
            render,
            songs,
            exports,
            apart,
            folders,
        } = *self;
        let goes = match asked.folder {
            None => Goes::InExports(folders::ours(&songs)?),
            Some(number) => {
                let picked = folders.and_then(|folders| folders.for_exports(number));
                Goes::Picked(picked.ok_or("dawai doesn't know that folder any more")?)
            }
        };
        let export = exports.begin(ToExport {
            render: render.at_rate(asked.rate),
            goes,
            name: asked.name,
            stems: asked.stems,
            format: match asked.depth {
                Depth::Int16 => Format::Int16,
                Depth::Int24 => Format::Int24,
                Depth::Float32 => Format::Float32,
            },
            bars: asked.bars,
            some: asked.some,
            apart,
            by: asked.by,
            by_name: asked.by_name,
            says: asked.says,
        })?;
        Ok(Box::new(export))
    }
}

/// What the job needs beside what it shares with whoever asks.
struct Job {
    render: Render,
    name: String,
    /// The number of the name it's promised, from 1.
    number: u32,
    stems: Option<Vec<(Id, String)>>,
    format: Format,
    bars: Vec<f64>,
    says: Box<dyn FnOnce(&Exported) -> Finished + Send>,
}

impl Exports {
    /// `first` is where the renders are that someone waits for. An export stands still while there's one.
    pub fn start(first: Renders) -> Result<Exports, String> {
        Ok(Exports {
            all: Arc::default(),
            thread: Renders::start("exports")?,
            first,
        })
    }

    fn all(&self) -> MutexGuard<'_, All> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Those that aren't done, and the newest that have ended, in the order they were asked for.
    pub fn list(&self) -> Vec<Export> {
        self.all().list.clone()
    }

    /// Takes it into the list, and doesn't wait for it. It looks at the disk, so **never on the song's thread.**
    pub fn begin(&self, asked: ToExport) -> Result<Export, String> {
        let ToExport {
            render,
            goes,
            name,
            stems,
            format,
            bars,
            some,
            apart,
            by,
            by_name,
            says,
        } = asked;
        // These are people's files, so this doesn't count on whoever asks to have looked.
        let inside = stems.iter().flatten().map(|(_, name)| name);
        for name in inside.chain([&name]) {
            if name.is_empty() || name.contains('/') || name.starts_with('.') {
                return Err(format!("{name:?} isn't a name for a file"));
            }
        }
        if let Some(stems) = &stems {
            let names: HashSet<String> =
                stems.iter().map(|(_, name)| name.to_lowercase()).collect();
            if names.len() < stems.len() {
                return Err("two of the stems have the same name".into());
            }
            if stems.len() > MOST_STEMS {
                return Err(format!("stems can be {MOST_STEMS} files at most"));
            }
        }
        if stems.is_some() != matches!(render.what, What::Stems { .. }) {
            return Err("it's either stems or the final mix".into());
        }
        let ending = if stems.is_some() { "" } else { ".wav" };
        // Read before the list is taken hold of: the song's thread waits for that, and a disk can be slow to wake.
        // `create_as` and `finish_as` catch what turns up meanwhile.
        let there = goes.folder().and_then(|folder| {
            let there = fs::read_dir(&folder).map_err(|e| goes.why(&e))?;
            let there = there.filter_map(|found| Some(found.ok()?.file_name()));
            Ok((there.collect::<Vec<_>>(), folder))
        });
        let (there, folder) = match (there, &goes) {
            (Ok(there), _) => there,
            (Err(why), Goes::InExports(_)) => return Err(why),
            // It fails when it's its turn, so the list says why, and the person can choose another folder there.
            (Err(_), Goes::Picked(picked)) => (vec![], picked.path().into()),
        };
        let export = {
            let mut all = self.all();
            if all.stopped {
                return Err("dawai is stopping".into());
            }
            let undone = all.list.iter().filter(|one| !one.how().has_ended());
            let undone: Vec<&Export> = undone.collect();
            if undone.len() >= MOST_UNDONE {
                return Err(format!(
                    "{MOST_UNDONE} files are being exported already. Wait until one is done, or cancel one"
                ));
            }
            // To a Mac, names that differ only in capitals are one file's. What's promised in another folder takes none here.
            let promised = undone.iter().map(|one| one.file());
            let promised = promised.filter(|file| file.parent() == Some(&*folder));
            let promised = promised.filter_map(|file| Some(file.file_name()?.to_os_string()));
            let taken: HashSet<String> = there
                .into_iter()
                .chain(promised)
                .map(|file| file.to_string_lossy().to_lowercase())
                .collect();
            let mut number = 1;
            while taken.contains(&file_name(&name, number, ending).to_lowercase()) {
                number += 1;
            }
            all.begun += 1;
            let export = Export(Arc::new(One {
                number: all.begun,
                by,
                by_name,
                goes,
                bars: some,
                apart,
                cancelled: AtomicBool::new(false),
                cancelled_by: OnceLock::new(),
                now: Mutex::new(Now {
                    file: folder.join(file_name(&name, number, ending)),
                    how: HowItIs::Waiting,
                    job: Some(Job {
                        render,
                        name,
                        number,
                        stems,
                        format,
                        bars,
                        says,
                    }),
                }),
            }));
            all.list.push(export.clone());
            export
        };
        let (exports, one) = (self.clone(), export.clone());
        self.thread.ask(move || exports.make(&one));
        Ok(export)
    }

    /// Cancels all of them and takes no more. It waits until nothing is being written, two seconds at most.
    pub fn stop(&self) {
        let list = {
            let mut all = self.all();
            all.stopped = true;
            all.list.clone()
        };
        for export in list {
            export.cancel(None);
        }
        let since = Instant::now();
        self.thread.when_free(|| since.elapsed() < STOPS);
    }

    /// On the thread for exports.
    fn make(&self, export: &Export) {
        let job = {
            let mut now = export.now();
            let job = now.job.take();
            if job.is_some() {
                now.how = HowItIs::Going { done: 0.0 };
            }
            job
        };
        // Nothing if it was cancelled while it waited.
        if let Some(job) = job {
            // After a fault what was being written is dropped like any other, and that removes it.
            let went = catch_unwind(AssertUnwindSafe(|| match job.stems.is_some() {
                true => self.write_stems(export, job).unwrap_or_else(|how| how),
                false => self.write(export, job),
            }));
            let how = went.unwrap_or_else(|_| HowItIs::Failed("a fault in dawai".into()));
            export.now().how = how;
        }
        self.tidy();
    }

    /// Lets go of all but the newest that have ended.
    fn tidy(&self) {
        let mut all = self.all();
        let ended = all.list.iter().filter(|one| one.how().has_ended()).count();
        let mut over = ended.saturating_sub(KEPT);
        all.list.retain(|one| {
            let goes = over > 0 && one.how().has_ended();
            over -= usize::from(goes);
            !goes
        });
    }

    /// Waits for the renders that go first. False once it's cancelled.
    fn waits(&self, export: &Export) -> bool {
        self.first.when_free(|| export.goes_on());
        export.goes_on()
    }

    /// Renders it into its file, and says how that went.
    fn write(&self, export: &Export, job: Job) -> HowItIs {
        if !self.waits(export) {
            return export.was_cancelled();
        }
        let Job {
            render,
            name,
            number,
            stems: _,
            format,
            bars,
            says,
        } = job;
        let rate = render.rate();
        let goes = &export.0.goes;
        // Looked at again: it may have waited for minutes, and the folder can be gone, or a link where it was.
        let folder = match goes.folder() {
            Ok(folder) => folder,
            Err(why) => return HowItIs::Failed(why),
        };
        let names = |from: u32| {
            let (folder, name) = (&folder, &name);
            (from..).map(move |number| folder.join(file_name(name, number, ".wav")))
        };
        // Since it was promised, the name may have been taken.
        let mut wav = None;
        for to in names(number) {
            match NewWav::create_as(format, &to, rate) {
                Ok(new) => wav = Some(new),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return HowItIs::Failed(goes.why(&e)),
            }
            break;
        }
        let mut wav = wav.expect("there's always another number");

        let ends: Vec<usize> = bars
            .iter()
            .map(|seconds| (seconds * f64::from(rate)).round() as usize)
            .collect();
        let mut loud = vec![false; ends.len()];
        let (mut at, mut bar) = (0, 0);
        let mut failed = None;
        let rendered = render.run_while(|piece, (done, of)| {
            if let Err(e) = wav.add(piece) {
                failed = Some(goes.why(&e));
                return ControlFlow::Break(());
            }
            for frame in piece {
                while bar < ends.len() && at >= ends[bar] {
                    bar += 1;
                }
                if bar < loud.len() && frame.iter().any(|x| x.abs() > SILENT) {
                    loud[bar] = true;
                }
                at += 1;
            }
            let done = done as f64 / of.max(1) as f64;
            export.now().how = HowItIs::Going { done };
            if self.waits(export) {
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            }
        });
        let rendered = match rendered {
            Err(why) => return HowItIs::Failed(why),
            Ok(None) => return failed.map_or_else(|| export.was_cancelled(), HowItIs::Failed),
            Ok(Some(rendered)) => rendered,
        };
        if !export.goes_on() {
            return export.was_cancelled();
        }
        let (over, file) = match wav.finish_as(names(number)) {
            Ok(done) => done,
            Err(e) => return HowItIs::Failed(goes.why(&e)),
        };
        export.now().file = file.clone();
        let silent = loud.iter().enumerate().filter(|(_, loud)| !**loud);
        is_done(
            says,
            &Exported {
                file: goes.told(&file),
                stems: vec![],
                seconds: rendered.samples as f64 / f64::from(rate),
                over,
                silent: silent.map(|(bar, _)| bar).collect(),
                still_sounding: rendered.still_sounding,
                off: rendered.off.iter().map(|off| off.node).collect(),
            },
        )
    }

    /// Renders all stems at once into their folder, and says how that went. Until every file is whole the folder is hidden,
    /// and whatever goes wrong, nothing of it is left.
    fn write_stems(&self, export: &Export, job: Job) -> Result<HowItIs, HowItIs> {
        let goes = &export.0.goes;
        let failed = |e: io::Error| HowItIs::Failed(goes.why(&e));
        if !self.waits(export) {
            return Err(export.was_cancelled());
        }
        let Job {
            render,
            name,
            number,
            stems,
            format,
            bars: _,
            says,
        } = job;
        let rate = render.rate();
        let stems = stems.unwrap_or_default();
        // Looked at again, as for one file.
        let folder = goes.folder().map_err(HowItIs::Failed)?;
        let rendering = render.begin().map_err(HowItIs::Failed)?;
        let free = mac::free_on_disk(&folder);
        has_room(stems.len(), rendering.at_most(), format, free).map_err(HowItIs::Failed)?;

        // Declared before the files in it, so that those are closed and gone before it's removed.
        let mut part = PartFolder::create(&folder, &name).map_err(failed)?;
        let mut files = vec![];
        for (track, name) in stems {
            let to = part.at().join(file_name(&name, 1, ".wav"));
            files.push(Stem {
                track,
                wav: NewWav::create_as(format, &to, rate).map_err(failed)?,
                name,
                is_heard: false,
            });
        }
        let mut broke = None;
        let rendered = rendering.run_stems(|pieces, (done, of)| {
            for (track, piece) in pieces {
                // One that's muted all through isn't among them.
                let Some(stem) = files.iter_mut().find(|stem| stem.track == *track) else {
                    continue;
                };
                stem.is_heard |= piece.iter().any(|frame| *frame != [0.0; 2]);
                if let Err(e) = stem.wav.add(piece) {
                    broke = Some(failed(e));
                    return ControlFlow::Break(());
                }
            }
            let done = done as f64 / of.max(1) as f64;
            export.now().how = HowItIs::Going { done };
            match self.waits(export) {
                true => ControlFlow::Continue(()),
                false => ControlFlow::Break(()),
            }
        });
        let Some(rendered) = rendered else {
            return Err(broke.unwrap_or_else(|| export.was_cancelled()));
        };
        // Those that were silent go now, and their files with them.
        files.retain(|stem| stem.is_heard);
        if files.is_empty() {
            let why = "every track that goes to Master is silent";
            return Err(HowItIs::Failed(why.into()));
        }
        let mut made = vec![];
        for stem in files {
            // Each waits for the disk.
            if !export.goes_on() {
                return Err(export.was_cancelled());
            }
            // The disk may take two names for one that `begin` didn't, such as an é made of one letter or of two.
            let names = (1..).map(|number| file_name(&stem.name, number, ".wav"));
            let over = part.finish(stem.wav, names).map_err(failed)?;
            made.push((stem.track, over));
        }
        // It looks once more whether it's cancelled. From there on it's done.
        let names = (number..).map(|number| folder.join(file_name(&name, number, "")));
        let given = part.give(
            names,
            || export.goes_on(),
            |from, to| fs::rename(from, to),
            |empty| fs::remove_dir(empty),
        );
        let file = given
            .map_err(failed)?
            .ok_or_else(|| export.was_cancelled())?;
        export.now().file = file.clone();
        Ok(is_done(
            says,
            &Exported {
                file: goes.told(&file),
                seconds: rendered.samples as f64 / f64::from(rate),
                over: made.iter().map(|(_, over)| over).sum(),
                stems: made,
                silent: vec![],
                still_sounding: rendered.still_sounding,
                off: rendered.off.iter().map(|off| off.node).collect(),
            },
        ))
    }
}

/// What's said once it has its name. It's there and whole by then, so a fault in putting that into words doesn't make it one
/// that failed: whoever asked would be told that nothing is left of it.
fn is_done(says: Box<dyn FnOnce(&Exported) -> Finished + Send>, made: &Exported) -> HowItIs {
    let said = catch_unwind(AssertUnwindSafe(|| says(made)));
    HowItIs::Done(said.unwrap_or_else(|_| {
        let name = made.file.file_name().unwrap_or_default().to_string_lossy();
        let is_stems = !made.stems.is_empty();
        let whole = if is_stems { "The files are whole" } else { "The file is whole" };
        Finished {
            said: format!(
                "Exported {name}.\n{}\n{whole}, but a fault in dawai kept it from saying more about \
                 the export. Tell the person.",
                made.file.display()
            ),
            seconds: made.seconds,
            over: made.over,
            silent: vec![],
            files: is_stems.then_some(made.stems.len()),
            still_sounding: made.still_sounding,
            // Their names are only known to what had the fault.
            broke: made.off.first().map(|_| "Something".into()).into_iter().collect(),
        }
    }))
}

/// One file of a set while it's made.
struct Stem {
    track: Id,
    /// Without `.wav`.
    name: String,
    wav: NewWav,
    /// It was something else than 0 at least once.
    is_heard: bool,
}

/// Whether so many files of so many samples each leave enough of the disk free. If nobody knows how much is free, the disk
/// itself says when it's full.
fn has_room(files: usize, samples: usize, format: Format, free: Option<u64>) -> Result<(), String> {
    let each = match format {
        Format::Int16 => 4,
        Format::Int24 => 6,
        Format::Float32 => 8,
    };
    let takes = files as u64 * samples as u64 * each;
    let Some(free) = free.filter(|free| *free < takes.saturating_add(STAYS_FREE)) else {
        return Ok(());
    };
    // Rounded so that it never looks as if it did fit.
    const TENTH: u64 = 100_000_000;
    let [takes, free] = [takes.div_ceil(TENTH), free / TENTH].map(|tenths| tenths as f64 / 10.0);
    Err(format!(
        "the disk is too full: the files can take {takes} GB, {free} GB is free, and 1 GB of that has to stay free so \
         that the song can still be saved"
    ))
}

/// `Name.wav`, then `Name 2.wav`, `Name 3.wav` and so on. A folder has nothing at the end.
fn file_name(name: &str, number: u32, ending: &str) -> String {
    match number {
        1 => format!("{name}{ending}"),
        _ => format!("{name} {number}{ending}"),
    }
}

/// The folder `Exports` in the songs folder, made if it isn't there. A link there is refused, so nothing is written
/// wherever it leads.
fn folder(songs: &Path) -> Result<PathBuf, String> {
    let folder = songs.join("Exports");
    let couldnt = |e: io::Error| format!("{}: {}", folder.display(), why(&e));
    // It may not be there yet, if the open song lies somewhere else.
    fs::create_dir_all(songs).map_err(couldnt)?;
    let there = match fs::symlink_metadata(&folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            match fs::create_dir(&folder) {
                Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(couldnt(e)),
                _ => {}
            }
            fs::symlink_metadata(&folder)
        }
        there => there,
    };
    if !there.map_err(couldnt)?.is_dir() {
        return Err(format!(
            "{} isn't a folder, so nothing is exported there",
            folder.display()
        ));
    }
    folders::ours(&folder)
}

fn why(e: &io::Error) -> String {
    match e.kind() {
        ErrorKind::StorageFull => "the disk is full".into(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "dawai isn't allowed to write in the Exports folder".into()
        }
        _ => format!("the file couldn't be written: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gigabyte_stays_free_beside_the_stems() {
        // 40 files of 3 minutes in 24 bits: 2.0736 GB.
        let has = |free| has_room(40, 180 * 48_000, Format::Int24, free);
        assert_eq!(has(Some(3_073_600_000)), Ok(()));
        assert_eq!(
            has(Some(3_073_599_999)).unwrap_err(),
            "the disk is too full: the files can take 2.1 GB, 3 GB is free, and 1 GB of that has to stay free so that the \
             song can still be saved"
        );
        assert_eq!(has(None), Ok(()));
    }
}
