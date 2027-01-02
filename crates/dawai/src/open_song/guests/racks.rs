//! A saved rack that somebody wants to hear before it's in a song.
//!
//! **Its note is made first, all of it, where nobody hears it,** and then played as any recording is. So nothing is heard that
//! wasn't measured, whatever is in the rack: if it's louder than dawai's own sounds it's turned down, after everything in it, and
//! never up. And what plays goes on just as it would have. A limiter in a plan makes everything late by a little, and so one of a
//! rack never gets into it.
//!
//! The disk is read and the note is made on a thread of their own that gives way to the sound. The song's thread only looks
//! whether it has come.
use super::waveform::drawn;
use super::*;
use crate::bring_in::TOO_LOUD;
use crate::browser::{Kept, Rests};
use crate::memory::Memory;
use crate::racks::Comes;
use crate::render::{Render, What};
use link::{BroughtRack, NotTaken};
use song::{Nodes, RackSort};
use sound_files::SoundFile;
use std::ops::ControlFlow;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};
use time::Ticks;

/// How long the key is down. What rings after it is heard too, for 10 seconds at most.
const HELD: f64 = 8.0; // seconds
/// It isn't heard if it takes longer than this in all, also if it's the disk that doesn't answer.
const TAKES: Duration = Duration::from_secs(10);
/// How loud it gets at most, in LUFS over 0.4 seconds, and at its highest sample. On a press as
/// hard as the browser's, the loudest of dawai's own sounds has -19.8.
const LOUDEST: f64 = -20.0;
const HIGHEST: f32 = 0.5;
/// So many are remembered, each with its key. The one that was heard longest ago goes. They go before anything else if a recording
/// needs their room.
const REMEMBERS: usize = 8;

/// What makes one note of a rack another than the next.
#[derive(Clone, Copy, PartialEq)]
struct WhichNote {
    rack: u64,
    pitch: Option<u8>,
    velocity: u8,
    tempo: f64,
}

/// One note of a rack, as it's heard.
pub(in crate::open_song) struct HeardRack {
    of: WhichNote,
    pub sound: Rests,
    /// Nothing if it's silent.
    pub waveform: Option<Waveform>,
}

/// One that was just made. Until the song's thread has it, it's no spare that could go.
pub(super) struct MadeRack {
    of: WhichNote,
    sound: Kept,
    waveform: Option<Waveform>,
}

/// One that's on its way. Without this nobody wants it, and it stops.
pub(super) struct Making {
    came: Receiver<Result<MadeRack, NotHeard>>,
    since: Instant,
    _wanted: Arc<()>,
}

impl Making {
    /// What came of it, once. It never waits.
    pub fn came(&self) -> Option<Result<MadeRack, NotHeard>> {
        match self.came.try_recv() {
            Ok(came) => Some(came),
            Err(TryRecvError::Empty) if self.since.elapsed() < TAKES => None,
            Err(TryRecvError::Empty) => Some(Err(too_long())),
            // Only a fault ends it without a word.
            Err(TryRecvError::Disconnected) => Some(Err(fails())),
        }
    }
}

/// Those that were heard, the last one at the end.
#[derive(Default)]
pub(super) struct Remembered {
    all: Vec<Arc<HeardRack>>,
    /// Where they're made, one at a time. Nothing until one is wanted.
    makes: Option<Renders>,
}

impl Remembered {
    /// With its sound, which can't go as long as anything has it.
    fn find(&mut self, of: WhichNote) -> Option<TriedSound> {
        let at = self.all.iter().position(|one| one.of == of)?;
        let one = self.all.remove(at);
        let sound = one.sound.sound()?;
        self.all.push(one.clone());
        Some(TriedSound::Rack(one, sound))
    }

    fn add(&mut self, one: Arc<HeardRack>) {
        self.all.push(one);
        if self.all.len() > REMEMBERS {
            self.all.remove(0);
        }
    }
}

