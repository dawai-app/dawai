//! Writing. `hound` knows what a WAV looks like. What's here is that half a file never looks like a whole one.
use hound::{SampleFormat, WavSpec, WavWriter};
use std::fs::{self, File};
use std::io::{self, BufWriter, Cursor, ErrorKind};
use std::path::{Path, PathBuf};

/// The most that 24 bits can say, and one more.
const FULL: f32 = (1 << 23) as f32;
/// A WAV writes down how long it is in 32 bits. This leaves room for what comes before the sound.
const MOST_BYTES: u64 = u32::MAX as u64 - 1024;

/// How each value is written down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Whole numbers, for a file that people listen to. What's over 0 dB is held there.
    Int24,
    /// Every value exactly as it is, also over 0 dB: for a sound that goes back into a song.
    Float32,
    /// Whole numbers, with a tiny noise that hides the rounding: for a file that other programs play. What's over 0 dB
    /// is held there.
    Int16,
}

impl Format {
    fn spec(self, rate: u32) -> WavSpec {
        let (bits, sample_format) = match self {
            Format::Int24 => (24, SampleFormat::Int),
            Format::Float32 => (32, SampleFormat::Float),
            Format::Int16 => (16, SampleFormat::Int),
        };
        WavSpec {
            channels: 2,
            sample_rate: rate,
            bits_per_sample: bits,
            sample_format,
        }
    }

    fn most_frames(self) -> u64 {
        let bits = self.spec(0).bits_per_sample;
        MOST_BYTES / (2 * u64::from(bits) / 8)
    }
}

/// A WAV being written: left and right, in 24 bits unless another [`Format`] is asked for. It takes the sound in pieces,
/// so a long one never has to be in memory whole. Until it's finished it has another name, and if it never is, it's
/// removed. Only when the program is stopped in the middle does that hidden `.part` file stay.
///
/// ```no_run
/// use sound_files::NewWav;
/// use std::path::Path;
///
/// let mut wav = NewWav::create(Path::new("song.wav"), 48_000)?;
/// wav.add(&[[0.5, -0.5]; 512])?;
/// wav.add(&[[0.0, 0.0]; 512])?;
/// let over = wav.finish()?;
/// assert_eq!(over, 0);
/// # Ok::<(), std::io::Error>(())
/// ```
pub struct NewWav {
    to: PathBuf,
    /// What it's called for now, beside where it will be.
    part: PathBuf,
    /// Nothing once it's finished.
    wav: Option<WavWriter<BufWriter<File>>>,
    format: Format,
    frames: u64,
    /// How many of those were over 0 dB, on one side or both, and are held there.
    over: u64,
}

impl NewWav {
    /// In 24 bits. Refuses a file that's already there.
    pub fn create(to: &Path, rate: u32) -> io::Result<NewWav> {
        NewWav::create_as(Format::Int24, to, rate)
    }

    /// The same in another format.
    pub fn create_as(format: Format, to: &Path, rate: u32) -> io::Result<NewWav> {
        is_free(to)?;
        let (part, file) = part_of(to)?;
        // From here on it's removed again if anything goes wrong.
        let mut new = NewWav {
            to: to.into(),
            part,
            wav: None,
            format,
            frames: 0,
            over: 0,
        };
        let wav = WavWriter::new(BufWriter::new(file), format.spec(rate));
        new.wav = Some(wav.map_err(plain)?);
        Ok(new)
    }

