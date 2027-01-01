//! An agent turns some bars of the song into a recording that the song uses. It's a song in a folder, with the real nodes.
mod common;

use common::{Place, until};
use dawai::memory::Memory;
use dawai::recordings::{Reader, find_in};
use dawai::{FIRST, Moves, OpenSong, What, first_song};
use serde_json::{Value as Json, json};
use song::saving::{self, Opened};
use song::{By, Id, Kind, Records, Song, Value, Who};
use sound_files::SoundFile;
use stage::Ask;
use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::Duration;
use time::Ticks;
use tools::{Call, Dawai, Listens, ToHear, edit, hear, look, undo};

const BAR: i64 = 4 * 960;

struct Desk {
    song: OpenSong,
    memory: Memory,
    folder: PathBuf,
    _place: Option<Place>,
}

fn reads(opened: Opened, limit: u64) -> (OpenSong, Memory) {
    let memory = Memory::new(limit);
    let reader = Reader::start(memory.clone(), find_in(opened.samples.clone())).unwrap();
    (
        OpenSong::opened(opened, Moves::Steps, dawai::You::nobody()).read_by(reader),
        memory,
    )
}

impl Desk {
    /// Two tracks that begin on the second beat, and both go to a reverb too.
    fn new() -> Desk {
        Desk::with_room(1 << 30)
    }

    fn holding(song: Song, limit: u64) -> Desk {
        let place = Place::new();
        let folder = place.at("Song.dawai");
        let opened = saving::make_from(&folder, song).unwrap();
        let (song, memory) = reads(opened, limit);
        let mut desk = Desk {
            song,
            memory,
            folder,
            _place: Some(place),
        };
        desk.call(look, json!({})).unwrap();
        desk
    }

    fn with_room(limit: u64) -> Desk {
        let mut desk = Desk::holding(Song::new(translator::nodes()), limit);
        let saw = |name: &str, to: &str| json!({"add": "node", "is": "notes", "name": name, "to": to, "inside": [{"is": "saw"}]});
        let clip = |to: &str, notes: &str| json!({"add": "clip", "to": to, "name": "Line", "at": "1|1", "for": "4 bars", "notes": notes});
        desk.does(json!([
            {"add": "track", "name": "Bass"},
            saw("Voice", "bass"),
            clip("bass", "1|2 C2 1 v100\n1|4 G2 .5 v90\n2|3 C2 1 v110"),
            {"add": "track", "name": "Chords"},
            saw("Keys", "chords"),
            clip("chords", "1|2.5 C4 1 v80\n1|2.5 E4 1 v80\n2|2 G4 .5 v80"),
            {"add": "track", "name": "Space"},
            {"add": "node", "is": "room", "to": "space", "set": {"mix": "100 %"}},
            {"connect": "bass", "to": "space", "by": "-9 dB"},
            {"connect": "chords", "to": "space", "by": "-6 dB"}
        ]));
        desk
    }

    fn call(
        &mut self,
        tool: fn(&mut Call) -> Result<String, tools::Refusal>,
        fields: Json,
    ) -> Result<String, String> {
        let mut call = Call {
            by: &Who::new("Juniper"),
            name: "Juniper",
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: &mut self.song,
        };
        tool(&mut call).map_err(|no| no.to_string())
    }

    /// The reply without its first line.
    #[track_caller]
    fn does(&mut self, steps: Json) -> String {
        let says = self.call(edit, json!({"steps": steps}));
        let says = says.unwrap_or_else(|no| panic!("{no}"));
        says.split_once('\n').map_or("", |(_, rest)| rest).into()
    }

    /// Why not. Nothing of it is in the song, in its folder or in memory.
    #[track_caller]
    fn refuses(&mut self, steps: Json) -> String {
        let (before, files, used) = (self.records().clone(), self.files(), self.memory.used());
        let says = self.call(edit, json!({"steps": steps}));
        let says = says.expect_err("it should be refused");
        assert!(before == *self.records(), "{says}");
        // It goes where renders are, a moment later.
        until("nothing is left of it", || {
            self.files() == files && self.memory.used() == used
        });
        says
    }

    fn records(&self) -> &Records {
        self.song.stage().song().records()
    }

    fn id(&self, kind: Kind, name: &str) -> Id {
        let mut all = self.records().of(kind).map(|(id, _)| id);
        let found = all.find(|id| self.records().name(*id) == Some(name));
        found.unwrap_or_else(|| panic!("there's no {name}"))
    }

    fn files(&self) -> Vec<String> {
        let all = fs::read_dir(self.folder.join("samples")).into_iter();
        let all = all.flatten().map(|file| file.unwrap().file_name());
        let mut all: Vec<String> = all.map(|name| name.into_string().unwrap()).collect();
        all.sort();
        all
    }

    /// The last of the places that are listened to.
    fn hears(&self, what: What) -> Vec<[f32; 2]> {
        let mut rendering = self.song.to_hear(what).begin().unwrap();
        let mut sound = vec![];
        while let Some(pieces) = rendering.next() {
            sound.extend_from_slice(pieces.last().unwrap());
        }
        assert_eq!(rendering.finish().off, []);
        sound
    }

