//! Cutting a sample into slices. The samples are put in the song by hand.
use super::*;
use std::sync::mpsc::channel;
use std::time::Duration;
use tools::Dawai;

const BREAK: [(&str, i64); 3] = [("rate", 48_000), ("frames", 96_001), ("channels", 1)];

fn by(name: &str) -> Ask {
    Ask::person(By::new(&Who::new(name), 0, 1))
}

/// A song with a break of 8 beats or of just over 2 seconds, and a sampler that has no samples yet.
fn desk(beats: Option<f64>) -> Desk {
    let mut desk = Desk::new();
    let sample = desk.song.make_steps(|song| song.new_id(Kind::Sample));
    let mut fields = vec![("name", Value::from("Break")), ("file", "break.wav".into())];
    fields.extend(BREAK.map(|(name, n)| (name, n.into())));
    fields.extend(beats.map(|beats| ("beats", beats.into())));
    let made = desk.song.edit(vec![Step::make(sample, fields)], by("p1"));
    made.unwrap();
    // It has to know how long the sample is before it can say where to cut.
    desk.shown();
    desk.does(json!([
        {"add": "track", "name": "Kit"},
        {"add": "node", "is": "notes", "name": "Hits", "to": "kit", "inside": [{"is": "sampler"}, {"is": "grains"}]}
    ]));
    desk
}

fn cut(to: Json) -> Json {
    json!([{"set": {"break.slices": to}}])
}

fn line(slice: &str, note: &str) -> Json {
    json!({"sample": slice, "lowest": note, "highest": note, "follow": "off"})
}

const UNUSED: &str = "\nNothing plays them yet. In a sampler, this gives each its own note: \"samples\": \
                      [{\"slices\": \"break\", \"from\": \"C2\"}]";

/// The one line that stands for all of the break's slices.
fn all_from(from: &str) -> Json {
    json!({"set": {"kit/sampler.samples": [{"slices": "break", "from": from}]}})
}

impl Desk {
    /// Each slice and the frame it starts at, in their order.
    fn slices(&self) -> Vec<(i64, Id)> {
        let records = self.records();
        let all = records.naming_of(self.id(Kind::Sample, "Break"), Kind::Entry);
        let at = |id| records.value(id, "set.at")?.whole();
        let mut all: Vec<(i64, Id)> = all.filter_map(|id| Some((at(id)?, id))).collect();
        all.sort();
        all
    }

    fn frames(&self) -> Vec<i64> {
        self.slices().into_iter().map(|(at, _)| at).collect()
    }

    /// The places `look` shows, as a list to send back.
    fn shown(&mut self) -> Vec<Json> {
        let text = self
            .call("Juniper", look, json!({"at": ["break"]}))
            .unwrap();
        let places = text.lines().filter_map(|line| {
            let (_, place) = line
                .trim()
                .strip_prefix("slice ")?
                .split_once(" starts at ")?;
            let number = place.split(' ').next()?;
            Some(serde_json::from_str(number).unwrap())
        });
        places.collect()
    }
}

/// What a cut into two slices or more says last of its own.
const HEARS: &str =
    "\nhear with \"what\": [\"Break\"] says how loud and how bright each one is";

#[test]
fn equal_parts_say_how_long_each_is() {
    let mut desk = desk(Some(8.0));
    let says = desk.does(cut(json!("8 equal")));
    let has = "Break has 8 slices, 1 beat each: Break/1 to Break/8";
    assert_eq!(says, format!("{has}{HEARS}{UNUSED}"));
    // One is 12,000 frames and an eighth of one, and half of one is rounded up.
    let at = [0, 12_000, 24_000, 36_000, 48_001, 60_001, 72_001, 84_001];
    assert_eq!(desk.frames(), at);
    let first = desk.slices();

    // Chopped finer, the first eight stay, and so does what plays them.
    desk.does(json!([{"set": {"kit/sampler.samples": [line("break/3", "C2")]}}]));
    let says = desk.does(cut(json!("16 equal")));
    let has = "Break has 16 slices, 0.5 beats each: Break/1 to Break/16";
    let moved = "\nSlices are numbered by where they start, so Break/2 is another slice now. What played a slice still \
                 plays the same one";
    assert_eq!(says, format!("{has}{HEARS}{moved}"));
    let now = desk.slices();
    assert!(first.iter().all(|slice| now.contains(slice)));
    let kit = desk.call("Juniper", look, json!({"at": ["kit/sampler"]}));
    assert!(kit.unwrap().contains("Break/5"));
    // The same again changes nothing.
    let same = desk.call("Juniper", edit, json!({"steps": cut(json!("16 EQUAL"))}));
    let nothing = "It was all like that already, so nothing was changed.\nBreak has 16 slices";
    assert!(same.unwrap().starts_with(nothing));
    assert_eq!(desk.slices(), now);
}

