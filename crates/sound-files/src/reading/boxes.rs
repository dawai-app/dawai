//! WAV, AIFF and M4A files are made of boxes, each with a name and a length. These are the ones `symphonia` leaves out.
//! And FLACs and MP3s can have tags after the sound, which it would take for sound.

use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};

/// More boxes than any real file has. A file that's all tiny boxes would otherwise take for ever.
const MOST: usize = 10_000;

/// What we found out for ourselves.
#[derive(Default)]
pub struct Notes {
    /// The first frame of the loop, and the first one after it.
    pub loops: Option<(u64, u64)>,
    /// The note it was recorded at, in semitones.
    pub note: Option<f64>,
    /// The parts of an M4A that are meant to be heard, one after another. Empty when it doesn't say.
    pub edits: Vec<Edit>,
    /// The same from a comment, which is all that Apple's own AAC files have: where the sound starts, and its length, both
    /// in frames.
    pub comment: Option<(u64, u64)>,
    /// Places in the file, and what should be there instead.
    pub mend: Vec<(u64, [u8; 4])>,
    /// An M4A has a track of pictures.
    pub is_film: bool,
    /// It's whole and begins like an M4A, but there's no track of sound in it. A photo from an iPhone is such a file.
    pub has_no_sound: bool,
    /// How many bytes at the end of the file are only tags.
    pub tags: u64,
}

pub struct Edit {
    /// In the track's own ticks.
    pub start: u64,
    /// A length, and how many of its unit are in a second.
    pub length: Option<(u64, u32)>,
}

/// One box: its name, where what's in it starts, and how long that is.
struct Part {
    name: [u8; 4],
    at: u64,
    size: u64,
}

fn big(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |sum, &b| sum << 8 | u64::from(b))
}

fn little(bytes: &[u8]) -> u64 {
    let bytes = bytes.iter().rev();
    bytes.fold(0, |sum, &b| sum << 8 | u64::from(b))
}

fn find<'a>(parts: &'a [Part], name: &[u8; 4]) -> Option<&'a Part> {
    parts.iter().find(|part| &part.name == name)
}

/// What's in a box, up to `most` bytes of it.
fn contents(file: &mut File, part: &Part, most: u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(part.at))?;
    let mut bytes = Vec::new();
    file.take(part.size.min(most)).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The boxes of a WAV or an AIFF. Whether they make sense is for `symphonia` to judge.
fn parts(file: &mut File, end: u64, number: fn(&[u8]) -> u64) -> io::Result<Vec<Part>> {
    let mut parts = Vec::new();
    let mut at = 12;
    while at + 8 <= end && parts.len() < MOST {
        let mut head = [0; 8];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut head)?;
        let part = Part {
            name: [head[0], head[1], head[2], head[3]],
            at: at + 8,
            size: number(&head[4..]),
        };
        // They start at even places.
        at = part.at + part.size + part.size % 2;
        parts.push(part);
    }
    Ok(parts)
}

pub fn wav(file: &mut File, end: u64) -> io::Result<Notes> {
    let parts = parts(file, end, little)?;
    // The length of the whole. Nothing needs it, and recorders often leave it wrong. This says it isn't known.
    let mut mend = vec![(4, [0xff; 4])];

    if let (Some(form), Some(data)) = (find(&parts, b"fmt "), find(&parts, b"data")) {
        let there = end - data.at;
        let never_written = match data.size {
            // Either it's really empty, and any other boxes end where the file does, or nobody came back to write it.
            0 => {
                let last = parts.last().map_or(end, |part| part.at + part.size);
                last.abs_diff(end) > 1
            }
            // What programs write when they can't know: the most there can be, or half of it, give or take.
            size => size > 0x7fff_0000 && size > there,
        };
        if never_written {
            let form = contents(file, form, 16)?;
            let frame = form.get(12..14).map_or(1, little).max(1);
            let whole = u32::try_from(there / frame * frame).unwrap_or(u32::MAX - 1);
            mend.push((data.at - 4, whole.to_le_bytes()));
        }
    }

    // A sampler box: 36 bytes about the sound, with the number of loops at 28, then 24 for each loop.
    let (mut loops, mut note) = (None, None);
    if let Some(part) = find(&parts, b"smpl") {
        let bytes = contents(file, part, 36 + 24 * 64)?;
        // The note, then how far above it, where all 32 bits are a whole semitone.
        note = bytes.get(12..20).and_then(|at| {
            let above = little(&at[4..]) as f64 / 2f64.powi(32);
            is_a_note(little(&at[..4])).map(|note| note + above)
        });
        let count = bytes.get(28..32).map_or(0, little) as usize;
        let mut each = bytes
            .get(36..)
            .unwrap_or(&[])
            .as_chunks::<24>()
            .0
            .iter()
            .take(count);
        // 0 is forwards. The end is the last frame that's played.
        loops = each
            .find(|each| little(&each[4..8]) == 0)
            .map(|each| (little(&each[8..12]), little(&each[12..16]) + 1));
    }
    Ok(Notes {
        loops,
        note,
        mend,
        ..Notes::default()
    })
}

