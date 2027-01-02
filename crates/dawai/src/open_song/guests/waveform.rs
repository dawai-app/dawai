//! The waveform of a sound that somebody tries. It's a render of the same small song that the guest was made from, with the same
//! note, so it shows what's heard, and no file is read for it.
//!
//! **The sound never waits for it.** It's asked for once the note is with the player, all of the work is done on a thread of its own
//! that gives way to the sound, and the song's thread only looks whether it has come. It's done once for each guest, and stops at
//! its next piece when the guest goes or the person pauses.
use super::Guests;
use crate::RATE;
use crate::render::{Render, Renders, What};
use link::Waveform;
use song::{Id, Kind, Record, Records, Value};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use time::Ticks;
use translator::Recordings;

/// How long one of dawai's own is listened to, with its key held.
const LISTENS: f64 = 4.0; // seconds
/// A note that's tried ends after this at the latest.
const HELD: f64 = 30.0; // seconds
/// Longer than that at any tempo there is.
const LONG: f64 = 256.0; // quarter notes
/// The loudest of so many samples is kept: 5 ms.
const EACH: usize = RATE as usize / 200;
/// How many numbers a window gets.
const PARTS: usize = 120;
/// What's this much below the loudest counts as silent.
const SILENT: f32 = 0.001; // -60 dB
/// Nothing is heard below this at all.
const NOTHING: f32 = 1e-6; // -120 dB

/// The number of the window's connection, and the window's own number for the note.
type By = (u64, u64);

/// How much of a sound is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Long {
    /// So many seconds.
    Exactly(f64),
    /// The first [`LISTENS`], without the silence at their end.
    UntilSilent,
}

/// For one guest.
pub(super) struct Picture {
    song: Records,
    recordings: Recordings,
    track: Id,
    key: u8,
    long: Long,
    how: How,
}

enum How {
    NotYet,
    GoesOn {
        /// Whose press it's for, if that one still wants it.
        by: Option<By>,
        came: Receiver<Option<Waveform>>,
        /// Without this nobody wants it, and it stops.
        _wanted: Arc<()>,
    },
    /// Nothing if there's none, such as when all of it is silent.
    Is(Option<Waveform>),
}

impl Picture {
    /// Of `track` in the small song. `all` has the recordings it plays. `cuts` are as [`super::recording_of`] says.
    pub fn new(song: Records, all: &Recordings, track: Id, key: u8, cuts: &[i64]) -> Picture {
        // Only its own, or it would keep the others from being freed.
        let mut recordings = Recordings::default();
        let mut long = Long::UntilSilent;
        for (_, sample) in song.of(Kind::Sample) {
            long = plays_for(sample, cuts, key);
            let Some(file) = sample.get("file").and_then(Value::text) else {
                continue;
            };
            if let Some((rate, sound)) = all.sound(file) {
                recordings.add(file, rate, sound);
            }
        }
        Picture {
            song,
            recordings,
            track,
            key,
            long,
            how: How::NotYet,
        }
    }

    /// It's known already.
    pub fn is(&mut self, waveform: Option<Waveform>) {
        self.how = How::Is(waveform);
    }

    /// Gives it if it's there. Otherwise it's begun, or goes on for this press.
    fn wanted(&mut self, press: By, velocity: u8, on: &Renders) -> Option<Waveform> {
        match &mut self.how {
            How::Is(waveform) => return waveform.clone(),
            How::GoesOn { by, .. } => *by = Some(press),
            How::NotYet => {
                let render = Render {
                    song: self.song.clone(),
                    recordings: self.recordings.clone(),
                    what: What::Note {
                        track: self.track,
                        pitch: self.key.into(),
                        velocity: velocity.into(),
                        long: Ticks::from_quarters(LONG),
                    },
                    rate: RATE,
                    before_levels: false,
                };
                let (tell, came) = channel();
                let wanted = Arc::new(());
                let (wants, long) = (Arc::downgrade(&wanted), self.long);
                on.ask(move || {
                    let goes_on = || wants.strong_count() > 0;
                    if goes_on() {
                        let _ = tell.send(draw(render, long, goes_on)); // it may just have been stopped
                    }
                });
                self.how = How::GoesOn {
                    by: Some(press),
                    came,
                    _wanted: wanted,
                };
            }
        }
        None
    }