#[test]
fn places_by_hand_are_cut_on_their_own_frame() {
    // A beat is 12,000 frames and an eighth of one.
    let mut in_beats = desk(Some(8.0));
    let says = in_beats.does(cut(json!([2, 0.75, 0, 1.5, 0.75])));
    let has = "Break has 4 slices: Break/1 to Break/4. They start at 0, 0.75, 1.5 and 2 beats";
    assert_eq!(says, format!("{has}{HEARS}{UNUSED}"));
    assert_eq!(in_beats.frames(), [0, 9000, 18_000, 24_000]);

    let mut in_seconds = desk(None);
    let says = in_seconds.does(cut(json!([0.21, 1])));
    let has = "Break has 2 slices: Break/1 to Break/2. They start at 0.21 and 1 seconds\n\
               What's before 0.21 seconds is in no slice";
    assert_eq!(says, format!("{has}{HEARS}{UNUSED}"));
    assert_eq!(in_seconds.frames(), [10_080, 48_000]);
    let says = in_seconds.does(cut(json!([1])));
    let has = "Break has 1 slice: Break/1. It starts at 1 second\nWhat's before 1 second is in no slice\n\
               Slices are numbered by where they start, so Break/1 is another slice now. What played a slice still plays \
               the same one";
    assert_eq!(says, format!("{has}{UNUSED}"));
    let says = in_seconds.does(cut(json!([])));
    assert_eq!(says, "Break isn't cut into slices now. It had 1");
    assert!(in_seconds.frames().is_empty());
}

/// `look` rounds what it shows, and none of these is a round number.
#[test]
fn what_look_shows_can_be_sent_back_and_one_of_it_moved() {
    for beats in [Some(8.0), Some(7.0), None] {
        let mut desk = desk(beats);
        let odd = [17, 9_001, 33_333, 33_337, 71_113, 96_000];
        let sample = desk.id(Kind::Sample, "Break");
        let steps = desk.song.make_steps(|song| song.cut(sample, &odd));
        desk.song.edit(steps, by("p1")).unwrap();
        let samples = [line("break/2", "C2"), line("break/5", "D2")];
        desk.call("Juniper", look, json!({})).unwrap();
        desk.does(json!([{"set": {"kit/sampler.samples": samples}}]));
        let (cuts, before) = (desk.slices(), desk.records().clone());

        // Two of them are so close that they show the same number, and it keeps both.
        let mut shown = desk.shown();
        assert_eq!(shown.len(), 6);
        desk.does(cut(json!(shown)));
        assert!(before == *desk.records(), "{beats:?}: {shown:?}");

        // Only the one that's moved goes, with what played it.
        shown[1] = json!(0.3);
        let says = desk.does(cut(json!(shown)));
        let lost =
            "\nKit/Sampler lost 1 entry of its samples, because its slice is gone: the one on C2\n";
        assert!(says.contains(lost), "{says}");
        let now = desk.slices();
        let kept = cuts.iter().filter(|cut| now.contains(cut)).count();
        assert_eq!((kept, now.len()), (5, 6), "{beats:?}");
        desk.undoes(None);
        assert!(before == *desk.records());
    }
}