    /// The next piece, left and right. What isn't a number is silent. In whole numbers what's over 0 dB is held there. In
    /// 32-bit float nothing is held, but what's infinite is silent too, as it would be when it's read.
    pub fn add(&mut self, sound: &[[f32; 2]]) -> io::Result<()> {
        // Where this piece begins in the whole file.
        let first = self.frames;
        self.frames += sound.len() as u64;
        let most = self.format.most_frames();
        if self.frames > most {
            let hours = most / (48_000 * 60 * 60);
            return Err(io::Error::other(format!(
                "a WAV can't hold more than 4 GB, which is about {hours} hours at 48 kHz"
            )));
        }
        let Some(wav) = &mut self.wav else {
            return Ok(());
        };
        for (at, frame) in (first..).zip(sound) {
            match self.format {
                Format::Int24 => {
                    self.over += u64::from(frame.iter().any(|x| x.abs() > 1.0));
                    for x in frame {
                        // As a file is read: 24 bits that are read and written again stay the same.
                        let x = (x * FULL).round().clamp(-FULL, FULL - 1.0);
                        wav.write_sample(x as i32).map_err(plain)?;
                    }
                }
                Format::Float32 => {
                    for x in frame {
                        let x = if x.is_finite() { *x } else { 0.0 };
                        wav.write_sample(x).map_err(plain)?;
                    }
                }
                Format::Int16 => {
                    self.over += u64::from(frame.iter().any(|x| x.abs() > 1.0));
                    for (side, x) in frame.iter().enumerate() {
                        let x = (f64::from(*x) * 32_768.0 + dither(at, side)).round();
                        // Held after the noise is added, so a loud sound never wraps round. No number becomes 0.
                        let x = x.clamp(-32_768.0, 32_767.0);
                        wav.write_sample(x as i32).map_err(plain)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// It's all there, so it gets its name. This gives how many samples were over 0 dB and are held there. A moment when
    /// both sides were counts once, and exactly 0 dB isn't over. In 32-bit float it's 0, because nothing is held.
    pub fn finish(self) -> io::Result<u64> {
        let to = self.to.clone();
        self.finish_as([to]).map(|(over, _)| over)
    }

    /// The same, under the first of these names that's free, and it says which that is. They have to be in the same folder
    /// as the name it was made with. Nothing that's there is ever written over.
    pub fn finish_as(
        mut self,
        names: impl IntoIterator<Item = PathBuf>,
    ) -> io::Result<(u64, PathBuf)> {
        if let Some(wav) = self.wav.take() {
            wav.finalize().map_err(plain)?;
        }
        // On the disk before it has its name, so that's true after a power cut too.
        File::open(&self.part)?.sync_all()?;
        for name in names {
            match give(&self.part, &name) {
                Ok(()) => {
                    // And the name is on the disk too. The file is there and whole by now, so if only this fails it isn't
                    // said to have failed: some disks, such as shared ones, can't do it for a folder.
                    let folder = name
                        .parent()
                        .filter(|folder| !folder.as_os_str().is_empty());
                    let folder = File::open(folder.unwrap_or(Path::new(".")));
                    let _ = folder.and_then(|folder| folder.sync_all());
                    return Ok((self.over, name));
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(taken())
    }
}

/// Gives what's in `part` this name too, unless something has it.
fn give(part: &Path, name: &Path) -> io::Result<()> {
    // A second name for the same file fails if something is there, in one go. `part` is removed afterwards.
    match fs::hard_link(part, name) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => {
            // A disk without that: looking and renaming is the best there is.
            is_free(name)?;
            fs::rename(part, name)
        }
        done => done,
    }
}

/// A whole WAV in [`Format::Float32`], for a sound that's in memory and goes to a place that names its files itself. It has
/// the same rules as one that's written in pieces.
pub fn float_wav(sound: &[[f32; 2]], rate: u32) -> io::Result<Vec<u8>> {
    let format = Format::Float32;
    if sound.len() as u64 > format.most_frames() {
        return Err(io::Error::other("a WAV can't hold more than 4 GB"));
    }
    let mut bytes = Cursor::new(Vec::with_capacity(sound.len() * 8 + 128));
    let mut wav = WavWriter::new(&mut bytes, format.spec(rate)).map_err(plain)?;
    for x in sound.as_flattened() {
        let x = if x.is_finite() { *x } else { 0.0 };
        wav.write_sample(x).map_err(plain)?;
    }
    wav.finalize().map_err(plain)?;
    Ok(bytes.into_inner())
}

impl Drop for NewWav {
    fn drop(&mut self) {
        // Closed first. Once it's finished this takes away the other name, and what has its own name stays.
        self.wav = None;
        let _ = fs::remove_file(&self.part);
    }
}

/// The noise for one value, in steps of 16 bits: from -1 to 1, and most often near 0. Only its place decides it, so the
/// same sound always makes the same file.
fn dither(frame: u64, side: usize) -> f64 {
    // SplitMix64: neighbouring places give numbers that have nothing to do with each other.
    let mut x = (2 * frame + side as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    // Two numbers from 0 to 1, one less the other.
    let part = |half: u32| f64::from(half) / 2f64.powi(32);
    part((x >> 32) as u32) - part(x as u32)
}

fn is_free(to: &Path) -> io::Result<()> {
    match fs::symlink_metadata(to) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(taken()),
    }
}

fn taken() -> io::Error {
    io::Error::new(
        ErrorKind::AlreadyExists,
        "there's already something with that name",
    )
}

/// A new file beside it that nobody else has.
fn part_of(to: &Path) -> io::Result<(PathBuf, File)> {
    let Some(name) = to.file_name() else {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "that isn't the name of a file",
        ));
    };
    let mut number = 0;
    loop {
        let mut part = std::ffi::OsString::from(".");
        part.push(name);
        part.push(format!(".{number}.part"));
        let part = to.with_file_name(part);
        match File::create_new(&part) {
            // Another one is being written, or was left by a crash.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => number += 1,
            made => return made.map(|file| (part, file)),
        }
    }
}

fn plain(e: hound::Error) -> io::Error {
    match e {
        hound::Error::IoError(e) => e,
        other => io::Error::other(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hours of sound would take too long to write here, so it's told that it has nearly all of it.
    #[test]
    fn it_refuses_more_than_a_wav_can_say() {
        for (format, bytes, hours) in [
            (Format::Int24, 6, 4),
            (Format::Float32, 8, 3),
            (Format::Int16, 4, 6),
        ] {
            let name = format!("sound-files-long-{format:?}-{}.wav", std::process::id());
            let to = std::env::temp_dir().join(name);
            let mut wav = NewWav::create_as(format, &to, 48_000).unwrap();
            wav.frames = (u64::from(u32::MAX) - 1024) / bytes - 1;
            wav.add(&[[0.0; 2]]).unwrap();
            let why = wav.add(&[[0.0; 2]]).unwrap_err().to_string();
            assert!(
                why.contains(&format!("4 GB, which is about {hours} hours")),
                "{why}"
            );
        }
    }
}
