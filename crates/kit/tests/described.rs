//! From the `node!` part alone, the kit gives the full description, and reads each setting as the page says.
use kit::describe::{Gives, Input, Runs, Unit, find, nodes};
use kit::engine::{Cell, Given, Row};
use kit::*;

choices!(Tone: Dark = "Quite dark", Bright);

node! {
    id: "all_parts", name: "All parts",
    about: "Has every part there is.",
    takes: [sound, trigger, notes],
    gives: Control(fast),
    runs: Once,
    delays: 3.0 ms,
    late_on_purpose: true,
    only_sends: true,
    settings: {
        cutoff: Hz(20.0..20000.0) fast = 1000.0, "Where it acts.";
        loud:   Level(-60.0..6.0) = -6.0, "How loud it is.";
        swell:  Level(-60.0..6.0) fast = 0.0, "How loud it is, quickly.";
        times as "Rounds": Count(1.0..8.0) = 3.0, "How many.";
        tone:   Choice(Tone) = Tone::Bright, "How bright it is.";
        hold:   Switch = true, "Whether it holds.";
        tape:   Sample = (), "A recording.";
    }
    list rows: "Its rows." {
        name:  Text = "", "What it's called.";
        key as "Plays on": Pitch(0.0..127.0) = 36.0, "The note that plays it.";
        level: Level(-60.0..6.0) = 0.0, "How loud it is.";
        tape:  Sample = (), "The recording.";
        tone:  Choice(Tone) = Tone::Dark, "How bright it is.";
        choke: Switch = false, "Whether it's cut short.";
    }
    shows: {
        first: Db(0.0..24.0), "One number.";
        second: Percent(-100.0..100.0), "And another.";
    }
    test_with: { hold: false, tone: Tone::Dark, times: 5.0 }
}

pub struct State<const V: usize>;

/// Gives back what it was given, to be looked at.
impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            io.sound[i] = Stereo {
                left: set.loud.at(i),
                right: set.swell.at(i),
            };
            let tone = if set.tone.at(i) == Tone::Bright {
                10.0
            } else {
                0.0
            };
            io.controls[i] = set.cutoff.at(i) + tone + if set.hold.at(i) { 1.0 } else { 0.0 };
        }
        io.show(Shows::first, set.times.at(0));
        let row = set
            .rows
            .iter()
            .find(|row| row.name == "Snare" && row.key == 38.0 && row.tone == Tone::Bright);
        let there = row.is_some_and(|row| {
            row.id == 7 && row.choke && row.tape.is_none() && set.tape.is_none()
        });
        io.show(
            Shows::second,
            Wide::all(if there {
                row.map_or(-1.0, |row| row.level)
            } else {
                -1.0
            }),
        );
    }
}