#[test]
fn it_says_what_lost_its_slice_and_one_undo_brings_it_back() {
    let mut desk = desk(Some(8.0));
    desk.does(cut(json!("8 equal")));
    let samples = [
        line("break/1", "C2"),
        line("break/2", "D2"),
        line("break/4", "F2"),
        json!({"sample": "break/6", "lowest": "C3", "highest": "C4"}),
    ];
    desk.does(json!([{"set": {"kit/sampler.samples": samples, "kit/grains.sample": "break/3"}}]));
    let before = desk.records().clone();
    let says = desk.does(cut(json!([0, 0.5])));
    let expected = "\
Break has 2 slices: Break/1 to Break/2. They start at 0 and 0.5 beats
hear with \"what\": [\"Break\"] says how loud and how bright each one is
Kit/Sampler lost 3 entries of its samples, because their slices are gone: the ones on D2, F2 and C3 to C4
Slices are numbered by where they start, so Break/2 is another slice now. What played a slice still plays the same one
Kit/Grains has no recording now, so it makes no sound";
    assert_eq!(says, expected);
    desk.undoes(None);
    assert!(before == *desk.records());
    // What a later step gives a recording again isn't said to have none.
    desk.call("Juniper", look, json!({})).unwrap();
    let says = desk.does(json!([
        {"set": {"break.slices": [0, 0.5]}},
        {"set": {"kit/grains.sample": "break/2"}}
    ]));
    assert!(!says.contains("no recording"), "{says}");
}

#[test]
fn new_slices_are_there_from_the_next_step_on() {
    let mut desk = desk(Some(8.0));
    let says = desk.does(json!([
        {"set": {"break.beats": 4, "break.slices": "4 equal"}},
        {"set": {"kit/sampler.samples": [line("break/4", "C2")]}}
    ]));
    // The number of beats in the same step counts already.
    assert!(says.contains("4 slices, 1 beat each"), "{says}");
    assert!(!says.contains("Nothing plays them"), "{says}");

    let id = desk.slices()[1].1.to_string();
    for (name, to, slice) in [
        ("kit/grains.sample", json!("break/1"), "Break/1"),
        // This name comes before the sample's own in the alphabet, and the others after it.
        ("KIT/grains.sample", json!("BREAK / 7"), "Break/7"),
        (
            "KIT/sampler.samples",
            json!([line("break/1", "C2")]),
            "Break/1",
        ),
        ("kit/grains.sample", json!(id), id.as_str()),
        (
            "kit/sampler.samples",
            json!([line("break", "C2"), line("break/9", "D2")]),
            "Break/9",
        ),
    ] {
        let no = desk.refuses(json!([{"set": {"break.slices": "8 equal", name: to}}]));
        let says = format!(
            "This step cuts Break, so it can't use {slice} as well. Cut it in a step before this one."
        );
        assert!(no.starts_with(&says), "{no}");
    }
    // The whole sample is the same before and after.
    desk.does(json!([{"set": {"break.slices": "8 equal", "kit/grains.sample": "break"}}]));
}

#[test]
fn what_someone_else_plays_is_not_lost_unseen() {
    for (name, theirs) in [
        ("kit/sampler.samples", json!([line("break/2", "E2")])),
        ("kit/grains.sample", json!("break/2")),
    ] {
        let mut desk = desk(Some(8.0));
        desk.does(cut(json!("4 equal")));
        let theirs = json!({"steps": [{"set": {name: theirs}}]});
        // An agent looks before its first edit.
        desk.call("Fern", look, json!({})).unwrap();
        desk.call("Fern", edit, theirs).unwrap();
        // This one keeps what Fern plays.
        desk.does(cut(json!("8 equal")));
        let no = desk.refuses(cut(json!([0, 0.5])));
        assert!(no.starts_with("Someone else changed this"), "{no}");
        desk.does(cut(json!([0, 0.5])));
        assert_eq!(desk.frames().len(), 2);
    }
}