    /// It never waits.
    fn came(&mut self) -> Option<(By, Waveform)> {
        let How::GoesOn { by, came, .. } = &self.how else {
            return None;
        };
        let waveform = match came.try_recv() {
            Ok(waveform) => waveform,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => None, // only a fault ends it without a word
        };
        let by = *by;
        self.how = How::Is(waveform.clone());
        by.zip(waveform)
    }
}

impl Guests {
    /// Somebody has pressed a key for the one that's there, without saying which note.
    pub(super) fn wants_a_waveform(&mut self, by: By, velocity: u8) {
        if self.draws.is_none() {
            // Without it there's no waveform, and the sound is heard all the same.
            self.draws = Renders::start("waveforms").ok();
        }
        if let (Some(now), Some(on)) = (&mut self.now, &self.draws) {
            let is_there = now.picture.wanted(by, velocity, on);
            self.drawn.extend(is_there.map(|waveform| (by, waveform)));
        }
    }

    /// Another key is pressed, so whoever pressed the last one isn't told any more. If it's for the same sound, the work goes on.
    pub(super) fn nobody_waits_for_a_waveform(&mut self) {
        let how = self.now.as_mut().map(|now| &mut now.picture.how);
        if let Some(How::GoesOn { by, .. }) = how {
            *by = None;
        }
    }

    /// The person pauses. The next press begins it again.
    pub(in crate::open_song) fn draws_no_more(&mut self) {
        let how = self.now.as_mut().map(|now| &mut now.picture.how);
        if let Some(how) = how.filter(|how| matches!(how, How::GoesOn { .. })) {
            *how = How::NotYet;
        }
    }

    /// Whether one is on its way, or a sound that has to be read or made first.
    pub(in crate::open_song) fn is_drawing(&self) -> bool {
        if self.reads.is_some() {
            return true;
        }
        let how = self.now.as_ref().map(|now| &now.picture.how);
        matches!(how, Some(How::GoesOn { .. }))
    }

    /// See [`link::Dawai::waveforms`].
    pub(in crate::open_song) fn waveforms(&mut self) -> Vec<(By, Waveform)> {
        let came = self.now.as_mut().and_then(|now| now.picture.came());
        self.drawn.extend(came);
        std::mem::take(&mut self.drawn)
    }
}

/// How long a sample plays on this key if it goes through once, at the speed that the key gives it.
fn plays_for(sample: &Record, cuts: &[i64], key: u8) -> Long {
    let whole = |field| sample.get(field).and_then(Value::whole).unwrap_or(0);
    let from = cuts.first().copied().unwrap_or(0);
    let to = cuts.get(1).copied().unwrap_or(whole("frames"));
    let root = sample.get("root").and_then(Value::number).unwrap_or(60.0);
    let speed = ((f64::from(key) - root) / 12.0).exp2();
    let seconds = (to - from).max(0) as f64 / whole("rate").max(1) as f64 / speed;
    Long::Exactly(seconds.min(HELD))
}

/// Nothing if it's stopped, can't be played or is silent.
fn draw(render: Render, long: Long, goes_on: impl Fn() -> bool) -> Option<Waveform> {
    let rate = f64::from(render.rate());
    let mut rendering = render.begin().ok()?;
    let seconds = match long {
        Long::Exactly(seconds) => seconds,
        Long::UntilSilent => LISTENS,
    };
    let samples = (seconds * rate).round() as usize;
    let mut each: Vec<f32> = vec![];
    let mut done = 0;
    while done < samples {
        if !goes_on() {
            return None;
        }
        // The final mix, and then the track by itself.
        let Some([_, track]) = rendering.next() else {
            break;
        };
        for [left, right] in track.iter().take(samples - done) {
            let at = done / EACH;
            if at == each.len() {
                each.push(0.0);
            }
            each[at] = each[at].max(left.abs()).max(right.abs());
            done += 1;
        }
    }
    if !rendering.off().is_empty() {
        return None;
    }
    let (each, seconds) = match long {
        Long::Exactly(_) => (&each[..], seconds),
        Long::UntilSilent => {
            let heard = &each[..until_silent(&each)];
            (heard, (heard.len() * EACH) as f64 / rate)
        }
    };
    let parts = fold(each)?;
    Some(Waveform { seconds, parts })
}

