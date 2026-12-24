//! Edits that are kept beside the song and worked out on it as it goes on, as a private try is.
use common::{by, nodes};
use song::random::{Dice, allowed};
use song::*;

mod common;

struct Trying {
    song: Song,
    edits: Vec<Vec<Step>>,
}

impl Trying {
    fn together(&mut self) -> Together {
        let edits: Vec<&[Step]> = self.edits.iter().map(Vec::as_slice).collect();
        let together = self.song.together(&edits);
        together.unwrap_or_else(|no| panic!("{no}"))
    }

    fn does(&mut self, steps: Vec<Step>) {
        self.song.edit(steps, by("anna")).unwrap();
    }

    fn track(&mut self, name: &str, order: f64) -> (Id, Vec<Step>) {
        self.song.new_track(name, 1, order)
    }
}

/// Edit 1 names Bass, 2 makes a track, 3 names that, and 4 removes Drums.
fn four() -> (Trying, Id, Id, Id) {
    let mut trying = Trying {
        song: Song::new(nodes()),
        edits: vec![],
    };
    let (bass, steps) = trying.track("Bass", 1.0);
    trying.does(steps);
    let (drums, steps) = trying.track("Drums", 2.0);
    trying.does(steps);
    let (new, makes) = trying.track("Keys", 3.0);
    trying.edits = vec![
        vec![Step::set(bass, "name", "Low")],
        makes,
        vec![Step::set(new, "name", "Bright")],
        vec![Step::Remove(drums)],
    ];
    (trying, bass, drums, new)
}

#[test]
fn edits_together_are_one_change_and_the_song_stays_as_it_is() {
    let (mut trying, bass, drums, new) = four();
    let (before, number) = (trying.song.records().clone(), trying.song.next_number());
    let all = trying.together();
    assert!(all.left_out.is_empty());
    assert!(before == *trying.song.records());
    assert_eq!(number, trying.song.next_number());
    let then = all.song.unwrap();
    assert_eq!(
        [bass, new].map(|id| then.name(id)),
        [Some("Low"), Some("Bright")]
    );
    assert!(then.get(drums).is_none());

    trying.does(all.steps);
    assert!(then == *trying.song.records());
    assert_eq!(trying.song.next_number(), number + 1);
}

#[test]
fn an_edit_that_no_longer_fits_is_left_out_with_whatever_needs_it() {
    let (mut trying, bass, _, new) = four();
    trying.does(vec![Step::Remove(bass)]);
    let all = trying.together();
    assert!(matches!(
        &all.left_out[..],
        [LeftOut {
            edit: 0,
            why: NoFit::Refused(_)
        }]
    ));
    assert_eq!(all.song.unwrap().name(new), Some("Bright"));

    // The second can't be made without its place, and the third is about what it makes.
    trying.edits[1].push(Step::set(bass, "name", "Lower"));
    let all = trying.together();
    let why: Vec<_> = all
        .left_out
        .iter()
        .map(|one| (one.edit, &one.why))
        .collect();
    assert!(
        matches!(
            why[..],
            [
                (0, NoFit::Refused(_)),
                (1, NoFit::Refused(_)),
                (2, NoFit::Needs(1))
            ]
        ),
        "{why:?}"
    );
    assert!(all.song.unwrap().get(new).is_none());
}

#[test]
fn what_others_removed_already_is_as_a_removal_wants_it() {
    let (mut trying, _, drums, _) = four();
    trying.does(vec![Step::Remove(drums)]);
    let all = trying.together();
    assert!(all.left_out.is_empty());
    assert!(!all.steps.contains(&Step::Remove(drums)));

    trying.edits = vec![vec![Step::Remove(drums)]];
    let all = trying.together();
    assert!(all.left_out.is_empty() && all.song.is_none());
}

/// Edits go into a try while others change the song. Whatever is left out really doesn't fit, and the rest is one change.
#[test]
fn a_try_goes_on_top_of_a_song_that_goes_on() {
    let (mut were_left_out, mut went_whole) = (0, 0);
    for seed in 0..150 {
        let mut dice = Dice::new(seed);
        let mut trying = Trying {
            song: Song::new(nodes()),
            edits: vec![],
        };
        for _ in 0..14 {
            if dice.one_in(2) {
                let steps = allowed(&mut trying.song, &mut dice);
                trying.does(steps);
            } else {
                let fit = trying.together().steps;
                let mut ahead = trying.song.clone();
                if !fit.is_empty() {
                    ahead.edit(fit.clone(), by("ben")).unwrap();
                }
                let steps = allowed(&mut ahead, &mut dice);
                // The ids it took are used up in the song too.
                let taken = ahead.new_id(Kind::Note).number();
                while trying.song.new_id(Kind::Note).number() < taken {}
                if trying.song.as_if([fit, steps.clone()].concat()).is_ok() {
                    trying.edits.push(steps);
                }
            }

            let before = trying.song.records().clone();
            let edits: Vec<&[Step]> = trying.edits.iter().map(Vec::as_slice).collect();
            let all = trying.song.together(&edits);
            assert!(before == *trying.song.records(), "seed {seed}");
            assert!(trying.song.records().lookups_are_right(), "seed {seed}");
            // Those that fit one by one can still not go as one change. Then nothing is said of any.
            let Ok(all) = all else { continue };
            if trying.song.clone().edit(edits.concat(), by("ben")).is_ok() {
                assert!(
                    all.left_out.is_empty(),
                    "seed {seed}: it goes as one change"
                );
                went_whole += 1;
            }
            let is_left_out = |n: usize| all.left_out.iter().any(|left| left.edit == n);
            for left in &all.left_out {
                let kept = (0..left.edit).filter(|n| !is_left_out(*n));
                let mut with: Vec<Step> = kept.flat_map(|n| edits[n].to_vec()).collect();
                with.extend(edits[left.edit].to_vec());
                assert!(trying.song.as_if(with).is_err(), "seed {seed}: {left:?}");
                were_left_out += 1;
            }
            let mut song = trying.song.clone();
            let is_changed = song.edit(all.steps, by("ben")).unwrap().is_some();
            assert_eq!(is_changed, all.song.is_some(), "seed {seed}");
            assert!(
                all.song.is_none_or(|then| then == *song.records()),
                "seed {seed}"
            );
        }
    }
    assert!(
        were_left_out > 100 && went_whole > 100,
        "{were_left_out} {went_whole}"
    );
}

/// An edit on top of others sees what they make, and says only what it does itself.
#[test]
fn a_draft_on_top_of_a_try_has_only_its_own_steps() {
    let (mut trying, bass, _, new) = four();
    let before = trying.song.records().clone();
    let under = trying.edits.concat();
    let mut draft = trying.song.draft_on(&under).unwrap();
    assert_eq!(draft.records().name(new), Some("Bright"));
    let step = Step::set(new, "name", "Dull");
    draft.step(step.clone()).unwrap();
    assert!(draft.step(Step::set(bass, "nothing", "x")).is_err());
    let (steps, outcome) = draft.done();
    assert_eq!(steps, [step]);
    assert!(outcome.made.is_empty() && outcome.gone.is_empty());
    assert!(before == *trying.song.records());
    drop(trying.song.draft_on(&under));
    assert!(before == *trying.song.records());
}
