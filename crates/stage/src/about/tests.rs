//! What's found quickly is what looking through the whole edit for each thing finds.
use super::*;
use song::random::{Dice, allowed};
use song::{Song, Step};
use song_tests::{all_nodes, by, make};

#[path = "../../../song/tests/common/mod.rs"]
mod song_tests;

/// The same as `About` in the plainest way, which takes far too long for an edit with thousands of notes.
struct Plain<'a> {
    song: &'a Records,
    sound: &'a Records,
    facts: &'a [Fact],
}

impl<'a> Plain<'a> {
    fn versions(&self, id: Id) -> Vec<&'a Record> {
        let now = [self.song.get(id), self.sound.get(id)];
        let had = self.facts.iter().filter_map(|fact| match fact {
            Fact::Made(of, record) | Fact::Gone(of, record) if *of == id => Some(record),
            _ => None,
        });
        now.into_iter().flatten().chain(had).collect()
    }

    /// Whether it's in a clip that can be heard, or in none.
    fn part_heard(&self, id: Id, before: &Heard) -> bool {
        let versions = self.versions(id);
        if id.kind() != Kind::Clip {
            let mut owners = versions.iter().map(|record| record.owner());
            return owners.any(|of| of.is_none_or(|of| self.part_heard(of, before)));
        }
        let Some(stretches) = &before.stretches else {
            return true;
        };
        let time = |record: &Record, field| record.get(field).and_then(Value::time);
        let mut times = versions
            .iter()
            .filter_map(|r| time(r, "at").zip(time(r, "for")));
        let plays = times.any(|(at, long)| {
            let end = Ticks(at.0.saturating_add(long.0));
            stretches.iter().any(|(from, to)| at < *to && end > *from)
        });
        plays || (before.launched)(id)
    }
}

const IN_CLIPS: [Kind; 4] = [Kind::Clip, Kind::Note, Kind::Curve, Kind::Point];

#[test]
fn what_an_edit_is_about_is_what_looking_at_all_of_it_says() {
    let (mut heard, mut not_heard, mut again) = (0, 0, 0);
    for seed in 0..12 {
        let mut dice = Dice::new(seed);
        let mut song = Song::new(all_nodes());
        let mut sound = song.records().clone();
        for n in 0..60 {
            let steps = allowed(&mut song, &mut dice);
            song.edit(steps, by("me")).unwrap();
            if dice.one_in(6) {
                sound = song.records().clone();
            }
            // Several changes as if they were one, so that the same thing is in it more than once.
            let from = song.since(0).count() as i64 - dice.whole(1, 12);
            let last = song.since(0).skip(from.max(0) as usize);
            let all: Vec<Fact> = last.flat_map(|change| change.facts.clone()).collect();
            let which = format!("seed {seed}, edit {n}");
            let plain = Plain {
                song: song.records(),
                sound: &sound,
                facts: &all,
            };
            let about = About::new(song.records(), &sound, &all);
            for fact in &all {
                let had: Vec<_> = about.versions(fact.id()).collect();
                assert_eq!(had, plain.versions(fact.id()), "{which}: {fact:?}");
                let in_it = about.had.iter().filter(|(id, _)| *id == fact.id());
                again += usize::from(in_it.count() > 1);
            }

            // Anything else can be heard whatever clips do.
            let parts = all.iter().filter(|fact| match fact {
                Fact::Set { id, field, .. } => {
                    id.kind() != Kind::Clip && IN_CLIPS.contains(&id.kind())
                        || id.kind() == Kind::Clip && field.to_string() != "name"
                }
                fact => IN_CLIPS.contains(&fact.id().kind()),
            });
            let parts: Vec<Fact> = parts.cloned().collect();
            let from = dice.whole(0, 60) as f64;
            let to = from + dice.whole(0, 8) as f64;
            let stretch = (Ticks::from_quarters(from), Ticks::from_quarters(to));
            let launched = song.records().of(Kind::Clip).map(|(id, _)| id);
            let launched = dice.pick(launched).filter(|_| dice.one_in(4));
            let before = Heard {
                stretches: (!dice.one_in(10)).then(|| vec![stretch]),
                launched: &|clip| Some(clip) == launched,
                runs: &|_| false,
            };
            let plain = Plain {
                facts: &parts,
                ..plain
            };
            let says = parts.iter().any(|f| plain.part_heard(f.id(), &before));
            let about = About::new(song.records(), &sound, &parts);
            assert_eq!(about.heard(&before), says, "{which}");
            if !parts.is_empty() {
                *(if says { &mut heard } else { &mut not_heard }) += 1;
            }
        }
    }
    // Or it would have compared next to nothing.
    assert!(
        heard > 50 && not_heard > 50 && again > 50,
        "{heard} heard, {not_heard} not, {again} there more than once"
    );
}