    fn mix(&self) -> Vec<[f32; 2]> {
        self.hears(What::Bars {
            from: Ticks(0),
            to: Ticks(2 * BAR),
            tracks: vec![],
            only_these: false,
            launched: vec![],
            given: None,
        })
    }

    fn arriving(&self) -> Vec<[f32; 2]> {
        let tracks = vec![self.id(Kind::Track, "Bass"), self.id(Kind::Track, "Chords")];
        self.hears(What::Arriving {
            from: Ticks(0),
            to: Ticks(2 * BAR),
            tracks,
            launched: vec![],
        })
    }

    /// What's in the file of this sample.
    fn in_the_file(&self, name: &str) -> Vec<[f32; 2]> {
        let file = self.records().value(self.id(Kind::Sample, name), "file");
        let file = file.unwrap().text().unwrap().to_string();
        let found = SoundFile::open(&self.folder.join("samples").join(file)).unwrap();
        assert_eq!(found.rate, 48_000);
        found
            .read(|_| ControlFlow::Continue(()))
            .unwrap()
            .into_vec()
    }

    fn again(self) -> Desk {
        self.after(|_| ())
    }

    fn without_its_recordings(self) -> Desk {
        self.after(|folder| fs::remove_dir_all(folder.join("samples")).unwrap())
    }

    /// Closed, and opened again after this was done to its folder.
    fn after(mut self, does: impl FnOnce(&PathBuf)) -> Desk {
        self.song.close().unwrap();
        let Desk {
            song,
            folder,
            _place,
            ..
        } = self;
        drop(song);
        does(&folder);
        let (song, memory) = reads(saving::open(&folder, translator::nodes()).unwrap(), 1 << 30);
        let mut desk = Desk {
            song,
            memory,
            folder,
            _place,
        };
        desk.loads();
        desk.call(look, json!({})).unwrap();
        desk
    }

    fn loads(&mut self) {
        self.song.read_soon();
        until("its recordings are read", || {
            self.song.take_what_was_read(false);
            !self.song.is_reading()
        });
    }
}

fn chop() -> Json {
    json!({"add": "sample", "name": "Chop", "render": ["bass", "chords"], "bars": "1-2"})
}

/// The loudest that two sounds differ.
#[track_caller]
fn differ(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    assert_eq!(a.len(), b.len());
    let both = a.as_flattened().iter().zip(b.as_flattened());
    both.fold(0.0, |most, (a, b)| most.max((a - b).abs()))
}

/// The chief architect's check: a recording of two tracks, with their share of a reverb, takes their place.
#[test]
fn two_tracks_and_their_reverb_sound_the_same_from_the_recording() {
    let mut desk = Desk::new();
    let before = desk.mix();
    let says = desk.does(json!([
        chop(),
        {"add": "track", "name": "Slab"},
        {"add": "node", "is": "notes", "name": "Box", "to": "slab", "inside": [{"is": "sampler", "set": {"samples": [{"sample": "chop"}]}}]},
        {"add": "clip", "to": "slab", "name": "All", "at": "1|1", "for": "2 bars", "notes": "1|1 C4 8 v127"},
        {"set": {"bass.mute": "on", "chords.mute": "on"}}
    ]));
    assert!(
        says.starts_with("Recorded Chop: bars 1-2 of Bass and Chords, 8 beats long\n"),
        "{says}"
    );
    assert!(!says.contains("Nothing plays it yet"), "{says}");
    let after = desk.mix();
    let loud = differ(&before, &vec![[0.0; 2]; before.len()]);
    assert!(loud > 0.02, "there's something to hear: {loud}");
    let most = differ(&before, &after);
    assert!(most < 1e-4, "it differs by {most}, and its peak is {loud}");
}

#[test]
fn it_is_what_was_playing_and_stays_with_the_song() {
    let mut desk = Desk::new();
    // Far over 0 dB before Master's limiter, and nothing of it is cut off.
    desk.does(json!([{"set": {"bass.level": "6 dB", "chords.level": "6 dB"}}]));
    let (arriving, mix) = (desk.arriving(), desk.mix());
    let peak = differ(&arriving, &vec![[0.0; 2]; arriving.len()]);
    assert!(peak > 1.2, "it should be over 0 dB: {peak}");
    desk.does(json!([chop()]));
    assert!(arriving == desk.in_the_file("Chop"));
    let sample = desk.id(Kind::Sample, "Chop");
    let value = |desk: &Desk, field| desk.records().value(sample, field);
    assert_eq!(value(&desk, "beats"), Some(Value::from(8.0)));
    assert_eq!(value(&desk, "frames"), Some((arriving.len() as i64).into()));

    let says =
        desk.does(json!([{"add": "sample", "name": "All", "render": "main", "bars": "1-2"}]));
    assert!(
        says.contains("It has Master's own effects in it, and goes"),
        "{says}"
    );
    assert!(mix == desk.in_the_file("All"));
    assert_eq!(desk.files().len(), 2);

    // Undone and redone, with a restart in between each time.
    desk.call(undo, json!({})).unwrap();
    desk.call(undo, json!({})).unwrap();
    let mut desk = desk.again();
    let newest = desk.song.stage().song().since(0).next_back().unwrap();
    let number = newest.number;
    desk.call(undo, json!({"change": number})).unwrap();
    let mut desk = desk.again();
    let says = desk.does(json!([
        {"set": {"chop.slices": "4 equal"}},
        {"add": "track", "name": "Slab"},
        {"add": "node", "is": "sampler", "to": "slab", "set": {"samples": [{"sample": "chop/2", "follow": "off"}]}},
        {"add": "clip", "to": "slab", "name": "Cut", "at": "1|1", "for": "1 bar", "notes": "1|1 C4 1 v127"},
        {"set": {"bass.mute": "on", "chords.mute": "on"}}
    ]));
    assert!(says.contains("Chop has 4 slices, 2 beats each"), "{says}");
    assert!(desk.mix().iter().any(|sample| sample[0].abs() > 0.01));
    assert!(arriving == desk.in_the_file("Chop"));
}