/// The same number is another place once someone has changed how many beats there are.
#[test]
fn places_in_old_beats_are_refused_once() {
    // From 8 beats to 4, and from seconds to beats.
    for (had, places) in [(Some(8.0), json!([0, 1, 2])), (None, json!([0, 0.5, 1]))] {
        let mut desk = desk(had);
        desk.does(cut(json!("4 equal")));
        let sample = desk.id(Kind::Sample, "Break");
        let steps = vec![Step::set(sample, "beats", 4.0)];
        desk.song.edit(steps, by("Fern")).unwrap();
        let no = desk.refuses(cut(places.clone()));
        assert!(no.starts_with("Someone else changed this"), "{no}");
        assert!(no.contains("4 beats long"), "{no}");
        desk.does(cut(places.clone()));
        let last = places[2].as_f64().unwrap() / 4.0 * 96_001.0;
        assert_eq!(desk.frames()[2], last.round() as i64);
        // Taking them all away needs no beats, but it asks for the same.
        let steps = vec![Step::set(sample, "beats", 8.0)];
        desk.song.edit(steps, by("Fern")).unwrap();
        desk.refuses(cut(json!([])));
        desk.does(cut(json!([])));
        assert!(desk.frames().is_empty());
    }
}

#[test]
fn what_cannot_be_cut_says_what_to_do() {
    let many: Vec<f64> = (0..80).map(|n| f64::from(n) / 10.0).collect();
    let ways = "Use \"hits\", 2 to 64 equal parts such as \"8 equal\", or a list of places such as [0, 0.75, 1.5].";
    let long = "Break is 8 beats long, so no slice can start at";
    let fix = "Use places from 0 to just under 8 beats.";
    let place = "Use beats from its start, as plain numbers, such as [0, 0.75, 1.5].";
    let mut in_beats = desk(Some(8.0));
    for (to, says) in [
        (
            json!("100 equal"),
            format!("\"100 equal\" can't be Break.slices. {ways}"),
        ),
        (
            json!("1 equal"),
            format!("\"1 equal\" can't be Break.slices. {ways}"),
        ),
        (
            json!("-8 equal"),
            format!("\"-8 equal\" can't be Break.slices. {ways}"),
        ),
        (json!(8), format!("\"8\" can't be Break.slices. {ways}")),
        (
            json!(null),
            format!("\"null\" can't be Break.slices. {ways}"),
        ),
        (json!([0, 9.5, 11]), format!("{long} 9.5. {fix}")),
        (json!([8]), format!("{long} 8. {fix}")),
        (json!([1e300]), format!("{long} 1")),
        (
            json!([0, "1|3"]),
            format!("\"1|3\" isn't a place in Break. {place}"),
        ),
        (
            json!([-0.5]),
            format!("\"-0.5\" isn't a place in Break. {place}"),
        ),
        (
            json!([[0]]),
            format!("\"[0]\" isn't a place in Break. {place}"),
        ),
        (
            json!(many),
            "That's 80 places, and a sample can have 64 slices at most. Use fewer.".into(),
        ),
    ] {
        let no = in_beats.refuses(cut(to));
        assert!(no.starts_with(&says), "{no}\n{says}");
    }
    let id = in_beats.id(Kind::Sample, "Break").to_string() + ".slices";
    let no = in_beats.refuses(json!([{"set": {"break.slices": [0], id.as_str(): "8 equal"}}]));
    assert!(no.starts_with("This sets Break.slices twice. "), "{no}");

    let mut in_seconds = desk(None);
    let no = in_seconds.refuses(cut(json!(["x"])));
    assert!(no.contains("Use seconds from its start"), "{no}");
    let no = in_seconds.refuses(cut(json!([2.5])));
    assert!(
        no.starts_with("Break is 2 seconds long, so no slice can start at 2.5. "),
        "{no}"
    );
}

/// Bursts at these samples, each this loud, over a hum that's this loud.
fn drums(long: usize, at: &[(usize, f32)], hum: f32) -> Vec<[f32; 2]> {
    let mut sound: Vec<[f32; 2]> = (0..long)
        .map(|i| [hum * (i as f32 * 0.02).sin(); 2])
        .collect();
    for (start, level) in at {
        for (i, sample) in sound[*start..].iter_mut().take(2_400).enumerate() {
            let x = level * (-(i as f32) / 400.0).exp() * (i as f32 * 0.9).cos();
            *sample = sample.map(|had| had + x);
        }
    }
    sound
}

const LONG: usize = 96_001;
const FOUR: [(usize, f32); 4] = [(0, 0.8), (24_000, 0.2), (36_000, 0.4), (72_000, 0.1)];

