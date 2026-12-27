//! What settings, choices and recordings become, and what the song is told about every node.
use common::*;
use engine::{EntryValue, Set};
use kit::Audio;
use song::{Hold, Kind, NodeInfo, Said, Setting, Value};
use std::sync::Arc;

mod common;

/// The same words in another order, which no real node has yet, and a range whose ends are just outside it once they're
/// rounded to six digits.
macro_rules! odd {
    ($name:ident, $id:literal, $($word:ident),*) => {
        mod $name {
            use kit::*;
            choices!(Way: Up, Down);
            choices!(Other: $($word),*);
            node! {
                id: $id, name: "Odd", about: "Only for tests.", takes: [], gives: Sound,
                settings: {
                    way:   Choice(Way) = Way::Up, "One way.";
                    other: Choice(Other) = Other::Up, "Another.";
                    fine:  Percent(0.1234561..98.76546) = 50.0, "Odd ends.";
                }
            }
            pub struct State<const V: usize>;
            impl<const V: usize> Node<V> for State<V> {
                type Settings<'a> = Settings<'a, V>;
                fn new(_: SampleRate) -> Self {
                    State
                }
                fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
            }
        }
    };
}
odd!(odd_one, "test_odd_one", Down, Up);
odd!(odd_two, "test_odd_two", Up, Down);

#[test]
fn switches_and_choices_are_numbers_and_so_they_are_on_a_curve() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let filter = desk.node(bass, "filter", &[("kind", "High".into())]);
    let stutter = desk.node(bass, "stutter", &[("hold", true.into())]);
    let kind = kit::describe::find("filter").unwrap().setting("kind");
    let kinds = kind.unwrap().choices;
    let which = |name: &str| kinds.iter().position(|kind| *kind == name).unwrap() as f32;
    let plan = desk.plan();
    assert_eq!(still(&plan, filter, "kind"), which("High"));
    assert_eq!(still(&plan, stutter, "hold"), 1.0);
    assert!(node(&plan, filter).on);

    let fill = [(1.0, true, "hold"), (1.5, false, "hold")];
    desk.curve(None, stutter, "hold", &fill);
    let kinds = [(0.0, "Low", "hold"), (2.0, "High", "hold")];
    desk.curve(None, filter, "kind", &kinds);
    desk.set(filter, "on", false);
    let plan = desk.plan();
    let values = |id, setting| {
        let points = &curve(&plan, id, setting).points;
        points.iter().map(|p| p.value).collect::<Vec<_>>()
    };
    assert_eq!(values(stutter, "hold"), [1.0, 0.0]);
    assert_eq!(values(filter, "kind"), [which("Low"), which("High")]);
    assert!(!node(&plan, filter).on);
}

#[test]
fn a_curve_that_goes_to_another_setting_or_node_has_that_ones_numbers() {
    let mut desk = Desk::default();
    let track = desk.track("Track");
    let odd = desk.node(track, "test_odd_one", &[]);
    let points = [(0.0, "Up", "hold"), (1.0, "Down", "hold")];
    let line = desk.curve(None, odd, "way", &points);
    let values = |desk: &mut Desk, setting| {
        let points = curve(&desk.plan(), odd, setting).points.clone();
        points.iter().map(|p| p.value).collect::<Vec<_>>()
    };
    assert_eq!(values(&mut desk, "way"), [0.0, 1.0]);
    desk.set(line, "setting", "other");
    assert_eq!(values(&mut desk, "other"), [1.0, 0.0]);
    desk.set(odd, "is", "test_odd_two");
    assert_eq!(values(&mut desk, "other"), [0.0, 1.0]);
}

/// Every frame says where it is.
fn counting(long: usize) -> Vec<[f32; 2]> {
    (0..long).map(|i| [i as f32, -(i as f32)]).collect()
}

/// A sampler that plays one thing.
struct Break {
    desk: Desk,
    sampler: song::Id,
    line: song::Id,
    sample: song::Id,
}

impl Break {
    fn new() -> Break {
        let mut desk = Desk::default();
        let drums = desk.track("Drums");
        let more = [
            ("root", 57.0.into()),
            ("beats", 4.0.into()),
            ("loop_from", 10i64.into()),
            ("loop_to", 90i64.into()),
        ];
        let sample = desk.sample("break.wav", counting(100), &more);
        let sampler = desk.node(drums, "sampler", &[]);
        let plays = [("sample", sample.into())];
        let line = desk.entry(sampler, "samples", Some(1.0), &plays);
        Break {
            desk,
            sampler,
            line,
            sample,
        }
    }