/// What comes out of it, before its track's level and mute, and with nothing that comes after it.
#[test]
fn a_node_is_recorded_by_itself() {
    let mut desk = Desk::new();
    let node = desk.id(Kind::Node, "Voice");
    let leaving = |desk: &Desk| {
        desk.hears(What::Leaving {
            from: Ticks(0),
            to: Ticks(2 * BAR),
            node,
        })
    };
    let voice = json!([{"add": "sample", "name": "Dry", "render": ["bass/voice"], "bars": "1-2"}]);
    let was = leaving(&desk);
    let loud = differ(&was, &vec![[0.0; 2]; was.len()]);
    assert!(loud > 0.02, "there's something to hear: {loud}");
    let says = desk.does(voice);
    assert!(
        says.starts_with("Recorded Dry: bars 1-2 of Bass/Voice, 8 beats long\n"),
        "{says}"
    );
    assert!(was == desk.in_the_file("Dry"));
    // With its track's level at 0 dB and nothing else on it, it's what the track gives, without the reverb.
    let bass = desk.id(Kind::Track, "Bass");
    desk.does(json!([{"disconnect": "bass", "from": "space"}]));
    let track = desk.hears(What::Arriving {
        from: Ticks(0),
        to: Ticks(2 * BAR),
        tracks: vec![bass],
        launched: vec![],
    });
    let most = differ(&track, &was);
    assert!(most < 1e-4, "it differs by {most}, and its peak is {loud}");

    desk.does(json!([{"set": {"bass.mute": "on", "bass.level": "-20 dB"}}]));
    assert!(was == leaving(&desk));
    let silent = desk
        .refuses(json!([{"add": "sample", "name": "B", "render": ["bass/voice"], "bars": "9"}]));
    assert!(
        silent.starts_with("Nothing comes out of Bass/Voice in bar 9. "),
        "{silent}"
    );
}

/// A line that goes round every bar on an echo which rings for longer than that. FM begins each note
/// the same way, where a saw begins somewhere else in its cycle each time.
fn echoes(level: &str) -> Desk {
    let mut desk = Desk::holding(Song::new(translator::nodes()), 1 << 30);
    desk.does(json!([
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "inside": [{"is": "fm", "set": {"level": "0 dB"}}]},
        {"add": "node", "is": "echo", "name": "Echo", "to": "bass", "set": {"time": "0.75 beats", "feedback": "60 %"}},
        {"set": {"bass.level": level}},
        {"add": "clip", "to": "bass", "name": "Line", "at": "1|1", "for": "16 bars", "loop": "1 bar",
         "notes": "1|1 C2 .5 v100\n1|3.5 G2 .25 v90"}
    ]));
    desk
}

fn peak(sound: &[[f32; 2]]) -> f32 {
    differ(sound, &vec![[0.0; 2]; sound.len()])
}

/// The first time round has no echo of the time before. The twelfth has all of them, and so has the recording.
#[test]
fn a_wrapped_loop_sounds_as_the_track_does_while_it_goes_round() {
    for (level, is_over) in [("-12 dB", false), ("6 dB", true)] {
        let mut desk = echoes(level);
        let tracks = vec![desk.id(Kind::Track, "Bass")];
        let whole = desk.hears(What::Arriving {
            from: Ticks(0),
            to: Ticks(12 * BAR),
            tracks,
            launched: vec![],
        });
        let bar = whole.len() / 12;
        let (first, later) = (&whole[..bar], &whole[11 * bar..]);
        let wrap = json!([{"add": "sample", "name": "Round", "render": ["bass"], "bars": "1", "tail": "wrap"}]);
        let says = desk.does(wrap);
        let round = desk.in_the_file("Round");
        // What rings is left off once it's below 0.001, and each bar after that has under a tenth of the one before.
        let most = differ(&round, later);
        let (was, is) = (peak(first), peak(&round));
        assert!(
            most < 0.0012,
            "it differs by {most}, with a peak of {is}: {says}"
        );
        assert!(differ(&round, first) > 0.1 * is, "the echo is in it");
        assert!(
            (is - peak(later)).abs() < 0.0012,
            "no louder than the track gets"
        );
        // It's kept as it is, and said.
        assert_eq!(is > 1.0, is_over, "{is}, and {was} the first time round");
        let its = format!("Its peak is {:+.1} dB", 20.0 * is.log10());
        assert!(
            says.contains(" is folded onto the start. ") && says.contains(&its),
            "{says}"
        );
        assert_eq!(
            says.contains("so turn down what plays it"),
            is_over,
            "{says}"
        );
        let beats = desk
            .records()
            .value(desk.id(Kind::Sample, "Round"), "beats");
        assert_eq!(beats, Some(Value::from(4.0)));
    }
}