impl OpenSong {
    /// See [`link::Dawai::try_rack`].
    pub(in crate::open_song) fn tries_a_rack(
        &mut self,
        by: (u64, u64),
        sound: TryInFolder,
    ) -> Result<(), String> {
        self.gets_ready_to_try(by)?;
        let racks = self.racks.clone();
        let racks = racks.ok_or("this dawai has no saved racks")?;
        let nodes = self.stage.song().records().nodes().clone();
        let comes = racks.comes(sound.sound).map_err(not_heard);
        let comes = comes.and_then(|comes| {
            let sort = comes.rack.about(&nodes).0;
            let not = "This rack makes no sound by itself";
            match sort {
                RackSort::Instrument => Ok(comes),
                _ => Err(no(not, "Add it to a track to hear it")),
            }
        });
        let comes = match comes {
            Ok(comes) => comes,
            Err(why) => {
                self.guests.tried.push((by, Err(why)));
                return Ok(());
            }
        };
        let of = WhichNote {
            rack: sound.sound,
            pitch: sound.pitch,
            velocity: sound.velocity,
            tempo: self.stage.tempo(),
        };
        if let Some(one) = self.guests.racks.find(of) {
            let went = self.plays_a_rack(by, one, of);
            self.guests.tried.push((by, went));
            return Ok(());
        }
        let makes = match self.guests.racks.makes.clone() {
            Some(makes) => makes,
            None => Renders::start("hears a rack")?,
        };
        self.guests.racks.makes = Some(makes.clone());
        let memory = self.reader.as_ref().map(|reader| reader.memory().clone());
        let (tell, came) = channel();
        let wanted = Arc::new(());
        let wants = Arc::downgrade(&wanted);
        let since = Instant::now();
        makes.ask(move || {
            let goes_on = || wants.strong_count() > 0 && since.elapsed() < TAKES;
            if goes_on() {
                let _ = tell.send(make(&comes, of, &nodes, memory, &goes_on)); // it may just have been stopped
            }
        });
        let making = Making {
            came,
            since,
            _wanted: wanted,
        };
        let reading = Reads::Rack(making);
        self.guests.reads = Some(Pressed { by, sound, reading });
        Ok(())
    }

    pub(super) fn plays_a_new_rack(
        &mut self,
        by: (u64, u64),
        one: MadeRack,
    ) -> Result<Option<Silent>, NotHeard> {
        let (of, sound) = (one.of, one.sound.sound());
        let one = Arc::new(HeardRack {
            of,
            sound: one.sound.rests(RATE),
            waveform: one.waveform,
        });
        self.guests.racks.add(one.clone());
        self.plays_a_rack(by, TriedSound::Rack(one, sound), of)
    }

    /// Its pitch and its velocity are in it already.
    fn plays_a_rack(
        &mut self,
        by: (u64, u64),
        one: TriedSound,
        of: WhichNote,
    ) -> Result<Option<Silent>, NotHeard> {
        // Only a press without a pitch is told the waveform.
        let how = (of.pitch.map(|_| MIDDLE_C), 127);
        self.plays_what_came(by, one, how)
    }
}

/// The note, as it would be on a new track in a song with this tempo, but for how loud it is.
fn make(
    comes: &Comes,
    of: WhichNote,
    nodes: &Arc<Nodes>,
    memory: Option<Memory>,
    goes_on: &dyn Fn() -> bool,
) -> Result<MadeRack, NotHeard> {
    let recordings = reads(comes, memory.as_ref(), goes_on)?;
    let (small, track) = alone(comes, nodes, of.tempo).ok_or_else(fails)?;
    let key = of.pitch.or_else(|| its_key(&small)).unwrap_or(MIDDLE_C);
    let render = Render {
        song: small,
        recordings,
        what: What::Note {
            track,
            pitch: key.into(),
            velocity: of.velocity.into(),
            long: Ticks::from_quarters(HELD * of.tempo / 60.0),
        },
        rate: RATE,
        before_levels: false,
    };
    let mut rendering = render.begin().map_err(|_| fails())?;
    let mut sound = vec![];
    // The final mix, and then the track by itself.
    while let Some([_, track]) = rendering.next() {
        sound.extend_from_slice(track);
        if !goes_on() {
            return Err(too_long());
        }
    }
    let is_broken = sound.as_flattened().iter().any(|x| !x.is_finite());
    if is_broken || !rendering.off().is_empty() {
        return Err(fails());
    }
    let loud = measure::loudest_moment(RATE, &sound).map_err(|_| fails())?;
    let lower = turned_down(loud, highest(&sound));
    sound
        .as_flattened_mut()
        .iter_mut()
        .for_each(|x| *x *= lower);
    let (mut sound, waveform) = drawn(sound);
    // A recording has to have something in it.
    if sound.is_empty() {
        sound = vec![[0.0; 2]; RATE as usize / 10];
    }
    let sound = Kept::new(sound, memory).map_err(cant_hear)?;
    Ok(MadeRack {
        of,
        sound,
        waveform,
    })
}

