//! Cutting a sample into slices. The samples are put in the song by hand: agents can't add one yet.
use super::*;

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

const UNUSED: &str = "\nNothing plays them yet. In a sampler's samples, give each its own note: \
                      {\"sample\": \"break/1\", \"lowest\": \"C2\", \"highest\": \"C2\", \"follow\": \"off\"}";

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

    fn undoes(&mut self) {
        let song = self.song.stage().song();
        let newest = song.since(0).next_back().unwrap().number;
        self.song.undo(newest, by("p1")).unwrap();
    }
}

#[test]
fn equal_parts_say_how_long_each_is() {
    let mut desk = desk(Some(8.0));
    let says = desk.does(cut(json!("8 equal")));
    let has = "Break has 8 slices, 1 beat each: Break/1 to Break/8";
    assert_eq!(says, format!("{has}{UNUSED}"));
    // One is 12,000 frames and an eighth of one, and half of one is rounded up.
    let at = [0, 12_000, 24_000, 36_000, 48_001, 60_001, 72_001, 84_001];
    assert_eq!(desk.frames(), at);
    let first = desk.slices();

    // Chopped finer, the first eight stay, and so does what plays them.
    desk.does(json!([{"set": {"kit/sampler.samples": [line("break/3", "C2")]}}]));
    let says = desk.does(cut(json!("16 equal")));
    let has = "Break has 16 slices, 0.5 beats each: Break/1 to Break/16\n\
               Slices are numbered by where they start, so Break/2 is another slice now. What played a slice still plays \
               the same one";
    assert_eq!(says, has);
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
    assert_eq!(says, format!("{has}{UNUSED}"));
    assert_eq!(in_beats.frames(), [0, 9000, 18_000, 24_000]);

    let mut in_seconds = desk(None);
    let says = in_seconds.does(cut(json!([0.21, 1])));
    let has = "Break has 2 slices: Break/1 to Break/2. They start at 0.21 and 1 seconds\n\
               What's before 0.21 seconds is in no slice";
    assert_eq!(says, format!("{has}{UNUSED}"));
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
        desk.undoes();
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
    desk.does(
        json!([{"set": {"kit/sampler.samples": samples, "kit/grains.recording": "break/3"}}]),
    );
    let before = desk.records().clone();
    let says = desk.does(cut(json!([0, 0.5])));
    let expected = "\
Break has 2 slices: Break/1 to Break/2. They start at 0 and 0.5 beats
Kit/Sampler lost 3 entries of its samples, because their slices are gone: the ones on D2, F2 and C3 to C4
Slices are numbered by where they start, so Break/2 is another slice now. What played a slice still plays the same one
Kit/Grains has no recording now, so it makes no sound";
    assert_eq!(says, expected);
    desk.undoes();
    assert!(before == *desk.records());
    // What a later step gives a recording again isn't said to have none.
    desk.call("Juniper", look, json!({})).unwrap();
    let says = desk.does(json!([
        {"set": {"break.slices": [0, 0.5]}},
        {"set": {"kit/grains.recording": "break/2"}}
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
        ("kit/grains.recording", json!("break/1"), "Break/1"),
        // This name comes before the sample's own in the alphabet, and the others after it.
        ("KIT/grains.recording", json!("BREAK / 7"), "Break/7"),
        (
            "KIT/sampler.samples",
            json!([line("break/1", "C2")]),
            "Break/1",
        ),
        ("kit/grains.recording", json!(id), id.as_str()),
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
    desk.does(json!([{"set": {"break.slices": "8 equal", "kit/grains.recording": "break"}}]));
}

#[test]
fn what_someone_else_plays_is_not_lost_unseen() {
    for (name, theirs) in [
        ("kit/sampler.samples", json!([line("break/2", "E2")])),
        ("kit/grains.recording", json!("break/2")),
    ] {
        let mut desk = desk(Some(8.0));
        desk.does(cut(json!("4 equal")));
        let theirs = json!({"steps": [{"set": {name: theirs}}]});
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
        assert!(no.contains("Fern: ") && no.contains("4 beats"), "{no}");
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
    let ways =
        "Use 2 to 64 equal parts such as \"8 equal\", or a list of places such as [0, 0.75, 1.5].";
    let long = "Break is 8 beats long, so no slice can start at";
    let fix = "Use places from 0 to just under 8 beats.";
    let place = "Use beats from its start, as plain numbers, such as [0, 0.75, 1.5].";
    let mut in_beats = desk(Some(8.0));
    for (to, says) in [
        (
            json!("hits"),
            "dawai can't find the hits in a sample yet. Use equal parts such as \"8 equal\", or a list of places such as \
             [0, 0.75, 1.5]."
                .to_string(),
        ),
        (json!("100 equal"), format!("\"100 equal\" can't be Break.slices. {ways}")),
        (json!("1 equal"), format!("\"1 equal\" can't be Break.slices. {ways}")),
        (json!("-8 equal"), format!("\"-8 equal\" can't be Break.slices. {ways}")),
        (json!(8), format!("\"8\" can't be Break.slices. {ways}")),
        (json!(null), format!("\"null\" can't be Break.slices. {ways}")),
        (json!([0, 9.5, 11]), format!("{long} 9.5. {fix}")),
        (json!([8]), format!("{long} 8. {fix}")),
        (json!([1e300]), format!("{long} 1")),
        (json!([0, "1|3"]), format!("\"1|3\" isn't a place in Break. {place}")),
        (json!([-0.5]), format!("\"-0.5\" isn't a place in Break. {place}")),
        (json!([[0]]), format!("\"[0]\" isn't a place in Break. {place}")),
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