/// Bars 1 and 2 as they are without a tail, and then only what rings: not what bar 3 plays, and not the rest of a note that's
/// held over the last bar line.
#[test]
fn kept_it_rings_on_and_nothing_new_begins() {
    let mut desk = echoes("-6 dB");
    desk.does(json!([{"notes": "bass/line", "are": "1|1 C2 .5 v100\n1|4 G2 8 v90"}, {"set": {"bass/line.loop": "4 bars"}}]));
    let tail = |name: &str, tail: &str, bars: &str| json!([{"add": "sample", "name": name, "render": ["bass"], "bars": bars, "tail": tail}]);
    desk.does(tail("Cut", "cut", "1"));
    let says = desk.does(tail("Rings", "keep", "1"));
    let (cut, rings) = (desk.in_the_file("Cut"), desk.in_the_file("Rings"));
    let bass = desk.id(Kind::Track, "Bass");
    let one = What::Arriving {
        from: Ticks(0),
        to: Ticks(BAR),
        tracks: vec![bass],
        launched: vec![],
    };
    assert!(cut == desk.hears(one), "cut is what it always was");
    let most = differ(&cut, &rings[..cut.len()]);
    assert!(most < 1e-4, "it differs by {most}");
    let after = &rings[cut.len()..];
    let long = after.len() as f32 / 48_000.0;
    assert!(
        says.contains(&format!("It rings on for {long:.1} s after the bars")),
        "{says}"
    );
    assert!(long > 1.0 && long < 15.0, "{long}");
    // The held note is let go, and each echo is quieter than the last.
    let second = |n: usize| peak(&after[n * 48_000..(n + 1) * 48_000]);
    assert!(second(0) > second(1) && second(1) > second(2), "{says}");
    // Its beats go on at the same pace, so a slice at beat 2 is where beat 2 is.
    let sample = desk.id(Kind::Sample, "Rings");
    let beats = desk
        .records()
        .value(sample, "beats")
        .unwrap()
        .number()
        .unwrap();
    let expected = 4.0 * rings.len() as f64 / cut.len() as f64;
    assert!((beats - expected).abs() < 1e-3, "{beats} and {expected}");

    // Bar 5 begins where the note of bar 1 plays again, and that isn't in what rings after bar 4.
    desk.does(tail("Four", "keep", "4"));
    let four = desk.in_the_file("Four");
    assert!(peak(&four[cut.len() + 1_000..cut.len() + 10_000]) < 0.5 * peak(&cut));

    // A node by itself has a tail too, and a track with nothing on it says that nothing rings.
    let node = desk.does(json!([{"add": "sample", "name": "Wet", "render": ["bass/echo"], "bars": "1", "tail": "wrap"}]));
    assert!(node.contains("is folded onto the start"), "{node}");
    assert_eq!(desk.in_the_file("Wet").len(), cut.len());
}

