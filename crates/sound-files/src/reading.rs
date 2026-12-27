//! Reading. `symphonia` does the decoding. What it leaves out is here: where a loop is, where an M4A's sound really
//! starts, how long an MP3 really is, and WAVs whose recorder never wrote their length.

mod aac;
mod boxes;

use boxes::Notes;
use std::fmt;
use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use symphonia::core::codecs::audio::well_known::CODEC_ID_AAC;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, Track, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream, ReadBytes};
use symphonia::core::packet::Packet;
use symphonia::default::formats::{AiffReader, FlacReader, IsoMp4Reader, MpaReader, WavReader};

/// What's in the file, whatever it's called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wav,
    Aiff,
    Flac,
    Mp3,
    M4a,
}

/// A sound file that's been looked at but not read yet.
///
/// ```no_run
/// use sound_files::SoundFile;
/// use std::{ops::ControlFlow, path::Path};
///
/// let file = SoundFile::open(Path::new("kick.wav"))?;
/// let all = file.frames;
/// // Refuse one that's too big here, before it takes any memory. A frame takes 8 bytes.
/// let sound = file.read(|done| {
///     println!("{} %", 100 * done / all);
///     ControlFlow::Continue(()) // or Break, to stop
/// })?;
/// # Ok::<(), sound_files::Unreadable>(())
/// ```
pub struct SoundFile {
    pub kind: Kind,
    /// Frames in a second.
    pub rate: u32,
    /// How long it is. A frame is one sample for each side. `read` gives exactly this many, or fails.
    pub frames: u64,
    /// How many channels the file has. `read` gives the first two, or the only one on both sides.
    pub channels: usize,
    /// The first frame of the loop saved in the file, and the first one after it. Only from a WAV or an AIFF, and only a
    /// loop that plays forwards.
    pub loops: Option<(u64, u64)>,
    /// The note it was recorded at, if a WAV or an AIFF says so: 60 is C4, and 60.5 a quarter tone above it.
    pub note: Option<f64>,
    /// How big the file is.
    pub bytes: u64,
    /// It's a film: there are moving pictures beside its sound. A cover isn't that.
    pub is_film: bool,
    /// There's more in the file than [`first`](Self::first) was asked for.
    pub goes_on: bool,
    /// Frames to leave out first: silence the encoder added.
    skip: u64,
    inside: Inside,
}

/// How much of a file is wanted. It's whichever of the two is over first.
#[derive(Clone, Copy, Debug)]
pub struct UpTo {
    pub seconds: u64,
    pub frames: u64,
}

/// Why a file can't be read. As text it's for a person, and makes sense after the file's name.
#[derive(Debug)]
pub enum Unreadable {
    /// The Mac wouldn't give us the file: it's gone, or not allowed.
    NoAccess(io::Error),
    /// Not a kind of sound file we know.
    NotSound,
    /// A kind we know, holding something we can't decode. The text says what, in `symphonia`'s words or ours.
    Unsupported(Kind, &'static str),
    /// There's no sound in it.
    Empty,
    /// The end of the file is missing. How many seconds were good, if we got that far.
    CutShort(Option<f64>),
    /// What's in it makes no sense. How many seconds were good, if we got that far.
    Damaged(Option<f64>),
    /// It doesn't fit in memory.
    TooBig,
    /// The caller stopped it.
    Stopped,
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Unreadable::*;
        match self {
            NoAccess(why) if why.kind() == ErrorKind::NotFound => {
                write!(f, "The file isn't there.")
            }
            NoAccess(why) => write!(f, "The file can't be read: {why}."),
            NotSound => write!(
                f,
                "This isn't a sound file dawai can read. It reads WAV, AIFF, FLAC, MP3 and M4A."
            ),
            Unsupported(kind, why) => {
                write!(f, "This is {kind}, but of a sort dawai can't read ({why}).")
            }
            Empty => write!(f, "There's no sound in this file."),
            CutShort(None) => write!(f, "This file is cut short: its end is missing."),
            CutShort(Some(after)) => write!(
                f,
                "This file is cut short or damaged: only the first {after:.1} s can be read."
            ),
            Damaged(None) => write!(f, "This file is damaged."),
            Damaged(Some(after)) => write!(f, "This file is damaged, {after:.1} s into the sound."),
            TooBig => write!(f, "There isn't enough memory for this file."),
            Stopped => write!(f, "Reading this file was stopped."),
        }
    }
}

