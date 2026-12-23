//! The recordings that are loaded, and what's made of them for the engine.
use kit::Audio;
use song::{Id, Kind, Record, Records, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// The recordings that are loaded, by the name of their file. One that isn't here is silent in the plan until it is.
#[derive(Clone, Default)]
pub struct Recordings(HashMap<String, Arc<Loaded>>);

struct Loaded {
    /// Samples a second.
    rate: f32,
    sound: Arc<[[f32; 2]]>,
}

impl Recordings {
    /// `file` is what a sample has in `file`, and `sound` is left and right. One that's in an `Arc` already isn't copied.
    pub fn add(&mut self, file: &str, rate: u32, sound: impl Into<Arc<[[f32; 2]]>>) {
        let loaded = Loaded {
            rate: rate as f32,
            sound: sound.into(),
        };
        self.0.insert(file.to_string(), Arc::new(loaded));
    }

    pub fn has(&self, file: &str) -> bool {
        self.0.contains_key(file)
    }

    /// Plans that already have it keep it.
    pub fn remove(&mut self, file: &str) {
        self.0.remove(file);
    }
}

/// Which part of a recording is played, and how. The same one gives the same sound.
#[derive(Clone)]
struct Cut {
    of: Arc<Loaded>,
    from: usize,
    to: usize,
    root: f32,
    beats: Option<f32>,
    loops: Option<(usize, usize)>,
}

impl Cut {
    fn is(&self, other: &Cut) -> bool {
        let numbers = |cut: &Cut| (cut.from, cut.to, cut.root, cut.beats, cut.loops);
        Arc::ptr_eq(&self.of, &other.of) && numbers(self) == numbers(other)
    }

    fn make(&self) -> Audio {
        Audio {
            rate: self.of.rate,
            root: self.root,
            beats: self.beats,
            loops: self.loops,
            sound: match &self.of.sound {
                all if (self.from, self.to) == (0, all.len()) => all.clone(),
                all => all[self.from..self.to].into(),
            },
        }
    }
}

/// What has been made for the samples and slices that are used. Making a slice copies its sound, so they're kept.
#[derive(Clone, Default)]
pub(crate) struct Made {
    now: HashMap<Id, (Cut, Arc<Audio>)>,
    before: HashMap<Id, (Cut, Arc<Audio>)>,
}

impl Made {
    /// Begins a new plan. What isn't asked for in this one is forgotten at the next.
    pub fn begin(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    /// The sound of a sample or a slice, if it's loaded.
    pub fn get(&mut self, records: &Records, from: &Recordings, id: Id) -> Option<Arc<Audio>> {
        let cut = cut(records, from, id)?;
        let made = self.now.get(&id).or_else(|| self.before.get(&id));
        let audio = match made.filter(|(was, _)| was.is(&cut)) {
            Some((_, audio)) => audio.clone(),
            None => Arc::new(cut.make()),
        };
        self.now.insert(id, (cut, audio.clone()));
        Some(audio)
    }
}

fn cut(records: &Records, from: &Recordings, id: Id) -> Option<Cut> {
    let whole = |record: &Record, field| record.get(field).and_then(Value::whole);
    let slice = (id.kind() != Kind::Sample).then_some(id);
    let id = match slice {
        Some(slice) => records.get(slice)?.owner()?,
        None => id,
    };
    let sample = records.get(id)?;
    let of = from.0.get(sample.get("file")?.text()?)?.clone();
    // A file that isn't as long as the song says plays as far as it goes.
    let long = of.sound.len();
    let frames = whole(sample, "frames")?;
    let place = |at: i64| usize::try_from(at).map_or(0, |at| at.min(long));
    let number = |field| sample.get(field).and_then(Value::number);
    let root = number("root").map_or(60.0, |root| root as f32);
    let beats = number("beats");
    let Some(slice) = slice else {
        let loops = whole(sample, "loop_from").zip(whole(sample, "loop_to"));
        let loops = loops.map(|(from, to)| (place(from), place(to)));
        return Some(Cut {
            from: 0,
            to: place(frames),
            of,
            root,
            beats: beats.map(|beats| beats as f32),
            loops: loops.filter(|(from, to)| from < to),
        });
    };
    let at = |slice| records.value(slice, "set.at")?.whole();
    let starts = at(slice)?;
    // It lasts until the next one, or the end.
    let slices = records.naming_of(id, Kind::Entry);
    let next = slices.filter_map(at).filter(|at| *at > starts).min();
    let ends = next.unwrap_or(frames);
    let part = (ends - starts) as f64 / frames as f64;
    Some(Cut {
        from: place(starts),
        to: place(ends),
        of,
        root,
        beats: beats.map(|beats| (beats * part) as f32),
        loops: None,
    })
}
