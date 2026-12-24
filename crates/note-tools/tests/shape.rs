//! What every tool shares, with the real tools and some made up for a test.
use note_tools::*;
use song::random::Dice;
use song::{By, Id, Kind, Nodes, Records, Song, Step, Value, Who};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use time::Ticks;

/// A note's start, length, pitch and velocity.
type Plain = (i64, i64, i64, i64);

const BAR: i64 = 3_840;

struct Tried {
    song: Song,
    clip: Id,
    /// In the order they were given, so the first is the oldest.
    notes: Vec<Id>,
}

fn me() -> By {
    By::new(&Who::new("me"), 0, 1)
}

fn time(ticks: i64) -> Value {
    Value::Time(Ticks(ticks))
}

fn make(id: Id, clip: Id, (at, len, pitch, vel): Plain) -> Step {
    let fields = [
        ("in", clip.into()),
        ("at", time(at)),
        ("len", time(len)),
        ("pitch", pitch.into()),
        ("vel", vel.into()),
    ];
    Step::make(id, fields)
}

/// A clip that goes round every bar, with these notes in it.
fn tried(notes: &[Plain]) -> Tried {
    let mut song = Song::new(Arc::new(Nodes::new(vec![])));
    let (track, mut steps) = song.new_track("Bass", 1, 1.0);
    let clip = song.new_id(Kind::Clip);
    let fields = [
        ("in", track.into()),
        ("name", "Line".into()),
        ("loop", time(BAR)),
        ("from", time(0)),
        ("at", time(0)),
        ("for", time(4 * BAR)),
    ];
    steps.push(Step::make(clip, fields));
    let ids: Vec<Id> = notes.iter().map(|_| song.new_id(Kind::Note)).collect();
    steps.extend(
        ids.iter()
            .zip(notes)
            .map(|(id, note)| make(*id, clip, *note)),
    );
    song.edit(steps, me()).unwrap();
    Tried {
        song,
        clip,
        notes: ids,
    }
}

fn plain(records: &Records, clip: Id) -> BTreeMap<Id, Plain> {
    let read = |id| {
        let time = |field| records.value(id, field).unwrap().time().unwrap().0;
        let whole = |field| records.value(id, field).unwrap().whole().unwrap();
        (id, (time("at"), time("len"), whole("pitch"), whole("vel")))
    };
    records.naming_of(clip, Kind::Note).map(read).collect()
}

fn tool(name: &str) -> &'static Tool {
    Tool::find(name).unwrap()
}

