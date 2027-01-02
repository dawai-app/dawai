//! `edit` with the real nodes, as an agent's calls from the outside: the examples of its description, and what comes out of
//! the speakers.
use dawai::{Moves, OpenSong};
use serde_json::{Value as Json, json};
use song::{By, Id, Kind, Records, Song, Step, Value, Who};
use stage::Ask;
use tools::{Call, cue, edit, find, look, undo};

#[path = "edits/bars.rs"]
mod bars;
#[path = "edits/entries.rs"]
mod entries;
#[path = "edits/help.rs"]
mod help;
#[path = "edits/keeps.rs"]
mod keeps;
#[path = "edits/players.rs"]
mod players;
#[path = "edits/shared_names.rs"]
mod shared_names;
#[path = "edits/slices.rs"]
mod slices;
#[path = "edits/stretches.rs"]
mod stretches;
#[path = "edits/units.rs"]
mod units;

/// dawai's own program runs players' code.
fn helper() -> ::players::Helper {
    ::players::Helper {
        program: env!("CARGO_BIN_EXE_dawai").into(),
        words: vec!["run-players".into()],
    }
}

struct Desk {
    song: OpenSong,
}

impl Desk {
    fn new() -> Desk {
        let song =
            OpenSong::new(Song::new(translator::nodes()), Moves::Steps).runs_players_by(helper());
        let mut desk = Desk { song };
        // Everything from before its first look counts as seen.
        for who in ["Juniper", "Robin"] {
            desk.call(who, look, json!({})).unwrap();
        }
        desk
    }

    fn call(
        &mut self,
        who: &str,
        tool: fn(&mut Call) -> Result<String, tools::Refusal>,
        fields: Json,
    ) -> Result<String, String> {
        let mut call = Call {
            by: &Who::new(who),
            name: who,
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: &mut self.song,
        };
        tool(&mut call).map_err(|no| no.to_string())
    }

    /// The reply without its first line, and without the ids, which differ with every node that's added.
    #[track_caller]
    fn does(&mut self, steps: Json) -> String {
        let reply = self.call("Juniper", edit, json!({"steps": steps}));
        let reply = reply.unwrap_or_else(|no| panic!("{no}"));
        no_ids(reply.split_once('\n').map_or("", |(_, rest)| rest))
    }

    /// What an undo of the last edit says, or of this one. Without its first line and the ids.
    #[track_caller]
    fn undoes(&mut self, change: Option<u64>) -> String {
        let fields = change.map_or(json!({}), |number| json!({"change": number}));
        let reply = self.call("Juniper", undo, fields);
        let reply = no_ids(&reply.unwrap_or_else(|no| panic!("{no}")));
        // Words for what's between nodes, which nobody has seen as places.
        for place in ["Mute", "In", "Sound"] {
            let is_one = |line: &str| {
                let words = line.trim_start().split([' ', ',', ':', '.']);
                line.contains(&format!(" {place} to ")) || words.last() == Some(place)
            };
            assert!(!reply.lines().any(is_one), "{reply}");
        }
        reply.split_once('\n').map_or("", |(_, rest)| rest).into()
    }

    /// Plays on by so many bars of four beats, at 120 beats a minute.
    fn goes_on(&mut self, bars: usize) {
        self.song.go_on(bars * 96_000, |_| ()).unwrap();
    }

    fn newest(&self) -> u64 {
        let song = self.song.stage().song();
        song.since(0).next_back().unwrap().number
    }

    #[track_caller]
    fn refuses(&mut self, steps: Json) -> String {
        let before = self.song.stage().song().records().clone();
        let no = self.call("Juniper", edit, json!({"steps": steps}));
        let no = no.expect_err("it should be refused");
        assert!(no.ends_with(". Nothing was changed."), "{no}");
        assert!(before == *self.records(), "{no}");
        no_ids(&no)
    }

    fn records(&self) -> &Records {
        self.song.stage().song().records()
    }

    /// The first with this name.
    fn id(&self, kind: Kind, name: &str) -> Id {
        let mut all = self.records().of(kind).map(|(id, _)| id);
        let found = all.find(|id| self.records().name(*id) == Some(name));
        found.unwrap_or_else(|| panic!("there's no {name}"))
    }

    /// Where the sound of something goes, by name.
    fn goes(&self, name: &str) -> Vec<String> {
        let from = self.id(Kind::Node, name);
        let records = self.records();
        let cables = records.naming_of(from, Kind::Cable);
        let to = cables.filter_map(|cable| {
            let is = |field| records.value(cable, field)?.id();
            let sound = records.value(cable, "amount").is_none();
            is("to").filter(|_| is("from") == Some(from) && sound)
        });
        let mut to: Vec<String> = to
            .map(|id| records.name(id).unwrap_or_default().to_string())
            .collect();
        to.sort();
        to
    }

    fn hears(&mut self) -> Vec<f32> {
        let mut sound = vec![];
        let render = self.song.to_render();
        let rendered = render.run(|piece| sound.extend(piece.iter().map(|[left, _]| *left)));
        assert_eq!(rendered.unwrap().off, []);
        sound
    }
}

/// `Voice (n14)` as `Voice`.
fn no_ids(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(" (") {
        let inside = &rest[at + 2..];
        let end = inside.find(')').unwrap_or(0);
        let is_id = inside[..end].parse::<Id>().is_ok();
        out.push_str(&rest[..if is_id { at } else { at + 2 }]);
        rest = if is_id { &inside[end + 1..] } else { inside };
    }
    out + rest
}

fn bass() -> Json {
    json!([
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "set": {"play": "Mono", "release": "80 ms"}, "inside": [
            {"is": "saw"},
            {"is": "filter", "set": {"cutoff": "300 Hz", "resonance": "25 %"}},
            {"is": "envelope", "set": {"decay": "250 ms", "sustain": "20 %"}}]},
        {"connect": "bass/envelope", "to": "bass/filter.cutoff", "by": "+36 st"},
        {"add": "clip", "to": "bass", "name": "Line", "at": "1|1", "loop": "2 bars", "for": "4 bars",
         "notes": "1|1 C2 1.5 v100\n1|3 C2 .5 v80\n1|4 Eb2 1 v96\n2|1 G1 2 v100\n2|3.5 Bb1 1 v88"}
    ])
}

fn kick() -> Json {
    json!([
        {"add": "track", "name": "Drums"},
        {"add": "node", "is": "notes", "name": "Kick", "to": "drums", "set": {"until": "The end"},
         "inside": [{"is": "kick", "name": "Body"}]},
        {"add": "clip", "to": "drums", "name": "Four", "at": "1|1", "loop": "1 bar", "for": "4 bars",
         "notes": "1|1 C2 .25 v110\n1|2 C2 .25 v110\n1|3 C2 .25 v110\n1|4 C2 .25 v110"},
        {"add": "node", "is": "compressor", "to": "bass", "set": {"threshold": "-30 dB", "ratio": "6:1", "attack": "2 ms",
         "release": "150 ms"}},
        {"connect": "drums/kick", "to": "bass/compressor.trigger"}
    ])
}

fn a_box(name: &str, to: &str) -> Json {
    json!({"add": "node", "is": "notes", "name": name, "to": to, "inside": [{"is": "saw", "name": format!("{name} saw")}]})
}

fn rms(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

#[test]
fn a_bass_from_nothing_is_heard() {
    let mut desk = Desk::new();
    let says = desk.does(bass());
    let expected = "\
Added the track Bass
Added Bass/Voice, a Notes box with Saw, Filter and Envelope in it
Connected Bass/Envelope to Bass/Filter.cutoff, +36 st at full
Added Bass/Line at 1|1, for 4 bars. It goes round every 2 bars, and has 5 notes
Bass now:
  Sound: Voice → level
  In Voice: Saw → Filter → out
  Envelope moves Bass/Filter.cutoff +36 st";
    assert_eq!(says, expected);
    assert!(rms(&desk.hears()) > 0.01);
}

/// Just after each kick the bass is quieter than just before it. With the kick itself silent, that's all there is to hear.
#[test]
fn a_kick_ducks_the_bass() {
    let mut desk = Desk::new();
    desk.does(bass());
    let says = desk.does(kick());
    let expected = "\
Added the track Drums
Added Drums/Kick, a Notes box with Body in it
Added Drums/Four at 1|1, for 4 bars. It goes round every bar, and has 4 notes
Added Bass/Compressor
Connected Drums/Kick to Bass/Compressor.trigger
Bass now:
  Sound: Voice → Compressor → level
  In Voice: Saw → Filter → out
  Envelope moves Bass/Filter.cutoff +36 st
Drums now:
  Sound: Kick → level
  Kick triggers Bass/Compressor
  In Kick: Body → out";
    assert_eq!(says, expected);
    // One long note, with nothing that moves by itself.
    desk.does(json!([
        {"disconnect": "bass/envelope", "from": "bass/filter.cutoff"},
        {"notes": "bass/line", "are": "1|1 C2 8 v100"},
        {"set": {"drums.level": "-60 dB"}},
    ]));
    let sound = desk.hears();
    // At 120, a beat is half a second.
    let beat = 24_000;
    for n in 1..7 {
        let kick = n * beat;
        let before = rms(&sound[kick - 3_600..kick]);
        let after = rms(&sound[kick + 1_200..kick + 4_800]);
        assert!(after < before * 0.7, "beat {n}: {before} and then {after}");
    }
}

#[test]
fn several_controls_move_one_setting() {
    let mut desk = Desk::new();
    desk.does(bass());
    let says = desk.does(json!([
        {"add": "node", "is": "lfo", "name": "Slow", "to": "bass", "set": {"cycle": "16 beats"}},
        {"connect": "bass/slow", "to": "bass/filter.cutoff", "by": "+12 st"}
    ]));
    assert!(
        says.contains("\n  Slow moves Bass/Filter.cutoff +12 st"),
        "{says}"
    );
    let cutoff = desk.call("Juniper", look, json!({"at": ["bass/filter.cutoff"]}));
    let cutoff = cutoff.unwrap();
    assert!(
        cutoff.contains("Slow") && cutoff.contains("Envelope"),
        "{cutoff}"
    );
    // Another amount, and then the same again.
    let steps = json!([{"connect": "bass/slow", "to": "bass/filter.cutoff", "by": "+5 st"}]);
    let says = desk.does(steps.clone());
    let line = "Bass/Slow moves Bass/Filter.cutoff +5 st at full. It was +12 st";
    assert_eq!(says.lines().next(), Some(line));
    let says = desk.does(steps);
    assert_eq!(
        says,
        "Bass/Slow was already connected to Bass/Filter.cutoff like that"
    );
}

#[test]
fn a_source_that_moves_another_is_also_heard_until_that_is_cut() {
    let mut desk = Desk::new();
    desk.does(bass());
    let says = desk.does(json!([
        {"add": "node", "is": "saw", "name": "Mod", "to": "bass/voice"},
        {"connect": "bass/mod", "to": "bass/saw.tune", "by": "+7 st"}
    ]));
    assert_eq!(desk.goes("Mod"), ["Filter"]);
    let line = "Bass/Mod is also heard by itself. {\"disconnect\": \"bass/mod\", \"from\": \"bass/filter\"} stops that";
    assert_eq!(says.lines().last(), Some(line));
    desk.does(json!([{"disconnect": "bass/mod", "from": "bass/filter"}]));
    assert_eq!(desk.goes("Mod"), [""; 0]);
}

/// The sound goes through a new effect whatever order things are added in.
#[test]
fn the_order_of_the_steps_does_not_matter_to_the_sound() {
    let mut desk = Desk::new();
    let says = desk.does(json!([
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "filter", "to": "bass"},
        {"add": "node", "is": "compressor", "to": "bass"},
        a_box("Voice", "bass"),
    ]));
    assert!(
        says.contains("\n  Sound: Voice → Filter → Compressor → level\n"),
        "{says}"
    );
    // The box goes and another comes.
    let says = desk.does(json!([{"remove": "bass/voice"}]));
    assert!(
        says.starts_with("Removed Bass/Voice, and with it 1 node\n"),
        "{says}"
    );
    assert!(
        says.contains("\nNothing on Bass makes a sound now"),
        "{says}"
    );
    desk.does(json!([a_box("New", "bass")]));
    assert_eq!(desk.goes("New"), ["Filter"]);
    // And a source inside it.
    desk.does(json!([{"add": "node", "is": "filter", "name": "Inner", "to": "bass/new"}]));
    desk.does(json!([
        {"remove": "bass/new saw"},
        {"add": "node", "is": "kick", "to": "bass/new"}
    ]));
    assert_eq!(desk.goes("Kick"), ["Inner"]);
}