impl std::error::Error for Unreadable {}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Kind::Wav => "a WAV",
            Kind::Aiff => "an AIFF",
            Kind::Flac => "a FLAC",
            Kind::Mp3 => "an MP3",
            Kind::M4a => "an M4A",
        })
    }
}

impl SoundFile {
    /// Finds out what's in a file without decoding it. One that doesn't say how long it is gets read through once.
    pub fn open(path: &Path) -> Result<SoundFile, Unreadable> {
        let file = File::open(path).map_err(Unreadable::NoAccess)?;
        SoundFile::of(file, |_| ControlFlow::Continue(()))
    }

    /// The same with a file that's open already. It never goes back to where that was, so what's read is this very file.
    /// Whoever has the same one open elsewhere finds that it was moved to another place in it.
    ///
    /// `heard` is only for one that has to be read through to know how long it is. It's told how many frames there are so far,
    /// many times for each second of sound, and can stop it.
    pub fn of(
        file: File,
        heard: impl FnMut(u64) -> ControlFlow<()>,
    ) -> Result<SoundFile, Unreadable> {
        safely(|| SoundFile::look(file, None, heard))
    }

    /// The same as if the file ended there, without reading what comes after it. So a long one costs no more than its beginning,
    /// also one that would have to be read through to know how long it is, and `frames` is no more than that. A loop that ends
    /// later is left out.
    pub fn first(
        file: File,
        up_to: UpTo,
        heard: impl FnMut(u64) -> ControlFlow<()>,
    ) -> Result<SoundFile, Unreadable> {
        safely(|| SoundFile::look(file, Some(up_to), heard))
    }

    /// The whole sound, left and right. Exact for WAV, AIFF, FLAC and lossless M4A of up to 24 bits. Louder than full
    /// level is kept, and what isn't a number becomes 0.
    ///
    /// `heard` is told how many frames are done, many times for each second of sound, and can stop it.
    pub fn read(
        self,
        heard: impl FnMut(u64) -> ControlFlow<()>,
    ) -> Result<Box<[[f32; 2]]>, Unreadable> {
        safely(|| self.decode(heard))
    }