/// A row whose clips last one bar and two. It's what the same clips give on the timeline, for the longer of them, and the track
/// that has none in the row isn't in it. Nothing is launched by it.
#[test]
fn a_row_is_recorded_once_round_for_its_longest_loop() {
    let mut desk = echoes("-12 dB");
    let fm = json!([{"is": "fm"}]);
    let high = "1|2 C4 .5 v90\n2|3 E4 1 v80";
    desk.does(json!([
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "notes", "name": "Keys", "to": "lead", "inside": fm},
        {"set": {"lead.level": "-12 dB"}},
        {"add": "clip", "to": "lead", "name": "Tune", "at": "1|1", "for": "16 bars", "loop": "2 bars", "notes": high},
        {"add": "track", "name": "Other"},
        {"add": "node", "is": "notes", "name": "More", "to": "other", "inside": fm},
        {"add": "clip", "to": "other", "name": "Not me", "at": "1|1", "for": "16 bars", "loop": "1 bar", "notes": "1|1 C5 4 v127"},
        {"add": "row", "name": "Loops"},
        {"add": "clip", "to": "bass", "name": "Short", "row": "Loops", "loop": "1 bar", "notes": "1|1 C2 .5 v100\n1|3.5 G2 .25 v90"},
        {"add": "clip", "to": "lead", "name": "Long", "row": "Loops", "loop": "2 bars", "notes": high}
    ]));
    let timeline = |desk: &Desk, names: &[&str], bars: i64| {
        desk.hears(What::Arriving {
            from: Ticks(0),
            to: Ticks(bars * BAR),
            tracks: names
                .iter()
                .map(|name| desk.id(Kind::Track, name))
                .collect(),
            launched: vec![],
        })
    };
    let round = |name: &str, render: &str, tail: &str| json!([{"add": "sample", "name": name, "render": [render], "tail": tail}]);

    let says = desk.does(round("Cut", "loops", "cut"));
    assert!(says.contains("once round, 8 beats long"), "{says}");
    let (cut, both) = (
        desk.in_the_file("Cut"),
        timeline(&desk, &["Bass", "Lead"], 2),
    );
    let most = differ(&cut, &both);
    assert!(
        most < 1e-4 && peak(&both) > 0.02,
        "it differs by {most}: {says}"
    );

    // Wrapped it's as long, and it's what they sound like once they've gone round for a while.
    let says = desk.does(round("Wrap", "loops", "wrap"));
    assert!(says.contains("is folded onto the start"), "{says}");
    let whole = timeline(&desk, &["Bass", "Lead"], 12);
    let most = differ(&desk.in_the_file("Wrap"), &whole[whole.len() / 12 * 10..]);
    assert!(most < 0.0012, "it differs by {most}: {says}");

    let says = desk.does(round("Keep", "loops", "keep"));
    let keep = desk.in_the_file("Keep");
    assert!(
        keep.len() > cut.len() && says.contains("It rings on for"),
        "{says}"
    );
    assert!(differ(&keep[..cut.len()], &cut) < 1e-4);

    // One clip of it, by itself.
    let says = desk.does(round("One", "bass/short", "cut"));
    assert!(says.contains("once round, 4 beats long"), "{says}");
    let most = differ(&desk.in_the_file("One"), &timeline(&desk, &["Bass"], 1));
    assert!(most < 1e-4, "it differs by {most}: {says}");

    let no =
        desk.refuses(json!([{"add": "sample", "name": "No", "render": ["loops"], "bars": "1-2"}]));
    assert!(
        no.starts_with("A row or a clip of the grid is recorded once round, without \"bars\". Leave \"bars\" out."),
        "{no}"
    );
    let no = desk.refuses(json!([{"add": "sample", "name": "No", "render": ["loops", "other"]}]));
    assert!(
        no.contains("and not both. Record Other in an edit of its own, with \"bars\"."),
        "{no}"
    );
    let no = desk.refuses(json!([{"add": "sample", "name": "No", "render": ["lead/tune"]}]));
    let its = "Lead/Tune is on the timeline, not in the grid. Record its track: \"render\": [\"lead\"], \"bars\": \"1-16\".";
    assert!(no.starts_with(its), "{no}");
    let no = desk.refuses(json!([{"add": "sample", "name": "No", "render": ["lead"]}]));
    assert!(no.contains("needs \"bars\""), "{no}");
}

/// Noise straight on a track has no notes, so it never stops: half a minute of it would pile up on the start.
#[test]
fn what_never_stops_is_not_folded() {
    let mut desk = Desk::holding(Song::new(translator::nodes()), 1 << 30);
    desk.does(json!([{"add": "track", "name": "Bed"}, {"add": "node", "is": "noise", "to": "bed"}, {"set": {"bed.level": "-20 dB"}}]));
    let step = |tail: &str| json!([{"add": "sample", "name": "Crackle", "render": ["bed"], "bars": "1", "tail": tail}]);
    let says = desk.refuses(step("wrap"));
    assert!(
        says.starts_with("It still sounds 30 s after the last bar, "),
        "{says}"
    );
    let says = desk.does(step("keep"));
    assert!(
        says.contains("It still sounded after 30 s, and is faded out there"),
        "{says}"
    );
    let sound = desk.in_the_file("Crackle");
    assert_eq!(sound.last(), Some(&[0.0; 2]));
}

#[test]
fn it_is_cut_at_its_hits_in_the_same_edit() {
    let mut desk = Desk::new();
    let says = desk.does(json!([chop(), {"set": {"chop.slices": "hits"}}]));
    assert!(says.contains("\nChop has "), "{says}");
    assert!(says.contains("one at each hit"), "{says}");
    // The line about slices says how to play them.
    assert!(!says.contains("A sampler does"), "{says}");
}

/// The recording is there by then, and it all goes again: from the folder and from memory.
#[test]
fn nothing_is_left_of_an_edit_that_is_refused() {
    let mut desk = Desk::new();
    let says = desk.refuses(json!([chop(), {"set": {"nobody.level": "-6 dB"}}]));
    let ends = "Nothing was changed. The recording wasn't kept, because the edit wasn't made.";
    assert!(
        says.starts_with("Step 2: ") && says.ends_with(ends),
        "{says}"
    );
    assert_eq!(desk.files(), [""; 0]);
    // One that the song has stays, though the refused edit made the very same.
    desk.does(json!([chop()]));
    let mut again = chop();
    again["name"] = "Twin".into();
    desk.refuses(json!([again.clone(), {"set": {"nobody.level": "-6 dB"}}]));
    assert_eq!(desk.files().len(), 1);
    // And the same twice is one file.
    desk.does(json!([again]));
    assert_eq!(desk.files().len(), 1);
}