/// Whatever was on either side of it is joined, on a track and in a box.
#[test]
fn the_sound_goes_on_where_a_node_is_taken_out() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"add": "node", "is": "compressor", "to": "bass"},
        {"add": "node", "is": "filter", "name": "Tone", "to": "bass"}
    ]));
    let says = desk.does(json!([{"remove": "bass/compressor"}]));
    assert!(says.contains("\n  Sound: Voice → Tone → level\n"), "{says}");
    let says = desk.does(json!([{"remove": "bass/filter"}]));
    assert!(says.contains("\n  In Voice: Saw → out"), "{says}");
    assert!(rms(&desk.hears()) > 0.01);
}

#[test]
fn an_effect_goes_where_after_says() {
    let mut desk = Desk::new();
    desk.does(
        json!([{"add": "track", "name": "Bass"}, a_box("Low", "bass"), a_box("High", "bass")]),
    );
    desk.does(json!([{"add": "node", "is": "filter", "to": "bass", "after": "low"}]));
    assert_eq!(desk.goes("Low"), ["Filter"]);
    assert_ne!(desk.goes("High"), ["Filter"]);
    // Right after the level is before the limiter, which has to be last.
    desk.does(json!([{"add": "node", "is": "compressor", "name": "First", "to": "main", "after": "level"}]));
    assert_eq!(desk.goes("First"), ["Limiter"]);
    desk.does(
        json!([{"add": "node", "is": "gate", "name": "Last", "to": "main", "after": "limiter"}]),
    );
    assert_eq!(desk.goes("Limiter"), ["Last"]);
}

#[test]
fn a_node_that_plays_notes_gets_a_box_and_the_reply_says_how_it_ends() {
    let mut desk = Desk::new();
    let says = desk.does(json!([
        {"add": "track", "name": "Drums"},
        {"add": "node", "is": "kick", "to": "drums"}
    ]));
    assert!(
        says.contains("\nAdded Drums/Kick in a new Notes box, Drums/Notes box\n"),
        "{says}"
    );
    let line = "Drums/Notes box plays a note until it's let go, then fades over 20 ms. A longer release fades it more \
                slowly. If the sound ends by itself, as a kick does, {\"set\": {\"drums/notes box.until\": \"The end\"}} \
                lets it ring out";
    assert_eq!(says.lines().last(), Some(line));
    assert!(
        says.contains("\nDrums has no clip yet, so nothing plays on it\n"),
        "{says}"
    );
    let says = desk.does(json!([{"set": {"drums/notes box.until": "The end"}}]));
    assert_eq!(says, "Drums/Notes box.until is The end. It was Let go");
}

#[test]
fn a_reverb_track_is_fine_with_its_send() {
    let mut desk = Desk::new();
    desk.does(bass());
    let no = desk.refuses(json!([{"add": "track", "name": "Echo"}]));
    let fix = r#"Nothing would come out of Echo. In the same edit, connect another track to it, such as {"connect": "bass", "to": "echo", "by": "-12 dB"}, or add"#;
    assert!(no.starts_with(fix), "{no}");
    // Nor is one with only a control.
    let no = desk.refuses(json!([
        {"add": "track", "name": "Echo"},
        {"add": "node", "is": "lfo", "to": "echo"}
    ]));
    assert!(no.contains("Nothing would come out of Echo"), "{no}");
    // With only effects it can be made first and sent to later.
    let says = desk.does(json!([
        {"add": "track", "name": "Echo"},
        {"add": "node", "is": "filter", "to": "echo"}
    ]));
    let line = r#"Nothing goes into Echo yet, so it's silent. To send a track there: {"connect": "bass", "to": "echo", "by": "-12 dB"}"#;
    assert!(says.lines().any(|one| one == line), "{says}");
    assert!(!says.contains("no clip"), "{says}");
    let send = json!({"connect": "bass", "to": "echo", "by": "-12 dB"});
    let says = desk.does(json!([send]));
    let line = "Bass goes to Echo too, at -12 dB: Bass/Echo.level";
    assert!(says.lines().any(|one| one == line), "{says}");
    assert!(!says.contains("still goes"), "{says}");
    assert_eq!(
        desk.does(json!([send])),
        "Bass was already connected to Echo like that"
    );
    let says = desk.does(json!([{"connect": "bass", "to": "echo", "by": "0 dB", "tap": "before"}]));
    let line =
        "Bass/Echo.level is 0 dB. It was -12 dB. Bass goes to Echo from before its level now";
    assert_eq!(says.lines().next(), Some(line));
    // A group: the plain way goes, and then the send too.
    let says = desk.does(json!([{"disconnect": "bass", "from": "main"}]));
    assert!(
        says.starts_with("Bass doesn't go to Master any more"),
        "{says}"
    );
    let says = desk.does(json!([{"disconnect": "bass", "from": "echo"}]));
    assert!(
        says.starts_with("Bass doesn't go to Echo any more. Its send went with it"),
        "{says}"
    );
    let back = "Bass goes nowhere now, so nobody hears it. {\"connect\": \"bass\", \"to\": \"Master\"} puts it back";
    assert!(says.lines().any(|line| line == back), "{says}");
    let says = desk.does(json!([{"connect": "bass", "to": "main"}]));
    assert_eq!(says.lines().next(), Some("Bass goes to Master"));
}

#[test]
fn what_is_taken_away_is_said_and_one_undo_brings_it_back() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(kick());
    let before = desk.records().clone();
    let says = desk.does(json!([{"remove": "drums"}]));
    assert!(
        says.starts_with("Removed Drums, and with it 2 nodes and 1 clip\n"),
        "{says}"
    );
    let line = "Bass/Compressor has no trigger now, so it follows its own sound";
    assert!(says.lines().any(|one| one == line), "{says}");
    let newest = desk
        .song
        .stage()
        .song()
        .since(0)
        .next_back()
        .unwrap()
        .number;
    let by = By::new(&Who::new("Juniper"), 0, 1);
    desk.song.undo(newest, Ask::person(by)).unwrap();
    assert!(before == *desk.records());
}

/// Reading a track shows all that's on it. What another track sends there isn't part of it, but goes too, so that's told
/// before anything is taken away.
#[test]
fn a_track_somebody_else_made_can_go_once_it_is_read() {
    let mut desk = Desk::new();
    desk.does(bass());
    let theirs = json!([
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "notes", "name": "Hits", "to": "lead", "set": {"rows": [{"name": "low", "note": "C2"}]},
         "inside": [{"is": "saw"}, {"is": "filter"}, {"is": "envelope"}]},
        {"connect": "lead/envelope", "to": "lead/filter.cutoff", "by": "+12 st"},
        {"add": "node", "is": "limiter", "to": "lead"},
        {"add": "clip", "to": "lead", "name": "Riff", "at": "1|1", "loop": "1 bar", "for": "4 bars", "notes": "1|1 C2 1"}
    ]);
    desk.call("Robin", edit, json!({"steps": theirs})).unwrap();
    desk.call("Juniper", look, json!({"at": ["lead"]})).unwrap();
    let says = desk.does(json!([{"remove": "lead"}]));
    assert!(says.starts_with("Removed Lead, and with it "), "{says}");

    let theirs = json!([
        {"add": "track", "name": "Echo"},
        {"add": "node", "is": "filter", "to": "echo"},
        {"connect": "bass", "to": "echo", "by": "-12 dB"}
    ]);
    desk.call("Robin", edit, json!({"steps": theirs})).unwrap();
    desk.call("Juniper", look, json!({"at": ["echo"]})).unwrap();
    let remove = json!({"steps": [{"remove": "echo"}]});
    let no = desk.call("Juniper", edit, remove.clone()).unwrap_err();
    assert!(
        no.starts_with("Someone else changed this") && no.contains("Bass"),
        "{no}"
    );
    desk.call("Juniper", edit, remove).unwrap();
}

/// What an agent wrote as `Ab1` comes back as that, wherever it reads it, and not as `G#1`.
#[test]
fn notes_are_spelled_the_way_the_key_does() {
    let mut desk = Desk::new();
    desk.does(json!([
        {"set": {"song.key": "F minor"}},
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "set": {"lowest": "Ab1"}, "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "bass", "name": "Riff", "at": "1|1", "loop": "1 bar", "for": "4 bars", "notes": "1|1 Ab1 1"}
    ]));
    let read = |desk: &mut Desk| {
        let at = json!({"at": ["bass/voice", "bass/riff"]});
        desk.call("Juniper", look, at).unwrap()
    };
    let says = read(&mut desk);
    assert!(says.contains("lowest Ab1"), "{says}");
    assert!(says.contains("1|1 Ab1 1 v96"), "{says}");
    assert!(!says.contains("G#"), "{says}");
    // In the reply to an edit, and in what the song says happened.
    let says = desk.does(json!([{"set": {"bass/voice.lowest": "Eb1"}}]));
    assert!(says.contains("Eb1") && !says.contains("D#1"), "{says}");
    let song = desk.song.stage().song();
    let title = song.since(0).next_back().unwrap().title.clone();
    assert!(title.contains("Eb1"), "{title}");

    desk.does(json!([{"set": {"song.key": "E minor"}}]));
    let says = read(&mut desk);
    assert!(says.contains("1|1 G#1 1 v96"), "{says}");
}

