//! An echo in a test song, so that something rings for seconds.
use dawai::OpenSong;
use song::{By, Kind, Part, Step, Who};
use stage::Ask;

/// The tune goes through it from now on. `feedback` is in percent.
pub fn add(open: &mut OpenSong, feedback: f64) {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let track = tracks.find(|id| records.name(*id) == Some("Tune")).unwrap();
    let mute = records.own_node(track, Part::Mute).unwrap();
    let is_box =
        |r: &song::Record| r.owner() == Some(track) && r.get("is") == Some(&"notes".into());
    let voices = records.of(Kind::Node).find(|(_, r)| is_box(r)).unwrap().0;
    let echo = open.make_steps(|song| song.new_id(Kind::Node));
    let node = [
        ("in", track.into()),
        ("is", "echo".into()),
        ("name", "Echo".into()),
        ("on", true.into()),
        ("set.feedback", feedback.into()),
    ];
    let mut steps = vec![Step::make(echo, node)];
    for (from, to) in [(voices, echo), (echo, mute)] {
        let cable = open.make_steps(|song| song.new_id(Kind::Cable));
        let ends = [
            ("from", from.into()),
            ("to", to.into()),
            ("into", "sound".into()),
        ];
        steps.push(Step::make(cable, ends));
    }
    let person = Ask::person(By::new(&Who::new("p1"), 0, 1));
    open.edit(steps, person).unwrap();
}