    fn sound(&mut self) -> Option<Arc<Audio>> {
        let plan = self.desk.plan();
        let values = &node(&plan, self.sampler).list[0].values;
        let numbers = values.iter().filter_map(|value| match value {
            EntryValue::Number(x) => Some(*x),
            _ => None,
        });
        // What the song doesn't say is where it starts.
        assert_eq!(
            numbers.collect::<Vec<_>>(),
            [0.0, 127.0, 1.0, 0.0, 0.0, 0.0, 100.0, 0.0, 0.0, 0.0, 0.0]
        );
        let EntryValue::Sample(audio) = &values[0] else {
            panic!("a recording comes first");
        };
        audio.clone()
    }
}

/// Its samples, one by one.
fn all(audio: &Audio) -> Vec<[f32; 2]> {
    let sound = &audio.sound;
    (0..sound.len()).map(|i| sound.get(i).unwrap()).collect()
}

#[test]
fn a_recording_is_played_as_the_song_says() {
    let mut b = Break::new();
    let whole = b.sound().unwrap();
    assert_eq!((whole.rate, whole.root), (48_000.0, 57.0));
    assert_eq!((whole.beats, whole.loops), (Some(4.0), Some((10, 90))));
    assert_eq!(all(&whole), counting(100));
    assert!(Arc::ptr_eq(&whole, &b.sound().unwrap()), "it's kept");
    // With another root it's another recording, but its sound isn't copied.
    b.desk.set(b.sample, "root", 60.0);
    let moved = b.sound().unwrap();
    assert_eq!(moved.root, 60.0);
    assert!(moved.sound.is(&whole.sound));
    b.desk.set(b.sample, "beats", 8.0);
    assert_eq!(b.sound().unwrap().beats, Some(8.0));
    b.desk.set(b.sample, "loop_to", 80i64);
    assert_eq!(b.sound().unwrap().loops, Some((10, 80)));
    // Another file under the same name, just as long.
    let other = vec![[0.5; 2]; 100];
    b.desk.recordings.add("break.wav", RATE, other.clone());
    assert_eq!(all(&b.sound().unwrap()), other);
    // A longer one plays as far as the song says, and one that ends before the loop begins has none.
    b.desk.recordings.add("break.wav", RATE, counting(120));
    assert_eq!(b.sound().unwrap().sound.len(), 100);
    b.desk.recordings.add("break.wav", RATE, counting(5));
    let short = b.sound().unwrap();
    assert_eq!((short.sound.len(), short.loops), (5, None));
}

/// 1 ms of a recording at 48,000 samples a second.
const MS: usize = 48;

impl Break {
    /// A longer recording, cut at these places, and the slices in that order.
    fn cut<const N: usize>(places: [i64; N]) -> (Break, [song::Id; N]) {
        let mut b = Break::new();
        let more = [("root", 57.0.into()), ("beats", 4.0.into())];
        b.sample = b.desk.sample("long.wav", counting(1000), &more);
        let slices = b.cut_again(places);
        (b, slices)
    }

    fn cut_again<const N: usize>(&mut self, places: [i64; N]) -> [song::Id; N] {
        let cuts = self.desk.song.cut(self.sample, &places);
        self.desk.edit(cuts);
        let records = self.desk.song.records();
        let slices: Vec<_> = records.naming_of(self.sample, Kind::Entry).collect();
        places.map(|at| {
            let here = |id: &&song::Id| records.value(**id, "set.at") == Some(at.into());
            *slices.iter().find(here).unwrap()
        })
    }

    fn slice(&mut self, slice: song::Id) -> Arc<Audio> {
        if self.desk.song.records().value(self.line, "set.sample") != Some(slice.into()) {
            self.desk.set(self.line, "set.sample", slice);
        }
        self.sound().unwrap()
    }
}