/// Two filters side by side with nothing in front of them: whatever comes next goes in after both.
#[test]
fn a_new_source_goes_where_all_that_is_left_goes() {
    let mut desk = Desk::new();
    desk.does(json!([
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "inside": [
            {"is": "saw", "name": "Left"}, {"is": "saw", "name": "Right"}, {"is": "level", "name": "Sum"}]},
        {"add": "node", "is": "filter", "name": "Low", "to": "bass", "after": "left"},
        {"add": "node", "is": "filter", "name": "High", "to": "bass", "after": "right"}
    ]));
    for (from, to) in [
        ("Left", "Low"),
        ("Right", "High"),
        ("Low", "Sum"),
        ("High", "Sum"),
    ] {
        assert_eq!(desk.goes(from), [to], "{from}");
    }
    desk.does(json!([
        {"remove": "bass/left"},
        {"remove": "bass/right"},
        {"add": "node", "is": "saw", "name": "New", "to": "bass/voice"}
    ]));
    assert_eq!(desk.goes("New"), ["Sum"]);
}

#[test]
fn a_macro_goes_with_its_connections_and_comes_back_with_them() {
    let mut desk = Desk::new();
    desk.does(bass());
    let says = desk.does(json!([{"add": "macro", "name": "Energy"}]));
    let expected = "\
Added the macro Energy
Macros: Energy 0 %, moves nothing yet";
    assert_eq!(says, expected);
    let energy = desk.id(Kind::Node, "Energy");
    let says =
        desk.does(json!([{"connect": "energy", "to": "bass/filter.cutoff", "by": "+24 st"}]));
    let last = "Energy is at 0 %, so it moves nothing until it's turned up";
    assert_eq!(says.lines().last(), Some(last));
    let before = desk.records().clone();
    let says = desk.does(json!([{"remove": "energy"}]));
    assert!(
        says.contains("It moved ") && says.contains("cutoff"),
        "{says}"
    );
    let filter = desk.id(Kind::Node, "Filter");
    let cutoff = |records: &Records| records.value(filter, "set.cutoff");
    assert_eq!(cutoff(desk.records()), cutoff(&before));
    assert!(desk.records().get(energy).is_none());
    assert!(desk.records().iter().count() < before.iter().count() - 1);
    let newest = desk.song.stage().song().since(0).next_back().unwrap();
    let (newest, me) = (newest.number, By::new(&Who::new("Juniper"), 0, 1));
    desk.song.undo(newest, Ask::person(me)).unwrap();
    assert!(before == *desk.records());
}

/// An envelope, an LFO and a macro add up on one setting.
#[test]
fn a_synth_with_one_knob_for_its_bite() {
    let steps = |bite: &str| {
        json!([
            {"add": "track", "name": "Lead"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "set": {"release": "200 ms"}, "inside": [
                {"is": "saw", "name": "Low"},
                {"is": "saw", "name": "High", "set": {"tune": "0.1 st"}},
                {"is": "filter", "set": {"cutoff": "500 Hz"}},
                {"is": "envelope"},
                {"is": "lfo", "name": "Wobble", "set": {"cycle": "0.5 beats"}}]},
            {"connect": "lead/envelope", "to": "lead/filter.cutoff", "by": "+36 st"},
            {"connect": "lead/wobble", "to": "lead/filter.cutoff", "by": "+5 st"},
            {"add": "macro", "name": "Bite"},
            {"connect": "bite", "to": "lead/filter.cutoff", "by": "+24 st"},
            {"set": {"bite": bite}},
            {"add": "clip", "to": "lead", "name": "Tune", "at": "1|1", "loop": "1 bar", "for": "4 bars",
             "notes": "1|1 C4 1 v100\n1|2.5 Eb4 .5 v90\n1|3 G4 2 v96"}
        ])
    };
    let mut desk = Desk::new();
    let says = desk.does(steps("40 %"));
    let expected = "\
Lead now:
  Sound: Voice → level
  In Voice: Low → Filter → out
  In Voice: High → Filter
  Envelope moves Lead/Filter.cutoff +36 st
  Wobble moves Lead/Filter.cutoff +5 st
Macros: Bite 40 %, moves Lead/Filter.cutoff +24 st";
    assert!(says.contains("\nAdded the macro Bite\n"), "{says}");
    assert!(says.ends_with(expected), "{says}");
    // The knob is heard.
    let mut turned_down = Desk::new();
    turned_down.does(steps("0 %"));
    assert!(desk.hears() != turned_down.hears());
}

/// The track goes, and with it what the macro moved. The macro itself stays.
#[test]
fn a_macro_that_lost_all_it_moved_is_said_to_move_nothing() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"add": "macro", "name": "Energy"},
        {"connect": "energy", "to": "bass/filter.cutoff", "by": "+24 st"},
        {"set": {"energy": "50 %"}}
    ]));
    let says = desk.does(json!([{"remove": "bass"}]));
    assert_eq!(says.lines().last(), Some("Energy moves nothing now"));
}

/// `look` and the replies call it Bass/Echo, so that's what an agent may write.
#[test]
fn a_send_can_be_ended_by_its_own_name_and_nothing_goes_after_it() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"add": "track", "name": "Echo"},
        {"add": "node", "is": "filter", "to": "echo"},
        {"connect": "bass", "to": "echo", "by": "-12 dB"}
    ]));
    let no = desk.refuses(json!([{"add": "node", "is": "filter", "to": "bass", "after": "echo"}]));
    let says =
        "Nothing can go after Echo, because it only sends sound to another track. The sound goes ";
    assert!(no.starts_with(says), "{no}");
    let says = desk.does(json!([{"disconnect": "bass/echo", "from": "echo"}]));
    let first = "Bass doesn't go to Echo any more. Its send went with it";
    assert_eq!(says.lines().next(), Some(first));
}

#[test]
fn two_things_cannot_get_one_name_at_once() {
    let mut desk = Desk::new();
    desk.does(bass());
    let both = json!({"bass/saw.name": "Low", "bass/filter.name": "low"});
    let no = desk.refuses(json!([{"set": both}]));
    assert!(no.contains("Bass already has a node called "), "{no}");
    desk.does(json!([{"set": {"bass/saw.name": "Low", "bass/filter.name": "High"}}]));
}

/// Two slices of a recording, each on a note of its own. The recording is put in the song by hand: agents can't yet.
#[test]
fn lists_are_set_whole() {
    let mut desk = Desk::new();
    let by = || Ask::person(By::new(&Who::new("p1"), 0, 1));
    let ids = desk.song.make_steps(|song| {
        [Kind::Sample, Kind::Entry, Kind::Entry, Kind::Entry].map(|kind| song.new_id(kind))
    });
    let [sample, slices @ ..] = ids;
    let mut steps = vec![Step::make(
        sample,
        [
            ("name", Value::from("Break")),
            ("file", "break.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", 48_000i64.into()),
            ("channels", 1i64.into()),
        ],
    )];
    for (n, slice) in slices.into_iter().enumerate() {
        let at = n as i64 * 16_000;
        let fields = [
            ("in", Value::from(sample)),
            ("list", "slices".into()),
            ("set.at", at.into()),
        ];
        steps.push(Step::make(slice, fields));
    }
    desk.song.edit(steps, by()).unwrap();
    // A slice's number means nothing to an agent that hasn't seen the slices.
    desk.call("Juniper", look, json!({})).unwrap();
    let line = |slice: &str, note: &str| json!({"sample": slice, "lowest": note, "highest": note, "follow": "off"});
    let samples = json!([line("break/1", "C2"), line("break/3", "D2")]);
    let rows = json!([{"name": "low", "note": "C2"}, {"name": "high", "note": "D2"}]);
    desk.does(json!([
        {"add": "track", "name": "Kit"},
        {"add": "node", "is": "notes", "name": "Hits", "to": "kit", "set": {"until": "The end", "rows": rows},
         "inside": [{"is": "sampler", "set": {"samples": samples}}]}
    ]));
    let says = desk.does(json!([{"set": {"kit/sampler.samples": samples}}]));
    assert_eq!(says, "Kit/Sampler.samples was like that already");
    let says = desk.does(json!([{"set": {"kit/sampler.samples": [line("break/2", "C2")]}}]));
    assert_eq!(
        says,
        "Kit/Sampler.samples has 1 entry now. It had 2 entries"
    );
    for (list, says) in [
        (
            json!("break"),
            "Kit/Sampler.samples is a list, set whole. Use [",
        ),
        (
            json!([{"sample": "break/9"}]),
            "There's no slice \"9\" of Break. It has 3 slices",
        ),
        (
            json!([{"sample": "thud"}]),
            "There's no sample called \"thud\". The only sample is Break",
        ),
        (
            json!([line("break/1", "C2"), {"slice": 2}]),
            "Entry 2 of Kit/Sampler.samples has no \"slice\". An entry has sample",
        ),
    ] {
        let no = desk.refuses(json!([{"set": {"kit/sampler.samples": list}}]));
        assert!(no.starts_with(says), "{no}");
    }
    let no = desk.refuses(json!([{"connect": "kit/low", "to": "kit/hits.release", "by": "x2"}]));
    assert!(no.starts_with("\"low\" is a row in Kit/Hits"), "{no}");
}

/// The nodes are asked, not spelled out here, so that a new one with a trigger is one file.
#[test]
fn a_node_with_no_trigger_is_told_which_have_one() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(kick());
    let connect = |to: &str| json!({"connect": "drums/kick", "to": format!("bass/{to}.trigger")});
    let nodes = translator::nodes();
    let have = nodes.all().iter();
    let have = have.filter(|node| node.inputs.contains(&"trigger"));
    let have: Vec<&str> = have.map(|node| node.id).collect();
    assert!(have.contains(&"compressor"), "{have:?}");

    let no = desk.refuses(json!([connect("filter")]));
    let says = no.strip_prefix("Bass/Filter has no trigger. These do: ");
    let says = says.and_then(|rest| rest.strip_suffix(". Nothing was changed."));
    let says = says.unwrap_or_else(|| panic!("{no}"));
    // A long list is cut short: `a, b, then 3 more`.
    let (names, more) = match says.split_once(", then ") {
        Some((names, more)) => (names, more.trim_end_matches(" more").parse().unwrap()),
        None => (says, 0),
    };
    let names = names.replace(" and ", ", ");
    let names: Vec<&str> = names.split(", ").collect();
    assert!(names.iter().all(|name| have.contains(name)), "{no}");
    assert_eq!(names.len() + more, have.len(), "{no}");

    // And each of them does take one.
    for is in have {
        let name = format!("On{is}");
        let says = desk.does(json!([
            {"add": "node", "is": is, "name": name, "to": "bass"},
            connect(&name),
        ]));
        let line = format!("Connected Drums/Kick to Bass/{name}.trigger");
        assert!(says.contains(&line), "{says}");
    }
}

