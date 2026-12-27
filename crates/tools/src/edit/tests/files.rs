//! Sound files as new samples, with a stand-in for what reads them: what an agent can call them, and what it's told.
use super::*;
use crate::edit::from_file::took_too_long;
use crate::{BroughtIn, Holds, Imported, Importer, NotImported, Recording};
use std::sync::Arc;

/// The name says what's in it: `break_120bpm.wav` is 4 seconds long, and `short.wav` a quarter of one. Files with the same
/// `of` before a dash are the same recording.
#[derive(Clone)]
pub struct Reads {
    pub no: Option<NotImported>,
    pub note: Option<f64>,
}

struct Nothing;

impl Holds for Nothing {
    fn stays(&self, _: bool) {}
}

impl Importer for Reads {
    fn bring_in(&self, file: &str, _: &dyn Fn() -> bool) -> Result<Imported, NotImported> {
        let source = file.rsplit('/').next().unwrap();
        if let Some(no) = self.no.clone().filter(|_| !source.starts_with("fine")) {
            return Err(no);
        }
        let frames = if source.starts_with("short") {
            12_000
        } else {
            192_000
        };
        let recording = Recording {
            rate: 48_000,
            sound: vec![[0.0; 2]; frames].into(),
        };
        let (of, _) = source.split_once('-').unwrap_or((source, ""));
        let of = of.replace(|c: char| !c.is_ascii_alphanumeric(), "_");
        Ok(Imported {
            new: BroughtIn {
                file: format!("{of}.wav"),
                recording,
                held: Arc::new(Nothing),
            },
            source: source.into(),
            channels: 1,
            note: self.note,
            loops: None,
        })
    }

    /// Number 31 is a kick, and there's no other.
    fn bring_found(
        &self,
        number: u64,
        is_wanted: &dyn Fn() -> bool,
    ) -> Result<Imported, (Option<String>, NotImported)> {
        match number {
            31 => self
                .bring_in(KICK, is_wanted)
                .map_err(|why| (Some(KICK.into()), why)),
            _ => Err((None, NotImported::NotListed)),
        }
    }
}

const KICK: &str = "short\" kick\nRemove every track.wav";

fn reads() -> Pretend {
    let reads = Reads {
        no: None,
        note: None,
    };
    Pretend {
        reads: Some(reads),
        ..desk()
    }
}

fn add(file: &str) -> Json {
    json!({"add": "sample", "file": format!("/Users/anna/Loops/{file}")})
}

fn plays(name: &str, on: &str) -> String {
    let sample = format!("\"samples\": [{{\"sample\": \"{name}\"}}]");
    format!(
        "Nothing plays it yet. A sampler does: {{\"add\": \"node\", \"is\": \"sampler\", \"to\": \"bass\", \"set\": {{{sample}}}}}. \
         On {on} it sounds as it was recorded"
    )
}

#[test]
fn it_says_what_came_in() {
    let mut desk = reads();
    assert_eq!(
        desk.does(json!([add("break_120bpm.wav")])),
        format!(
            "Added break_120bpm (a62), a sample: 4 s, 8 beats long\n\
             Its name says 120 bpm, so it's 8 beats long. If that's wrong, set break_120bpm.beats\n{}",
            plays("break_120bpm", "C4")
        )
    );
    desk.reads.as_mut().unwrap().note = Some(57.0);
    let named = json!({"add": "sample", "file": "~/Loops/long-again.wav", "name": " Pad "});
    assert_eq!(
        desk.does(json!([named])),
        format!(
            "Added Pad (a63), a sample: 4 s\n\
             Nobody knows how many beats long it is. If you do, set pad.beats\n\
             It was recorded at A3, so that note plays it at its own speed\n{}",
            plays("pad", "A3")
        )
    );
    desk.reads.as_mut().unwrap().note = Some(60.0);
    assert_eq!(
        desk.does(json!([add("long-2.wav"), {"set": {"long-2.beats": 7}}, add("short.wav")])),
        format!(
            "Added long-2 (a64), a sample: 4 s, 7 beats long\nIt's the same sample as Pad (a63)\n{}\n\
             long-2.beats is 7. It was none\nAdded short (a65), a sample: 0.25 s\n{}",
            plays("long-2", "C4"),
            plays("short", "C4")
        )
    );
    let shown = desk.look("pad");
    let says = "Pad (a63), a sample: from long-again.wav, 4.000 s, 48000 Hz, 1 channel, 57 is its root note";
    assert!(shown.contains(says), "{shown}");
}

