//! `add: "sample"` with `file`: a sound file from the Mac becomes a recording of the song's own. All files of an edit are read
//! in one go, before any of it is done, and away from the song. Which file may be opened isn't decided here: see
//! [`Importer`](crate::Importer).
//!
//! `from_file` is what a file's name says, and why one can't come in.
use super::act::Act;
use super::from_file::{beats_at, in_no_folder, name_from, refused, tempo_in, took_too_long};
use super::step::{Fields, maybe, only};
use super::{Found, Making, Wanted, from_draft, gone_by, in_step, too_late};
use crate::about::{from_outside, nothing_plays, seconds};
use crate::look::values::Reading;
use crate::names::Names;
use crate::places::plain;
use crate::slow::{self, Waits};
use crate::{Call, Imported, NotImported, Recording, Refusal};
use serde_json::Value as Json;
use song::{AddSample, Id, Kind, Records};
use stage::Ask;

/// The most in one edit: a drum kit.
const MOST: usize = 16;
/// A shorter one isn't a loop, so nobody misses its beats. In seconds.
const SHORT: f64 = 1.0;
const FIELDS: [&str; 3] = ["add", "name", "file"];

/// A step whose file isn't here yet, and what's wrong with it otherwise.
pub(crate) struct ToRead {
    pub step: usize,
    right: Result<(), Refusal>,
}

/// Every file of the edit, with the step it's for.
pub(crate) struct Files(Vec<(usize, Imported)>);

/// What a step that brought one in says.
pub struct Done {
    sample: Id,
    seconds: f64,
    /// From the file's name: the tempo, and the beats that makes.
    tempo: Option<(f64, f64)>,
    note: Option<f64>,
    /// One that's the same recording and was there before.
    same: Option<Id>,
}

/// A step's fields, if it brings a file in.
pub fn asks_for_one(step: &Json) -> Option<&Fields> {
    let fields = step.as_object()?;
    let has_file = fields.get("file").is_some_and(|file| !file.is_null());
    (has_file && fields.get("add")? == "sample").then_some(fields)
}

/// What such a step has: its file and its name.
fn read(fields: &Fields) -> Result<(&str, Option<&str>), Refusal> {
    only(fields, "add", &FIELDS)?;
    let file = maybe(fields, "file")?.unwrap_or_default();
    Ok((file, maybe(fields, "name")?))
}

/// Its name is looked at before its file is asked for.
pub fn wants(making: &Making, fields: &Fields) -> Option<Wanted> {
    if making.imported().is_some() {
        return None;
    }
    let right = read(fields).and_then(|(_, name)| match name {
        Some(name) => making.reading().names.can_call(None, None, name),
        None => Ok(()),
    });
    let step = making.step;
    Some(Wanted::Files(ToRead { step, right }))
}

/// Has them all read, unless it's clear at once that they can't be.
pub(crate) fn bring_in(
    call: &mut Call,
    found: Vec<Found>,
    wanted: ToRead,
    steps: &[Json],
    ask: &Ask,
) -> Result<Waits, Refusal> {
    let all = steps.len();
    let no = |no| in_step(wanted.step, all, no);
    let importer = call.dawai.importer();
    let importer = importer.ok_or_else(|| no(in_no_folder()))?;
    wanted.right.map_err(no)?;
    let mut files: Vec<(usize, String, Option<String>)> = vec![];
    for (n, step) in steps.iter().enumerate() {
        if let Some(fields) = asks_for_one(step) {
            let (file, name) = read(fields).map_err(|no| in_step(n, all, no))?;
            files.push((n, file.into(), name.map(|name| name.trim().into())));
        }
    }
    if files.len() > MOST {
        let wrong = format!("That's {} sound files in one edit", files.len());
        let fix = format!("Send {MOST} at most, and the rest in another edit");
        return Err(Refusal::new(wrong, fix));
    }
    if let Some(bar) = gone_by(call, ask) {
        let wrong = format!("Bar {bar} has already gone by");
        let fix = "Ask for a later bar, or leave `when` out";
        return Err(too_late(&found, bar).unwrap_or_else(|| Refusal::new(wrong, fix)));
    }
    let named: Vec<&str> = files.iter().map(|(_, file, _)| &**file).collect();
    let busy = took_too_long(&named);
    slow::read_files(call, found, busy, move |is_wanted| {
        let each = files.into_iter().map(|(n, file, name)| {
            let one = importer.bring_in(&file, is_wanted);
            let one = one.map_err(|why| in_step(n, all, refused(&file, name.as_deref(), why)))?;
            Ok((n, one))
        });
        // What came in before one that can't goes again with this.
        Ok(Found::Files(Files(each.collect::<Result<_, _>>()?)))
    })
}