/// Every refusal says what's wrong and what to do, by the names the agent used.
#[test]
fn what_is_refused_says_what_to_do() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(kick());
    desk.does(json!([{"add": "node", "is": "lfo", "name": "Slow", "to": "bass"}]));
    let node = |more: Json| {
        let mut step = json!({"add": "node", "is": "filter", "to": "bass"});
        for (name, to) in more.as_object().unwrap() {
            step[name] = to.clone();
        }
        step
    };
    let connect = |from: &str, to: &str, by: Json| json!({"connect": from, "to": to, "by": by});
    let none = Json::Null;
    for (step, says) in [
        (json!({"add": "track"}), "A new track needs a name. Use"),
        (
            json!({"add": "track", "name": "bass"}),
            "There's already a track called Bass. Use another name",
        ),
        (
            json!({"add": "track", "name": "Pad", "sound": "pad"}),
            "There's no sound called \"pad\". dawai comes with",
        ),
        (
            json!({"add": "track", "name": "Pad", "colour": 2}),
            "An \"add\" step has no \"colour\"",
        ),
        (
            json!({"add": "cable"}),
            "dawai can't add a cable yet. An edit can",
        ),
        (
            json!({"add": "node", "to": "bass"}),
            "A new node needs \"is\". You can add sources: ",
        ),
        (
            json!({"add": "node", "is": "filter"}),
            "A new node needs \"to\", a track or a Notes box. The tracks are",
        ),
        (
            node(json!({"is": "reverb"})),
            "There's no node called \"reverb\". You can add sources: ",
        ),
        (
            node(json!({"is": "mute"})),
            "Every track has its own mute already. Set bass.mute",
        ),
        (
            node(json!({"is": "out"})),
            "Every track has its own out already. Leave this step out",
        ),
        (
            node(json!({"is": "feed"})),
            "A feed is made by connecting. Use",
        ),
        (
            node(json!({"is": "macro"})),
            "A macro is for the whole song, not a track. Use {\"add\": \"macro\", \"name\": \"Bite\"}",
        ),
        (
            json!({"add": "macro"}),
            "A new macro needs a name. Use {\"add\": \"macro\", \"name\": \"Bite\"}",
        ),
        (
            json!({"add": "macro", "name": "bass"}),
            "There's already a track called Bass. Use another name",
        ),
        (
            json!({"add": "macro", "name": "Energy", "to": "bass"}),
            "A macro is for the whole song, so it has no \"to\". Connect it in a later step: {\"connect\": \"energy\", \"to\": \"bass/filter.cutoff\", \"by\": \"+24 st\"}",
        ),
        (
            node(json!({"to": "bass/filter"})),
            "Bass/Filter can't hold nodes. To put one after it, use \"to\": \"bass\", \"after\": \"filter\"",
        ),
        (
            node(json!({"to": "bass/line"})),
            "Bass/Line isn't a track or a Notes box. The tracks are",
        ),
        (
            node(json!({"inside": [{"is": "saw"}]})),
            "Only a Notes box can have \"inside\". Use \"is\": \"notes\"",
        ),
        (
            node(json!({"name": "filter"})),
            "Bass already has a node called Filter. Use another name, or leave it out",
        ),
        (
            node(json!({"name": "Out"})),
            "\"Out\" already means where a track's sound leaves in dawai. Use another name, or leave it out and dawai picks one",
        ),
        (
            node(json!({"name": "C4"})),
            "\"C4\" looks like one of dawai's own ids, a letter and a number. Use another name, or leave it out and dawai picks one",
        ),
        (
            json!({"add": "macro", "name": "Main"}),
            "\"Main\" already means the final mix in dawai. Use another name. Nothing",
        ),
        (
            node(json!({"set": {"freq": 3}})),
            "A filter has no \"freq\". It has kind, cutoff and resonance",
        ),
        (
            node(json!({"is": "notes", "inside": [{"is": "saw", "after": "filter"}]})),
            "A node in \"inside\" has no \"after\". They work in the order you list them. To put one after a single source, \
             leave it out here and add it in a later step, with the box as \"to\" and that source as \"after\"",
        ),
        (
            node(json!({"set": {"cutoff": "30 khz"}})),
            "\"30 khz\" can't be Bass/Filter 2.cutoff. It can be from 20 Hz to 20",
        ),
        (
            node(json!({"is": "limiter", "to": "bass/voice"})),
            "Limiter works on the whole sound, so it can't go in a Notes box. Use \"to\": \"bass\"",
        ),
        (
            node(json!({"is": "notes", "to": "bass/voice"})),
            "A Notes box can't go in another one. Use \"to\": \"bass\", and it's a layer",
        ),
        (
            node(json!({"is": "envelope"})),
            "An envelope follows the notes of a Notes box, so it goes in one. Use \"to\": \"bass/voice\"",
        ),
        (
            node(json!({"is": "envelope", "to": "main"})),
            "An envelope follows the notes of a Notes box, and Master can't have one. Add it to a Notes box on another track",
        ),
        (
            node(json!({"is": "saw", "to": "main"})),
            "Master plays what the tracks send to it. Add a new track instead",
        ),
        (
            node(json!({"is": "notes", "to": "main"})),
            "Master plays what the tracks send to it. Add a new track instead",
        ),
        (
            node(json!({"is": "lfo", "after": "voice"})),
            "LFO is a control, so no sound goes through it",
        ),
        (
            node(json!({"after": "out"})),
            "Nothing comes after out. Leave \"after\" out",
        ),
        (
            node(json!({"after": "slow"})),
            "Nothing can go after Slow, because no sound comes out of it. The sound goes Voice → Compressor → level",
        ),
        (
            node(json!({"after": "chorus"})),
            "There's no \"chorus\" on Bass. The sound goes Voice → Compressor → level",
        ),
        (
            node(json!({"to": "drums", "after": "bass/filter"})),
            "Filter is in Bass/Voice, and \"to\" says Drums. Use \"to\": \"bass/voice\"",
        ),
        (
            json!({"connect": "bass/slow"}),
            "\"connect\" needs \"to\". Name a setting",
        ),
        (
            connect("bass/slow", "bass/filter.resonance", none.clone()),
            "\"connect\" needs \"by\" here: how far Bass/Slow moves Bass/Filter.resonance. Use \"by\": \"+20 %\"",
        ),
        (
            connect("bass/slow", "bass/filter.cutoff", json!("500 Hz")),
            "\"500 Hz\" can't be how far Bass/Filter.cutoff moves. Use \"by\": \"+12 st\"",
        ),
        (
            connect("bass/slow", "bass/filter.cutoff", json!("+3000 st")),
            "\"+3000 st\" is too far for Bass/Filter.cutoff. It can be",
        ),
        (
            connect("bass/slow", "bass/filter.kind", json!(1)),
            "Nothing can move Bass/Filter.kind. Set it: {\"set\": {\"bass/filter.kind\": \"Low\"}}",
        ),
        (
            connect("bass/slow", "bass/filter", none.clone()),
            "Bass/Slow is a control, so it moves a setting. Use \"to\": \"bass/filter.cutoff\"",
        ),
        (
            connect("bass/saw", "drums/body.punch", json!("+5 st")),
            "Bass/Saw is a sound, and can't move Drums/Body.punch. Use an LFO or an envelope. It can move tune and level",
        ),
        (
            connect("bass/envelope", "bass/voice.release", json!("x2")),
            "Envelope is in Bass/Voice, so it can't move Bass/Voice itself",
        ),
        (
            connect("drums/body", "bass/compressor.trigger", none.clone()),
            "Body is in Drums/Kick, and its sound only leaves through that. Use {\"connect\": \"drums/kick\", \"to\": \"bass/compressor.trigger\"}",
        ),
        (
            connect("drums/body", "bass/filter.cutoff", json!("+5 st")),
            "Body is in Drums/Kick, and its sound only leaves through that. Use {\"connect\": \"drums/kick\", \"to\": \"bass/filter.cutoff\", \"by\": \"+5 st\"}",
        ),
        (
            connect("bass", "drums", json!("+12 st")),
            "\"+12 st\" can't be how much a send lets through. It's a level",
        ),
        (
            connect("bass", "main", json!("-6 dB")),
            "Bass already goes to Master in full. Set bass.level, or disconnect it from master first",
        ),
        (
            connect("drums", "bass/compressor", none.clone()),
            "Drums can't go into Bass/Compressor. A track goes to another track, or to a trigger. Use \"to\": \"bass/compressor.trigger\"",
        ),
        (
            connect("drums/kick", "bass/filter", none.clone()),
            "Drums/Kick and Bass/Filter are on different tracks. Only a whole track",
        ),
        (
            connect("drums/kick", "bass", none.clone()),
            "Only a whole track can be sent. Use {\"connect\": \"drums\", \"to\": \"bass\"",
        ),
        (
            connect("bass/saw", "bass/compressor", none.clone()),
            "Saw is in Bass/Voice, and its sound only leaves through that. Use {\"connect\": \"bass/voice\", \"to\": \"bass/compressor\"}",
        ),
        (
            connect("drums/kick", "bass/compressor.trigger", json!("-6 dB")),
            "A trigger has no \"by\". Leave it out, and set Bass/Compressor",
        ),
        (
            json!({"connect": "bass", "to": "drums", "by": "-6 dB", "tap": "raw"}),
            "\"tap\" can't be \"raw\" for a send",
        ),
        (
            json!({"connect": "drums", "to": "bass/compressor.trigger", "tap": "wet"}),
            "\"tap\" can't be \"wet\". It can be \"raw\"",
        ),
        (
            json!({"connect": "drums/kick", "to": "bass/compressor.trigger", "tap": "raw"}),
            "Only a track's send or trigger has a \"tap\". Leave it out",
        ),
        (
            json!({"connect": "bass/filter", "to": "bass/saw"}),
            "No sound can go into Bass/Saw, because it makes its own. To move a setting with it, use \"to\": \"bass/saw.",
        ),
        (
            json!({"connect": "drums", "to": "bass/line"}),
            "Bass/Line is a clip, so nothing connects to it",
        ),
        (
            json!({"connect": "bass/voice", "to": "bass/line"}),
            "Bass/Line is a clip, so nothing connects to it",
        ),
        (
            json!({"disconnect": "bass/envelope"}),
            "\"disconnect\" needs \"from\". Use",
        ),
        (
            json!({"disconnect": "bass/slow", "from": "bass/filter.cutoff"}),
            "Bass/Slow isn't connected to Bass/Filter.cutoff. It goes nowhere",
        ),
        (
            json!({"disconnect": "bass/envelope", "from": "bass/filter.resonance"}),
            "Bass/Envelope isn't connected to Bass/Filter.resonance. It goes to Bass/Filter.cutoff",
        ),
        (
            json!({"remove": "main"}),
            "Master can't be removed, because every track ends there",
        ),
        (
            json!({"remove": "song"}),
            "dawai can't remove a song yet. An edit can",
        ),
        (
            json!({"move": "bass", "to": "drums"}),
            "dawai can only move a clip, a node or a rack. An edit can",
        ),
        (
            json!({"move": "bass/filter"}),
            "Say where Bass/Filter goes. Use \"after\" with the name of what should come before it",
        ),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(
            no.starts_with(says),
            "{step}\n  wanted: {says}\n  got: {no}"
        );
    }
}