/// Programs that don't know write 0, and more than 127 is no note.
fn is_a_note(number: u64) -> Option<f64> {
    (1..=127).contains(&number).then_some(number as f64)
}

pub fn aiff(file: &mut File, end: u64) -> io::Result<Notes> {
    let parts = parts(file, end, big)?;
    let mut notes = Notes::default();
    let Some(instrument) = find(&parts, b"INST") else {
        return Ok(notes);
    };
    let instrument = contents(file, instrument, 20)?;
    // Its second byte is a fine tuning, and programs don't agree on which way that goes.
    notes.note = instrument.first().and_then(|&note| is_a_note(note.into()));
    let Some(marks) = find(&parts, b"MARK") else {
        return Ok(notes);
    };
    // The loop while a key is held: how it plays, then the marks it runs between. 1 is forwards.
    if instrument.get(8..10).map(big) != Some(1) {
        return Ok(notes);
    }
    let marks = contents(file, marks, 1 << 20)?;
    let place = |id: Option<&[u8]>| {
        let mut rest = marks.get(2..)?;
        // Each has a number, a place, and a name whose length comes first, made even.
        while rest.len() >= 7 {
            if Some(&rest[..2]) == id {
                return Some(big(&rest[2..6]));
            }
            let name = usize::from(rest[6]) + 1;
            rest = rest.get(6 + name + name % 2..)?;
        }
        None
    };
    // A mark is between two frames, so the end is already the first one after the loop.
    notes.loops = place(instrument.get(10..12)).zip(place(instrument.get(12..14)));
    Ok(notes)
}

/// The boxes inside a stretch of an M4A.
fn inside(file: &mut File, from: u64, end: u64) -> io::Result<Vec<Part>> {
    let mut parts = Vec::new();
    let mut at = from;
    while at + 8 <= end && parts.len() < MOST {
        let mut head = [0; 16];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut head[..8])?;
        let (mut before, mut size) = (8, big(&head[..4]));
        if size == 1 {
            file.read_exact(&mut head[8..])?;
            (before, size) = (16, big(&head[8..]));
        } else if size == 0 {
            size = end - at;
        }
        if size < before {
            break;
        }
        // No box goes past the end of the one it's in. For those at the top, that's the end of the file.
        if size > end - at {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        parts.push(Part {
            name: [head[4], head[5], head[6], head[7]],
            at: at + before,
            size: size - before,
        });
        at += size;
    }
    Ok(parts)
}

/// An encoder needs a run-up, so an M4A holds a little more than its sound, and says which part to play.
pub fn m4a(file: &mut File, end: u64) -> io::Result<Notes> {
    let mut notes = Notes {
        has_no_sound: true,
        ..Notes::default()
    };
    let top = inside(file, 0, end)?;
    let Some(movie) = find(&top, b"moov") else {
        return Ok(notes);
    };
    let movie = inside(file, movie.at, movie.at + movie.size)?;
    let mut scale = 0;
    if let Some(header) = find(&movie, b"mvhd") {
        let header = contents(file, header, 24)?;
        // It comes after two dates, which are longer in the newer sort.
        let at = if header.first() == Some(&1) { 20 } else { 12 };
        scale = header.get(at..at + 4).map_or(0, big) as u32;
    }
    // Whatever is wrong in there, the sound can still be fine.
    notes.comment = comment(file, &movie).unwrap_or(None);
    notes.is_film = movie.iter().any(|part| has_pictures(file, part));
    for track in movie.iter().filter(|part| &part.name == b"trak") {
        let track = inside(file, track.at, track.at + track.size)?;
        let Some(media) = find(&track, b"mdia") else {
            continue;
        };
        let media = inside(file, media.at, media.at + media.size)?;
        let Some(sort) = find(&media, b"hdlr") else {
            continue;
        };
        if contents(file, sort, 12)?.get(8..12) != Some(b"soun") {
            continue;
        }
        // The first with sound is the one that's read.
        notes.has_no_sound = false;
        let Some(edits) = find(&track, b"edts") else {
            break;
        };
        let edits = inside(file, edits.at, edits.at + edits.size)?;
        if let Some(list) = find(&edits, b"elst") {
            let bytes = contents(file, list, 1 << 16)?;
            // A length and a start, both longer in the newer sort, then a speed.
            let wide = if bytes.first() == Some(&1) { 8 } else { 4 };
            for each in bytes.get(8..).unwrap_or(&[]).chunks_exact(2 * wide + 4) {
                let (length, start) = (big(&each[..wide]), &each[wide..2 * wide]);
                // A start of -1 is only a wait before the sound.
                if start.iter().any(|&b| b != 0xff) {
                    notes.edits.push(Edit {
                        start: big(start),
                        length: (scale > 0 && length > 0).then_some((length, scale)),
                    });
                }
            }
        }
        break;
    }
    Ok(notes)
}