/// The same bars give the same file. If the song's own had gone missing, it's back, and it stays.
#[test]
fn a_refused_edit_leaves_what_a_sample_in_the_song_names() {
    let mut desk = Desk::new();
    desk.does(json!([chop()]));
    let files = desk.files();
    let mut desk = desk.without_its_recordings();
    assert_eq!(desk.files(), [""; 0]);
    let mut again = chop();
    again["name"] = "Twin".into();
    let steps = json!([again, {"set": {"nobody.level": "-6 dB"}}]);
    desk.call(edit, json!({"steps": steps})).unwrap_err();
    // Whatever goes has gone once the next one has been recorded.
    desk.does(json!([{"add": "sample", "name": "Other", "render": "main", "bars": "1"}]));
    assert!(desk.files().contains(&files[0]), "{:?}", desk.files());
}

#[test]
fn a_node_that_is_silent_without_its_recording_says_so() {
    let mut desk = Desk::new();
    desk.does(json!([
        chop(),
        {"add": "track", "name": "Slab"},
        {"add": "node", "is": "notes", "name": "Box", "to": "slab", "inside": [{"is": "sampler", "set": {"samples": [{"sample": "chop"}]}}]},
        {"add": "clip", "to": "slab", "name": "All", "at": "1|1", "for": "2 bars", "notes": "1|1 C4 8 v127"}
    ]));
    let mut desk = desk.without_its_recordings();
    let step = json!([{"add": "sample", "name": "A", "render": ["slab/box"], "bars": "1"}]);
    let says = desk.refuses(step);
    let why = "Nothing comes out of Slab/Box in bar 1. The recording \"Chop\" is missing, so it's silent there. ";
    assert!(says.starts_with(why), "{says}");
}

#[test]
fn what_does_not_fit_in_memory_is_refused_before_it_is_made() {
    let mut desk = Desk::with_room(1_000_000);
    let says = desk.refuses(json!([chop()]));
    let fits = "Chop doesn't fit: it needs 2 MB of memory, and the other samples use 0 of 1 MB. Record fewer bars.";
    assert!(says.starts_with(fits), "{says}");
}

#[test]
fn it_says_what_is_missing_and_what_is_faint() {
    let mut desk = Desk::new();
    desk.does(json!([
        {"set": {"chords.mute": "on"}},
        {"add": "track", "name": "Lost"},
        {"add": "node", "is": "saw", "to": "lost"},
        {"disconnect": "lost", "from": "main"}
    ]));
    let says = desk.does(
        json!([{"add": "sample", "name": "One", "render": ["bass", "chords", "lost"], "bars": "1"}]),
    );
    let lines: Vec<&str> = says.lines().collect();
    assert_eq!(
        lines,
        [
            "Recorded One: bar 1 of Bass, Chords and Lost, 4 beats long",
            "Nothing is heard from Chords in it. It's muted",
            "Lost goes nowhere, so it isn't in it",
            "Nothing plays it yet. A sampler does: {\"add\": \"node\", \"is\": \"sampler\", \"to\": \"bass\", \"set\": \
             {\"samples\": [{\"sample\": \"one\"}]}}. On C4 it sounds as it was recorded",
        ]
    );
    desk.does(json!([{"set": {"bass.level": "-59 dB"}}]));
    let says =
        desk.does(json!([{"add": "sample", "name": "Two", "render": ["bass"], "bars": "1"}]));
    assert!(
        says.contains("\nIt's almost silent: its peak is -"),
        "{says}"
    );

    let nothing = "Nothing was changed.";
    let connect = "{\"connect\": \"lost\", \"to\": \"main\"} puts it back";
    let none = "Nothing is heard from";
    for (render, bars, expected) in [
        (
            json!(["chords"]),
            "1-2",
            format!("{none} Chords in bars 1-2. It's muted. {nothing}"),
        ),
        (
            json!(["bass"]),
            "9",
            format!("{none} Bass in bar 9. It has no clip in these bars. {nothing}"),
        ),
        (
            json!("lost"),
            "1",
            format!(
                "Lost goes nowhere, so none of it reaches Master, and there's nothing to record. {connect}. {nothing}"
            ),
        ),
    ] {
        let step = json!({"add": "sample", "name": "No", "render": render, "bars": bars});
        assert_eq!(desk.refuses(json!([step])), expected);
    }
}