fn semitones(by: i64) -> [(&'static str, Value); 1] {
    [("semitones", by.into())]
}

impl Tried {
    fn transpose(&self, which: &Which, by: i64) -> Result<Shaped, Refusal> {
        let settings = semitones(by);
        shape(
            self.song.records(),
            self.clip,
            which,
            tool("transpose"),
            &settings,
        )
    }

    /// Does the steps, and gives the notes as they are then.
    fn does(&mut self, shaped: Shaped) -> Vec<Plain> {
        self.song.edit(shaped.steps, me()).unwrap();
        self.plain()
    }

    fn plain(&self) -> Vec<Plain> {
        plain(self.song.records(), self.clip)
            .into_values()
            .collect()
    }
}

/// A tool only for a test. Its settings are transpose's.
fn made_up(change: fn(&Given, &mut [Note])) -> Tool {
    Tool {
        change,
        ..tool("transpose").clone()
    }
}

#[test]
fn every_file_is_a_tool_with_a_name_help_and_settings_that_fit() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/all");
    let files = std::fs::read_dir(folder).unwrap();
    let files = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    let files: BTreeSet<String> = files.filter(|file| !file.starts_with('.')).collect();
    let listed = tools().iter().map(|tool| format!("{}.rs", tool.id));
    assert_eq!(files, listed.collect::<BTreeSet<_>>());
    assert!(
        ["transpose", "octave_up", "octave_down"]
            .iter()
            .all(|id| tools().iter().any(|tool| tool.id == *id))
    );

    let t = tried(&[(250, 240, 60, 100), (1_210, 240, 64, 90)]);
    for tool in tools() {
        assert!(
            !tool.name.is_empty() && tool.help.ends_with('.'),
            "{}",
            tool.id
        );
        let found = [tool.id, tool.name, &tool.name.to_uppercase()].map(Tool::find);
        assert!(found.iter().all(|found| found.unwrap().id == tool.id));
        assert_eq!(tool.amount.is_some(), tool.example.is_some(), "{}", tool.id);
        if let Some((id, value)) = tool.amount.zip(tool.example.clone()) {
            let example = shape(t.song.records(), t.clip, &Which::All, tool, &[(id, value)]);
            assert!(
                example.unwrap().changed > 0,
                "{}: its example does nothing",
                tool.id
            );
        }
        for setting in &tool.settings {
            assert!(!setting.name.is_empty() && setting.help.ends_with('.'));
            // Its start is written so that it's read back, which also shows that it may be that.
            let of_song = setting.of_song();
            let written = setting.written(&setting.start);
            assert_eq!(
                of_song.read(&written),
                Ok(setting.start.clone()),
                "{}",
                tool.id
            );
            let settings = [(setting.id, setting.start.clone())];
            shape(t.song.records(), t.clip, &Which::All, tool, &settings).unwrap();
        }
        // Whether it changes pitch is as it says.
        let mut tries = vec![vec![]];
        for setting in &tool.settings {
            if let Hold::Whole { low, high } = setting.holds {
                tries.extend([low, high].map(|n| vec![(setting.id, Value::Whole(n))]));
            }
        }
        let changes = tries.iter().any(|settings| {
            let shaped = shape(t.song.records(), t.clip, &Which::All, tool, settings).unwrap();
            let is_pitch =
                |step: &Step| matches!(step, Step::Set { field, .. } if field == "pitch");
            shaped.steps.iter().any(is_pitch)
        });
        assert_eq!(changes, tool.changes_pitch, "{}", tool.id);
    }
}

#[test]
fn settings_are_read_and_written_with_their_unit() {
    let by = tool("transpose").setting("semitones").unwrap().of_song();
    for text in ["+12 st", "12", "12st", " +12 ST ", "12\u{a0}st"] {
        assert_eq!(by.read(text), Ok(12i64.into()), "{text}");
    }
    assert_eq!(
        [-3.0, 0.0, 12.0].map(|x| by.written.write(x)),
        ["-3 st", "0 st", "+12 st"]
    );
    assert_eq!(by.read("-3 st"), Ok((-3i64).into()));
    let setting = tool("transpose").setting("semitones").unwrap();
    assert_eq!(setting.range(), "-48 st to +48 st");
    let can = "It can be from -48 st to +48 st in whole numbers";
    for text in ["49", "1.5", "12 dB", "", "inf"] {
        assert_eq!(by.read(text), Err(can.into()), "{text}");
    }
}

#[test]
fn a_choice_and_a_switch_say_what_they_can_be() {
    let one = tool("transpose").setting("semitones").unwrap();
    let kind = |holds, start| Setting {
        holds,
        start,
        ..one.clone()
    };
    let choice = kind(Hold::Choice(&["Down", "Up", "Both"]), "Up".into());
    assert_eq!(choice.range(), "Down, Up or Both");
    assert_eq!(choice.written(&choice.start), "Up");
    let switch = kind(Hold::Switch, true.into());
    assert_eq!(switch.range(), "on or off");
    assert_eq!(switch.written(&switch.start), "on");
}