/// It has this part of the recording, and its last `fades` samples go down to nothing in a straight line.
#[track_caller]
fn is_part(sound: &Audio, part: std::ops::Range<usize>, fades: usize) {
    let sound = all(sound);
    let whole = &counting(1000)[part];
    assert_eq!(sound.len(), whole.len());
    let full = whole.len() - fades;
    assert_eq!(sound[..full], whole[..full]);
    for i in 0..fades {
        let left = 1.0 - (i + 1) as f32 / fades as f32;
        for side in 0..2 {
            let (is, wants) = (sound[full + i][side], whole[full + i][side] * left);
            assert!(
                (is - wants).abs() < 1e-3,
                "at {}: {is}, not {wants}",
                full + i
            );
        }
    }
    assert_eq!(sound.last(), Some(&[0.0; 2]));
}

#[test]
fn a_slice_lasts_until_the_next_one_and_fades_out_past_it() {
    // Not in the order they come in.
    let (mut b, [last, middle, first]) = Break::cut([750, 250, 0]);
    // The last has nothing after it to run on into.
    for (slice, part, beats) in [
        (first, 0..250 + MS, 1.0),
        (middle, 250..750 + MS, 2.0),
        (last, 750..1000, 1.0),
    ] {
        let sound = b.slice(slice);
        // What it says about itself stays from cut to cut.
        assert_eq!(
            (sound.root, sound.beats, sound.loops),
            (57.0, Some(beats), None)
        );
        is_part(&sound, part, MS);
        assert!(Arc::ptr_eq(&sound, &b.sound().unwrap()), "it's kept");
    }
}

#[test]
fn a_slice_is_made_again_only_when_its_end_moves() {
    let (mut b, [first, middle, last]) = Break::cut([0, 250, 750]);
    // Another node plays the first one all the time, so both are in every plan.
    let holder = b.desk.track("Pad");
    let grains = b.desk.node(holder, "grains", &[("sample", first.into())]);
    let both = |b: &mut Break| {
        let sound = b.slice(middle);
        let plan = b.desk.plan();
        let Some(Set::Sample(Some(other))) = setting(&plan, grains, "sample") else {
            panic!("it's loaded");
        };
        (other.clone(), sound)
    };
    let (kept, was) = both(&mut b);
    b.desk.set(last, "set.at", 800i64);
    let (same, longer) = both(&mut b);
    assert!(Arc::ptr_eq(&kept, &same));
    assert!(!Arc::ptr_eq(&was, &longer));
    is_part(&longer, 250..800 + MS, MS);
    // With the last cut taken away, the middle one is the last.
    b.cut_again([0, 250]);
    let (same, longest) = both(&mut b);
    assert!(Arc::ptr_eq(&kept, &same));
    is_part(&longest, 250..1000, MS);
}

#[test]
fn slices_shorter_than_their_fade_are_fine() {
    // 0.2 ms apart, and the last is as short.
    let (mut b, [first, short, long, last]) = Break::cut([0, 100, 110, 990]);
    is_part(&b.slice(first), 0..100 + MS, MS);
    is_part(&b.slice(short), 100..110 + MS, MS);
    is_part(&b.slice(long), 110..1000, MS);
    is_part(&b.slice(last), 990..1000, 10);
}

#[test]
fn a_file_shorter_than_the_song_says_plays_as_far_as_it_goes() {
    let (mut b, [_, middle, last]) = Break::cut([0, 250, 750]);
    b.desk.recordings.add("long.wav", RATE, counting(400));
    is_part(&b.slice(middle), 250..400, MS);
    assert_eq!(b.slice(last).sound.len(), 0);
}

#[test]
fn the_fade_is_1_ms_at_the_recordings_own_rate() {
    let (mut b, [first, _]) = Break::cut([0, 500]);
    b.desk.recordings.add("long.wav", 96_000, counting(1000));
    is_part(&b.slice(first), 0..500 + 96, 96);
}

#[test]
fn a_recording_that_is_not_loaded_is_empty_until_it_is() {
    let mut b = Break::new();
    b.desk.recordings.remove("break.wav");
    assert!(b.sound().is_none());
    b.desk.recordings.add("break.wav", RATE, counting(100));
    assert!(b.sound().is_some());

    let grains = b.desk.track("Pad");
    let plays = [("sample", b.sample.into())];
    let grains = b.desk.node(grains, "grains", &plays);
    let plan = b.desk.plan();
    let Some(Set::Sample(Some(audio))) = setting(&plan, grains, "sample") else {
        panic!("it's loaded");
    };
    assert_eq!(audio.sound.len(), 100);
    b.desk.recordings.remove("break.wav");
    let plan = b.desk.plan();
    let empty = setting(&plan, grains, "sample");
    assert!(matches!(empty, Some(Set::Sample(None))));
}