/// Whether this is a film's track of pictures. A cover isn't in a track. One that makes no sense isn't one: it's the sound that
/// has to be right.
fn has_pictures(file: &mut File, part: &Part) -> bool {
    let mut look = || -> io::Result<bool> {
        let track = inside(file, part.at, part.at + part.size)?;
        let Some(media) = find(&track, b"mdia") else {
            return Ok(false);
        };
        let media = inside(file, media.at, media.at + media.size)?;
        let Some(sort) = find(&media, b"hdlr") else {
            return Ok(false);
        };
        Ok(contents(file, sort, 12)?.get(8..12) == Some(b"vide"))
    };
    &part.name == b"trak" && look().unwrap_or(false)
}

/// What iTunes and macOS write about the run-up: numbers in hex, of which the second is how many frames to leave out at
/// the start, the third how many at the end, and the fourth how many are left.
fn comment(file: &mut File, movie: &[Part]) -> io::Result<Option<(u64, u64)>> {
    let Some(user) = find(movie, b"udta") else {
        return Ok(None);
    };
    let user = inside(file, user.at, user.at + user.size)?;
    let Some(about) = find(&user, b"meta") else {
        return Ok(None);
    };
    // Four bytes of its own come before the boxes in it.
    let about = inside(file, about.at + 4, about.at + about.size)?;
    let Some(list) = find(&about, b"ilst") else {
        return Ok(None);
    };
    for item in inside(file, list.at, list.at + list.size)? {
        if &item.name != b"----" {
            continue;
        }
        let item = inside(file, item.at, item.at + item.size)?;
        let (Some(name), Some(data)) = (find(&item, b"name"), find(&item, b"data")) else {
            continue;
        };
        // Both start with bytes that say what sort of text it is.
        if contents(file, name, 64)?.get(4..) != Some(b"iTunSMPB") {
            continue;
        }
        let bytes = contents(file, data, 512)?;
        let text = String::from_utf8_lossy(bytes.get(8..).unwrap_or(&[]));
        let mut numbers = text.split_whitespace().skip(1);
        let mut next = || {
            numbers
                .next()
                .and_then(|hex| u64::from_str_radix(hex, 16).ok())
        };
        let (start, _end, length) = (next(), next(), next());
        return Ok(start.zip(length));
    }
    Ok(None)
}

/// Tags at the very end: 128 bytes that start with TAG, and before those perhaps one that ends with its own length.
pub fn ends_with_tags(file: &mut File, end: u64) -> io::Result<Notes> {
    let mut tags = 0;
    let mut last = |before: u64, size: u64| -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        if let Some(at) = end.checked_sub(before + size) {
            file.seek(SeekFrom::Start(at))?;
            file.take(size).read_to_end(&mut bytes)?;
        }
        Ok(bytes)
    };
    if last(0, 128)?.starts_with(b"TAG") {
        tags = 128;
    }
    let foot = last(tags, 32)?;
    if foot.starts_with(b"APETAGEX") {
        // Its length leaves out a head of 32 bytes, which a flag says is there.
        let head = if foot[23] & 0x80 != 0 { 32 } else { 0 };
        tags += little(&foot[12..16]) + head;
    }
    Ok(Notes {
        tags: tags.min(end),
        ..Notes::default()
    })
}
