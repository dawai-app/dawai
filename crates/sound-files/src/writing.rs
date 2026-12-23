//! Writing. `hound` knows what a WAV looks like. What's here is that half a file never looks like a whole one.
use hound::{SampleFormat, WavSpec, WavWriter};
use std::fs::{self, File};
use std::io::{self, BufWriter, ErrorKind};
use std::path::{Path, PathBuf};

const BITS: u16 = 24;
/// The most that 24 bits can say, and one more.
const FULL: f32 = (1 << (BITS - 1)) as f32;
const BYTES_A_FRAME: u64 = 2 * BITS as u64 / 8;
/// A WAV writes down how long it is in 32 bits. This leaves room for what comes before the sound.
const MOST_FRAMES: u64 = (u32::MAX as u64 - 1024) / BYTES_A_FRAME;

/// A WAV being written: 24 bits, left and right. It takes the sound in pieces, so a long one never has to be in memory
/// whole. Until it's finished it has another name, and if it never is, it's removed. Only when the program is stopped in
/// the middle does that hidden `.part` file stay.
///
/// ```no_run
/// use sound_files::NewWav;
/// use std::path::Path;
///
/// let mut wav = NewWav::create(Path::new("song.wav"), 48_000)?;
/// wav.add(&[[0.5, -0.5]; 512])?;
/// wav.add(&[[0.0, 0.0]; 512])?;
/// wav.finish()?;
/// # Ok::<(), std::io::Error>(())
/// ```
pub struct NewWav {
    to: PathBuf,
    /// What it's called for now, beside where it will be.
    part: PathBuf,
    /// Nothing once it's finished.
    wav: Option<WavWriter<BufWriter<File>>>,
    frames: u64,
}

impl NewWav {
    /// Refuses a file that's already there.
    pub fn create(to: &Path, rate: u32) -> io::Result<NewWav> {
        is_free(to)?;
        let (part, file) = part_of(to)?;
        let spec = WavSpec {
            channels: 2,
            sample_rate: rate,
            bits_per_sample: BITS,
            sample_format: SampleFormat::Int,
        };
        // From here on it's removed again if anything goes wrong.
        let mut new = NewWav {
            to: to.into(),
            part,
            wav: None,
            frames: 0,
        };
        let wav = WavWriter::new(BufWriter::new(file), spec);
        new.wav = Some(wav.map_err(plain)?);
        Ok(new)
    }

    /// The next piece, left and right. What's over full scale is held there, and what isn't a number is silent.
    pub fn add(&mut self, sound: &[[f32; 2]]) -> io::Result<()> {
        self.frames += sound.len() as u64;
        if self.frames > MOST_FRAMES {
            return Err(io::Error::other(
                "a WAV can't hold more than 4 GB, which is about four hours",
            ));
        }
        let Some(wav) = &mut self.wav else {
            return Ok(());
        };
        for x in sound.as_flattened() {
            // As a file is read: 24 bits that are read and written again stay the same.
            let x = (x * FULL).round().clamp(-FULL, FULL - 1.0);
            wav.write_sample(x as i32).map_err(plain)?;
        }
        Ok(())
    }

    /// It's all there, so it gets its name.
    pub fn finish(mut self) -> io::Result<()> {
        if let Some(wav) = self.wav.take() {
            wav.finalize().map_err(plain)?;
        }
        // On the disk before it has its name, so that's true after a power cut too.
        File::open(&self.part)?.sync_all()?;
        is_free(&self.to)?;
        fs::rename(&self.part, &self.to)
    }
}

impl Drop for NewWav {
    fn drop(&mut self) {
        // Closed first. Once it has its own name there's nothing here to remove.
        self.wav = None;
        let _ = fs::remove_file(&self.part);
    }
}

fn is_free(to: &Path) -> io::Result<()> {
    match fs::symlink_metadata(to) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(io::Error::new(
            ErrorKind::AlreadyExists,
            "there's already something with that name",
        )),
    }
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

    /// Four hours of sound would take too long to write here, so it's told that it has nearly all of it.
    #[test]
    fn it_refuses_more_than_a_wav_can_say() {
        let name = format!("sound-files-long-{}.wav", std::process::id());
        let mut wav = NewWav::create(&std::env::temp_dir().join(name), 48_000).unwrap();
        wav.frames = MOST_FRAMES - 1;
        wav.add(&[[0.0; 2]]).unwrap();
        let why = wav.add(&[[0.0; 2]]).unwrap_err().to_string();
        assert!(why.contains("4 GB"), "{why}");
    }
}