fn about<'a>(of: &'a NodeInfo, setting: &str) -> &'a Setting {
    of.settings.iter().find(|s| s.id == setting).unwrap()
}

#[test]
fn the_song_is_told_about_every_node() {
    let nodes = translator::nodes();
    for def in kit::describe::nodes() {
        let info = nodes.get(def.id).unwrap();
        assert_eq!(info.settings.len(), def.settings.len(), "{}", def.id);
        assert_eq!(info.lists.len(), usize::from(def.list.is_some()));
    }
    let get = |id| nodes.get(id).unwrap();
    assert_eq!(get("compressor").inputs, ["sound", "trigger"]);
    assert_eq!(get("notes").inputs, ["out"]);
    assert!(get("notes").holds_nodes && !get("filter").holds_nodes);
    assert!(get("macro").runs_once && !get("filter").runs_once);
    assert!(get("feed").only_sends_on && !get("filter").only_sends_on);
    assert!(get("filter").gives_sound && !get("lfo").gives_sound);

    let cutoff = about(get("filter"), "cutoff");
    assert_eq!(cutoff.start, Some(1000.0.into()));
    assert!(cutoff.fast && !about(get("compressor"), "ratio").fast);
    assert_eq!(cutoff.written.write(400.0), "400 Hz");
    assert_eq!(cutoff.amount_written.write(7.0), "+7 st");
    assert_eq!(about(get("sampler"), "tune").written.write(-3.0), "-3 st");
    assert_eq!(about(get("grains"), "sample").start, None);
    assert_eq!(about(get("mute"), "mute").amount, None);
}

#[test]
fn no_two_settings_of_a_node_are_shown_with_the_same_name() {
    let nodes = translator::nodes();
    let mut renamed = 0;
    for node in nodes.all() {
        let lists = node.lists.iter().map(|list| &list.values);
        for settings in lists.chain([&node.settings]) {
            let mut names: Vec<_> = settings
                .iter()
                .map(|one| song::name_of_setting(one).to_lowercase())
                .collect();
            names.sort();
            let all = names.len();
            names.dedup();
            assert_eq!(names.len(), all, "{}: {names:?}", node.id);
            renamed += settings.iter().filter(|one| one.shown.is_some()).count();
        }
    }
    assert!(renamed > 0);
    let shown = |node, id| song::name_of_setting(about(nodes.get(node).unwrap(), id));
    assert_eq!(shown("room", "wait"), "Pre-delay");
    assert_eq!(shown("compressor", "threshold"), "Threshold");
}

/// Every setting and every value in a list, of every node in the program.
fn all_settings() -> Vec<(&'static str, Setting)> {
    let nodes = translator::nodes();
    let all = nodes.all().iter().flat_map(|node| {
        let in_lists = node.lists.iter().flat_map(|list| &list.values);
        let own = node.settings.iter().chain(in_lists);
        own.map(|setting| (node.id, setting.clone()))
    });
    all.collect()
}

/// Both ends, and many in between, close together at the low end and at the high one.
fn some_of(low: f64, high: f64) -> Vec<f64> {
    let parts = (0..=1000).map(|n| f64::from(n) / 1000.0);
    let spread = |part: f64| {
        let evenly = low + (high - low) * part;
        [evenly, low + (high - low) * part.powi(4)]
    };
    parts.flat_map(spread).chain([low, high]).collect()
}

/// As the song keeps it, which is what it's compared with.
fn kept(x: f64) -> f64 {
    format!("{x:.5e}").parse().unwrap()
}

#[test]
fn every_value_reads_back_from_its_words() {
    for (node, setting) in all_settings() {
        let same = |value: Value, words: &str| {
            for words in [words.to_string(), words.replace(' ', "\u{a0}")] {
                let read = setting.read(&words);
                let of = setting.id;
                assert_eq!(read, Ok(value.clone()), "{node}'s {of} from \"{words}\"");
            }
        };
        match setting.holds {
            Hold::Number { low, high } => {
                for x in some_of(low, high).into_iter().map(kept) {
                    same(x.into(), &setting.written.write(x));
                }
            }
            Hold::Whole { low, high } => {
                for x in low..=high.min(low + 10_000) {
                    same(x.into(), &setting.written.write(x as f64));
                }
            }
            Hold::Choice(all) => all.iter().for_each(|one| same((*one).into(), one)),
            Hold::Switch => {
                same(false.into(), "off");
                same(true.into(), "on");
            }
            // A name is kept just as it's written.
            Hold::Text { .. } => {
                for name in ["Kick, 2", "Kick,\u{a0}2"] {
                    assert_eq!(setting.read(name), Ok(name.into()));
                }
            }
            _ => assert!(setting.read("C4").is_err()),
        }
    }
}