fn loudest(each: &[f32]) -> f32 {
    each.iter().fold(0.0, |most, x| x.abs().max(most))
}

/// How many there are without the silence at their end.
fn until_silent(each: &[f32]) -> usize {
    let least = loudest(each) * SILENT;
    let last = each.iter().rposition(|loud| *loud > least);
    last.map_or(0, |last| last + 1)
}

/// Of a sound that's all there, at [`RATE`]: the sound without the silence at its end, and its waveform unless it's all silent.
pub(super) fn drawn(mut sound: Vec<[f32; 2]>) -> (Vec<[f32; 2]>, Option<Waveform>) {
    let each = sound.chunks(EACH).map(|part| loudest(part.as_flattened()));
    let each: Vec<f32> = each.collect();
    let heard = until_silent(&each);
    sound.truncate(heard * EACH);
    let seconds = sound.len() as f64 / f64::from(RATE);
    let parts = fold(&each[..heard]);
    (sound, parts.map(|parts| Waveform { seconds, parts }))
}

/// The loudest in each of so many parts, with the highest as 1.
fn fold(each: &[f32]) -> Option<Vec<f32>> {
    let (most, long) = (loudest(each), each.len());
    if most <= NOTHING {
        return None;
    }
    let part = |n: usize| {
        let (from, to) = (n * long / PARTS, ((n + 1) * long).div_ceil(PARTS));
        loudest(&each[from..to]) / most
    };
    Some((0..PARTS).map(part).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use song::{AddSample, Recording, Song};

    #[test]
    fn it_is_folded_into_its_parts_with_the_highest_as_one() {
        // Ten in each part, and one loud place in the 31st.
        let mut each = vec![0.125; 10 * PARTS];
        each[305] = 0.5;
        let parts = fold(&each).unwrap();
        assert_eq!(parts.len(), PARTS);
        for (n, part) in parts.iter().enumerate() {
            assert_eq!(*part, if n == 30 { 1.0 } else { 0.25 }, "{n}");
        }
        // Fewer than there are parts.
        let parts = fold(&[0.5, 0.25]).unwrap();
        assert_eq!(parts.len(), PARTS);
        assert_eq!([parts[0], parts[59]], [1.0, 1.0]);
        assert_eq!([parts[60], parts[119]], [0.5, 0.5]);
        assert_eq!(fold(&[0.0; 9]), None);
        assert_eq!(fold(&[]), None);
    }

    #[test]
    fn a_recording_is_shown_for_as_long_as_it_plays_on_its_key() {
        let mut song = Song::new(translator::nodes());
        let mut draft = song.draft();
        let sample = draft.add_sample(AddSample {
            name: "Low".into(),
            of: Recording {
                file: "low.wav".into(),
                source: None,
                rate: 1_000,
                frames: 20_000,
                channels: 2,
            },
            root: Some(48.0),
            beats: None,
            loops: None,
        });
        let sample = draft.records().get(sample.unwrap()).unwrap();
        let long = |cuts: &[i64], key| plays_for(sample, cuts, key);
        assert_eq!(long(&[], 48), Long::Exactly(20.0));
        // An octave up it's over in half the time, and an octave down the note ends before it does.
        assert_eq!(long(&[], 60), Long::Exactly(10.0));
        assert_eq!(long(&[], 36), Long::Exactly(30.0));
        assert_eq!(long(&[5_000, 8_000], 48), Long::Exactly(3.0));
        assert_eq!(long(&[5_000], 48), Long::Exactly(15.0));
    }

    #[test]
    fn silence_at_the_end_goes_and_in_the_middle_stays() {
        let each = [0.5, 0.0, 0.01, 0.0004, 0.0];
        assert_eq!(until_silent(&each), 3);
        assert_eq!(until_silent(&[0.0; 4]), 0);
    }
}