#[test]
fn a_chord_with_an_octave_in_it_moves_through_itself_and_loses_nothing() {
    let mut t = tried(&[(0, 960, 48, 100), (0, 960, 60, 90), (0, 960, 72, 80)]);
    let before = t.song.records().clone();
    let shaped = shape(
        t.song.records(),
        t.clip,
        &Which::All,
        tool("octave_up"),
        &[],
    )
    .unwrap();
    assert_eq!(
        (shaped.given, shaped.changed, &shaped.went),
        (3, 3, &vec![])
    );
    let after = [(0, 960, 60, 100), (0, 960, 72, 90), (0, 960, 84, 80)];
    assert_eq!(t.does(shaped), after);
    let ids: Vec<Id> = plain(t.song.records(), t.clip).into_keys().collect();
    assert_eq!(ids, t.notes, "they're the same notes");
    let last = t.song.since(0).next_back().unwrap().number;
    t.song.undo(last, me()).unwrap();
    assert!(*t.song.records() == before);
    let down = shape(
        t.song.records(),
        t.clip,
        &Which::All,
        tool("Octave down"),
        &[],
    );
    assert_eq!(t.does(down.unwrap())[0], (0, 960, 36, 100));
}

#[test]
fn it_takes_all_the_notes_a_stretch_or_chosen_ones() {
    let notes = [
        (0, 240, 60, 100),
        (960, 240, 60, 100),
        (1_920, 240, 60, 100),
    ];
    let pitches = |which: &Which| {
        let mut t = tried(&notes);
        let shaped = t.transpose(which, 5).unwrap();
        let given = shaped.given;
        let pitches = t.does(shaped).into_iter().map(|note| note.2);
        (given, pitches.collect::<Vec<_>>())
    };
    assert_eq!(pitches(&Which::All), (3, vec![65, 65, 65]));
    // From the first to just before the last.
    let stretch = Which::Stretch(Ticks(960), Ticks(1_920));
    assert_eq!(pitches(&stretch), (1, vec![60, 65, 60]));
    let ids = tried(&notes).notes;
    let twice = Which::Chosen(vec![ids[2], ids[0], ids[2]]);
    assert_eq!(pitches(&twice), (2, vec![65, 60, 65]));
}

#[test]
fn a_note_that_does_not_change_gets_no_step() {
    let t = tried(&[(0, 240, 60, 100), (960, 240, 62, 100)]);
    let still = Shaped {
        given: 2,
        ..Shaped::default()
    };
    assert_eq!(t.transpose(&Which::All, 0), Ok(still));
    let only_low = made_up(|_, notes| notes[0].vel = 50);
    let shaped = shape(t.song.records(), t.clip, &Which::All, &only_low, &[]).unwrap();
    assert_eq!(shaped.steps, [Step::set(t.notes[0], "vel", 50i64)]);
    assert_eq!((shaped.given, shaped.changed), (2, 1));
}

#[test]
fn a_pitch_no_note_can_have_refuses_all_of_it() {
    let t = tried(&[
        (0, 240, 60, 100),
        (960, 240, 120, 100),
        (1_920, 240, 127, 100),
    ]);
    let refused = |by| t.transpose(&Which::All, by).unwrap_err();
    let high = refused(8);
    assert_eq!(
        high,
        Refusal::OutOfRange {
            too_high: 2,
            too_low: 0
        }
    );
    assert_eq!(
        high.to_string(),
        "Two notes would be too high. Nothing was changed."
    );
    let one = "One note would be too high. Nothing was changed.";
    assert_eq!(refused(1).to_string(), one);
    let t = tried(&[(0, 240, 0, 100), (960, 240, 60, 100)]);
    let low = t.transpose(&Which::All, -1).unwrap_err();
    assert_eq!(
        low,
        Refusal::OutOfRange {
            too_high: 0,
            too_low: 1
        }
    );
    // To the very ends is fine.
    let t = tried(&[(0, 240, 12, 100), (960, 240, 115, 100)]);
    for name in ["octave_up", "octave_down"] {
        shape(t.song.records(), t.clip, &Which::All, tool(name), &[]).unwrap();
    }
}

