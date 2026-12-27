//! A whole rack that's off, as it sounds. The engine knows nothing of racks.
use common::*;
use song::{Id, Kind, Part, Step};

mod common;

const LEVEL: f32 = 0.25;

/// A level that goes on, and that's made much louder and then dirty.
struct Loud {
    desk: Desk,
    kit: Id,
    both: [Id; 2],
    rack: Id,
}

fn loud() -> Loud {
    let mut desk = Desk::default();
    desk.no_limiter();
    let sample = desk.sample("tone.wav", vec![[LEVEL; 2]; 480_000], &[]);
    let track = desk.track("Bass");
    let kit = desk.node(track, "notes", &[]);
    let sampler = desk.node(kit, "sampler", &[]);
    desk.entry(sampler, "samples", Some(1.0), &[("sample", sample.into())]);
    desk.cable(sampler, kit);
    let louder = desk.node(track, "level", &[("level", 6.0.into())]);
    let drive = desk.node(track, "drive", &[("amount", 24.0.into())]);
    let mute = desk.own(track, Part::Mute);
    desk.cable(kit, louder);
    desk.cable(louder, drive);
    desk.cable(drive, mute);
    let clip = desk.clip(track, 0.0, 8.0, 8.0, 0.0);
    desk.notes(clip, &[(0.0, 8.0, 60, 127)]);
    let rack = desk.make(
        Kind::Rack,
        &[("in", track.into()), ("name", "Growl".into())],
    );
    let both = [louder, drive];
    desk.edit(both.map(|id| Step::set(id, "rack", rack)).to_vec());
    Loud {
        desk,
        kit,
        both,
        rack,
    }
}

#[test]
fn a_rack_that_is_off_is_the_same_plan_as_each_of_its_nodes_off() {
    let mut by_hand = loud();
    let on = told(&by_hand.desk.plan());
    let off = by_hand.both.map(|id| Step::set(id, "on", false));
    by_hand.desk.edit(off.to_vec());
    let expected = told(&by_hand.desk.plan());
    assert_ne!(on, expected);

    let mut l = loud();
    l.desk.set(l.rack, "on", false);
    assert_eq!(told(&l.desk.plan()), expected);
    // One that's off by itself as well stays off once the rack is on.
    l.desk.set(l.both[0], "on", false);
    assert_eq!(told(&l.desk.plan()), expected);
    l.desk.edit(vec![Step::clear(l.rack, "on")]);
    let plan = l.desk.plan();
    let now = l.both.map(|id| node(&plan, id).on);
    assert_eq!(now, [false, true]);
}

#[test]
fn a_rack_that_is_off_is_as_loud_as_what_goes_into_it() {
    let mut l = loud();
    let at = |heard: Vec<[f32; 2]>| heard[2 * BEAT][0];
    let on = at(l.desk.hear(0.0, 3 * BEAT));
    assert!((on - LEVEL).abs() > 0.05, "{on}");
    l.desk.set(l.rack, "on", false);
    let off = at(l.desk.hear(0.0, 3 * BEAT));
    assert!((off - LEVEL).abs() < 0.001, "{off}");
    // With the instrument in it there's nothing to hear.
    l.desk.set(l.kit, "rack", l.rack);
    assert_eq!(at(l.desk.hear(0.0, 3 * BEAT)), 0.0);
}