/// The tracks that the newest change is about, before it has landed.
fn tracks_of_newest(song: &Song, sound: &Records) -> Vec<Id> {
    let change = song.since(0).next_back().unwrap();
    About::new(song.records(), sound, &change.facts).tracks()
}

/// The tracks that an edit with these steps is about, and those that its undo is about. The edit stays undone.
fn there_and_back(song: &mut Song, steps: Vec<Step>) -> [Vec<Id>; 2] {
    let before = song.records().clone();
    let number = song.edit(steps, by("me")).unwrap().unwrap();
    let there = tracks_of_newest(song, &before);
    let after = song.records().clone();
    song.undo(number, by("me")).unwrap();
    [there, tracks_of_newest(song, &after)]
}

fn both_ways(tracks: &[Id]) -> [Vec<Id>; 2] {
    [tracks.to_vec(), tracks.to_vec()]
}

#[test]
fn a_track_that_comes_or_goes_is_not_about_master() {
    let mut song = Song::new(all_nodes());
    let (bass, add) = song.new_track("Bass", 1, 1.0);
    let said = there_and_back(&mut song, add);
    assert_eq!(said, both_ways(&[bass]), "adding it");

    // An id is never used twice, also after an undo.
    let (bass, add) = song.new_track("Bass", 1, 1.0);
    song.edit(add, by("me")).unwrap();
    let said = there_and_back(&mut song, vec![Step::Remove(bass)]);
    assert_eq!(said, both_ways(&[bass]), "removing it");
}

#[test]
fn a_new_track_and_an_effect_on_master_are_about_both() {
    let mut song = Song::new(all_nodes());
    let (bass, mut steps) = song.new_track("Bass", 1, 1.0);
    let effect = song.new_id(Kind::Node);
    steps.push(make(effect, "in=main is=plain name=Effect on=yes"));
    let said = there_and_back(&mut song, steps);
    assert_eq!(said, both_ways(&[Id::MAIN, bass]));
}

#[test]
fn a_new_track_and_its_send_are_about_both() {
    let mut song = Song::new(all_nodes());
    let (reverb, add) = song.new_track("Reverb", 1, 1.0);
    song.edit(add, by("me")).unwrap();
    let (bass, mut steps) = song.new_track("Bass", 1, 2.0);
    let send = song.new_id(Kind::Cable);
    steps.push(make(send, &format!("from={bass} tap=after to={reverb}")));
    let said = there_and_back(&mut song, steps);
    assert_eq!(said, both_ways(&[reverb, bass]));
}

#[test]
fn a_cable_that_leaves_master_is_about_both_and_where_it_goes() {
    let mut song = Song::new(all_nodes());
    let (group, add) = song.new_track("Group", 1, 1.0);
    song.edit(add, by("me")).unwrap();
    let (bass, add) = song.new_track("Bass", 1, 2.0);
    song.edit(add, by("me")).unwrap();
    let cable = song.records().naming_of(bass, Kind::Cable).next();
    let cable = cable.unwrap();
    let said = there_and_back(&mut song, vec![Step::set(cable, "to", group)]);
    assert_eq!(said, both_ways(&[Id::MAIN, group, bass]));
}