#[test]
fn a_chosen_note_stays_where_it_lands_on_another() {
    // The other is longer, louder and older, and still goes.
    let mut t = tried(&[(0, 960, 62, 127), (0, 240, 60, 10)]);
    let shaped = t.transpose(&Which::Chosen(vec![t.notes[1]]), 2).unwrap();
    assert_eq!(shaped.went, [t.notes[0]]);
    assert_eq!((shaped.given, shaped.changed), (1, 1));
    assert_eq!(t.does(shaped), [(0, 240, 62, 10)]);
}

#[test]
fn of_two_given_notes_the_longer_stays_then_the_louder_then_the_older() {
    let together = made_up(|_, notes| notes.iter_mut().for_each(|note| note.pitch = 60));
    for (first, second, stays) in [
        ((240, 127), (480, 1), 1),
        ((480, 1), (240, 127), 0),
        ((240, 90), (240, 91), 1),
        ((240, 91), (240, 90), 0),
        ((240, 90), (240, 90), 0),
    ] {
        // Whichever is lower, so whichever comes first.
        for pitches in [(50, 70), (70, 50)] {
            let notes = [
                (0, first.0, pitches.0, first.1),
                (0, second.0, pitches.1, second.1),
            ];
            let mut t = tried(&notes);
            let shaped = shape(t.song.records(), t.clip, &Which::All, &together, &[]).unwrap();
            assert_eq!(shaped.went, [t.notes[1 - stays]]);
            // The one that goes is only removed.
            assert_eq!(shaped.steps.len(), 2);
            assert!(shaped.steps.contains(&Step::Remove(t.notes[1 - stays])));
            let (_, len, _, vel) = notes[stays];
            assert_eq!(t.does(shaped), [(0, len, 60, vel)]);
        }
    }
}

#[test]
fn it_works_halfway_through_an_edit_where_two_notes_have_one_place() {
    let mut t = tried(&[(0, 240, 60, 100), (0, 240, 62, 100), (960, 240, 60, 100)]);
    let [first, second, third] = [0, 1, 2].map(|n| t.notes[n]);
    let mut draft = t.song.draft();
    draft.step(Step::set(first, "pitch", 62i64)).unwrap();
    let up = semitones(1);
    let shaped = |which| shape(draft.records(), t.clip, &which, tool("transpose"), &up).unwrap();
    // Neither was given to the tool, so that's for the edit to refuse.
    let other = shaped(Which::Chosen(vec![third]));
    assert_eq!(other.went, []);
    // One of them moves away.
    assert_eq!(shaped(Which::Chosen(vec![second])).went, []);
    // Both move, and the older stays.
    assert_eq!(shaped(Which::All).went, [second]);
    let still = semitones(0);
    let stays = shape(
        draft.records(),
        t.clip,
        &Which::Chosen(vec![second]),
        tool("transpose"),
        &still,
    );
    assert_eq!(stays.unwrap().went, [first], "the one that was given stays");
}

#[test]
fn no_tool_can_make_a_note_that_is_not_heard_or_not_allowed() {
    let wild = made_up(|_, notes| {
        for (note, at) in notes.iter_mut().zip([-1, BAR, BAR - 1, i64::MAX]) {
            (note.at, note.len, note.vel) = (Ticks(at), Ticks(i64::MIN), i64::MAX);
        }
    });
    let mut t = tried(&[
        (0, 240, 60, 100),
        (960, 240, 60, 100),
        (1_920, 240, 60, 100),
        // It starts after the loop's end, so it isn't heard now either.
        (BAR + 240, 240, 60, 100),
    ]);
    let shaped = shape(t.song.records(), t.clip, &Which::All, &wild, &[]).unwrap();
    let after = [
        (0, 1, 60, 127),
        (960, 1, 60, 127),
        (BAR - 1, 1, 60, 127),
        (BAR + 240, 1, 60, 127),
    ];
    assert_eq!(t.does(shaped), after);
}