/// The break is loaded, with these drums in it.
fn with_drums(beats: Option<f64>, at: &[(usize, f32)], hum: f32) -> Desk {
    let mut desk = desk(beats);
    let sound = drums(LONG, at, hum);
    desk.song.loaded(vec![("break.wav", 48_000, sound)]);
    desk
}

#[test]
fn hits_are_cut_just_before_each_and_what_is_shown_goes_back() {
    let mut desk = with_drums(None, &FOUR, 0.0);
    let says = desk.does(cut(json!("Hits")));
    let has = "Break has 4 slices, one at each hit: Break/1 to Break/4. They start at 0, 0.4";
    assert!(says.starts_with(has), "{says}");
    assert!(says.ends_with(UNUSED), "{says}");
    let frames = desk.frames();
    for (frame, (hit, _)) in frames.iter().zip(FOUR) {
        let early = hit as i64 - frame;
        assert!((0..=150).contains(&early), "{frame} for {hit}");
    }
    let cuts = desk.slices();
    let shown = desk.shown();
    desk.does(cut(json!(shown)));
    assert_eq!(desk.slices(), cuts);
}

#[test]
fn cutting_equal_parts_at_the_hits_says_what_it_cost_and_one_undo_brings_it_back() {
    let mut desk = with_drums(Some(8.0), &FOUR, 0.0);
    desk.does(cut(json!("8 equal")));
    let samples = [line("break/1", "C2"), line("break/2", "D2")];
    desk.does(json!([{"set": {"kit/sampler.samples": samples}}]));
    let before = desk.records().clone();
    let says = desk.does(cut(json!("hits")));
    let lost =
        "\nKit/Sampler lost 1 entry of its samples, because its slice is gone: the one on D2\n";
    assert!(says.contains(lost), "{says}");
    desk.undoes(None);
    assert!(before == *desk.records());
}

#[test]
fn what_is_heard_before_the_first_hit_has_a_slice() {
    let mut desk = with_drums(Some(8.0), &FOUR[1..], 0.01);
    let says = desk.does(cut(json!("hits")));
    let has = "Break has 4 slices: what's before the first hit, and one at each of 3 hits: Break/1 to Break/4. \
               They start at 0, ";
    assert!(says.starts_with(has), "{says}");
    let mut desk = with_drums(Some(8.0), &FOUR[1..2], 0.003);
    let says = desk.does(cut(json!("hits")));
    let has = "Break has 2 slices: what's before the hit, and one at the hit: Break/1 to Break/2. They start at 0 and ";
    assert!(says.starts_with(has), "{says}");
}

#[test]
fn of_too_many_hits_the_strongest_are_used() {
    // Every fifth is quiet, and there are 80. They have room, because a quiet one close behind a loud one is missed.
    const EACH: usize = 4_800;
    let many: Vec<(usize, f32)> = (0..80)
        .map(|n| (n * EACH, if n % 5 == 4 { 0.1 } else { 0.7 }))
        .collect();
    let mut desk = desk(None);
    let sample = desk.id(Kind::Sample, "Break");
    let long = Step::set(sample, "frames", (80 * EACH) as i64);
    desk.song.edit(vec![long], by("Juniper")).unwrap();
    let mut sound = vec![[0.0; 2]; 80 * EACH];
    for (start, level) in &many {
        for i in 0..1_200 {
            // Short ones, so that each is clear of the one before.
            let x = level * (-(i as f32) / 80.0).exp() * (i as f32 * 0.9).cos();
            sound[start + i] = [x; 2];
        }
    }
    desk.song.loaded(vec![("break.wav", 48_000, sound)]);
    let says = desk.does(cut(json!("hits")));
    assert!(
        says.contains("\nThere are 80 hits. The 64 strongest are used\n"),
        "{says}"
    );
    let frames = desk.frames();
    assert_eq!(frames.len(), 64);
    let is_loud = |frame: &i64| (*frame + 150) / EACH as i64 % 5 != 4;
    assert!(frames.iter().all(is_loud), "{frames:?}");
}