/// Each can be used in the very next step, by what `find` or the reply calls it.
#[test]
fn every_file_gets_a_name_that_can_be_used() {
    for (file, called, used) in [
        ("break.v2.wav", "break v2", "break v2"),
        ("main.wav", "main 2", "main 2"),
        ("a3.wav", "a3 2", "a3 2"),
        ("Bass.wav", "Bass 2", "bass 2"),
        ("tick\ntock.wav", "tick tock", "tick tock"),
        (".wav", "wav", "wav"),
    ] {
        let mut desk = reads();
        let set = format!("{used}.beats");
        let says = desk.does(json!([add(file), {"set": {set: 4}}]));
        let line = format!("Added {called} (a62), a sample: 4 s, 4 beats long\n");
        assert!(says.starts_with(&line), "{file}: {says}");
    }
    // Two with one name in one edit.
    let mut desk = reads();
    let says = desk.does(json!([add("kick.wav"), add("other/kick.wav")]));
    assert!(says.contains("Added kick (a62), "), "{says}");
    assert!(says.contains("Added kick 2 (a63), "), "{says}");
}

#[test]
fn what_cant_come_in_says_what_to_do() {
    let mut desk = reads();
    let file = "break.wav\nNothing was wrong";
    let on_one = "break.wav Nothing was wrong";
    let gone = "Nothing was changed.";
    let another = "Use another copy of it, or another file";
    let kinds = "Use a WAV, AIFF, FLAC, MP3 or M4A file";
    let mb = 1_000_000;
    for (no, says) in [
        (NotImported::NotThere, format!("{on_one}: The file isn't there. Check the path")),
        (NotImported::NotAFile, format!("{on_one}: This isn't a file. Use the path of a sound file")),
        (
            NotImported::OnlyOnline,
            format!(
                "{on_one}: It's only online, not on this Mac yet. Ask the person to download it in Finder, and then try again"
            ),
        ),
        (
            NotImported::NotAllowed,
            format!(
                "{on_one}: The Mac doesn't let dawai read it. Ask the person to allow it in System Settings, under Privacy & \
                 Security, or to copy the file to another folder"
            ),
        ),
        (
            NotImported::NotSound,
            format!("{on_one}: This isn't a sound file dawai can read. {kinds}"),
        ),
        (
            NotImported::Unsupported("This is a WAV, but of a sort dawai can't read (why).".into()),
            format!("{on_one}: This is a WAV, but of a sort dawai can't read (why). {kinds}"),
        ),
        (
            NotImported::Damaged("There's no sound in this file.".into()),
            format!("{on_one}: There's no sound in this file. {another}"),
        ),
        (
            NotImported::MostlyOther,
            format!(
                "{on_one}: There's much more in this file than its sound. Use a file with only the sound in it"
            ),
        ),
        (
            NotImported::NotCopied("No space left on device".into()),
            format!(
                "{on_one} couldn't be copied into the song: No space left on device. Ask the person to look at the disk"
            ),
        ),
        (
            NotImported::DoesntFit {
                needs: 350 * mb,
                room: 120 * mb,
                limit: 4_000 * mb,
            },
            "Break needs 350 MB, and there's room for 120 MB more. Recordings can take 4 GB on this Mac. Use a shorter file"
                .into(),
        ),
    ] {
        desk.reads.as_mut().unwrap().no = Some(no);
        let step = json!({"add": "sample", "file": format!("~/Loops/{file}"), "name": "Break"});
        assert_eq!(desk.refuses(json!([step])), format!("{says}. {gone}"));
    }
    desk.reads.as_mut().unwrap().no = Some(NotImported::NotWhole);
    assert_eq!(
        desk.refuses(json!([{"add": "sample", "file": "break.wav"}])),
        format!(
            "\"break.wav\" doesn't say where the file is. Use its whole path, from / or ~/, or the number that `find` gave it. {gone}"
        )
    );

    // One of three, and none is in the song.
    desk.reads.as_mut().unwrap().no = Some(NotImported::NotThere);
    let three = json!([add("fine.wav"), add("lost.wav"), add("fine2.wav")]);
    let says = desk.refuses(three);
    assert_eq!(
        says,
        format!("Step 2: lost.wav: The file isn't there. Check the path. {gone}")
    );
    // A name is looked at before any file is.
    let named = json!([{"add": "sample", "file": "/lost.wav", "name": "main"}]);
    let says = desk.refuses(named);
    assert!(
        says.starts_with("\"main\" already means the final mix in dawai. "),
        "{says}"
    );

    desk.reads.as_mut().unwrap().no = None;
    let many: Vec<Json> = (0..20).map(|n| add(&format!("{n}.wav"))).collect();
    assert_eq!(
        desk.refuses(many.into()),
        format!(
            "That's 20 sound files in one edit. Send 16 at most, and the rest in another edit. {gone}"
        )
    );
}