/// Puts it in the song that's being put together.
pub fn add(making: &mut Making, fields: &Fields) -> Result<Act, Refusal> {
    let Some(imported) = making.imported() else {
        return Err(Refusal::new("The file isn't here", "Try again"));
    };
    let Imported {
        new, source, note, ..
    } = imported;
    let (_, name) = read(fields)?;
    let (name, same) = {
        let reading = making.reading();
        let name = match name {
            Some(name) => {
                reading.names.can_call(None, None, name)?;
                name.trim().into()
            }
            None => reading.names.free_alone(&name_from(source)),
        };
        let mut samples = reading.song.of(Kind::Sample);
        let same = samples.find(|(_, sample)| {
            let file = sample.get("file").and_then(|file| file.text());
            file == Some(new.file.as_str())
        });
        (name, same.map(|(id, _)| id))
    };
    let (seconds, tempo) = (seconds_of(imported), tempo_of(imported));
    let add = called(imported, name);
    let sample = from_draft(making, |draft| draft.add_sample(add))?;
    Ok(Act::Imported(Done {
        sample,
        seconds,
        tempo,
        note: *note,
        same,
    }))
}

fn seconds_of(one: &Imported) -> f64 {
    let Recording { rate, sound } = &one.new.recording;
    sound.len() as f64 / f64::from(*rate)
}

/// From its file's name: the tempo, and the beats that makes.
fn tempo_of(one: &Imported) -> Option<(f64, f64)> {
    let bpm = tempo_in(&one.source)?;
    Some((bpm, beats_at(bpm, seconds_of(one))?))
}

fn called(one: &Imported, name: String) -> AddSample {
    let Recording { rate, sound } = &one.new.recording;
    AddSample {
        name,
        of: song::Recording {
            file: one.new.file.clone(),
            source: Some(from_outside(&one.source)),
            rate: i64::from(*rate),
            frames: sound.len() as i64,
            channels: one.channels,
        },
        root: one.note,
        beats: tempo_of(one).map(|(_, beats)| beats),
        loops: one.loops,
    }
}

/// The sample an agent would get of this file if it gave no name.
pub fn sample_of(one: &Imported, song: &Records) -> AddSample {
    let name = Names::new(song).free_alone(&name_from(&one.source));
    called(one, name)
}

/// How many beats long the sample would be, from the tempo in its file's name.
pub fn beats_of(source: &str, seconds: f64) -> Option<f64> {
    beats_at(tempo_in(source)?, seconds)
}

/// Why the file with this name didn't come in, as an agent is told.
pub fn not_imported(source: &str, why: NotImported) -> Refusal {
    refused(source, None, why)
}

impl<'a> Making<'a> {
    fn imported(&self) -> Option<&'a Imported> {
        let found: &'a [Found] = self.found;
        let files = found.iter().filter_map(|one| match one {
            Found::Files(files) => Some(&files.0),
            Found::Hits(_) | Found::Recorded(_) | Found::Tried(_) => None,
        });
        let one = files.flatten().find(|(step, _)| *step == self.step);
        one.map(|(_, one)| one)
    }
}

impl Files {
    pub fn all(&self) -> impl Iterator<Item = &Imported> {
        self.0.iter().map(|(_, one)| one)
    }

    /// `break.wav was being read`, for when something happened meanwhile.
    pub fn meanwhile(&self) -> String {
        match &self.0[..] {
            [(_, one)] => format!("{} was being read", from_outside(&one.source)),
            all => format!("{} sound files were being read", all.len()),
        }
    }
}

impl Done {
    pub fn lines(&self, reading: &Reading) -> Vec<String> {
        let Some(sample) = reading.song.get(self.sample) else {
            return vec![];
        };
        let names = &reading.names;
        let name = plain(&names.name(self.sample));
        // A later step can have said it.
        let beats = sample.get("beats").and_then(|beats| beats.number());
        let long = |beats: f64| match beats {
            1.0 => "1 beat long".into(),
            _ => format!("{beats} beats long"),
        };
        let added = format!(
            "Added {}, a sample: {} s",
            names.with_id(self.sample),
            seconds(self.seconds)
        );
        let mut lines = vec![match beats {
            Some(beats) => format!("{added}, {}", long(beats)),
            None => added,
        }];
        match self.tempo {
            Some((bpm, its)) if beats == Some(its) => lines.push(format!(
                "Its name says {bpm} bpm, so it's {}. If that's wrong, set {name}.beats",
                long(its)
            )),
            _ if beats.is_none() && self.seconds > SHORT => lines.push(format!(
                "Nobody knows how many beats long it is. If you do, set {name}.beats"
            )),
            _ => {}
        }
        let note = self.note.map(|note| note.round() as i64);
        if let Some(note) = note.filter(|note| *note != 60) {
            let note = names.notes.write(note);
            lines.push(format!(
                "It was recorded at {note}, so that note plays it at its own speed"
            ));
        }
        if let Some(same) = self.same.filter(|same| reading.song.get(*same).is_some()) {
            let same = names.with_id(same);
            lines.push(format!("It's the same sample as {same}"));
        }
        lines.extend(nothing_plays(reading, self.sample));
        lines
    }
}
