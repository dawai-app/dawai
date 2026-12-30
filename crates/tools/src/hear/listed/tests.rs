use super::*;
use crate::test_song::{Small, quarters, small};
use song::{Part, Step};

/// The level of the track of this name.
fn level(small: &Small, name: &str) -> Id {
    let song = small.made.song().records();
    let mut tracks = song.of(Kind::Track);
    let track = tracks.find(|(id, _)| song.name(*id) == Some(name));
    let (track, _) = track.expect("there's one of that name");
    song.own_node(track, Part::Level).expect("a track has one")
}

/// The tracks that are touched when these are done to the song, by name.
fn after(small: &Small, steps: Vec<Step>) -> Option<Vec<String>> {
    let was = small.made.song().records().clone();
    let then = was.clone().with(steps.clone()).expect("the steps fit");
    touched(&was, &then, &steps).map(|all| {
        // One that's removed has its name in the song as it was.
        let name = |id| then.name(id).or_else(|| was.name(id)).expect("a name");
        let mut all: Vec<String> = all.into_iter().map(|id| name(id).to_string()).collect();
        all.sort();
        all
    })
}

fn named(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|&name| name.to_string()).collect())
}

fn down(small: &Small, name: &str) -> Vec<Step> {
    vec![Step::set(level(small, name), "set.level", -6.0)]
}

#[test]
fn a_track_and_what_its_sound_goes_into() {
    let small = small();
    assert_eq!(after(&small, down(&small, "Bass")), named(&["Bass"]));
    assert_eq!(
        after(&small, down(&small, "Pads")),
        named(&["Pads", "Reverb"])
    );
    assert_eq!(after(&small, down(&small, "Reverb")), named(&["Reverb"]));
    assert_eq!(after(&small, vec![]), named(&[]));
    // What's for Master is no track's.
    assert_eq!(after(&small, down(&small, "Master")), named(&[]));
}

#[test]
fn what_a_removed_thing_was_cabled_to_is_listed() {
    let small = small();
    let song = small.made.song().records();
    let mut tracks = song.of(Kind::Track);
    let reverb = tracks.find(|(id, _)| song.name(*id) == Some("Reverb"));
    let (reverb, _) = reverb.expect("there's one");
    // The pads send to it.
    let both = named(&["Pads", "Reverb"]);
    assert_eq!(after(&small, vec![Step::Remove(reverb)]), both);
    let mut nodes = song.of(Kind::Node);
    let send = nodes.find(|(id, _)| song.name(*id) == Some("Reverb"));
    let (send, _) = send.expect("the node that sends");
    assert_eq!(after(&small, vec![Step::Remove(send)]), both);
}

#[test]
fn a_macro_is_about_what_it_moves() {
    let small = small();
    let turned = vec![Step::set(small.energy, "set.value", 0.7)];
    assert_eq!(after(&small, turned), named(&["Bass"]));
}

#[test]
fn what_something_on_master_moves_is_listed() {
    let mut small = small();
    let sweep = small.made.node(Id::MAIN, "macro", "Sweep");
    small.made.moved(sweep, small.filter, "cutoff", 12.0);
    let turned = vec![Step::set(sweep, "set.value", 0.7)];
    assert_eq!(after(&small, turned), named(&["Bass"]));
}

#[test]
fn what_is_for_every_track_lists_all() {
    let small = small();
    let tempo = small.made.song().records().of(Kind::Tempo).next();
    let tempo = tempo.map(|(id, _)| id).expect("a new song has one");
    assert_eq!(after(&small, vec![Step::set(tempo, "bpm", 100.0)]), None);
    let end = Step::set(Id::SONG, "end", quarters(64.0));
    assert_eq!(after(&small, vec![end]), None);
    let moves_the_tempo = Step::set(small.energy, "tempo", 20.0);
    assert_eq!(after(&small, vec![moves_the_tempo]), None);
}