#[test]
fn it_says_why_it_does_nothing() {
    let t = tried(&[(0, 240, 60, 100)]);
    let refused = |clip, which: &Which, settings: &[(&str, Value)]| {
        shape(t.song.records(), clip, which, tool("transpose"), settings).unwrap_err()
    };
    let none = Id::new(Kind::Note, 999);
    assert_eq!(
        refused(t.notes[0], &Which::All, &[]),
        Refusal::NotAClip(t.notes[0])
    );
    let gone = Id::new(Kind::Clip, 999);
    assert_eq!(refused(gone, &Which::All, &[]), Refusal::NotAClip(gone));
    let later = Which::Stretch(Ticks(1), Ticks(BAR));
    assert_eq!(refused(t.clip, &later, &[]), Refusal::NoNotes);
    assert_eq!(
        refused(t.clip, &Which::Chosen(vec![]), &[]),
        Refusal::NoNotes
    );
    let chosen = Which::Chosen(vec![t.notes[0], none]);
    assert_eq!(
        refused(t.clip, &chosen, &[]),
        Refusal::NotInTheClip(vec![none])
    );

    let one = || ("semitones", Value::Whole(1));
    let all = &Which::All;
    let twice = refused(t.clip, all, &[one(), one()]);
    assert_eq!(twice, Refusal::SetTwice("semitones"));
    let unknown = refused(t.clip, all, &[("cents", Value::Whole(1))]);
    let says = "There's no setting cents. It has semitones. Nothing was changed.";
    assert_eq!(unknown.to_string(), says);
    let says = "semitones: It can be from -48 st to +48 st in whole numbers. Nothing was changed.";
    for wrong in [
        Value::Whole(49),
        Value::Whole(-49),
        Value::Number(1.0),
        "1".into(),
    ] {
        assert_eq!(
            refused(t.clip, all, &[("semitones", wrong)]).to_string(),
            says
        );
    }
    let octave = shape(t.song.records(), t.clip, all, tool("octave_up"), &[one()]);
    let says = "There's no setting semitones. It has none. Nothing was changed.";
    assert_eq!(octave.unwrap_err().to_string(), says);
}

/// Whatever the notes, the edit is valid, says what it did, and one undo takes it all back.
#[test]
fn random_clips_stay_valid_and_undo_is_exact() {
    // Squeezes a clip into few places, so that many notes land on each other.
    let squeeze = made_up(|_, notes| {
        for note in notes {
            note.at = Ticks(note.at.0 / 960 * 960);
            note.pitch = 60 + note.pitch % 3;
        }
    });
    let (mut went, mut refused) = (0, 0);
    for seed in 1..=300 {
        let mut dice = Dice::new(seed);
        let mut places = BTreeMap::new();
        for _ in 0..dice.whole(1, 40) {
            let off = if dice.one_in(3) {
                dice.whole(1, 479)
            } else {
                0
            };
            let place = (dice.whole(0, 9) * 480 + off, dice.whole(30, 100));
            places.insert(place, (dice.whole(1, 960), dice.whole(1, 127)));
        }
        let notes = places
            .iter()
            .map(|((at, pitch), (len, vel))| (*at, *len, *pitch, *vel));
        let mut t = tried(&notes.collect::<Vec<_>>());
        let which = match dice.whole(1, 3) {
            1 => Which::All,
            2 => {
                let from = dice.whole(0, BAR);
                Which::Stretch(Ticks(from), Ticks(from + dice.whole(1, BAR)))
            }
            _ => Which::Chosen(t.notes.iter().copied().filter(|_| dice.one_in(2)).collect()),
        };
        let by = semitones(dice.whole(-48, 48));
        let picked = dice.pick(tools()).unwrap();
        let random: Vec<(&str, Value)> = picked
            .settings
            .iter()
            .map(|setting| {
                let value = match setting.holds {
                    Hold::Whole { low, high } => Value::Whole(dice.whole(low, high)),
                    Hold::Choice(all) => (*dice.pick(all).unwrap()).into(),
                    ref other => panic!("no random {other:?}"),
                };
                (setting.id, value)
            })
            .collect();
        let (tool, settings) = match dice.whole(1, 3) {
            1 => (&squeeze, &[][..]),
            2 => (picked, &random[..]),
            _ => (tool("transpose"), &by[..]),
        };
        let before = t.song.records().clone();
        let old = plain(&before, t.clip);
        let shaped = match shape(&before, t.clip, &which, tool, settings) {
            Ok(shaped) => shaped,
            Err(Refusal::NoNotes | Refusal::OutOfRange { .. }) => {
                refused += 1;
                continue;
            }
            Err(other) => panic!("seed {seed}: {other}"),
        };
        assert_eq!(
            shape(&before, t.clip, &which, tool, settings),
            Ok(shaped.clone()),
            "seed {seed}"
        );
        let done = t.song.edit(shaped.steps.clone(), me());
        let done = done.unwrap_or_else(|refusal| panic!("seed {seed}: {refusal}"));
        let new = plain(t.song.records(), t.clip);
        let gone = old.keys().filter(|id| !new.contains_key(id));
        assert_eq!(
            gone.copied().collect::<Vec<_>>(),
            shaped.went,
            "seed {seed}"
        );
        let changed = new.iter().filter(|(id, note)| old[id] != **note).count();
        assert_eq!(changed, shaped.changed, "seed {seed}");
        went += shaped.went.len();
        if let Some(number) = done {
            t.song.undo(number, me()).unwrap();
            assert!(*t.song.records() == before, "seed {seed}");
        }
    }
    assert!(went > 100 && refused > 10, "{went} went, {refused} refused");
}