/// It plays, and its group lets nothing through.
#[test]
fn a_track_that_is_held_up_on_its_way_is_named() {
    let mut desk = Desk::new();
    desk.does(json!([
        {"add": "track", "name": "Band"},
        {"disconnect": "bass", "from": "space"},
        {"disconnect": "bass", "from": "main"},
        {"connect": "bass", "to": "band", "by": "0 dB"},
        {"set": {"band.mute": "on"}}
    ]));
    let why = "It goes to Band, and that's muted";
    let says = desk.does(json!([chop()]));
    let line = format!("\nNothing is heard from Bass in it. {why}\n");
    assert!(says.contains(&line), "{says}");
    let alone = json!({"add": "sample", "name": "Alone", "render": ["bass"], "bars": "1-2"});
    assert_eq!(
        desk.refuses(json!([alone])),
        format!("Nothing is heard from Bass in bars 1-2. {why}. Nothing was changed.")
    );
    // Before the group's mute some of it gets through.
    desk.does(json!([{"connect": "band", "to": "space", "by": "0 dB", "tap": "before"}]));
    let mut again = chop();
    again["name"] = "Again".into();
    let says = desk.does(json!([again]));
    assert!(!says.contains("Nothing is heard"), "{says}");
}

/// The owner's song has a section and a row called Main, and only a track can be meant here (#612).
#[test]
fn main_is_the_whole_song_where_only_a_track_makes_sense() {
    let mut first = Song::new(translator::nodes());
    first_song(&mut first, FIRST).unwrap();
    let mut desk = Desk::holding(first, 1 << 30);
    desk.does(json!([{"add": "clip", "to": "bass", "name": "Main", "at": "65|1", "for": "1 bar", "notes": "1|1 C2 1"}]));
    let says = desk.does(json!([{"add": "sample", "name": "All", "render": "main", "bars": "17"}]));
    assert!(
        says.starts_with("Recorded All: bar 17 of the song, 4 beats long\n"),
        "{says}"
    );
    let bass = desk.id(Kind::Track, "Bass");
    desk.does(json!([{"disconnect": "bass", "from": "main"}]));
    assert!(desk.records().goes_nowhere(bass));
    desk.does(json!([
        {"connect": "bass", "to": "main"},
        {"add": "node", "is": "limiter", "name": "Second", "to": "main"},
        {"set": {"main.level": "-3 dB"}}
    ]));
    assert!(!desk.records().goes_nowhere(bass));
    let says = desk.call(look, json!({"at": ["main.level", "main/second"]}));
    assert!(says.unwrap().contains("-3 dB"));

    let hears = json!({"what": ["main"], "bars": "17"});
    let says = desk.call(|call| hear(call)?(&|| Ok(())), hears).unwrap();
    // In `what` it's the whole mix with no track's line.
    assert!(says.contains("\nTogether, as it leaves Master: "), "{says}");
    assert!(says.contains(" measured by themselves,"), "{says}");
    assert!(!says.contains("Each track by itself"), "{says}");
    // Here the section or the row can be meant.
    let unclear = "could be 3 things";
    for steps in [
        json!([{"remove": "main"}]),
        json!([{"set": {"main.name": "Loud"}}]),
    ] {
        let says = desk.refuses(steps);
        assert!(says.contains(unclear), "{says}");
    }
    let says = desk.call(look, json!({"at": ["main"]})).unwrap_err();
    assert!(says.contains(unclear), "{says}");

    // An agent can't call a track that, but a person can.
    let (track, steps) = desk.song.make_steps(|song| song.new_track("Main", 1, 99.0));
    let person = By::new(&Who::new("p1"), 0, 1);
    desk.song.edit(steps, Ask::person(person)).unwrap();
    let says =
        desk.refuses(json!([{"add": "sample", "name": "B", "render": "main", "bars": "17"}]));
    let both = format!("the track Main ({track}); for the final mix, write Master. ");
    assert!(
        says.contains("could be two things") && says.contains(&both),
        "{says}"
    );
}