/// For players: they work values out while the song plays, and a good one never stops over a number that's a little too high.
#[test]
fn a_number_past_the_end_of_any_range_becomes_that_end_and_words_are_read_as_ever() {
    for (node, setting) in all_settings() {
        let (low, high) = match setting.holds {
            Hold::Number { low, high } => (low, high),
            Hold::Whole { low, high } => (low as f64, high as f64),
            _ => continue,
        };
        let near = |x: f64| {
            let (is, is_other) = setting.read_near(Said::Number(x)).unwrap();
            let is = match is {
                Value::Whole(n) => n as f64,
                other => other.number().unwrap(),
            };
            (is, is_other)
        };
        assert_eq!(near(high + 1.0), (high, true), "{node}.{}", setting.id);
        assert_eq!(near(low - 1.0), (low, true), "{node}.{}", setting.id);
        let start = near((low + high) / 2.0).0;
        assert_eq!(near(start), (start, false), "{node}.{}", setting.id);
        let text = setting.written.write(start);
        let (is, _) = setting.read_near(Said::Text(&text)).unwrap();
        assert_eq!(Ok(is), setting.read(&text), "{node}.{}", setting.id);
        for no in [Said::Text("400 Bananas"), Said::Number(f64::NAN)] {
            assert!(setting.read_near(no).is_err(), "{node}.{}", setting.id);
        }
    }
}

#[test]
fn every_amount_reads_back_from_its_words() {
    for (node, setting) in all_settings() {
        let Some(Hold::Number { low, high }) = setting.amount else {
            assert!(setting.read_amount("1").is_err());
            continue;
        };
        for x in some_of(low, high).into_iter().map(kept) {
            // Rounding can leave the ends a hair outside.
            if x < low || x > high {
                continue;
            }
            let words = setting.amount_written.write(x);
            let read = setting.read_amount(&words);
            assert_eq!(read, Ok(x.into()), "{node}'s {} by {words}", setting.id);
        }
    }
}

#[test]
fn a_value_out_of_range_is_refused_in_its_own_unit() {
    let nodes = translator::nodes();
    let refused = |node, setting, words: &str| {
        let setting = about(nodes.get(node).unwrap(), setting);
        setting.read(words).unwrap_err()
    };
    assert_eq!(
        refused("filter", "cutoff", "5 Hz"),
        "It can be from 20 Hz to 20 kHz"
    );
    assert_eq!(
        refused("filter", "cutoff", "loud"),
        "It can be from 20 Hz to 20 kHz"
    );
    assert_eq!(
        refused("level", "level", "12 dB"),
        "It can be from off to 6 dB"
    );
    assert_eq!(
        refused("notes", "voices", "2.5"),
        "It can be from 1 to 64 in whole numbers"
    );
    assert_eq!(
        refused("notes", "play", "duet"),
        "It can be one of: Poly, Mono, Legato"
    );
    let lowest = refused("notes", "lowest", "H2");
    assert_eq!(lowest, "It can be from C-1 to G9");
    assert_eq!(refused("mute", "mute", "maybe"), "It can be on or off");
    let cutoff = about(nodes.get("filter").unwrap(), "cutoff");
    let by = cutoff.read_amount("+200 st").unwrap_err();
    assert_eq!(by, "It can be from -119.59 st to +119.59 st");
}

#[test]
fn a_cable_can_move_a_setting_from_one_end_to_the_other() {
    let nodes = translator::nodes();
    let ends = |id: &str, name: &str| match about(nodes.get(id).unwrap(), name).amount {
        Some(Hold::Number { low, high }) => (low, high),
        _ => panic!("{name} can be moved"),
    };
    // 119.589 semitones from 20 Hz to 20 kHz.
    let (low, high) = ends("filter", "cutoff");
    assert!(high >= 12.0 * 1000f64.log2() && high <= 119.59, "{high}");
    assert_eq!(low, -high);
    assert_eq!(ends("filter", "resonance"), (-100.0, 100.0));
    assert_eq!(ends("level", "pan"), (-200.0, 200.0));
    // By times: from 0.0625 beats to 64.
    let (low, high) = ends("lfo", "cycle");
    assert!(
        high == 1024.0 && low <= 1.0 / 1024.0 && low > 0.000_976,
        "{low}"
    );
}