    fn look(
        mut file: File,
        up_to: Option<UpTo>,
        heard: impl FnMut(u64) -> ControlFlow<()>,
    ) -> Result<SoundFile, Unreadable> {
        let about = file.metadata().map_err(Unreadable::NoAccess)?;
        if !about.is_file() {
            return Err(Unreadable::NotSound);
        }
        let bytes = about.len();
        if bytes == 0 {
            return Err(Unreadable::Empty);
        }
        let (kind, start) = what_is_it(&mut file).map_err(Unreadable::NoAccess)?;
        let kind = kind.ok_or(Unreadable::NotSound)?;
        let notes = match kind {
            Kind::Wav => boxes::wav(&mut file, bytes),
            Kind::Aiff => boxes::aiff(&mut file, bytes),
            Kind::M4a => boxes::m4a(&mut file, bytes),
            Kind::Flac | Kind::Mp3 => boxes::ends_with_tags(&mut file, bytes),
        };
        let notes = notes.map_err(|why| explain(kind, Error::IoError(why), None))?;
        if notes.has_no_sound {
            return Err(Unreadable::NotSound);
        }
        if notes.edits.len() > 1 {
            return Err(Unreadable::Unsupported(kind, "edited in several pieces"));
        }

        // Each of these begins again in the same file, and only the last is used.
        let open = || Inside::open(&file, kind, start, &notes);
        let mut inside = open()?;
        // It can also say so nowhere but in the sound itself.
        if inside.is_he_aac() {
            return Err(Unreadable::Unsupported(kind, aac::HE));
        }
        if inside.used {
            inside = open()?;
        }
        let (rate, channels) = (inside.rate, inside.channels);
        let most = up_to.map_or(u64::MAX, |up_to| {
            let long = up_to.seconds.saturating_mul(rate.into());
            long.min(up_to.frames)
        });
        let mut skip = u64::from(inside.about().delay.unwrap_or(0));
        let mut frames = match inside.length() {
            Some(frames) => frames,
            None => {
                // What's left out at the start isn't part of what's wanted.
                let edit = notes.edits.first().map(|edit| inside.in_frames(edit.start));
                let starts = edit.or(notes.comment.map(|(start, _)| start));
                let enough = most.saturating_add(starts.unwrap_or(0).max(skip));
                let counted = inside.count(enough, heard)?;
                inside = open()?;
                // Without its end it's only known to be long enough.
                counted.map_or(u64::MAX, |counted| counted.saturating_sub(skip))
            }
        };
        if let Some(edit) = notes.edits.first() {
            skip = inside.in_frames(edit.start);
            frames = frames.saturating_sub(skip);
            if let Some((length, scale)) = edit.length {
                // Rounded up: it's often in thousandths of a second, and the other length is finer.
                let length = (u128::from(length) * u128::from(rate)).div_ceil(u128::from(scale));
                frames = frames.min(u64::try_from(length).unwrap_or(u64::MAX));
            }
        } else if let Some((start, length)) = notes.comment {
            // Only if it's about this sound: a program that shortened the file may have left it as it was.
            if length > 0 && start.checked_add(length).is_some_and(|end| end <= frames) {
                (skip, frames) = (start, length);
            }
        }
        if frames == 0 {
            return Err(Unreadable::Empty);
        }
        let goes_on = frames > most;
        frames = frames.min(most);
        let loops = notes.loops.filter(|(_, to)| !goes_on || *to <= frames);
        let loops = loops.map(|(from, to)| (from, to.min(frames)));
        let loops = loops.filter(|(from, to)| from < to);
        Ok(SoundFile {
            kind,
            rate,
            frames,
            channels,
            loops,
            note: notes.note,
            is_film: notes.is_film,
            goes_on,
            skip,
            bytes,
            inside,
        })
    }

    fn decode(
        mut self,
        mut heard: impl FnMut(u64) -> ControlFlow<()>,
    ) -> Result<Box<[[f32; 2]]>, Unreadable> {
        let too_big = |_| Unreadable::TooBig;
        let mut sound: Vec<[f32; 2]> = Vec::new();
        // The length is only what the file says, so a small file can't ask for much before it's shown to be there.
        let likely = self.frames.min(self.bytes.saturating_mul(64));
        sound
            .try_reserve_exact(usize::try_from(likely).unwrap_or(usize::MAX))
            .map_err(too_big)?;

        let mut piece: Vec<f32> = Vec::new();
        let mut skip = self.skip;
        while (sound.len() as u64) < self.frames {
            let done = sound.len() as u64;
            if heard(done).is_break() {
                return Err(Unreadable::Stopped);
            }
            let after = Some(done as f64 / f64::from(self.rate));
            let why = |why| explain(self.kind, why, after);
            let packet = self.inside.next().map_err(why)?;
            let packet = packet.ok_or(Unreadable::CutShort(after))?;
            // symphonia leaves out a FLAC's damaged packets without a word.
            if self.kind == Kind::Flac && packet.pts.get() as u64 != done {
                return Err(Unreadable::Damaged(after));
            }
            let decoded = self.inside.decoder.decode(&packet).map_err(why)?;
            if decoded.spec().rate() != self.rate || decoded.num_planes() != self.channels {
                return Err(Unreadable::Damaged(after));
            }
            decoded.copy_to_vec_interleaved(&mut piece);
            let left_out = skip.min(decoded.frames() as u64);
            skip -= left_out;
            let wanted = usize::try_from(self.frames - done).unwrap_or(usize::MAX);
            let new = piece
                .chunks_exact(self.channels)
                .skip(left_out as usize)
                .take(wanted);
            sound.try_reserve(new.len()).map_err(too_big)?;
            sound.extend(new.map(|frame| {
                let [left, right] = [frame[0], frame[frame.len().min(2) - 1]];
                [left, right].map(|value| if value.is_finite() { value } else { 0.0 })
            }));
        }
        // A FLAC carries a sum of its whole sound, which notices what its smaller checks miss.
        if !self.goes_on && self.inside.decoder.finalize().verify_ok == Some(false) {
            return Err(Unreadable::Damaged(None));
        }
        let _ = heard(self.frames);
        Ok(sound.into_boxed_slice())
    }
}