/// Does one tool to all the notes, or to some, and gives the notes as they are then.
fn run(t: &mut Tried, which: &Which, id: &str, settings: &[(&str, Value)]) -> Vec<Plain> {
    let shaped = shape(t.song.records(), t.clip, which, tool(id), settings).unwrap();
    t.does(shaped)
}

fn starts(notes: &[Plain]) -> Vec<i64> {
    notes.iter().map(|note| note.0).collect()
}

/// As `tried`, in 7/8 all the way.
fn tried_in_seven(notes: &[Plain]) -> Tried {
    let mut t = tried(notes);
    let (signature, _) = t.song.records().of(Kind::Signature).next().unwrap();
    let steps = vec![
        Step::set(signature, "top", 7i64),
        Step::set(signature, "bottom", 8i64),
    ];
    t.song.edit(steps, me()).unwrap();
    let longer = Step::set(t.clip, "loop", time(2 * 3_360));
    t.song.edit(vec![longer], me()).unwrap();
    t
}

fn swing(percent: i64, notes: &str) -> [(&'static str, Value); 2] {
    [("percent", percent.into()), ("notes", notes.into())]
}

#[test]
fn swing_sets_a_place_and_leaves_triplets_and_rolls() {
    let mut t = tried(&[(0, 100, 60, 100), (240, 100, 60, 100), (480, 100, 60, 100)]);
    let once = run(&mut t, &Which::All, "swing", &swing(60, "1/16"));
    assert_eq!(starts(&once), [0, 288, 480]);
    assert_eq!(run(&mut t, &Which::All, "swing", &swing(60, "1/16")), once);
    let straight = run(&mut t, &Which::All, "swing", &swing(50, "1/16"));
    assert_eq!(starts(&straight), [0, 240, 480]);

    // 1/8 triplets, with both kinds of pair.
    let triplets = [(0, 100, 60, 100), (320, 100, 60, 100), (640, 100, 60, 100)];
    let mut t = tried(&triplets);
    for pairs in ["1/8", "1/16"] {
        let after = run(&mut t, &Which::All, "swing", &swing(70, pairs));
        assert_eq!(after, triplets, "{pairs}");
    }

    // A straight 1/32 roll over a whole bar loses no note.
    let roll: Vec<Plain> = (0..32).map(|n| (n * 120, 100, 60, 100)).collect();
    for pairs in ["1/8", "1/16"] {
        for percent in [60, 70] {
            let mut t = tried(&roll);
            let after = run(&mut t, &Which::All, "swing", &swing(percent, pairs));
            assert_eq!(after.len(), 32, "{percent} {pairs}");
        }
    }

    // In 7/8 the last 1/8 has no pair. The one after the bar line starts a new one.
    let mut t = tried_in_seven(&[(2_880 + 450, 100, 60, 100), (3_360 + 450, 100, 60, 100)]);
    let after = run(&mut t, &Which::All, "swing", &swing(60, "1/8"));
    assert_eq!(starts(&after), [3_330, 3_936]);
}

#[test]
fn humanise_is_by_chance_but_the_same_for_the_same_seed() {
    let notes: Vec<Plain> = (0..8).map(|n| (240 + n * 420, 100, 60 + n, 80)).collect();
    let loose = |notes: &[Plain], seed: i64| {
        let settings = [
            ("timing", 100i64.into()),
            ("velocity", 100i64.into()),
            ("seed", seed.into()),
        ];
        run(&mut tried(notes), &Which::All, "humanise", &settings)
    };
    let once = loose(&notes, 7);
    assert_eq!(loose(&notes, 7), once);
    assert_ne!(loose(&notes, 8), once);
    assert_ne!(starts(&once), starts(&notes));
    for (after, before) in once.iter().zip(&notes) {
        assert!((after.0 - before.0).abs() <= 60 && (after.3 - before.3).abs() <= 40);
    }
    // One note less, and the others are as they were.
    assert_eq!(loose(&notes[1..], 7), once[1..]);

    let mut t = tried(&notes);
    let only = [("velocity", 100i64.into())];
    let after = run(&mut t, &Which::All, "humanise", &only);
    assert_eq!(starts(&after), starts(&notes));
    assert_ne!(after, notes);
}

#[test]
fn reverse_twice_gives_back_what_was_there() {
    let notes = [
        (0, 480, 60, 100),
        (960, 240, 62, 90),
        (1_920, 960, 64, 80),
        (3_000, 100, 65, 70),
    ];
    let mut t = tried(&notes);
    let after = run(&mut t, &Which::All, "reverse", &[]);
    assert_eq!(starts(&after), [3_360, 2_640, 960, 740]);
    assert_eq!(run(&mut t, &Which::All, "reverse", &[]), notes);

    let chosen = Which::Chosen(vec![t.notes[1], t.notes[2]]);
    let after = run(&mut t, &chosen, "reverse", &[]);
    assert_eq!(starts(&after), [0, 2_640, 960, 3_000]);
    assert_eq!(run(&mut t, &chosen, "reverse", &[]), notes);

    let mut t = tried(&[(960, 240, 60, 100), (1_920, BAR, 62, 100)]);
    let stretch = Which::Stretch(Ticks(960), Ticks(BAR));
    let after = run(&mut t, &stretch, "reverse", &[]);
    assert_eq!(starts(&after), [BAR - 240, 960]);
}

#[test]
fn snap_finds_the_nearest_line_of_the_bar() {
    let grid = |grid: &str| [("grid", grid.into())];
    let mut t = tried_in_seven(&[(3_300, 100, 60, 100)]);
    let after = run(&mut t, &Which::All, "snap", &grid("1/2"));
    assert_eq!(starts(&after), [3_360]);

    let mut t = tried(&[(BAR - 10, 100, 60, 100), (350, 100, 62, 100)]);
    let after = run(&mut t, &Which::All, "snap", &grid("1/8 T"));
    assert_eq!(starts(&after), [BAR - 320, 320]);
}

#[test]
fn a_note_past_the_loops_end_stays() {
    let notes = [(250, 100, 60, 100), (BAR + 250, 100, 62, 100)];
    for id in ["swing", "humanise", "reverse", "snap"] {
        let tool = tool(id);
        let amount = tool.amount.zip(tool.example.clone());
        let mut t = tried(&notes);
        let after = run(&mut t, &Which::All, id, amount.as_slice());
        assert_eq!(after[1].0, BAR + 250, "{id}");
        assert_ne!(after[0].0, 250, "{id}");
    }
}