/// The song itself refuses this one, and the reply still has the names.
#[test]
fn a_circle_is_named() {
    let mut desk = Desk::new();
    desk.does(json!([{"add": "track", "name": "Bass"}, a_box("Voice", "bass")]));
    desk.does(
        json!([{"add": "track", "name": "Echo"}, {"connect": "bass", "to": "echo", "by": "-6 dB"}]),
    );
    let no = desk.refuses(json!([
        {"set": {"bass.level": "-3 dB"}},
        {"connect": "echo", "to": "bass", "by": "-6 dB"}
    ]));
    let says = "Step 2: This would feed back into itself: ";
    assert!(no.starts_with(says), "{no}");
    assert!(
        no.contains("Bass > Echo") || no.contains("Echo > Bass"),
        "{no}"
    );
}

#[test]
fn a_source_without_notes_is_said_to_sound_all_the_time() {
    let mut desk = Desk::new();
    let line = "Hats/Noise plays no notes, so it sounds all the time. In a Notes box it sounds with each note";
    let says = desk.does(json!([
        {"add": "track", "name": "Hats"},
        {"add": "node", "is": "noise", "to": "hats"}
    ]));
    assert!(says.lines().any(|one| one == line), "{says}");
    assert!(!says.contains("no clip"), "{says}");
    let says = desk.does(json!([
        {"add": "node", "is": "notes", "name": "Closed", "to": "hats", "inside": [{"is": "noise", "name": "Hiss"}]}
    ]));
    assert!(!says.contains("plays no notes"), "{says}");
}

/// What `find` lists, by id.
fn listed(desk: &Desk) -> Vec<String> {
    let list = find(
        desk.records(),
        &[],
        json!({"kind": "node"}).as_object().unwrap(),
    )
    .unwrap();
    let lines = list.lines().filter_map(|line| line.strip_prefix("  "));
    let ids = lines.filter_map(|line| Some(line.split_once(':')?.0.into()));
    ids.collect()
}

/// By its name as well as its id, because `find` takes both. Without a name of its own, that's what it's called.
#[test]
fn a_node_can_be_added_by_the_name_find_knows_it_by() {
    let listed = listed(&Desk::new());
    assert!(!listed.is_empty());
    for node in stage::Found::every_node() {
        // A macro isn't added as a node.
        if node.id == stage::MACRO || !listed.iter().any(|id| id == node.id) {
            continue;
        }
        let mut desk = Desk::new();
        desk.does(json!([
            {"add": "track", "name": "Bass"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "inside": [{"is": "saw", "name": "Buzz"}]}
        ]));
        // What follows notes goes in the box.
        let is_inside = node.takes_notes && !node.holds_nodes;
        let to = if is_inside { "bass/voice" } else { "bass" };
        desk.does(json!([{"add": "node", "is": node.name, "to": to}]));
        let made = match node.id {
            "level" => continue, // a track has one of its own with that name
            _ => desk.id(Kind::Node, node.name),
        };
        assert_eq!(desk.records().value(made, "is"), Some(node.id.into()));
    }
}

/// Or an agent would read about a node, and be refused when it adds it.
#[test]
fn find_lists_what_edit_can_add() {
    let mut desk = Desk::new();
    let mut listed = listed(&desk);
    let no = desk.refuses(json!([{"add": "node", "is": "nothing", "to": "master"}]));
    let (_, all) = no.split_once("You can add ").unwrap();
    let all = all.strip_suffix(". Nothing was changed.").unwrap();
    let sorts = all.split(". ").map(|sort| sort.split_once(": ").unwrap().1);
    let mut can: Vec<&str> = sorts.flat_map(|sort| sort.split(", ")).collect();
    // It's added to the song, and not as a node.
    desk.does(json!([{"add": "macro", "name": "Bite"}]));
    can.push("macro");
    listed.sort();
    can.sort();
    assert_eq!(listed, can);
}

/// On a track it's always written with its track, so it's an ordinary name there.
#[test]
fn a_node_and_a_clip_can_be_called_main() {
    let mut desk = Desk::new();
    desk.does(bass());
    let says = desk.does(json!([
        {"add": "node", "is": "saw", "name": "Main", "to": "bass/voice", "set": {"tune": "0.1 st"}},
        {"set": {"bass/main.tune": "0.2 st"}},
        {"add": "node", "is": "lfo", "name": "Wobble", "to": "bass/voice"},
        {"connect": "bass/wobble", "to": "bass/main.tune", "by": "+1 st"},
        {"add": "node", "is": "filter", "name": "Tone", "to": "bass/voice", "after": "main"}
    ]));
    assert!(says.contains("Bass/Main"), "{says}");
    assert_eq!(desk.goes("Main"), ["Tone"]);
    desk.does(json!([{"set": {"bass/line.name": "Main song"}}]));
    let says = desk.does(json!([
        {"set": {"bass/main.name": "Low"}},
        {"set": {"bass/main song.name": "Main"}},
        {"set": {"main.level": "-1 dB"}}
    ]));
    assert!(
        says.contains("Main song is called Main now") && says.contains("Master.level"),
        "{says}"
    );
    assert_eq!(desk.id(Kind::Clip, "Main").kind(), Kind::Clip);
    desk.refuses(json!([{"set": {"bass.name": "Main"}}]));
}

/// An undo that changed where sound goes shows it as an edit does, and says nothing of each cable.
#[test]
fn an_undo_shows_where_everything_goes_now() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"add": "node", "is": "compressor", "to": "bass"}]));
    let added = desk.newest();
    let says = desk.undoes(None);
    assert!(says.starts_with(&format!("undid #{added}: ")), "{says}");
    assert!(
        says.contains("\nBass now:\n  Sound: Voice → level\n"),
        "{says}"
    );
    assert!(!says.contains("onnected"), "{says}");
    // The same when it's brought back.
    let says = desk.undoes(Some(desk.newest()));
    assert!(
        says.starts_with(&format!("brought back #{added}: ")),
        "{says}"
    );
    assert!(
        says.contains("\nBass now:\n  Sound: Voice → Compressor → level\n"),
        "{says}"
    );
}

/// A send is a node of its own, so that's told too, but nothing of each cable.
#[test]
fn an_undone_send_and_an_undone_connection_of_a_macro_are_gone_from_what_is_shown() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"add": "track", "name": "Echo"},
        {"add": "node", "is": "filter", "to": "echo"},
        {"connect": "bass", "to": "echo", "by": "-12 dB"}
    ]));
    desk.does(json!([{"connect": "bass", "to": "echo", "by": "-6 dB", "tap": "before"}]));
    desk.does(json!([{"disconnect": "bass", "from": "echo"}]));
    let says = desk.undoes(None);
    assert!(!says.contains("onnected"), "{says}");
    let mut lines = says.lines().skip_while(|line| *line != "Bass now:");
    assert_eq!(lines.next(), Some("Bass now:"), "{says}");
    assert!(lines.any(|line| line.contains("Echo")), "{says}");
    let says = desk.undoes(Some(desk.newest()));
    assert!(!says.contains("onnected"), "{says}");
    let mut lines = says.lines().skip_while(|line| *line != "Bass now:");
    assert_eq!(lines.next(), Some("Bass now:"), "{says}");
    assert!(!lines.any(|line| line.contains("Echo")), "{says}");

    desk.does(json!([{"add": "macro", "name": "Energy"}]));
    desk.does(json!([{"connect": "energy", "to": "bass/filter.cutoff", "by": "+24 st"}]));
    let says = desk.undoes(None);
    assert!(says.contains("\nBass now:\n"), "{says}");
    assert!(
        says.contains("\nMacros: Energy 0 %, moves nothing"),
        "{says}"
    );
    assert!(!says.contains("+24 st"), "{says}");
}

/// What nobody would see from the tracks is said too, and an undo of values or notes ends where it did.
#[test]
fn an_undo_says_whats_worth_knowing_only_if_it_changed_what_goes_where() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(kick());
    // Its trigger is taken away, and what's undone is that it came back.
    desk.does(json!([{"disconnect": "drums/kick", "from": "bass/compressor.trigger"}]));
    desk.does(json!([{"connect": "drums/kick", "to": "bass/compressor.trigger"}]));
    desk.does(json!([{"set": {"bass/filter.cutoff": "500 Hz"}}]));
    let says = desk.undoes(None);
    assert!(
        says.ends_with("500 Hz → 300 Hz") && !says.contains("now:"),
        "{says}"
    );
    let says = desk.undoes(None);
    let line = "Bass/Compressor has no trigger now, so it follows its own sound";
    assert!(says.lines().any(|one| one == line), "{says}");
}

/// How loud each bar is, at 120 bpm.
fn bars(sound: &[f32]) -> Vec<f32> {
    sound.chunks(48_000 * 2).map(rms).collect()
}