/// Files come from anywhere, and a mistake in a decoder mustn't take dawai down with it.
fn safely<T>(work: impl FnOnce() -> Result<T, Unreadable>) -> Result<T, Unreadable> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(Unreadable::Damaged(None)))
}

fn explain(kind: Kind, why: Error, after: Option<f64>) -> Unreadable {
    match why {
        Error::IoError(why) if why.kind() == ErrorKind::UnexpectedEof => {
            Unreadable::CutShort(after)
        }
        Error::IoError(why) => Unreadable::NoAccess(why),
        Error::Unsupported(why) => Unreadable::Unsupported(kind, why),
        _ => Unreadable::Damaged(after),
    }
}

/// The kind, and where it starts: MP3s, and now and then a FLAC, have tags before the sound.
fn what_is_it(file: &mut File) -> io::Result<(Option<Kind>, u64)> {
    let mut start = 0;
    loop {
        file.seek(SeekFrom::Start(start))?;
        let mut head = Vec::new();
        file.take(12).read_to_end(&mut head)?;
        head.resize(12, 0);
        let kind = match (&head[..4], &head[4..8], &head[8..]) {
            (b"RIFF", _, b"WAVE") => Some(Kind::Wav),
            (b"FORM", _, b"AIFF" | b"AIFC") => Some(Kind::Aiff),
            (b"fLaC", ..) => Some(Kind::Flac),
            (_, b"ftyp", _) => Some(Kind::M4a),
            ([b'I', b'D', b'3', _], ..) => {
                let size = head[6..10]
                    .iter()
                    .fold(0, |sum, &b| sum << 7 | u64::from(b & 0x7f));
                let footer = if head[5] & 0x10 != 0 { 10 } else { 0 };
                start += 10 + size + footer;
                continue;
            }
            // Eleven bits set, and a layer. Some programs leave zeros between a tag and that.
            ([0xff, next, ..], ..) if next & 0xe0 == 0xe0 && next & 0x06 != 0 => Some(Kind::Mp3),
            ([0, 0, 0, 0], ..) if start > 0 => Some(Kind::Mp3),
            _ => None,
        };
        return Ok((kind, start));
    }
}

/// What `symphonia` needs to read one file.
struct Inside {
    kind: Kind,
    rate: u32,
    channels: usize,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    /// Which sort of MP3 the first packet was. Tags between or after the sound can look like a packet of another sort.
    sort: Option<[u8; 2]>,
    /// Some of it has been read, so it has to be opened again to start from the beginning.
    used: bool,
}