#[test]
fn the_ends_of_every_range_can_be_kept_in_a_song_and_played() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    for def in kit::describe::nodes() {
        if ["in", "out", "notes"].contains(&def.id) {
            continue;
        }
        let [low, high] = [desk.node(bass, def.id, &[]), desk.node(bass, def.id, &[])];
        for s in def.settings {
            let holds = about(desk.song.records().nodes().get(def.id).unwrap(), s.id);
            if let Hold::Number { low: a, high: b } = holds.holds {
                for (node, end) in [(low, a), (high, b)] {
                    // It may already start there.
                    let step = song::Step::set(node, format!("set.{}", s.id), end);
                    if let Some(change) = desk.song.edit(vec![step], by()).unwrap() {
                        let facts = &desk.song.change(change).unwrap().facts;
                        desk.translator.changed(desk.song.records(), facts);
                    }
                }
            }
        }
    }
    let plan = desk.plan();
    engine::Ready::new(plan, RATE).map(drop).unwrap();
}

/// What a line comes to is worked out twice: by the song, when it cuts a line or makes few points, and by the kit, when
/// it's heard.
#[test]
fn partway_along_a_line_is_the_same_in_the_song_as_it_is_heard() {
    let nodes = translator::nodes();
    let mut looked_at = 0;
    for def in kit::describe::nodes() {
        for s in def.settings {
            let told = about(nodes.get(def.id).unwrap(), s.id);
            if !told.can_be_automated() {
                continue;
            }
            looked_at += 1;
            let value = |x: f32| match told.holds {
                Hold::Number { .. } => Value::Number(x.into()),
                Hold::Whole { .. } => Value::Whole(x as i64),
                Hold::Switch => Value::Switch(x > 0.5),
                Hold::Choice(names) => names[x as usize].into(),
                _ => panic!("{} {} can't be on a curve", def.id, s.id),
            };
            let ends = [s.lowest, s.highest, s.start, s.at_place(0.3)];
            for (from, to) in ends.iter().flat_map(|a| ends.map(|b| (*a, b))) {
                for part in [0.0, 0.1, 0.25, 0.5, 0.77, 0.999, 1.0] {
                    let song = told.between(&value(from), &value(to), part.into());
                    let heard = s.between(from, to, part);
                    let case = format!("{} {}: {part} from {from} to {to}", def.id, s.id);
                    if let Value::Number(x) = song {
                        let off = (x - f64::from(heard)).abs();
                        let widest = f64::from(s.highest - s.lowest);
                        // The kit counts in 32 bits, and the song keeps six digits.
                        let allowed = 2e-5 * x.abs() + 1e-6 * widest;
                        assert!(off <= allowed, "{case}: {x}, but {heard} is heard");
                        continue;
                    }
                    // Right at a half, 32 bits and 64 can round to different sides: the step comes a hair sooner or later.
                    let exact = f64::from(from) + f64::from(to - from) * f64::from(part);
                    let at_a_half = (exact.fract().abs() - 0.5).abs() < 1e-4;
                    match (&song, value(heard)) {
                        (Value::Whole(a), Value::Whole(b)) if at_a_half => {
                            assert!((a - b).abs() <= 1, "{case}: {a}, but {b} is heard");
                        }
                        (_, heard) => assert_eq!(song, heard, "{case}"),
                    }
                }
            }
        }
    }
    assert!(looked_at > 50, "only {looked_at} settings");
}

/// Only sound goes through a node. One that just listens to a trigger is no effect.
#[test]
fn a_trigger_alone_is_not_taken_for_sound() {
    let all = translator::nodes();
    let of = |id: &str| all.get(id).unwrap();
    assert!(of("filter").takes_sound() && !of("saw").takes_sound());
    assert!(of("compressor").takes_sound());
    assert!(!of("follow").takes_sound() && !of("random").takes_sound());
    assert!(!of("notes").takes_sound(), "only from inside it");
    assert!(of("saw").plays_notes && of("envelope").plays_notes && !of("lfo").plays_notes);
}