/// What each sample is multiplied by. Never more than 1.
fn turned_down(loud: Option<f64>, highest: f32) -> f32 {
    let over = loud.map_or(0.0, |loud| (loud - LOUDEST).max(0.0));
    let by_ear = 10f64.powf(-over / 20.0) as f32;
    by_ear.min(HIGHEST / highest.max(HIGHEST))
}

fn highest(sound: &[[f32; 2]]) -> f32 {
    let all = sound.as_flattened().iter();
    all.fold(0.0, |most, x| x.abs().max(most))
}

/// The rack on a track of its own in a small song, and that track.
fn alone(comes: &Comes, nodes: &Arc<Nodes>, tempo: f64) -> Option<(Records, Id)> {
    let mut small = Song::new(nodes.clone());
    let brought = BroughtRack {
        number: comes.number,
        rack: comes.rack.clone(),
        instead: None,
    };
    let mut draft = small.draft();
    let (rack, _) = link::add_saved(&mut draft, &brought, None).ok()?;
    let tempo = Step::set(Id::new(Kind::Tempo, 1), "bpm", tempo);
    draft.step(tempo).ok()?;
    let track = draft.records().get(rack)?.owner()?;
    let steps = draft.done().0;
    small.edit(steps, By::new(&Who::new("p1"), 0, 1)).ok()?;
    Some((small.records().clone(), track))
}

/// All its recordings. They're only here until the note is made.
fn reads(
    comes: &Comes,
    memory: Option<&Memory>,
    goes_on: &dyn Fn() -> bool,
) -> Result<Recordings, NotHeard> {
    let mut all = Recordings::default();
    let mut frames = 0;
    for (file, name) in comes.files() {
        let damaged = || {
            no(
                &format!("The file of its sample {name} is damaged"),
                "Choose another one, or save it again from a song that has it",
            )
        };
        let cant = |_| match goes_on() {
            true => damaged(),
            false => too_long(),
        };
        let keeps_on = |_| match goes_on() {
            true => ControlFlow::Continue(()),
            false => ControlFlow::Break(()),
        };
        let open = comes.opens(file, name).map_err(not_heard)?;
        let one = SoundFile::of(open, keeps_on).map_err(cant)?;
        frames += one.frames;
        if memory.is_some_and(|memory| memory.has_room(frames).is_err()) {
            return Err(cant_hear(CantHear::NoMemory));
        }
        let rate = one.rate;
        let sound = one.read(keeps_on).map_err(cant)?;
        if sound.iter().flatten().any(|x| x.abs() > TOO_LOUD) {
            return Err(damaged());
        }
        all.add(file, rate, sound);
    }
    Ok(all)
}

fn no(wrong: &str, fix: &str) -> NotHeard {
    NotHeard {
        wrong: wrong.into(),
        fix: Some(fix.into()),
    }
}

fn not_heard(not: NotTaken) -> NotHeard {
    no(&not.wrong, &not.fix)
}

fn too_long() -> NotHeard {
    no("It took too long to get this rack ready", "Try again")
}

fn fails() -> NotHeard {
    no(
        "A device in this rack failed",
        "Add it to a track to see which",
    )
}

#[cfg(test)]
mod tests;