impl Inside {
    fn open(file: &File, kind: Kind, start: u64, notes: &Notes) -> Result<Inside, Unreadable> {
        let why = |why| match explain(kind, why, None) {
            // Its first two bytes looked like an MP3's, but nothing after them did.
            Unreadable::CutShort(_) if kind == Kind::Mp3 => Unreadable::NotSound,
            why => why,
        };
        let mut file = file.try_clone().map_err(Unreadable::NoAccess)?;
        // It shares its place in the file with the others.
        file.rewind().map_err(Unreadable::NoAccess)?;
        let end = file
            .metadata()
            .map_err(Unreadable::NoAccess)?
            .len()
            .saturating_sub(notes.tags);
        let source = Mended {
            file,
            at: 0,
            end,
            mend: notes.mend.clone(),
        };
        let mut stream = MediaSourceStream::new(Box::new(source), Default::default());
        if kind == Kind::M4a {
            // Its reader steps back over four bytes, which it expects someone to have looked at.
            stream.read_quad_bytes().map_err(Unreadable::NoAccess)?;
        } else {
            stream
                .seek(SeekFrom::Start(start))
                .map_err(Unreadable::NoAccess)?;
        }
        let options = FormatOptions::default();
        let format: Box<dyn FormatReader> = match kind {
            Kind::Wav => Box::new(WavReader::try_new(stream, options).map_err(why)?),
            Kind::Aiff => Box::new(AiffReader::try_new(stream, options).map_err(why)?),
            Kind::Flac => Box::new(FlacReader::try_new(stream, options).map_err(why)?),
            Kind::Mp3 => Box::new(MpaReader::try_new(stream, options).map_err(why)?),
            Kind::M4a => Box::new(IsoMp4Reader::try_new(stream, options).map_err(why)?),
        };
        let track = format.default_track(TrackType::Audio);
        let track = track.ok_or(Unreadable::Unsupported(
            kind,
            "no sound it knows how to decode",
        ))?;
        let sound = track
            .codec_params
            .as_ref()
            .and_then(|params| params.audio());
        let sound = sound.ok_or(Unreadable::Damaged(None))?;
        // The ends are trimmed in `decode` instead: symphonia goes by its own estimate of an MP3's length.
        let options = AudioDecoderOptions::default().gapless(false).verify(true);
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(sound, &options)
            .map_err(why)?;
        let params = decoder.codec_params();
        let rate = params.sample_rate.unwrap_or(0);
        let channels = params
            .channels
            .as_ref()
            .map_or(0, |channels| channels.count());
        // What a song can hold.
        if !(1..=1_000_000).contains(&rate) || !(1..=64).contains(&channels) {
            return Err(Unreadable::Damaged(None));
        }
        // HE-AAC keeps its top half in a way symphonia doesn't read, and what's left would sound dull. A file can say so in
        // its settings, or only by giving twice the rate of what's in them.
        if sound.codec == CODEC_ID_AAC {
            let doubled = |other: u32| other == 2 * rate;
            let ticks = track
                .time_base
                .is_some_and(|base| doubled(base.denom.get()));
            let settings = sound.extra_data.as_deref().unwrap_or(&[]);
            if ticks || sound.sample_rate.is_some_and(doubled) || aac::says_he(settings) {
                return Err(Unreadable::Unsupported(kind, aac::HE));
            }
        }
        let track = track.id;
        let inside = Inside {
            kind,
            rate,
            channels,
            format,
            decoder,
            track,
            sort: None,
            used: false,
        };
        Ok(inside)
    }

    fn about(&self) -> &Track {
        let mut tracks = self.format.tracks().iter();
        tracks
            .find(|track| track.id == self.track)
            .expect("it was there when the file was opened")
    }

    /// How long the file says it is, in frames. None when it doesn't say.
    fn length(&self) -> Option<u64> {
        let about = self.about();
        match self.kind {
            Kind::Wav | Kind::Aiff => Some(about.num_frames.unwrap_or(0)),
            // Only an encoder that wrote its delay is trusted with the length too. Otherwise it's often an estimate.
            Kind::Mp3 => about
                .num_frames
                .filter(|_| about.delay.is_some_and(|delay| delay > 0)),
            Kind::Flac => about.num_frames.filter(|&frames| frames > 0),
            Kind::M4a => about
                .duration
                .map(|ticks| self.in_frames(ticks.get()))
                .filter(|&frames| frames > 0),
        }
    }

