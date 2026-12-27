//! Files whose sound is known, because it's worked out from its place alone. Those in `files/` were made by `make.py`,
//! and three by the Mac: `afconvert -f m4af` on macOS 27.3, with `-d aac`, `aach` and `aacp`, from the same sound.
//! To try one of your own, and see how long it takes: `cargo run --release -p sound-files --example look -- <file>`
use sound_files::{Kind, SoundFile, Unreadable, UpTo};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

type Sound = Box<[[f32; 2]]>;

/// How many frames the files in `files/` have.
const FRAMES: usize = 5_000;

/// The same as in `files/make.py`.
fn level(i: usize, channel: usize) -> i32 {
    let turn = ((300 + 200 * channel) * i + i * i / (4 << channel)) % 65_536;
    turn.min(65_536 - turn) as i32 - 16_384
}

fn wanted(i: usize, channel: usize) -> f32 {
    level(i, channel) as f32 / 32_768.0
}

fn made(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/files")
        .join(name)
}

/// A file that's gone again after the test.
struct Scratch(PathBuf);

impl Scratch {
    fn new(bytes: &[u8]) -> Scratch {
        Scratch::named("x", bytes)
    }

    fn named(name: &str, bytes: &[u8]) -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("sound-files-{}-{next}.{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        Scratch(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn all(path: &Path) -> Result<Sound, Unreadable> {
    let file = SoundFile::open(path)?;
    let frames = file.frames;
    let sound = file.read(|_| ControlFlow::Continue(()))?;
    assert_eq!(
        sound.len() as u64,
        frames,
        "read gives as many as open said"
    );
    Ok(sound)
}

fn read(bytes: &[u8]) -> Result<Sound, Unreadable> {
    all(&Scratch::new(bytes).0)
}

fn said(bytes: &[u8]) -> String {
    match read(bytes) {
        Ok(sound) => format!("{} frames", sound.len()),
        Err(why) => why.to_string(),
    }
}

#[derive(Clone, Copy)]
struct Form {
    /// 1 is whole numbers, 3 is floats.
    tag: u16,
    bits: u16,
    channels: u16,
}

const PLAIN: Form = Form {
    tag: 1,
    bits: 16,
    channels: 2,
};

fn part(name: &[u8; 4], inside: &[u8]) -> Vec<u8> {
    let mut bytes = name.to_vec();
    bytes.extend((inside.len() as u32).to_le_bytes());
    bytes.extend(inside);
    bytes.resize(bytes.len().next_multiple_of(2), 0);
    bytes
}

fn part_big(name: &[u8; 4], inside: &[u8]) -> Vec<u8> {
    let mut bytes = part(name, inside);
    bytes[4..8].copy_from_slice(&(inside.len() as u32).to_be_bytes());
    bytes
}

fn wav(form: Form, sound: &[u8], after: &[u8]) -> Vec<u8> {
    let frame = form.channels * form.bits / 8;
    let mut about = Vec::new();
    about.extend(form.tag.to_le_bytes());
    about.extend(form.channels.to_le_bytes());
    about.extend(44_100u32.to_le_bytes());
    about.extend((44_100 * u32::from(frame)).to_le_bytes());
    about.extend(frame.to_le_bytes());
    about.extend(form.bits.to_le_bytes());
    let inside = [
        b"WAVE".to_vec(),
        part(b"fmt ", &about),
        part(b"data", sound),
        after.to_vec(),
    ];
    part(b"RIFF", &inside.concat())
}

/// Where a file from `wav` keeps the length of its sound.
const LENGTH: std::ops::Range<usize> = 40..44;

/// 16-bit sound, for a WAV.
fn plain(frames: usize, channels: usize) -> Vec<u8> {
    let each = (0..frames).flat_map(|i| (0..channels).map(move |c| level(i, c) as i16));
    each.flat_map(i16::to_le_bytes).collect()
}

/// An AIFF at 44,100, whose rate is a float of 80 bits.
fn aiff(bits: u16, channels: u16, sound: &[u8], frames: u32, after: &[u8]) -> Vec<u8> {
    let mut about = channels.to_be_bytes().to_vec();
    about.extend(frames.to_be_bytes());
    about.extend(bits.to_be_bytes());
    about.extend([0x40, 0x0e, 0xac, 0x44, 0, 0, 0, 0, 0, 0]);
    let sound = [&[0; 8], sound].concat();
    let inside = [
        b"AIFF".to_vec(),
        part_big(b"COMM", &about),
        part_big(b"SSND", &sound),
        after.to_vec(),
    ];
    part_big(b"FORM", &inside.concat())
}

#[track_caller]
fn assert_exact(sound: &[[f32; 2]], wanted: impl Fn(usize) -> [f32; 2]) {
    for (i, frame) in sound.iter().enumerate() {
        assert_eq!(*frame, wanted(i), "frame {i}");
    }
}

fn stereo(i: usize) -> [f32; 2] {
    [wanted(i, 0), wanted(i, 1)]
}

/// How far a sound is from what it was made from, as a part of its size, when it's moved by some frames.
fn distance(sound: &[[f32; 2]], right: usize, moved: isize) -> f64 {
    let (mut apart, mut size) = (0.0, 0.0);
    for i in 200..FRAMES - 200 {
        let there = sound[(i as isize + moved) as usize];
        for (side, channel) in [(0, 0), (1, right)] {
            let wanted = f64::from(wanted(i, channel));
            apart += (f64::from(there[side]) - wanted).powi(2);
            size += wanted * wanted;
        }
    }
    (apart / size).sqrt()
}

#[test]
fn wavs_match_exactly() {
    let sound = read(&wav(PLAIN, &plain(3_000, 2), &[])).unwrap();
    assert_eq!(sound.len(), 3_000);
    assert_exact(&sound, stereo);

    let small: Vec<u8> = (0..=255).collect();
    let sound = read(&wav(
        Form {
            bits: 8,
            channels: 1,
            ..PLAIN
        },
        &small,
        &[],
    ))
    .unwrap();
    assert_exact(&sound, |i| [(i as f32 - 128.0) / 128.0; 2]);

    let deep = |i: usize| (level(i, 0) * 512 + i as i32 % 501).clamp(-8_388_608, 8_388_607);
    let bytes: Vec<u8> = (0..3_000)
        .flat_map(|i| deep(i).to_le_bytes()[..3].to_vec())
        .collect();
    let sound = read(&wav(
        Form {
            bits: 24,
            channels: 1,
            ..PLAIN
        },
        &bytes,
        &[],
    ))
    .unwrap();
    assert_exact(&sound, |i| [deep(i) as f32 / 8_388_608.0; 2]);
}

#[test]
fn floats_keep_what_is_too_loud_and_lose_what_is_not_a_number() {
    let values = [0.1, -3.5, f32::NAN, f32::INFINITY, 1.0e-20, 1.25];
    let bytes: Vec<u8> = values.into_iter().flat_map(f32::to_le_bytes).collect();
    let form = Form {
        tag: 3,
        bits: 32,
        channels: 1,
    };
    let sound = read(&wav(form, &bytes, &[])).unwrap();
    assert_eq!(*sound, [0.1, -3.5, 0.0, 0.0, 1.0e-20, 1.25].map(|v| [v; 2]));
}

#[test]
fn aiffs_match_exactly() {
    let bytes: Vec<u8> = (0..3_000)
        .flat_map(|i| [level(i, 0), level(i, 1)])
        .flat_map(|v| (v as i16).to_be_bytes())
        .collect();
    let sound = read(&aiff(16, 2, &bytes, 3_000, &[])).unwrap();
    assert_eq!(sound.len(), 3_000);
    assert_exact(&sound, stereo);

    let deep = |i: usize| level(i, 0) * 256 + i as i32 % 251;
    let bytes: Vec<u8> = (0..3_000)
        .flat_map(|i| deep(i).to_be_bytes()[1..].to_vec())
        .collect();
    let sound = read(&aiff(24, 1, &bytes, 3_000, &[])).unwrap();
    assert_exact(&sound, |i| [deep(i) as f32 / 8_388_608.0; 2]);
}

#[test]
fn flacs_and_lossless_m4as_match_exactly() {
    for (name, kind) in [("stereo-16.flac", Kind::Flac), ("lossless.m4a", Kind::M4a)] {
        let file = SoundFile::open(&made(name)).unwrap();
        assert_eq!(
            (file.kind, file.rate, file.frames, file.channels),
            (kind, 44_100, FRAMES as u64, 2),
            "{name}"
        );
        assert_exact(&all(&made(name)).unwrap(), stereo);
    }
    let sound = all(&made("mono-24.flac")).unwrap();
    assert_eq!(sound.len(), FRAMES);
    assert_exact(&sound, |i| {
        [(level(i, 0) * 256 + i as i32 % 251) as f32 / 8_388_608.0; 2]
    });
}

/// The encoder's silence is taken off both ends, so a loop stays a loop.
#[test]
fn mp3s_and_m4as_start_and_end_in_the_right_place() {
    for (name, right) in [
        ("stereo.mp3", 1),
        ("mono.mp3", 0),
        ("aac.m4a", 1),
        ("apple-aac.m4a", 1),
    ] {
        let sound = all(&made(name)).unwrap();
        assert_eq!(sound.len(), FRAMES, "{name}");
        let best = (-100..=100)
            .min_by(|a, b| distance(&sound, right, *a).total_cmp(&distance(&sound, right, *b)));
        let here = distance(&sound, right, 0);
        println!("{name}: {:.1} % from what it was made from", 100.0 * here);
        assert_eq!(best, Some(0), "{name}");
        assert!(here < 0.15, "{name}: {here}");
    }
}

/// An M4A box, with other boxes or anything else inside.
fn boxed(name: &[u8; 4], inside: &[u8]) -> Vec<u8> {
    [&(inside.len() as u32 + 8).to_be_bytes()[..], name, inside].concat()
}

/// `aac.m4a` as macOS would have written it: no list of what to play, and a comment instead.
fn as_apple_writes(comment: &str) -> Vec<u8> {
    with_comment(comment, false)
}

fn with_comment(comment: &str, keep_list: bool) -> Vec<u8> {
    let mut bytes = std::fs::read(made("aac.m4a")).unwrap();
    let find =
        |bytes: &[u8], name: &[u8]| bytes.windows(4).position(|four| four == name).unwrap() - 4;
    let size = |bytes: &[u8], at: usize| {
        u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    };
    if !keep_list {
        let list = find(&bytes, b"edts");
        bytes[list + 4..list + 8].copy_from_slice(b"free");
    }
    // What's about the whole file comes last, so only the box round it has to grow.
    let (movie, user) = (find(&bytes, b"moov"), find(&bytes, b"udta"));
    assert_eq!(
        (user + size(&bytes, user), movie + size(&bytes, movie)),
        (bytes.len(), bytes.len())
    );
    bytes.truncate(user);
    let item = [
        boxed(b"mean", b"\0\0\0\0com.apple.iTunes"),
        boxed(b"name", b"\0\0\0\0iTunSMPB"),
        boxed(
            b"data",
            &[b"\0\0\0\x01\0\0\0\0", comment.as_bytes()].concat(),
        ),
    ];
    let list = boxed(b"ilst", &boxed(b"----", &item.concat()));
    let kind = boxed(b"hdlr", b"\0\0\0\0\0\0\0\0mdirappl\0\0\0\0\0\0\0\0\0");
    bytes.extend(boxed(
        b"udta",
        &boxed(b"meta", &[&[0; 4][..], &kind, &list].concat()),
    ));
    let whole = (bytes.len() - movie) as u32;
    bytes[movie..movie + 4].copy_from_slice(&whole.to_be_bytes());
    bytes
}

#[test]
fn an_m4a_from_apple_starts_and_ends_where_its_comment_says() {
    let wanted = all(&made("aac.m4a")).unwrap();
    let zeros = " 00000000".repeat(8);
    // 1,024 frames before the sound, 5,000 of it.
    let right = format!(" 00000000 00000400 00000078 0000000000001388{zeros}");
    assert_eq!(read(&as_apple_writes(&right)).unwrap(), wanted);

    // A list of what to play wins over it.
    assert_eq!(read(&with_comment(" 0 10 10 20", true)).unwrap(), wanted);

    // One that's broken, or about some other sound, is passed over: all of it is there, with the run-up.
    for wrong in [
        "",
        "frogs",
        " 0 400",
        " 0 zz 78 1388",
        " 0 400 78 0",
        &zeros,
        " 0 400 78 1389",
        " 0 1 1 ffffffffffffffff",
    ] {
        let sound = read(&as_apple_writes(wrong)).unwrap_or_else(|why| panic!("{wrong:?}: {why}"));
        assert_eq!(sound.len(), 1_024 + FRAMES, "{wrong:?}");
        assert_eq!(sound[1_024..], wanted[..]);
    }
}

/// It keeps its top half in a way that isn't read here, and would open at half its rate, sounding dull.
#[test]
fn he_aac_is_refused_however_it_is_marked() {
    let wanted = "This is an M4A, but of a sort dawai can't read (HE-AAC).";
    for name in ["apple-he-aac.m4a", "apple-he-aac-2.m4a"] {
        let bytes = std::fs::read(made(name)).unwrap();
        assert_eq!(said(&bytes), wanted, "{name}");
        // The decoder's settings: plain AAC and its rate, then a mark. Without the mark, only the sound itself tells.
        let settings = bytes
            .windows(4)
            .position(|four| four[0] == 0x13 && four[2..] == [0x56, 0xe5])
            .unwrap();
        let mut unmarked = bytes.clone();
        unmarked[settings + 2..settings + 5].fill(0);
        assert_eq!(said(&unmarked), wanted, "{name}, unmarked");
    }
    // The other way to mark it comes first in the settings.
    let mut bytes = std::fs::read(made("apple-he-aac.m4a")).unwrap();
    let settings = bytes
        .windows(5)
        .position(|five| five == [0x13, 0x90, 0x56, 0xe5, 0xa0])
        .unwrap();
    bytes[settings..settings + 5].copy_from_slice(&[0x2b, 0x92, 0x08, 0, 0]);
    let said = said(&bytes);
    assert!(
        said.starts_with("This is an M4A, but of a sort dawai can't read"),
        "{said}"
    );
}

/// Without a header the length is counted, not guessed from the first packets. It has the encoder's silence in it.
#[test]
fn an_mp3_that_does_not_say_its_length_is_counted() {
    let bytes = std::fs::read(made("no-length.mp3")).unwrap();
    let whole = all(&made("no-length.mp3")).unwrap();
    // 5,000 frames, and the encoder's 1,105 before them, take this many packets of 1,152.
    assert_eq!(whole.len(), 6 * 1_152);
    let best =
        (900..1_300).min_by(|a, b| distance(&whole, 1, *a).total_cmp(&distance(&whole, 1, *b)));
    assert_eq!(best, Some(1_105));

    // Tags around it change nothing: a cover before, a title in 16-bit letters and one of the old sort after.
    let tag = |inside: &[u8]| {
        [
            b"ID3\x03\0\0\0\0",
            &[(inside.len() >> 7) as u8, inside.len() as u8 & 127][..],
            inside,
        ]
        .concat()
    };
    let cover = tag(&[0xff; 700]);
    let title = tag(b"TIT2\0\0\0\x0b\0\0\x01\xff\xfeA\0B\0C\0D\0");
    let old = [&b"TAG"[..], &[b' '; 125]].concat();
    assert_eq!(
        read(&[&cover[..], &[0; 50], &bytes, &title, &old].concat()).unwrap(),
        whole
    );
}

/// Some programs write a length and nothing about the encoder, and it can be out by a packet.
#[test]
fn an_mp3_whose_length_comes_without_a_delay_is_counted() {
    let bytes = std::fs::read(made("no-length.mp3")).unwrap();
    let mut header = [&[0xff, 0xfb, 0x50, 0x44][..], &[0; 204]].concat();
    header[36..48].copy_from_slice(b"Xing\0\0\0\x01\0\0\0\x07");
    assert_eq!(
        read(&[header, bytes.clone()].concat()).unwrap(),
        read(&bytes).unwrap()
    );
}

/// A guess from the first packets would be far too short here: they're much bigger than the silent ones that follow.
#[test]
fn an_mp3_that_gets_quieter_is_not_cut_off() {
    let bytes = std::fs::read(made("no-length.mp3")).unwrap().repeat(4);
    let silent = [&[0xff, 0xfb, 0x10, 0x44][..], &[0; 100]].concat();
    let sound = read(&[bytes, silent.repeat(200)].concat()).unwrap();
    assert_eq!(sound.len(), (4 * 6 + 200) * 1_152);
}

#[test]
fn one_channel_goes_to_both_sides_and_of_many_the_first_two_are_used() {
    let sound = read(&wav(
        Form {
            channels: 1,
            ..PLAIN
        },
        &plain(500, 1),
        &[],
    ))
    .unwrap();
    assert_exact(&sound, |i| [wanted(i, 0); 2]);

    let four = Scratch::new(&wav(
        Form {
            channels: 4,
            ..PLAIN
        },
        &plain(500, 4),
        &[],
    ));
    assert_eq!(SoundFile::open(&four.0).unwrap().channels, 4);
    assert_exact(&all(&four.0).unwrap(), stereo);

    assert_eq!(SoundFile::open(&made("six-16.flac")).unwrap().channels, 6);
    assert_exact(&all(&made("six-16.flac")).unwrap(), stereo);
}

fn sampler(loops: &[[u32; 3]]) -> Vec<u8> {
    let mut inside = [0u32; 9];
    inside[7] = loops.len() as u32;
    let mut all = inside.to_vec();
    all.extend(
        loops
            .iter()
            .flat_map(|&[how, from, to]| [0, how, from, to, 0, 0]),
    );
    part(
        b"smpl",
        &all.into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
    )
}

fn marks(how: u16) -> Vec<u8> {
    let mut marks = 3u16.to_be_bytes().to_vec();
    for (id, place, name) in [(1u16, 5u32, "a"), (2, 100, "from"), (3, 400, "to!")] {
        marks.extend(id.to_be_bytes());
        marks.extend(place.to_be_bytes());
        marks.push(name.len() as u8);
        marks.extend(name.bytes());
        marks.resize(marks.len().next_multiple_of(2), 0);
    }
    let numbers = [how, 2, 3, 0, 0, 0];
    let instrument: Vec<u8> = [0; 8]
        .into_iter()
        .chain(numbers.into_iter().flat_map(u16::to_be_bytes))
        .collect();
    [part_big(b"MARK", &marks), part_big(b"INST", &instrument)].concat()
}

#[test]
fn loops_come_from_wavs_and_aiffs() {
    let of = |bytes: &[u8]| SoundFile::open(&Scratch::new(bytes).0).unwrap().loops;
    let with = |loops: &[[u32; 3]]| of(&wav(PLAIN, &plain(500, 2), &sampler(loops)));
    // A WAV names the last frame that's played, so the one after it is the end.
    assert_eq!(with(&[[0, 100, 399]]), Some((100, 400)));
    assert_eq!(
        with(&[[1, 0, 50], [0, 100, 399]]),
        Some((100, 400)),
        "one that goes back and forth is passed over"
    );
    assert_eq!(
        with(&[[0, 100, 500]]),
        Some((100, 500)),
        "some programs write one too many"
    );
    for wrong in [&[][..], &[[0, 400, 100]], &[[0, 600, 700]]] {
        assert_eq!(with(wrong), None);
    }
    let sound = vec![0; 1_000];
    assert_eq!(of(&aiff(16, 1, &sound, 500, &marks(1))), Some((100, 400)));
    assert_eq!(of(&aiff(16, 1, &sound, 500, &marks(0))), None);
    assert_eq!(of(&aiff(16, 1, &sound, 500, &[])), None);
}

#[test]
fn the_note_comes_from_wavs_and_aiffs() {
    let of = |bytes: &[u8]| SoundFile::open(&Scratch::new(bytes).0).unwrap().note;
    let with = |note: u32, above: u32| {
        let mut about = [0u32; 9];
        (about[3], about[4]) = (note, above);
        let about: Vec<u8> = about.into_iter().flat_map(u32::to_le_bytes).collect();
        of(&wav(PLAIN, &plain(500, 2), &part(b"smpl", &about)))
    };
    assert_eq!(with(57, 0), Some(57.0));
    assert_eq!(with(57, 0x8000_0000), Some(57.5));
    for not_said in [0, 128, u32::MAX] {
        assert_eq!(with(not_said, 0), None);
    }
    // One that ends before its note is only without it.
    let short = part(b"smpl", &[0; 14]);
    assert_eq!(of(&wav(PLAIN, &plain(500, 2), &short)), None);
    assert_eq!(of(&wav(PLAIN, &plain(500, 2), &[])), None);

    // An AIFF says it whether or not there's a loop. This one is a third of a semitone off, and that's left out.
    let instrument = |note: u8| {
        let mut about = [0; 20];
        (about[0], about[1]) = (note, 33);
        of(&aiff(16, 1, &[0; 1_000], 500, &part_big(b"INST", &about)))
    };
    assert_eq!(instrument(57), Some(57.0));
    assert_eq!(instrument(0), None);
}

#[test]
fn a_film_is_one_and_a_cover_isnt() {
    let of = |bytes: &[u8]| SoundFile::open(&Scratch::new(bytes).0).unwrap();
    let mut bytes = std::fs::read(made("aac.m4a")).unwrap();
    let sound = of(&bytes);
    assert!(!sound.is_film);
    assert_eq!(sound.bytes, bytes.len() as u64);
    // What's about the whole file comes last, so another track goes behind it: the same as the first, but of pictures.
    let place = |name: &[u8]| bytes.windows(4).position(|four| four == name).unwrap();
    let (movie, track, kind) = (place(b"moov") - 4, place(b"trak") - 4, place(b"soun"));
    let long = u32::from_be_bytes(bytes[track..track + 4].try_into().unwrap()) as usize;
    let mut pictures = bytes[track..track + long].to_vec();
    pictures[kind - track..][..4].copy_from_slice(b"vide");
    bytes.extend(pictures);
    let whole = (bytes.len() - movie) as u32;
    bytes[movie..movie + 4].copy_from_slice(&whole.to_be_bytes());
    assert!(of(&bytes).is_film);
}

/// Every kind, because each begins to read in another place.
#[test]
fn an_open_file_is_read_without_going_back_to_its_path() {
    let wav = wav(PLAIN, &plain(3_000, 2), &[]);
    let packed = [
        "mono-24.flac",
        "stereo.mp3",
        "no-length.mp3",
        "apple-aac.m4a",
        "lossless.m4a",
    ];
    let packed = packed.map(|name| std::fs::read(made(name)).unwrap());
    for bytes in packed.iter().chain([&wav]) {
        let right = read(bytes).unwrap();
        let scratch = Scratch::new(bytes);
        let mut file = std::fs::File::open(&scratch.0).unwrap();
        std::fs::remove_file(&scratch.0).unwrap();
        // Wherever someone else left it.
        std::io::copy(&mut file, &mut std::io::sink()).unwrap();
        let found = SoundFile::of(file, |_| ControlFlow::Continue(())).unwrap();
        let sound = found.read(|_| ControlFlow::Continue(())).unwrap();
        assert!(sound[..] == right[..], "{} bytes", bytes.len());
    }
}

/// Recorders and streams write 0 or the most there can be for a length they don't know.
#[test]
fn a_wav_with_no_length_goes_to_the_end_of_the_file() {
    for length in [0, u32::MAX, u32::MAX - 36, 0x7fff_ffff, 0x7fff_f000] {
        for whole in [0, 36, u32::MAX] {
            let mut bytes = wav(PLAIN, &plain(3_000, 2), &[]);
            bytes[LENGTH].copy_from_slice(&length.to_le_bytes());
            bytes[4..8].copy_from_slice(&whole.to_le_bytes());
            bytes.push(7); // part of a frame
            let sound = read(&bytes).unwrap_or_else(|why| panic!("{length:#x}, {whole:#x}: {why}"));
            assert_eq!(sound.len(), 3_000);
            assert_exact(&sound, stereo);
        }
    }
}

#[test]
fn what_follows_the_sound_is_left_alone() {
    let words = part(b"LIST", b"INFOISFT\x06\0\0\0dawai\0");
    for after in [&words[..], b"some junk", &[0xff; 999]] {
        let mut bytes = wav(PLAIN, &plain(3_000, 2), &[]);
        bytes.extend(after);
        assert_exact(&read(&bytes).unwrap(), stereo);
    }
    // The length of the whole can also be wrong when the sound's own is right.
    let mut bytes = wav(PLAIN, &plain(3_000, 2), &words);
    bytes[4..8].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(read(&bytes).unwrap().len(), 3_000);
    // Tags of the two sorts that go at the end, the second with a picture that looks like sound.
    let old = [&b"TAG"[..], &[b' '; 125]].concat();
    let picture = [0xff, 0xfb, 0x90, 0].repeat(300);
    let ends = |flags: u8| {
        [
            &b"APETAGEX\xd0\x07\0\0"[..],
            &1_232u32.to_le_bytes(),
            &[1, 0, 0, 0, 0, 0, 0, flags],
            &[0; 8],
        ]
        .concat()
    };
    let newer = [ends(0xa0), picture, ends(0x80)].concat();
    for name in ["stereo-16.flac", "stereo.mp3", "no-length.mp3"] {
        let bytes = std::fs::read(made(name)).unwrap();
        for after in [&old, &newer, &[&newer[..], &old].concat()] {
            let same = read(&[&bytes[..], after].concat()).unwrap() == all(&made(name)).unwrap();
            assert!(same, "{name}");
        }
    }
    for name in ["stereo.mp3", "lossless.m4a"] {
        let bytes = std::fs::read(made(name)).unwrap();
        let same = read(&[&bytes[..], b"\0\0\0\x0cjunk1234"].concat()).unwrap()
            == all(&made(name)).unwrap();
        assert!(same, "{name}");
    }
}

#[test]
fn a_name_means_nothing() {
    let wrong = Scratch::named("mp3", &wav(PLAIN, &plain(100, 2), &[]));
    assert_eq!(SoundFile::open(&wrong.0).unwrap().kind, Kind::Wav);
    let not = Scratch::named("wav", b"Dear diary, today I made a song about frogs.");
    let why = SoundFile::open(&not.0).err().unwrap().to_string();
    assert_eq!(
        why,
        "This isn't a sound file dawai can read. It reads WAV, AIFF, FLAC, MP3 and M4A."
    );
}

/// It begins like an M4A and has no track, as those from an iPhone.
fn photo() -> Vec<u8> {
    let part = |name: &[u8], has: &[u8]| {
        let size = (8 + has.len() as u32).to_be_bytes();
        [&size[..], name, has].concat()
    };
    [
        part(b"ftyp", b"heic\0\0\0\0mif1heic"),
        part(b"meta", &part(b"hdlr", b"\0\0\0\0\0\0\0\0pict")),
        part(b"mdat", &[0x5a; 4_000]),
    ]
    .concat()
}

/// It has a track, but only of pictures.
#[test]
fn a_film_without_sound_isnt_a_sound_file() {
    let mut bytes = std::fs::read(made("aac.m4a")).unwrap();
    let kind = bytes.windows(4).position(|four| four == b"soun").unwrap();
    bytes[kind..kind + 4].copy_from_slice(b"vide");
    assert!(said(&bytes).starts_with("This isn't a sound file"));
}

/// Nothing says how long this one is, so all of it is gone through first.
#[test]
fn counting_how_long_it_is_can_be_stopped() {
    let open = || std::fs::File::open(made("no-length.mp3")).unwrap();
    let mut asked = 0;
    let whole = SoundFile::of(open(), |_| {
        asked += 1;
        ControlFlow::Continue(())
    });
    assert!(whole.is_ok());
    assert!(asked > 2, "it was asked {asked} times");
    let mut told = vec![];
    let stopped = SoundFile::of(open(), |frames| {
        told.push(frames);
        match told.len() {
            2 => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        }
    });
    assert!(matches!(stopped, Err(Unreadable::Stopped)));
    assert_eq!(told.len(), 2);
    assert!(told[1] > told[0]);
}

/// The first so many frames, or seconds at 44,100, and how far it was told it is.
fn first(bytes: &[u8], up_to: UpTo) -> (SoundFile, u64, std::fs::File) {
    let scratch = Scratch::new(bytes);
    let file = std::fs::File::open(&scratch.0).unwrap();
    // The two share their place in it.
    let same = file.try_clone().unwrap();
    let mut furthest = 0;
    let looked = SoundFile::first(file, up_to, |frames| {
        furthest = furthest.max(frames);
        ControlFlow::Continue(())
    });
    (looked.unwrap(), furthest, same)
}

#[test]
fn the_beginning_is_as_in_the_whole_file() {
    let wav = wav(PLAIN, &plain(FRAMES, 2), &sampler(&[[0, 100, 1_999]]));
    let mut files = vec![("a WAV", wav)];
    for name in [
        "stereo-16.flac",
        "lossless.m4a",
        "aac.m4a",
        "apple-aac.m4a",
        "stereo.mp3",
        "no-length.mp3",
    ] {
        files.push((name, std::fs::read(made(name)).unwrap()));
    }
    for (name, bytes) in files {
        let whole = read(&bytes).unwrap();
        for frames in [1_500, 2_000, 1 << 40] {
            let up_to = UpTo { seconds: 1, frames };
            let (file, ..) = first(&bytes, up_to);
            let goes_on = frames < whole.len() as u64;
            let loops = file.loops;
            assert_eq!(file.goes_on, goes_on, "{name}");
            // One that ends later isn't there.
            let is_there = name == "a WAV" && frames >= 2_000;
            assert_eq!(loops, is_there.then_some((100, 2_000)), "{name}");
            let sound = file.read(|_| ControlFlow::Continue(())).unwrap();
            let right = &whole[..whole.len().min(frames as usize)];
            assert!(*sound == *right, "{name}, {frames} frames");
        }
    }
}

/// Nothing past its first seconds is read, also if it doesn't say how long it is.
#[test]
fn a_long_file_costs_only_its_beginning() {
    use std::io::Seek;
    let up_to = UpTo {
        seconds: 2,
        frames: u64::MAX,
    };
    let long = std::fs::read(made("no-length.mp3")).unwrap().repeat(400); // a minute
    let wav = wav(PLAIN, &plain(60 * 44_100, 2), &[]);
    for bytes in [long, wav] {
        let (file, counted, mut same) = first(&bytes, up_to);
        assert_eq!((file.frames, file.goes_on), (88_200, true));
        assert!(counted < 100_000, "it was counted up to {counted}");
        let sound = file.read(|_| ControlFlow::Continue(())).unwrap();
        assert_eq!(sound.len(), 88_200);
        let read = same.stream_position().unwrap();
        assert!(read < bytes.len() as u64 / 10, "{read} of {}", bytes.len());
    }
}

#[test]
fn what_cannot_be_read_says_why() {
    let cut = &wav(PLAIN, &plain(44_100, 2), &[])[..100_000];
    let mut huge = wav(PLAIN, &plain(10, 2), &[]);
    huge[LENGTH].copy_from_slice(&0x7000_0000u32.to_le_bytes());
    let mut odd = wav(PLAIN, &plain(10, 2), &[]);
    odd[20..22].copy_from_slice(&0x55u16.to_le_bytes());
    let mut flac = std::fs::read(made("stereo-16.flac")).unwrap();
    let middle = flac.len() / 2;
    flac[middle] ^= 16;
    // The first two bytes of this look like an MP3's.
    let text = format!(
        "\u{feff}{}",
        "Frogs and other friends of mine. ".repeat(3_000)
    );
    let long: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let letters: Vec<u8> = "\u{feff}Frogs"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    for (bytes, wanted) in [
        (&b""[..], "There's no sound in this file."),
        (&wav(PLAIN, &[], &[]), "There's no sound in this file."),
        (
            &wav(PLAIN, &[], &part(b"LIST", b"INFO")),
            "There's no sound in this file.",
        ),
        (
            cut,
            "This file is cut short or damaged: only the first 0.6 s can be read.",
        ),
        (
            &huge,
            "This file is cut short or damaged: only the first 0.0 s can be read.",
        ),
        (&odd, "This is a WAV, but of a sort dawai can't read"),
        (&flac, "This file is damaged"),
        (&letters, "This isn't a sound file"),
        (&long, "This isn't a sound file"),
        (&photo(), "This isn't a sound file"),
        (b"RIFF", "This isn't a sound file"),
        (b"\xff\xfb\x90\x00", "This isn't a sound file"),
    ] {
        let said = said(bytes);
        assert!(said.starts_with(wanted), "{said:?} should be {wanted:?}");
    }
    let gone = SoundFile::open(Path::new("/no/such/file.wav"))
        .err()
        .unwrap();
    assert_eq!(gone.to_string(), "The file isn't there.");
    assert!(matches!(
        SoundFile::open(&std::env::temp_dir()),
        Err(Unreadable::NotSound)
    ));

    for name in ["stereo-16.flac", "stereo.mp3", "aac.m4a", "lossless.m4a"] {
        let bytes = std::fs::read(made(name)).unwrap();
        let said = said(&bytes[..bytes.len() * 2 / 3]);
        assert!(said.starts_with("This file is cut short"), "{name}: {said}");
    }
}

/// 68 billion frames would take 550 GB. It's only believed as far as the file could hold it.
#[test]
fn a_huge_length_in_a_small_file_takes_no_memory() {
    let mut bytes = std::fs::read(made("stereo-16.flac")).unwrap();
    // The last 36 bits before the sum of the whole sound.
    bytes[21] |= 0x0f;
    bytes[22..26].fill(0xff);
    let file = Scratch::new(&bytes);
    assert_eq!(SoundFile::open(&file.0).unwrap().frames, (1 << 36) - 1);
    assert!(matches!(all(&file.0), Err(Unreadable::CutShort(Some(_)))));
}

#[test]
fn reading_says_how_far_it_is_and_can_be_stopped() {
    let file = Scratch::new(&wav(PLAIN, &plain(44_100, 2), &[]));
    let mut heard = Vec::new();
    let sound = SoundFile::open(&file.0).unwrap().read(|done| {
        heard.push(done);
        ControlFlow::Continue(())
    });
    assert!(sound.is_ok() && heard.is_sorted() && heard.len() > 20);
    assert_eq!((heard[0], heard[heard.len() - 1]), (0, 44_100));

    let mut calls = 0;
    let stopped = SoundFile::open(&file.0).unwrap().read(|done| {
        calls += 1;
        if done > 10_000 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    assert!(matches!(stopped, Err(Unreadable::Stopped)) && calls < 15);
}

/// Files with a few bytes changed or the end gone. Any answer will do, but there has to be one, and what's read has to
/// be numbers. For more of them: `ROUNDS=20000 cargo test --release -p sound-files damage`.
#[test]
fn no_damage_crashes_it() {
    let mut files: Vec<(String, Vec<u8>)> = [
        "stereo-16.flac",
        "stereo.mp3",
        "no-length.mp3",
        "aac.m4a",
        "apple-aac.m4a",
        "apple-he-aac.m4a",
        "lossless.m4a",
    ]
    .map(|name| (name.into(), std::fs::read(made(name)).unwrap()))
    .into();
    files.push((
        "wav".into(),
        wav(PLAIN, &plain(400, 2), &sampler(&[[0, 1, 9]])),
    ));
    files.push(("aiff".into(), aiff(16, 1, &[1; 800], 400, &marks(1))));
    let mut state = 195u64;
    let mut random = |below: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % below
    };
    let rounds = std::env::var("ROUNDS").map_or(100, |rounds| rounds.parse().unwrap());
    for (name, good) in files {
        let (mut read_well, mut refused) = (0, 0);
        for round in 0..rounds {
            let mut bytes = good.clone();
            // Half the time near the start, where the lengths are. An M4A has them at its end.
            let near = if round % 2 == 0 {
                bytes.len()
            } else {
                bytes.len().min(120)
            };
            for _ in 0..1 + random(4) {
                let place = if name.ends_with("m4a") && round % 4 < 2 {
                    bytes.len() - 1 - random(800)
                } else {
                    random(near)
                };
                bytes[place] = [0, 0xff, 0x7f, random(256) as u8][random(4)];
            }
            if random(4) == 0 {
                bytes.truncate(random(bytes.len()));
            }
            match read(&bytes) {
                Ok(sound) => {
                    assert!(sound.iter().flatten().all(|value| value.is_finite()));
                    read_well += 1;
                }
                Err(_) => refused += 1,
            }
        }
        println!("{name}: {read_well} read, {refused} refused");
    }
}