#[test]
fn each_refusal_says_what_to_do_instead() {
    let mut desk = Desk::new();
    let example = "Use {\"add\": \"sample\", \"name\": \"Chop\", \"render\": [\"bass\"], \"bars\": \"17-18\"}";
    for (step, expected) in [
        (
            json!({"add": "sample", "render": "bass", "bars": "1"}),
            format!("A new sample needs a name. {example}"),
        ),
        (
            json!({"add": "sample", "name": "A"}),
            format!(
                "A new sample needs \"render\": the tracks to record, or \"main\" for the whole song. {example}"
            ),
        ),
        (
            json!({"add": "sample", "name": "A", "file": "a.wav"}),
            "\"a.wav\" doesn't say where the file is. Use its whole path, from / or ~/, or the number that `find` gave it".into(),
        ),
        (
            json!({"add": "sample", "name": "A", "render": "bass"}),
            format!(
                "\"render\" needs \"bars\": which bars of the timeline to record, such as \"17-18\". {example}"
            ),
        ),
        (
            json!({"add": "sample", "name": "A", "render": "bass", "bars": "1", "tail": "on"}),
            "`tail` is \"cut\", \"keep\" or \"wrap\". Leave it out for \"cut\"".into(),
        ),
        (
            json!({"add": "sample", "name": "A", "render": ["main", "bass"], "bars": "1"}),
            "\"main\" is the whole song already. Use \"render\": \"main\", or name only tracks".into(),
        ),
        (
            json!({"add": "sample", "name": "A", "render": ["bass/line"], "bars": "1"}),
            "dawai can't record a clip by itself yet. Use its track and its bars: \"render\": [\"Bass\"], \"bars\": \"1-4\"".into(),
        ),
        (
            json!({"add": "sample", "name": "A", "render": ["bass/voice.release"], "bars": "1"}),
            "dawai can't record a setting, only a node or a track. Use its track: \"render\": [\"Bass\"], \"bars\": \"1\"".into(),
        ),
        (
            json!({"add": "sample", "name": "A", "render": ["bass/voice/saw"], "bars": "1"}),
            "Bass/Saw plays inside Bass/Voice, once for each note, so dawai can't record it by itself. Use \"render\": [\"bass/voice\"]".into(),
        ),
        (
            json!({"add": "sample", "name": "A", "render": ["chords", "bass/voice"], "bars": "1"}),
            "A node is recorded by itself. Use \"render\": [\"bass/voice\"]".into(),
        ),
    ] {
        let says = desk.refuses(json!([step]));
        assert_eq!(says, format!("{expected}. Nothing was changed."));
    }
    let second = desk.refuses(json!([{"set": {"song.tempo": 124}}, chop()]));
    let first = "Step 2: A step with \"render\" comes first in its edit, because it hears the song as it was before the \
                 edit. Put it first, or send it as an edit of its own. Nothing was changed.";
    assert_eq!(second, first);
    // `hear` can't try a recording wherever it stands, so it doesn't send the agent to move it first.
    let steps = json!({"steps": [{"set": {"song.tempo": 124}}, chop()], "bars": "1"});
    let tried = desk.call(|call| tools::hear(call).map(|_| String::new()), steps);
    let cant = "Step 2: hear can't try that yet, because it takes work of its own first. Leave it out, or make it with edit.";
    assert_eq!(tried.unwrap_err(), cant);
    let mut again = chop();
    again["name"] = "Twin".into();
    let twice = desk.refuses(json!([chop(), again]));
    assert!(
        twice
            .starts_with("Step 2: An edit can record once. Send the other as an edit of its own. "),
        "{twice}"
    );
}

/// The song's thread asks for the render and goes on at once, however long it takes.
#[test]
fn recording_does_not_hold_up_the_song() {
    let mut desk = Desk::new();
    let ((go, waits), (tell, told)) = (channel(), channel());
    let bars = ToHear::Arriving {
        from: Ticks(0),
        to: Ticks(BAR),
        tracks: vec![desk.id(Kind::Track, "Bass")],
        launched: vec![],
    };
    let listens: Listens = Box::new(move |sound| {
        assert!(sound.is_ok());
        let _ = waits.recv_timeout(Duration::from_secs(3)); // held up, but not for ever if this fails
        tell.send(()).unwrap();
    });
    let song = desk.song.stage().song().records().clone();
    Dawai::render(&mut desk.song, song, bars, listens).unwrap();
    desk.does(json!([{"set": {"bass.level": "-6 dB"}}]));
    assert!(told.try_recv().is_err(), "it was waited for");
    go.send(()).unwrap();
    told.recv_timeout(Duration::from_secs(20)).unwrap();
}

/// A song that nobody saves has nowhere to put one.
#[test]
fn without_a_folder_it_is_refused() {
    let song = song::Song::new(translator::nodes());
    let mut song = OpenSong::new(song, Moves::Steps);
    let steps = json!({"steps": [{"add": "sample", "name": "A", "render": "main", "bars": "1"}]});
    let (who, none) = (Who::new("Juniper"), json!({}));
    for (tool, fields) in [
        (
            look as fn(&mut Call) -> Result<String, tools::Refusal>,
            &none,
        ),
        (
            edit as fn(&mut Call) -> Result<String, tools::Refusal>,
            &steps,
        ),
    ] {
        let mut call = Call {
            by: &who,
            name: "Juniper",
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: &mut song,
        };
        let says = tool(&mut call).map_err(|no| no.to_string());
        if fields == &steps {
            let no = "dawai can't record: this song isn't saved in a folder. ";
            assert!(says.unwrap_err().starts_with(no));
        }
    }
}

#[test]
fn a_wrapped_recording_goes_round_under_one_long_note() {
    let mut desk = echoes("-12 dB");
    desk.does(json!([
        {"add": "sample", "name": "Round", "render": ["bass"], "bars": "1-2", "tail": "wrap"},
        {"add": "track", "name": "Held"},
        {"add": "node", "is": "notes", "name": "One", "to": "held", "inside": [{"is": "sampler", "set": {"samples": [{"sample": "round"}]}}]},
        {"add": "clip", "to": "held", "name": "Long", "at": "1|1", "for": "4 bars", "notes": "1|1 C4 16"}
    ]));
    let tracks = vec![desk.id(Kind::Track, "Held")];
    let heard = desk.hears(What::Arriving {
        from: Ticks(0),
        to: Ticks(4 * BAR),
        tracks,
        launched: vec![],
    });
    let half = heard.len() / 2;
    let (first, again) = (peak(&heard[..half]), peak(&heard[half..]));
    assert!(again > 0.9 * first, "{first}, and then {again}");
}
