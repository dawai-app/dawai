//! A person sets something to what an older change still waits to set. The song has that value already, and it's a change all the
//! same (#1693). Which fields those are, only the stage knows.
use common::{all_nodes, by};
use song::saving::{Opened, make, open};
use song::*;

mod common;

struct Desk {
    song: Song,
    level: Id,
    mute: Id,
}

fn with(song: &mut Song) -> [Id; 2] {
    let (bass, steps) = song.new_track("Bass", 1, 1.0);
    song.edit(steps, by("anna")).unwrap();
    [Part::Level, Part::Mute].map(|part| song.records().own_node(bass, part).unwrap())
}

fn desk() -> Desk {
    let mut song = Song::new(all_nodes());
    let [level, mute] = with(&mut song);
    Desk { song, level, mute }
}

/// As the stage says it: by the name the field has in a change.
fn field(song: &Song, id: Id, name: &str) -> Field {
    let mut facts = song.since(0).flat_map(|change| &change.facts);
    let field = facts.find_map(|fact| match fact {
        Fact::Set { id: of, field, .. } if *of == id && field.to_string() == name => Some(*field),
        _ => None,
    });
    field.expect("it was set before")
}

fn set(song: &mut Song, steps: Vec<Step>, same: &[(Id, Field)]) -> Option<u64> {
    song.edit_as(None, vec![], same, None, steps, by("anna"))
        .unwrap()
}

#[test]
fn only_a_field_that_waits_is_kept_the_same() {
    let Desk {
        mut song,
        level,
        mute,
    } = desk();
    let louder = Step::set(level, "set.level", -6.0);
    let muted = Step::set(mute, "set.mute", true);
    set(&mut song, vec![louder.clone(), muted.clone()], &[]).unwrap();
    assert_eq!(
        set(&mut song, vec![louder.clone(), muted.clone()], &[]),
        None
    );

    let waits = [
        (level, field(&song, level, "set.level")),
        (mute, field(&song, mute, "set.mute")),
    ];
    let records = song.records().clone();
    for (step, waits, title, line) in [
        (louder, waits[0], "set Bass's level to -6", "Bass Level: -6"),
        (muted.clone(), waits[1], "muted Bass", "Bass Mute: on"),
    ] {
        let same = set(&mut song, vec![step], &[waits]).unwrap();
        let change = song.change(same).unwrap().clone();
        assert_eq!(
            (&*change.title, &change.lines[..]),
            (title, &[line.into()][..])
        );
        let [Fact::Set { was, now, .. }] = &change.facts[..] else {
            panic!("{change:?}")
        };
        assert_eq!(was, now);
        let undo = song.undo(same, by("anna")).unwrap();
        assert_eq!(song.change(undo).unwrap().facts, change.facts);
        assert_eq!(*song.records(), records);
    }

    // What counts is where all of the edit ends up.
    let there = |to: f64| Step::set(level, "set.level", to);
    let back = set(&mut song, vec![there(-9.0), there(-6.0)], &waits[..1]).unwrap();
    assert_eq!(song.change(back).unwrap().facts.len(), 1);
    let on = set(&mut song, vec![there(-9.0)], &waits[..1]).unwrap();
    let Fact::Set { was, now, .. } = &song.change(on).unwrap().facts[0] else {
        panic!()
    };
    assert_ne!(was, now);
}

#[test]
fn it_is_in_a_saved_song_like_any_other() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let folder = folder.join(format!("same-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let place = folder.join("Same.dawai");
    let Opened {
        mut song,
        mut saver,
        ..
    } = make(&place, all_nodes()).unwrap();
    let [level, _] = with(&mut song);
    let step = || vec![Step::set(level, "set.level", 0.0)];
    set(&mut song, vec![Step::set(level, "set.level", -30.0)], &[]).unwrap();
    let agents = set(&mut song, step(), &[]).unwrap();
    let waits = (level, field(&song, level, "set.level"));
    let same = set(&mut song, step(), &[waits]).unwrap();
    saver.save(&song);
    saver.close(&song).unwrap();
    for undone in [false, true] {
        let Opened {
            song: mut again,
            mut saver,
            notes,
            ..
        } = open(&place, all_nodes()).unwrap();
        assert_eq!(notes, []);
        assert!(again.records().iter().eq(song.records().iter()));
        assert_eq!(again.change(same), song.change(same));
        assert_eq!(again.undone_by(same).is_some(), undone);
        if undone {
            again.undo(agents, by("anna")).unwrap();
            let level = again.records().value(level, "set.level");
            assert_eq!(level, Some((-30.0).into()));
        } else {
            again.undo(same, by("anna")).unwrap();
        }
        saver.save(&again);
        saver.close(&again).unwrap();
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