/// In the order 3, 1 and 4: each is as loud as its own drum, and nothing of another is in it.
#[test]
fn each_slice_plays_its_own_drum() {
    // Not one that begins with the recording: a note fades in over 1 ms, which would take the edge off that.
    let [(_, loud), rest @ ..] = FOUR;
    let four = [&[(480, loud)], &rest[..]].concat();
    let mut desk = with_drums(None, &four, 0.0);
    desk.does(json!([
        {"set": {"break.slices": "hits"}},
        {"set": {"kit/sampler.samples": [line("break/3", "C2"), line("break/1", "D2"), line("break/4", "E2")]}},
        {"add": "clip", "to": "kit", "at": "1|1", "loop": "1 bar",
         "notes": "1|1 C2 .5 v127\n1|2 D2 .5 v127\n1|3 E2 .5 v127"}
    ]));
    let mut heard = vec![];
    let render = desk.song.to_hear(dawai::What::Song);
    render.run(|piece| heard.extend_from_slice(piece)).unwrap();
    let peak = |beat: usize| {
        let of = &heard[beat * 24_000..(beat + 1) * 24_000];
        of.iter().map(|sample| sample[0].abs()).fold(0.0, f32::max)
    };
    let [third, first, fourth] = [0, 1, 2].map(peak);
    assert!((first / third - 2.0).abs() < 0.1, "{first} and {third}");
    assert!((first / fourth - 8.0).abs() < 0.4, "{first} and {fourth}");
}

#[test]
fn hits_that_cannot_be_found_say_why() {
    let mut desk = desk(None);
    let no = desk.refuses(cut(json!("hits")));
    let missing = "The file of Break is missing, so its hits can't be found. Use \"8 equal\", or ask the person where it is.";
    assert!(no.starts_with(missing), "{no}");

    desk.song
        .loaded(vec![("break.wav", 48_000, vec![[0.0; 2]; LONG])]);
    let no = desk.refuses(cut(json!("hits")));
    let none = "There are no clear hits in Break. Cut it in equal parts: \"8 equal\".";
    assert!(no.starts_with(none), "{no}");

    let sample = desk.id(Kind::Sample, "Break");
    let long = Step::set(sample, "frames", 605i64 * 48_000);
    desk.song.edit(vec![long], by("Juniper")).unwrap();
    let no = desk.refuses(cut(json!("hits")));
    let long = "Break is 11 minutes long, and dawai can find hits in 10 minutes at most. Use equal parts such as \"8 equal\", \
                or a list of places such as [0, 0.75, 1.5].";
    assert!(no.starts_with(long), "{no}");
}

/// Someone else cut the sample again, so a number the agent knows can mean another slice (#488).
#[test]
fn a_number_that_means_another_slice_is_refused_until_it_has_been_seen() {
    let mut desk = desk(Some(8.0));
    desk.does(cut(json!("4 equal")));
    let cuts = |desk: &mut Desk, to: Json| {
        // What it takes away can be what Robin plays.
        desk.call("Juniper", look, json!({})).unwrap();
        desk.does(cut(to));
    };
    let robin = |desk: &mut Desk, steps: &Json| desk.call("Robin", edit, json!({"steps": steps}));
    let looks = |desk: &mut Desk| desk.call("Robin", look, json!({})).unwrap();
    let kit = |slice: &str| json!([{"set": {"kit/sampler.samples": [line(slice, "C2")]}}]);
    let grains = |slice: &str| json!([{"set": {"kit/grains.sample": slice}}]);
    looks(&mut desk);

    // A later cut moves only the numbers after it.
    cuts(&mut desk, json!([0, 2, 4, 5, 6]));
    robin(&mut desk, &kit("break/2")).unwrap();
    for steps in [kit("break/4"), grains("break/4")] {
        let before = desk.records().clone();
        let number = desk.newest();
        let no = robin(&mut desk, &steps).unwrap_err();
        assert!(before == *desk.records());
        for part in [
            "Someone else changed this, and you hadn't seen it yet:\n",
            "\n  #",
            "\nHow it is now:\n",
            "slice 5",
            "Break/4 doesn't mean what it did when you last saw Break. Take the number or id you mean from the list above and \
             send your edit again. The same edit again uses Break/4 as it is now. Nothing was changed.",
        ] {
            assert!(no.contains(part), "{part}: {no}");
        }
        assert!(!no.contains("replaces"), "{no}");
        // It has seen them now.
        robin(&mut desk, &steps).unwrap();
        assert_ne!(desk.newest(), number);
        // For the next one, someone does it once more after a look.
        cuts(&mut desk, json!([0, 2, 4, 6]));
        looks(&mut desk);
        cuts(&mut desk, json!([0, 2, 4, 5, 6]));
    }

    // There were four, so five meant nothing. By its id it's always the same.
    let no = robin(&mut desk, &kit("break/5")).unwrap_err();
    assert!(no.contains("Break/5 doesn't mean"), "{no}");
    cuts(&mut desk, json!([0, 1, 2, 4, 5, 6]));
    let five = desk.slices()[4].1;
    robin(&mut desk, &kit(&five.to_string())).unwrap();

    // The first is gone, so two is one it has seen under another number. Two at once are named together.
    looks(&mut desk);
    cuts(&mut desk, json!([1, 2, 4, 5, 6]));
    let two =
        json!([{"set": {"kit/sampler.samples": [line("break/2", "C2"), line("break/3", "D2")]}}]);
    let no = robin(&mut desk, &two).unwrap_err();
    assert!(
        no.contains("Break/2 and Break/3 don't mean what they did when you last saw Break. "),
        "{no}"
    );

    // Cut again, and back as it was: every number means what it did.
    looks(&mut desk);
    cuts(&mut desk, json!("16 equal"));
    desk.undoes(None);
    robin(&mut desk, &kit("break/3")).unwrap();
}