#[test]
fn a_level_thats_drawn_is_heard_and_read_back_as_it_was_written() {
    let mut desk = Desk::new();
    desk.does(bass());
    let points = "1|1 -48 dB line\n3|1 0 dB hold\n4|1 -48 dB line";
    let says = desk.does(json!([{"curve": "bass.level", "are": points}]));
    let line = "Bass.level in the song: 0 points → 3, with 3 added. It stays at -48 dB from 4|1 on";
    assert_eq!(says, line);
    let loud = bars(&desk.hears());
    assert!(
        loud[0] < loud[2] / 5.0 && loud[3] < loud[2] / 50.0,
        "{loud:?}"
    );
    // What look shows is what edit takes.
    let shown = desk.call("Juniper", look, json!({"at": ["bass.level"]}));
    let shown = shown.unwrap().replace('\u{a0}', " ");
    for point in points.lines() {
        assert!(shown.contains(point), "{shown}");
    }
    let before = desk.records().clone();
    let says = desk.does(json!([{"curve": "bass.level", "are": points}]));
    assert!(says.starts_with("Bass.level had just those points in the song already"));
    assert!(before == *desk.records());
    // A point at the same time is the same point.
    let id =
        |desk: &Desk| -> Vec<Id> { desk.records().of(Kind::Point).map(|(id, _)| id).collect() };
    let ids = id(&desk);
    let says = desk.does(json!([
        {"curve": "bass.level", "are": "1|1 -48 dB\n3|1 -6 dB hold\n4|1 -48 dB"}
    ]));
    assert!(says.contains(": 3 points → 3, with 1 changed."), "{says}");
    assert_eq!(id(&desk), ids);
    let says = desk.does(json!([{"curve": "bass.level", "are": "2|1 -6 dB"}]));
    let says_set = desk.does(json!([{"set": {"bass.level": "-3 dB"}}]));
    let end = "It's automated in the song, and those points are heard there instead. To change those, use `curve`";
    assert!(says_set.ends_with(end), "{says_set}");
    let line = "Bass.level in the song: 3 points → 1, with 1 added and 3 taken out. It's -6 dB all the way";
    assert_eq!(says, line);
    let says = desk.does(json!([{"curve": "bass.level", "are": ""}]));
    assert!(
        says.starts_with("Bass.level has no curve in the song any more. It's "),
        "{says}"
    );
    assert_eq!(desk.records().of(Kind::Curve).count() + id(&desk).len(), 0);
    let says = desk.does(json!([{"curve": "bass.level", "are": ""}]));
    assert!(
        says.starts_with("Bass.level had no curve in the song already. It's "),
        "{says}"
    );
    // The lowest there is has a name of its own, and that's taken too.
    desk.does(json!([{"curve": "bass.level", "are": "1|1 off\n3|1 0 dB"}]));
    let shown = desk.call("Juniper", look, json!({"at": ["bass.level"]}));
    assert!(shown.unwrap().contains("1|1 off"));
}

/// A musician tunes a kick to a note, and what a reply shows of it is taken back as the same.
#[test]
fn a_setting_in_hz_takes_a_note() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(kick());
    let says = desk.does(json!([{"set": {"drums/body.tune": "F1", "bass/filter.cutoff": "Gb3"}}]));
    let lines = [
        "Drums/Body.tune is 43.6535 Hz (F1). It was 50 Hz",
        "Bass/Filter.cutoff is 184.997 Hz (F#3). It was 300 Hz",
    ];
    for line in lines {
        assert!(says.contains(line), "{says}");
    }
    let before = desk.records().clone();
    let says = desk.does(json!([{"set": {"drums/body.tune": "43.6535 Hz (F1)"}}]));
    assert!(says.contains("was 43.6535 Hz (F1) already"), "{says}");
    assert!(before == *desk.records());
    let no = desk.refuses(json!([{"set": {"drums/body.tune": "C-1"}}]));
    assert!(no.contains("It can be from 20 Hz to 2 kHz"), "{no}");
    // The points stay as `edit` takes them.
    desk.does(json!([{"curve": "bass/filter.cutoff", "are": "1|1 a4\n3|1 1 kHz hold"}]));
    let shown = desk.call("Juniper", look, json!({"at": ["bass/filter.cutoff"]}));
    let shown = shown.unwrap().replace('\u{a0}', " ");
    assert!(
        shown.ends_with("\n1|1 440 Hz line\n3|1 1 kHz hold"),
        "{shown}"
    );
}

#[test]
fn a_clip_has_a_curve_of_its_own_in_its_own_bars() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"add": "macro", "name": "Energy"}, {"curve": "energy", "are": "1|1 20 %"}]));
    desk.does(json!([{"curve": "bass/filter.cutoff", "are": "1|1 400 Hz"}]));
    let says = desk.does(json!([
        {"curve": "bass/filter.cutoff", "in": "bass/line", "are": "1|1 200 Hz\n2|1 2 kHz\n3|1 200 Hz"}
    ]));
    let line = "Bass/Filter.cutoff in Bass/Line: 0 points → 3, with 3 added. It stays at 200 Hz from 3|1 on. 1 of them is after its loop ends. While Bass/Line plays, this is heard instead of the curve in the song";
    assert_eq!(says, line);
    let says = desk.does(json!([{"curve": "bass/filter.cutoff", "in": "bass/line", "are": ""}]));
    let line = "Bass/Filter.cutoff has no curve in Bass/Line any more. While that plays, it follows its curve in the song";
    assert_eq!(says, line);
    // Nothing is between two choices, so without a word it holds.
    desk.does(json!([{"curve": "bass/filter.kind", "are": "1|1 High\n2|1 Low"}]));
    let points = desk.records().of(Kind::Point);
    let holds = points.filter(|(_, point)| point.get("then").and_then(Value::text) == Some("hold"));
    assert_eq!(holds.count(), 2);
}

/// #1953: the refusal says it's the switch that can't, and what it points to is taken as it's said.
#[test]
fn a_curve_on_a_switch_is_refused_and_points_to_the_mix() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"add": "node", "is": "drive", "to": "bass"}]));
    let curve = |of: &str| json!([{"curve": of, "are": "1|1 off"}]);
    let says = desk.refuses(curve("bass/drive.on"));
    assert!(
        says.starts_with(
            "The switch Bass/Drive.on can't have a curve. Draw Bass/Drive.mix instead"
        ) && says.contains("still through Bass/Drive.level"),
        "{says}"
    );
    let says = desk.refuses(curve("bass/filter.on"));
    assert!(
        says.contains("Bass/Filter has no mix. These can have a curve: Bass/Filter.kind"),
        "{says}"
    );

    // A rack with two mixes and one device without.
    desk.does(json!([{"add": "node", "is": "echo", "to": "bass"}, {"add": "node", "is": "compressor", "to": "bass"}]));
    desk.does(json!([{"group": ["bass/drive", "bass/echo", "bass/compressor"], "name": "Growl"}]));
    let says = desk.refuses(curve("bass/growl.on"));
    assert!(
        says.contains("Draw Bass/Drive.mix and Bass/Echo.mix instead")
            && says.contains("connect a macro of the rack")
            && says.contains("Bass/Compressor has no mix"),
        "{says}"
    );
    desk.does(json!([
        {"add": "macro", "name": "Dirt", "to": "bass/growl"},
        {"set": {"bass/drive.mix": "0 %", "bass/echo.mix": "0 %"}},
        {"connect": "bass/dirt", "to": "bass/drive.mix", "by": "+100 %"},
        {"connect": "bass/dirt", "to": "bass/echo.mix", "by": "+30 %"},
        {"curve": "bass/dirt", "are": "1|1 0 % hold\n9|1 100 %"}
    ]));
}

#[test]
fn a_curve_that_cant_be_drawn_says_why() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(kick());
    let curve = |are: &str| json!({"curve": "bass/filter.cutoff", "are": are});
    for (step, says) in [
        (
            json!({"curve": "bass/filter.cutoff"}),
            "This doesn't say which points. Use {\"curve\": ",
        ),
        (curve("1|1"), "\"1|1\" has no value. Write one point a line"),
        (
            curve("1|1 line"),
            "\"1|1 line\" has no value. Write one point a line",
        ),
        (curve("x 400 Hz"), "\"x\" isn't a place. Write bar|beat"),
        (
            curve("1|1 30 khz"),
            "\"30 khz\" can't be Bass/Filter.cutoff. It can be from 20 Hz to 20",
        ),
        (
            curve("1|1 400 Hz\n1 500 Hz"),
            "\"1 500 Hz\": there's already a point there. Write one point for each time",
        ),
        (
            json!({"curve": "bass/filter.kind", "are": "1|1 Low line"}),
            "\"1|1 Low line\": Bass/Filter.kind has nothing in between, so it can't be a line",
        ),
        (
            json!({"curve": "bass/filter", "are": ""}),
            "Bass/Filter can't have a curve. These can: Bass/Filter.kind, Bass/Filter.cutoff and Bass/Filter.resonance",
        ),
        (
            json!({"curve": "song.tempo", "are": "1|1 90"}),
            "song.tempo can't have a curve. Only a setting of a node",
        ),
        (
            json!({"curve": "bass/filter.cutoff", "in": "drums/four", "are": "1|1 400 Hz"}),
            "Drums/Four is on Drums, and a clip's curve only moves what's on its own track, so not Bass/Filter.cutoff",
        ),
        (
            json!({"curve": "bass/filter.cutoff", "in": "drums", "are": "1|1 400 Hz"}),
            "Drums is a track. Use the name of a clip",
        ),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.starts_with(says), "{no}");
    }
}

/// A person's point is taken away only by an agent that knows about it.
#[test]
fn a_persons_point_isnt_replaced_without_a_word() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"curve": "bass.level", "are": "1|1 -6 dB\n3|1 0 dB"}]));
    desk.call("Robin", look, json!({})).unwrap();
    desk.call("Robin", look, json!({"at": ["bass.level"]}))
        .unwrap();
    let theirs =
        json!({"steps": [{"curve": "bass.level", "are": "1|1 -6 dB\n2|1 -20 dB\n3|1 0 dB"}]});
    desk.call("Robin", edit, theirs).unwrap();
    let mine = json!([{"curve": "bass.level", "are": "1|1 -9 dB\n3|1 0 dB"}]);
    let no = desk.refuses(mine.clone());
    assert!(
        no.starts_with("Someone else changed this") && no.contains("2|1 -20 dB"),
        "{no}"
    );
    let says = desk.does(mine);
    assert!(
        says.contains("3 points → 2, with 1 taken out and 1 changed"),
        "{says}"
    );
}

#[test]
fn a_node_that_is_swapped_keeps_what_fits_and_says_what_doesnt() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(kick());
    desk.does(json!([{"curve": "bass/compressor.ratio", "are": "1|1 2:1"}]));
    let compressor = desk.id(Kind::Node, "Compressor");
    let says = desk.does(json!([{"swap": "bass/compressor", "is": "gate", "name": "Chop"}]));
    let first = says.lines().next().unwrap();
    assert!(
        first.starts_with("Bass/Compressor is a gate now, called Bass/Chop"),
        "{says}"
    );
    assert!(first.contains("It couldn't keep "), "{says}");
    assert!(first.contains("the curve of ratio in the song"), "{says}");
    assert!(!says.contains("has no trigger now"), "{says}");
    assert_eq!(desk.id(Kind::Node, "Chop"), compressor);
    let records = desk.records();
    assert_eq!(records.of(Kind::Curve).count(), 0);
    let into_it = records.naming_of(compressor, Kind::Cable);
    let triggers = into_it.filter(|id| records.value(*id, "into") == Some("trigger".into()));
    assert_eq!(triggers.count(), 1);
    // One that has no trigger can't follow the kick any more, and that's said once.
    let says =
        desk.does(json!([{"swap": "bass/chop", "is": "filter", "set": {"cutoff": "900 Hz"}}]));
    assert!(says.contains("the trigger from Drums/Kick"), "{says}");
    assert_eq!(says.matches("trigger").count(), 1, "{says}");
    assert!(rms(&desk.hears()) > 0.01);
    let before = desk.records().clone();
    desk.does(json!([{"swap": "bass/saw", "is": "noise"}]));
    desk.undoes(None);
    assert!(before == *desk.records());
}