    /// How many of the file's own ticks are in a second. Only in an M4A can they be anything but frames.
    fn scale(&self) -> u64 {
        match self.about().time_base {
            Some(base) if self.kind == Kind::M4a => {
                u64::from(base.denom.get()) / u64::from(base.numer.get())
            }
            _ => u64::from(self.rate),
        }
    }

    fn in_frames(&self, ticks: u64) -> u64 {
        let scale = u128::from(self.scale().max(1));
        let frames = (u128::from(ticks) * u128::from(self.rate) + scale / 2) / scale;
        u64::try_from(frames).unwrap_or(u64::MAX)
    }

    /// The next piece of the sound, not decoded yet, or None at the end.
    fn next(&mut self) -> Result<Option<Packet>, Error> {
        self.used = true;
        while let Some(packet) = self.format.next_packet()? {
            if packet.track_id != self.track {
                continue;
            }
            if let (Kind::Mp3, [_, second, third, ..]) = (self.kind, &*packet.data) {
                let sort = [second & 0xfe, third & 0x0c];
                if *self.sort.get_or_insert(sort) != sort {
                    continue;
                }
            }
            return Ok(Some(packet));
        }
        Ok(None)
    }

    /// Whether its first packets carry the top half of an HE-AAC. That's only done at low rates.
    fn is_he_aac(&mut self) -> bool {
        if self.decoder.codec_params().codec != CODEC_ID_AAC || self.rate > 24_000 {
            return false;
        }
        let (mut carry, mut looked_at) = (0, 0);
        while looked_at < 8 {
            // Whatever is wrong here, `read` will say so and where.
            let Ok(Some(packet)) = self.next() else { break };
            looked_at += 1;
            carry += usize::from(aac::carries_he(&packet.data));
        }
        2 * carry > looked_at
    }

    /// How long it really is, in frames, found by going through all of it without decoding. None if it's more than `enough`:
    /// it's not looked at any further then.
    fn count(
        &mut self,
        enough: u64,
        mut heard: impl FnMut(u64) -> ControlFlow<()>,
    ) -> Result<Option<u64>, Unreadable> {
        let mut ticks: u64 = 0;
        while let Some(packet) = self.next().map_err(|why| explain(self.kind, why, None))? {
            let so_far = self.in_frames(ticks);
            if so_far > enough {
                return Ok(None);
            }
            if heard(so_far).is_break() {
                return Err(Unreadable::Stopped);
            }
            let length = match (self.kind, &*packet.data) {
                // From the packet's own first bytes: symphonia 0.6.1 counts wrong once it's past its estimate.
                (Kind::Mp3, [_, second, ..]) if second & 0x18 == 0x18 => 1_152,
                (Kind::Mp3, _) => 576,
                _ => packet.block_dur().get(),
            };
            ticks = ticks.saturating_add(length);
        }
        Ok(Some(self.in_frames(ticks)))
    }
}

/// A file as it should have been: a few bytes come out differently from what's on the disk, and it can end sooner. The
/// file itself never changes.
struct Mended {
    file: File,
    at: u64,
    end: u64,
    mend: Vec<(u64, [u8; 4])>,
}

impl Read for Mended {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let left = usize::try_from(self.end.saturating_sub(self.at)).unwrap_or(usize::MAX);
        let most = into.len().min(left);
        let read = self.file.read(&mut into[..most])?;
        for (place, bytes) in &self.mend {
            for (place, byte) in (*place..).zip(bytes) {
                let here = place
                    .checked_sub(self.at)
                    .and_then(|i| usize::try_from(i).ok());
                if let Some(old) = here.and_then(|i| into[..read].get_mut(i)) {
                    *old = *byte;
                }
            }
        }
        self.at += read as u64;
        Ok(read)
    }
}

impl Seek for Mended {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let to = match to {
            SeekFrom::End(by) => SeekFrom::Start(self.end.saturating_add_signed(by)),
            to => to,
        };
        self.at = self.file.seek(to)?;
        Ok(self.at)
    }
}

impl MediaSource for Mended {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.end)
    }
}