/// What an agent cuts itself it knows, whoever cut it before.
#[test]
fn after_its_own_cut_every_number_is_known() {
    let mut desk = desk(Some(8.0));
    let cuts = |desk: &mut Desk, to: Json| {
        // What it takes away can be what Robin plays.
        desk.call("Juniper", look, json!({})).unwrap();
        desk.does(cut(to));
    };
    let robin = |desk: &mut Desk, steps: Json| desk.call("Robin", edit, json!({"steps": steps}));
    let kit = |slice: &str| json!({"set": {"kit/sampler.samples": [line(slice, "C2")]}});
    desk.call("Robin", look, json!({})).unwrap();
    cuts(&mut desk, json!("4 equal"));
    // In one edit, and in the one after it. Nothing that was there is taken away.
    robin(
        &mut desk,
        json!([{"set": {"break.slices": "8 equal"}}, kit("break/3")]),
    )
    .unwrap();
    robin(&mut desk, json!([kit("break/4")])).unwrap();

    // Someone's work and a number in one edit: one refusal says both.
    desk.does(json!([{"set": {"kit.level": "-3 dB"}}, {"set": {"break.slices": "16 equal"}}]));
    let both = json!([{"set": {"kit.level": "-6 dB"}}, kit("break/2")]);
    let no = robin(&mut desk, both.clone()).unwrap_err();
    let first = "The same edit again uses Break/2 as it is now. Fit your edit to that and send it again. Sending the same \
                 edit again replaces ";
    assert!(
        no.contains(first) && no.ends_with(" work. Nothing was changed."),
        "{no}"
    );
    robin(&mut desk, both).unwrap();
}

/// The song's thread asks for slow work and goes on at once, whatever that work takes.
#[test]
fn slow_work_does_not_hold_up_the_song() {
    let mut desk = with_drums(None, &FOUR, 0.0);
    let ((go, waits), (tell, told)) = (channel(), channel());
    let job = move || {
        let _ = waits.recv_timeout(Duration::from_secs(3)); // held up, but not for ever if this fails
        tell.send(()).unwrap();
    };
    Dawai::works(&mut desk.song, Box::new(job)).unwrap();
    desk.does(cut(json!("8 equal")));
    assert_eq!(desk.slices().len(), 8);
    assert!(told.try_recv().is_err(), "it was waited for");
    go.send(()).unwrap();
    told.recv_timeout(Duration::from_secs(20)).unwrap();
}