#[test]
fn a_track_gets_another_instrument_and_keeps_its_effects() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([{"add": "node", "is": "filter", "name": "Tone", "to": "bass"}]));
    let says = desk.does(json!([
        {"swap": "bass", "is": "notes", "name": "Lead", "set": {"release": "90 ms"}, "inside": [{"is": "saw"}, {"is": "envelope"}]},
        {"set": {"bass/tone.cutoff": "2000 Hz"}}
    ]));
    let line = "Bass has another instrument: Bass/Lead, a Notes box with Saw and Envelope in it. Gone with the old one: Bass/Voice. It's no louder than the track was before its swaps: Bass/Saw.level is ";
    assert!(says.starts_with(line), "{says}");
    assert!(
        says.contains("\nBass now:\n  Sound: Lead → Tone → level\n"),
        "{says}"
    );
    assert!(rms(&desk.hears()) > 0.01);
    let says = desk.does(json!([{"swap": "bass", "is": "kick"}]));
    assert!(
        says.starts_with(
            "Bass has another instrument: Bass/Kick, in a new Notes box, Bass/Notes box. Gone"
        ),
        "{says}"
    );
}

/// The new instrument has none of it, and nobody would hear why.
#[test]
fn another_instrument_says_what_the_old_one_moved_and_what_moved_it() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"add": "node", "is": "filter", "name": "Tone", "to": "bass"},
        {"add": "node", "is": "envelope", "name": "Shape", "to": "bass/voice"},
        {"connect": "bass/shape", "to": "bass/tone.cutoff", "by": "+12 st"},
        {"curve": "bass/saw.level", "are": "1|1 -12 dB\n5|1 -6 dB"},
        {"curve": "bass/saw.tune", "are": "1|1 0 st\n2|1 1 st", "in": "bass/line"},
        {"curve": "bass/tone.cutoff", "are": "1|1 400 Hz\n5|1 2 kHz"}
    ]));
    let says = desk
        .does(json!([{"swap": "bass", "is": "notes", "name": "Lead", "inside": [{"is": "saw"}]}]));
    let first = says.lines().next().unwrap();
    assert!(
        first.contains(
            "Gone with the old one: Bass/Voice, and with it the automation of 2 settings. "
        ),
        "{says}"
    );
    assert!(
        first.contains("Bass/Shape no longer moves Bass/Tone.cutoff"),
        "{says}"
    );
    // The one on what stays is still there.
    assert_eq!(desk.records().of(Kind::Curve).count(), 1);
}

#[test]
fn a_swap_that_cant_be_says_what_to_do_instead() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"add": "macro", "name": "Bite"},
        {"add": "node", "is": "filter", "name": "Tone", "to": "bass"}
    ]));
    for (step, says) in [
        (
            json!({"swap": "bass/line", "is": "saw"}),
            "Bass/Line isn't a node or a track",
        ),
        (
            json!({"swap": "bass.level", "is": "saw"}),
            "Bass.level isn't a node or a track",
        ),
        (
            json!({"swap": "bite", "is": "lfo"}),
            "Bite is a macro, and nothing else can take its place",
        ),
        (
            json!({"swap": "bass/filter"}),
            "A new node needs \"is\". You can add sources",
        ),
        (
            json!({"swap": "bass/filter", "is": "saw"}),
            "Bass/Filter is an effect, and a saw is a source. Use one of the same sort: chorus, compressor, delay, drive, echo, eq, filter, gate",
        ),
        (
            json!({"swap": "bass/voice", "is": "kick"}),
            "Bass/Voice is a Notes box, so a kick can't take its place. Swap the track's whole instrument: {\"swap\": \"bass\", \"is\": \"kick\"}",
        ),
        (
            json!({"swap": "bass/saw", "is": "notes"}),
            "Bass/Saw isn't a Notes box, so a Notes box can't take its place",
        ),
        (
            json!({"swap": "bass/filter", "is": "limiter"}),
            "A limiter works on the whole sound, so it can't go in a Notes box. Remove Bass/Filter, and add the new one to \"bass\"",
        ),
        (
            json!({"swap": "bass/filter", "is": "gate", "name": "Tone"}),
            "Bass already has a node called Tone",
        ),
        (
            json!({"swap": "bass/filter", "is": "gate", "inside": []}),
            "\"inside\" is for swapping a track's whole instrument",
        ),
        (
            json!({"swap": "bass", "is": "gate"}),
            "A gate makes no sound by itself, so it can't be the instrument of Bass",
        ),
        (
            json!({"swap": "bass", "is": "notes"}),
            "An empty Notes box makes no sound. Say what goes in it",
        ),
        (
            json!({"swap": "main", "is": "saw"}),
            "Master plays what the tracks send to it. Add a new track instead",
        ),
        (
            json!({"swap": "main/limiter", "is": "saw"}),
            "Master plays what the tracks send to it. Add a new track instead",
        ),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.starts_with(says), "{no}");
    }
}

/// What a person changed on it would go without a word.
#[test]
fn a_swap_that_takes_away_what_someone_else_did_is_refused_once() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.call("Robin", look, json!({})).unwrap();
    let theirs = json!({"steps": [{"set": {"bass/filter.resonance": "60 %"}}]});
    desk.call("Robin", edit, theirs).unwrap();
    let mine = json!([{"swap": "bass/filter", "is": "gate"}]);
    let no = desk.refuses(mine.clone());
    assert!(no.starts_with("Someone else changed this"), "{no}");
    let says = desk.does(mine);
    assert!(says.contains("resonance 60 %"), "{says}");
}

/// What dawai called it by its kind is called by its new kind. A name that someone chose stays.
#[test]
fn a_swapped_node_gets_a_name_that_fits_it() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(json!([
        {"add": "node", "is": "filter", "to": "bass"},
        {"add": "node", "is": "filter", "name": "Filter sweep", "to": "bass"},
        {"add": "node", "is": "gate", "to": "bass"}
    ]));
    let says = desk.does(json!([
        {"swap": "bass/filter 2", "is": "gate"},
        {"swap": "bass/filter sweep", "is": "gate"}
    ]));
    let begins = "Bass/Filter 2 is a gate now, called Bass/Gate 2";
    assert!(says.starts_with(begins), "{says}");
    assert!(says.contains("\nBass/Filter sweep is a gate now"), "{says}");
    assert!(!says.contains("called Bass/Gate 3"), "{says}");
}

/// A Pluck is mostly peak, so its number is high. Noise that holds came in 12 LU louder with a number 6 dB under its own.
#[test]
fn an_agents_new_instrument_is_no_louder_than_the_one_before() {
    for (old, new) in [("pluck", "noise"), ("pluck", "saw"), ("metal_noise", "saw")] {
        let mut desk = Desk::new();
        desk.does(json!([
            {"add": "track", "name": "Lead"},
            {"add": "node", "is": old, "to": "lead"},
            {"add": "clip", "to": "lead", "name": "Line", "at": "1|1", "loop": "1 bar", "notes": "1|1 C4 1 v127"}
        ]));
        let was = loudness(&desk.hears());
        let says = desk.does(json!([{"swap": "lead", "is": new}]));
        let louder = loudness(&desk.hears()) - was;
        println!("{new} for {old}: {louder:+.1} LU. {says}");
        assert!(louder <= 3.0, "{new} for {old} is {louder} LU louder");
    }
}

fn loudness(left: &[f32]) -> f64 {
    let mut meter = measure::Meter::new(dawai::RATE).unwrap();
    let both: Vec<[f32; 2]> = left.iter().map(|sample| [*sample; 2]).collect();
    meter.add(&both);
    meter.finish().loudness.expect("it's heard")
}

/// Something elsewhere hung on the old instrument. What it triggered goes on, and a macro that moved it would go without a word.
#[test]
fn another_instrument_triggers_what_the_old_one_did_and_says_what_a_macro_no_longer_moves() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.does(kick());
    desk.does(json!([
        {"add": "macro", "name": "Bite"},
        {"connect": "bite", "to": "drums/body.tail", "by": "x2"},
        {"connect": "bite", "to": "bass/filter.cutoff", "by": "+12 st"}
    ]));
    let says = desk.does(json!([{"swap": "drums", "is": "noise"}]));
    let lost = ". Bite no longer moves Drums/Body.tail. It's no louder than the track was before its swaps: Drums/Noise.level is ";
    assert!(says.lines().next().unwrap().contains(lost), "{says}");
    // That hears the new one now.
    assert!(!says.contains("has no trigger now"), "{says}");
    let says = desk.call("Robin", look, json!({"at": "bass/compressor"}));
    let says = says.unwrap();
    assert!(says.contains(" triggers Bass/Compressor"), "{says}");

    // One that heard only some of the old sound hears more now, and that's told.
    desk.does(json!([
        {"add": "track", "name": "Kit"}, a_box("Kick", "kit"), a_box("Snare", "kit"),
        {"add": "node", "is": "gate", "to": "bass"},
        {"connect": "kit/kick", "to": "bass/gate.trigger"}
    ]));
    let says = desk.does(json!([{"swap": "kit", "is": "noise"}]));
    let line = "Bass/Gate was triggered by Kick only. That's gone, so all of Kit's new sound triggers it now";
    assert!(says.lines().any(|one| one == line), "{says}");
}