#[test]
fn the_description_has_everything() {
    let def = find("all_parts").unwrap();
    let ids: Vec<_> = nodes().iter().map(|def| def.id).collect();
    assert_eq!(ids, ["all_parts", "notes"]); // the Notes box is in the kit itself
    assert!(find("nothing").is_none());
    assert_eq!(
        (def.name, def.about),
        ("All parts", "Has every part there is.")
    );
    assert_eq!(def.takes, [Input::Sound, Input::Trigger, Input::Notes]);
    assert_eq!(
        (def.gives, def.runs, def.delays),
        (Gives::FastControl, Runs::Once, 3.0)
    );
    assert!(def.eight.is_none(), "it never runs inside a Notes box");

    let cutoff = def.setting("cutoff").unwrap();
    assert_eq!(
        (cutoff.unit, cutoff.lowest, cutoff.highest, cutoff.start),
        (Unit::Hz, 20.0, 20_000.0, 1000.0)
    );
    assert_eq!((cutoff.fast, cutoff.help), (true, "Where it acts."));
    let shown = |id| def.setting(id).unwrap().shown;
    assert_eq!((shown("cutoff"), shown("times")), (None, Some("Rounds")));
    let in_list = def.list.as_ref().unwrap().each.iter();
    let in_list: Vec<_> = in_list.filter_map(|s| s.shown).collect();
    assert_eq!(in_list, ["Plays on"]);
    let words: Vec<_> = def
        .settings
        .iter()
        .map(|s| format!("{} {}", s.id, s.written(s.start)))
        .collect();
    let expected = [
        "cutoff 1 kHz",
        "loud -6 dB",
        "swell 0 dB",
        "times 3",
        "tone Bright",
        "hold on",
        "tape ",
    ];
    assert_eq!(words, expected);

    let list = def.list.as_ref().unwrap();
    assert_eq!((list.id, list.help), ("rows", "Its rows."));
    let each: Vec<_> = list.each.iter().map(|s| (s.id, s.unit)).collect();
    let units = [
        Unit::Text,
        Unit::Pitch,
        Unit::Level,
        Unit::Sample,
        Unit::Choice,
        Unit::Switch,
    ];
    assert_eq!(
        each,
        ["name", "key", "level", "tape", "tone", "choke"]
            .into_iter()
            .zip(units)
            .collect::<Vec<_>>()
    );
    assert!(def.only_sends && def.late_on_purpose && !def.holds_nodes);
    assert!(!find("notes").unwrap().late_on_purpose);
    let tone = def.setting("tone").unwrap();
    assert_eq!(tone.choices, ["Quite dark", "Bright"]); // several words, or its own name
    let shows: Vec<_> = def
        .shows
        .iter()
        .map(|s| (s.id, s.written(s.highest), s.help))
        .collect();
    assert_eq!(
        shows,
        [
            ("first", "24 dB".to_string(), "One number."),
            ("second", "100 %".to_string(), "And another.")
        ]
    );
    let test_with: Vec<_> = def.test_with.iter().map(|(id, x)| (*id, x())).collect();
    assert_eq!(test_with, [("hold", 0.0), ("tone", 0.0), ("times", 5.0)]);
}

#[test]
fn each_setting_reaches_the_node_as_its_unit_says() {
    let def = find("all_parts").unwrap();
    let mut runner = (def.one)(SampleRate(48_000.0));
    let cutoff: [Wide<1>; BLOCK] = std::array::from_fn(|i| Wide([100.0 + i as f32 * 100.0]));
    let from_off = |to| {
        let [from, to] = [-60.0, to].map(|x| def.setting("loud").unwrap().gets(Wide([x])));
        Given::moving(from, to)
    };
    let given = [
        Given {
            every: Some(&cutoff),
            ..Given::still(Wide::ONE)
        },
        from_off(0.0),
        from_off(-60.0),
        Given::moving(Wide([2.0]), Wide([3.4])),
        Given {
            step: 10,
            ..Given::moving(Wide([0.0]), Wide([1.0]))
        },
        Given {
            step: 20,
            ..Given::moving(Wide([1.0]), Wide([0.0]))
        },
        Given::sample(None),
    ];
    let values = [
        Cell::Text("Snare"),
        Cell::Number(38.0),
        Cell::Number(-60.0),
        Cell::Sample(None),
        Cell::Number(1.0),
        Cell::Number(1.0),
    ];
    let mut io = Io::quiet();
    runner.play(
        &given,
        &[Row {
            id: 7,
            values: &values,
        }],
        &mut io,
    );

    // A level is a multiplier, and its lowest is real silence.
    assert_eq!(
        (io.sound[0].left, io.sound[15].left, io.sound[31].left),
        (Wide([1.0 / 32.0]), Wide([0.5]), Wide([1.0]))
    );
    assert!(io.sound.iter().all(|x| x.right == Wide::ZERO), "off is off");
    // A fast setting is right at every sample. The choice changes on sample 10, and the switch on sample 20.
    let hold_and_tone =
        |i: usize| if i >= 10 { 10.0 } else { 0.0 } + if i < 20 { 1.0 } else { 0.0 };
    assert!((0..BLOCK).all(|i| io.controls[i] == cutoff[i] + hold_and_tone(i)));
    // A count is whole from the first sample. The list was read right, with its level off.
    assert_eq!((io.shown[0], io.shown[1]), (Wide([3.0]), Wide([0.0])));
}