#[test]
fn one_line_is_the_same_as_each_slice_written_out() {
    for how in ["4 equal", "hits"] {
        let [mut short, mut long] = [0, 1].map(|_| with_drums(Some(8.0), &FOUR, 0.0));
        let says = short.does(json!([{"set": {"break.slices": how}}, all_from("C2")]));
        assert!(
            says.contains("Break/1 to Break/4 are on C2 to D#2, one note each"),
            "{says}"
        );
        long.does(cut(json!(how)));
        let notes = ["C2", "C#2", "D2", "D#2"];
        let lines: Vec<Json> = (1..)
            .zip(notes)
            .map(|(n, note)| line(&format!("break/{n}"), note))
            .collect();
        long.does(json!([{"set": {"kit/sampler.samples": lines}}]));
        let shown = |desk: &mut Desk| {
            let look = desk.call("Juniper", look, json!({"at": ["kit/sampler"]}));
            no_ids(&look.unwrap())
        };
        assert_eq!(shown(&mut short), shown(&mut long), "{how}");
    }
}

#[test]
fn cut_again_what_played_goes_on_and_the_reply_has_the_line() {
    let mut desk = desk(Some(8.0));
    desk.does(json!([{"set": {"break.slices": "8 equal"}}, all_from("C2")]));
    let kit = |desk: &mut Desk| {
        desk.call("Juniper", look, json!({"at": ["kit/sampler"]}))
            .unwrap()
    };
    let before = kit(&mut desk);
    let says = desk.does(cut(json!("16 equal")));
    let again = "Kit/Sampler had every slice on a note of its own, from C2. To have that again: \
                 {\"set\": {\"kit/sampler.samples\": [{\"slices\": \"break\", \"from\": \"C2\"}]}}";
    assert!(says.ends_with(again), "{says}");
    // The eight that played are on the same notes as before.
    assert_eq!(
        kit(&mut desk).matches("Break/").count(),
        before.matches("Break/").count()
    );
    let line = again.split_once("again: ").unwrap().1;
    let says = desk.does(json!([serde_json::from_str::<Json>(line).unwrap()]));
    assert!(
        says.contains("Break/1 to Break/16 are on C2 to D#3, one note each"),
        "{says}"
    );
}

#[test]
fn the_line_is_left_out_if_it_would_be_refused_or_undo_something() {
    for (also, to) in [
        (json!({}), json!([])),
        (json!({"trim": "-6 dB"}), json!("16 equal")),
        (json!({"follow": "on"}), json!("16 equal")),
    ] {
        let mut desk = desk(Some(8.0));
        let mut line = json!({"slices": "break", "from": "C2"});
        line.as_object_mut()
            .unwrap()
            .extend(also.as_object().unwrap().clone());
        desk.does(
            json!([{"set": {"break.slices": "8 equal"}}, {"set": {"kit/sampler.samples": [line]}}]),
        );
        let says = desk.does(cut(to));
        assert!(!says.contains("To have that again"), "{says}");
    }
}

#[test]
fn a_line_for_all_slices_that_cant_be_is_refused() {
    let mut desk = desk(Some(8.0));
    let not_cut = desk.refuses(json!([all_from("C2")]));
    assert!(
        not_cut.contains("Break isn't cut into slices. Cut it first: "),
        "{not_cut}"
    );
    let same = json!([{"set": {"break.slices": "4 equal", "kit/sampler.samples": [{"slices": "break", "from": "C2"}]}}]);
    let same = desk.refuses(same);
    assert!(
        same.contains("This step cuts Break, so it can't use its slices as well. "),
        "{same}"
    );
    desk.does(cut(json!("4 equal")));
    for (line, why) in [
        (
            json!({"slices": "break"}),
            "\"slices\" needs \"from\": the note for the first one. ",
        ),
        (
            json!({"slices": "break", "from": "C2", "lowest": "C2"}),
            "A line with \"slices\" can't have \"lowest\" too. ",
        ),
        (
            json!({"slices": "break", "from": "F9"}),
            "Break has 4 slices, and from F9 there are only 3 notes. Use \"from\": \"E9\" or lower",
        ),
    ] {
        let said = desk.refuses(json!([{"set": {"kit/sampler.samples": [line]}}]));
        assert!(said.contains(why), "{said}");
    }
}