/// An agent is told to use the names a reply gives, so every reply has to give the same one.
#[test]
fn a_setting_is_called_the_same_wherever_it_changed() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.call("Robin", look, json!({})).unwrap();
    for (say, cutoff) in [(None, "500 Hz"), (Some("brighter"), "700 Hz")] {
        let mut theirs = json!({"steps": [{"set": {"bass/filter.cutoff": cutoff}}]});
        if let Some(say) = say {
            theirs["say"] = say.into();
        }
        desk.call("Robin", edit, theirs).unwrap();
    }
    let clip = json!({"say": "longer", "steps": [{"set": {"bass/line.for": "8 bars", "bass.level": "-3 dB"}}]});
    desk.call("Robin", edit, clip).unwrap();
    let says = desk.call("Juniper", look, json!({})).unwrap();
    // The first is told as it was then, though the second came after it.
    for line in [
        ": Bass/Filter.cutoff: 300 Hz → 500 Hz\n",
        ": brighter. Bass/Filter.cutoff: 500 Hz → 700 Hz\n",
        "Bass/Line.for: 4 bars → 8 bars",
        "Bass.level: 0 dB → -3 dB",
    ] {
        assert!(says.contains(line), "no {line} in {says}");
    }
    desk.does(json!([{"set": {"Bass/Filter.cutoff": "900 Hz"}}]));
    let says = desk.undoes(None);
    assert!(
        says.ends_with("\nBass/Filter.cutoff: 900 Hz → 700 Hz"),
        "{says}"
    );
    // The song's own words are for people, and stay.
    let last = desk.song.stage().song().since(0).next_back().unwrap();
    assert_eq!(last.lines, ["Bass Cutoff: 900\u{a0}Hz → 700\u{a0}Hz"]);
}

/// With the first of them gone, the second line could be taken for either.
#[test]
fn two_that_changed_alike_keep_the_songs_words_once_one_is_gone() {
    let mut desk = Desk::new();
    desk.does(json!([
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "inside": [
            {"is": "saw"},
            {"is": "filter", "name": "One", "set": {"cutoff": "300 Hz"}},
            {"is": "filter", "name": "Two", "set": {"cutoff": "300 Hz"}}]}
    ]));
    desk.call("Robin", look, json!({})).unwrap();
    desk.call("Marlow", look, json!({})).unwrap();
    let both = json!({"say": "open", "steps": [{"set": {"bass/one.cutoff": "500 Hz", "bass/two.cutoff": "500 Hz"}}]});
    desk.call("Robin", edit, both).unwrap();
    let says = desk.call("Marlow", look, json!({})).unwrap();
    let line = "open. Bass/One.cutoff: 300 Hz → 500 Hz; Bass/Two.cutoff: 300 Hz → 500 Hz";
    assert!(says.contains(line), "{says}");
    let gone = json!({"steps": [{"remove": "bass/one"}]});
    desk.call("Robin", edit, gone).unwrap();
    let says = desk.call("Juniper", look, json!({})).unwrap();
    let line = "open. Bass One Cutoff: 300 Hz → 500 Hz; Bass Two Cutoff: 300 Hz → 500 Hz";
    assert!(says.contains(line), "{says}");
}

#[test]
fn a_node_can_be_added_switched_off() {
    let mut desk = Desk::new();
    desk.does(json!([
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [
            {"is": "saw"}, {"is": "filter", "name": "Dull", "set": {"on": "off"}}]},
        {"add": "node", "is": "filter", "to": "lead", "set": {"on": "off", "cutoff": "400 Hz"}}
    ]));
    for name in ["lead/filter", "lead/dull"] {
        let says = desk.call("Juniper", look, json!({"at": [name]})).unwrap();
        assert!(says.contains(", switched off"), "{says}");
    }
}

#[test]
fn a_name_in_set_wins_over_the_one_beside_it() {
    let mut desk = Desk::new();
    let says = desk.does(json!([
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "set": {"name": "Reed"}, "inside": [{"is": "saw"}]}
    ]));
    assert!(
        says.contains("Lead/Reed") && !says.contains("Lead/Voice"),
        "{says}"
    );
}

#[test]
fn a_private_try_is_neither_in_the_song_nor_heard_until_it_is_applied() {
    let mut desk = Desk::new();
    desk.does(bass());
    desk.song.play().unwrap();
    desk.goes_on(1);
    let before = desk.records().clone();
    let (newest, sound) = (desk.newest(), desk.song.stage().sound().clone());
    let steps = json!([
        {"set": {"bass/filter.cutoff": "2 kHz"}},
        {"add": "clip", "to": "bass", "name": "Reply", "at": "5|1", "loop": "1 bar", "for": "4 bars", "notes": "1|1 C3 1"}
    ]);
    let tries = json!({"try": "brighter", "steps": steps});
    let said = desk.call("Juniper", edit, tries).unwrap();
    assert!(
        said.starts_with("Your try \"brighter\" has 1 edit now."),
        "{said}"
    );
    desk.goes_on(2);
    assert!(before == *desk.records());
    assert!(sound == *desk.song.stage().sound());
    assert_eq!(
        (desk.newest(), desk.song.stage().waiting().len()),
        (newest, 0)
    );
    let outline = desk.call("Juniper", look, json!({})).unwrap();
    assert!(outline.contains("\"brighter\" (1 edit)"), "{outline}");
    let others = desk.call("Robin", look, json!({})).unwrap();
    assert!(!others.contains("brighter"), "{others}");

    // It lands on a bar like any edit.
    let said = desk
        .call("Juniper", edit, json!({"apply": "brighter"}))
        .unwrap();
    assert!(said.contains(" lands at bar "), "{said}");
    assert!(sound == *desk.song.stage().sound());
    desk.goes_on(1);
    assert!(*desk.records() == *desk.song.stage().sound());
    assert_eq!(
        desk.records().name(desk.id(Kind::Clip, "Reply")),
        Some("Reply")
    );
}

/// Somebody puts an effect in the place of the one a try takes away, before it, after it, beside it, or nothing at all.
/// Applying the try is never louder: with the straight way beside theirs, the bass came out up to twice as loud.
#[test]
fn a_try_never_goes_past_what_a_person_put_in_its_place() {
    let tone = |name: &str, after: &str| {
        // As good as open, so that what goes past it adds up.
        json!({"add": "node", "is": "filter", "name": name, "to": "bass", "after": after, "set": {"cutoff": "20 kHz"}})
    };
    let cut = |from: &str, to: &str| json!({"disconnect": from, "from": to});
    let join = |from: &str, to: &str| json!({"connect": from, "to": to});
    let (voice, old, dark) = ("bass/voice", "bass/tone", "bass/dark");
    let gone = json!({"remove": old});
    // One that removes the effect, and two that go past it and leave one of its connections.
    let tries = [
        vec![gone.clone()],
        vec![cut(voice, old), join(voice, "bass")],
        vec![cut(old, "bass"), join(voice, "bass")],
    ];
    let robins = [
        vec![],
        vec![gone, tone("Dark", "voice")],
        vec![tone("Dark", "voice")],
        vec![tone("Dark", "tone")],
        // Another way past the old effect, which keeps its way in, or its way out.
        vec![tone("Dark", "tone"), cut(old, dark), join(voice, dark)],
        vec![tone("Dark", "voice"), cut(dark, old), join(dark, "bass")],
    ];
    for steps in tries {
        // As one edit, and as two in either order.
        let mut ways = vec![vec![json!(steps)]];
        if let [one, two] = &steps[..] {
            ways.push(vec![json!([one]), json!([two])]);
            ways.push(vec![json!([two]), json!([one])]);
        }
        let all = ways
            .iter()
            .flat_map(|way| robins.iter().map(move |robin| (way, robin)));
        for (tried, robin) in all {
            let mut desk = Desk::new();
            desk.does(bass());
            desk.does(json!([tone("Tone", "voice")]));
            for steps in tried {
                let tried = json!({"try": "a", "steps": steps});
                desk.call("Juniper", edit, tried).unwrap();
            }
            for step in robin {
                desk.call("Robin", look, json!({})).unwrap();
                let steps = json!({"steps": [step]});
                desk.call("Robin", edit, steps).unwrap();
            }
            desk.call("Juniper", look, json!({})).unwrap();
            let before = desk.records().clone();
            let applied = desk.call("Juniper", edit, json!({"apply": "a"}));
            if applied.is_err() {
                assert!(!robin.is_empty(), "{tried:?}: {applied:?}");
                assert!(before == *desk.records());
                continue;
            }
            // Only what went in can be louder, and rendering takes long.
            let after = rms(&desk.hears());
            desk.call("Juniper", undo, json!({})).unwrap();
            let before = rms(&desk.hears());
            assert!(before > 0.01);
            let louder = 20.0 * (after / before).log10();
            let said = format!("{louder} dB louder, {tried:?}, {robin:?}: {applied:?}");
            assert!(louder.abs() < 1.0, "{said}");
            assert!(robin.is_empty(), "{said}");
        }
    }
}

/// A Saw that kept a Pluck's level would be far louder. A level the agent gives is its own.
#[test]
fn a_source_an_agent_puts_in_the_place_of_another_is_no_louder() {
    let level = |desk: &Desk| {
        let id = desk.id(Kind::Node, "Source");
        let level = desk.records().value(id, "set.level");
        level.and_then(|level| level.number()).unwrap()
    };
    let mut desk = Desk::new();
    desk.does(json!([
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "pluck", "name": "Source", "to": "lead", "set": {"level": "-3.5 dB"}}]));
    let says = desk.does(json!([{"swap": "lead/source", "is": "saw"}]));
    assert!((level(&desk) - -25.1).abs() < 0.01, "{}", level(&desk));
    assert!(says.contains("Lead/Source.level is -25.1 dB now"), "{says}");
    desk.undoes(None);
    assert_eq!(level(&desk), -3.5);
    let says = desk.does(json!([{"swap": "lead/source", "is": "saw", "set": {"level": "-12 dB"}}]));
    assert_eq!(level(&desk), -12.0);
    assert!(!says.contains("no louder than before"), "{says}");
    // A curve moves all the same, or it would still play the Saw at the Pluck's number.
    desk.undoes(None);
    desk.does(json!([{"curve": "lead/source.level", "are": "1|1 -3.5 dB"}]));
    let says = desk.does(json!([{"swap": "lead/source", "is": "saw", "set": {"level": "-12 dB"}}]));
    assert_eq!(level(&desk), -12.0);
    let records = desk.records();
    let (_, point) = records.of(Kind::Point).next().unwrap();
    let value = point.get("value").and_then(|value| value.number()).unwrap();
    assert!((value - -25.1).abs() < 0.01, "{value}");
    assert!(
        says.contains("1 point of its level's curves moved too"),
        "{says}"
    );
    // Nor can the number go down if it's off until something lifts it, so the lift does.
    desk.does(json!([
        {"add": "track", "name": "Keys"},
        {"add": "node", "is": "notes", "name": "Box", "to": "keys",
         "inside": [{"is": "pluck"}, {"is": "envelope"}]},
        {"set": {"keys/pluck.level": "-60 dB"}},
        {"connect": "keys/envelope", "to": "keys/pluck.level", "by": "+50 dB"}]));
    let says = desk.does(json!([{"swap": "keys/pluck", "is": "saw"}]));
    assert!(
        says.contains("What lifts its level lifts it less now"),
        "{says}"
    );
}