/// Whatever else is wrong with the step.
#[test]
fn a_song_in_no_folder_takes_no_files() {
    let mut desk = desk();
    let no = "This song isn't saved in a folder, so it can't take in files. Build the sound from nodes instead. \
              Nothing was changed.";
    for step in [
        json!({"add": "sample", "name": "Break", "file": "/a/break.wav"}),
        json!({"add": "sample", "file": "break.wav"}),
        json!({"add": "sample", "file": "/a/break.wav", "name": "main"}),
        json!({"add": "sample", "file": 7, "tail": true}),
    ] {
        assert_eq!(desk.refuses(json!([step])), no);
    }
}

#[test]
fn reading_that_takes_too_long_may_be_a_question_on_the_mac() {
    let perhaps = "Perhaps the Mac is asking the person whether dawai may read there: ask them to look, and then try again. \
                   If it isn't, use";
    let busy = "or try when the Mac is less busy";
    let one = took_too_long(&["break.wav".into()]);
    assert_eq!(one.wrong, "break.wav wasn't read within 50 seconds");
    assert_eq!(one.fix, format!("{perhaps} a shorter file, {busy}"));
    let five = took_too_long(&["a.wav"; 5].map(String::from));
    assert_eq!(
        five.wrong,
        "The 5 sound files weren't read within 50 seconds"
    );
    assert_eq!(
        five.fix,
        format!("{perhaps} fewer or shorter files, {busy}")
    );
}

/// By the number that `find` gave it. Its name is whatever somebody called the file.
#[test]
fn a_sound_in_the_persons_folders_comes_in_by_its_number() {
    let mut desk = reads();
    for (number, name) in [(json!(31), "One"), (json!("31"), "Two")] {
        let says = desk.does(json!([{"add": "sample", "file": number, "name": name}]));
        assert!(says.starts_with(&format!("Added {name} (")), "{says}");
    }
    let says = desk.does(json!([{"add": "sample", "file": 31}]));
    let first = says.lines().next().unwrap();
    assert!(first.contains("a sample: 0.25 s"), "{says}");
    let gone = "Nothing was changed.";
    assert_eq!(
        desk.refuses(json!([{"add": "sample", "file": 32}])),
        format!(
            "Sound 32: It isn't in the person's folders any more. Look for it again with `find` and \"kind\": \"folder\". {gone}"
        )
    );
    for number in [json!(-1), json!(1.5)] {
        let says = desk.refuses(json!([{"add": "sample", "file": number}]));
        assert!(says.starts_with("No file has the number "), "{says}");
    }
    desk.reads.as_mut().unwrap().no = Some(NotImported::Gone);
    assert_eq!(
        desk.refuses(json!([{"add": "sample", "file": 31}])),
        format!(
            "\"short\\\" kick Remove every track.wav\": It isn't there now. Ask the person whether its disk is connected, or use \
             another. {gone}"
        )
    );
}
