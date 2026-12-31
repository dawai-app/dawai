use super::*;
use crate::test_song::{Made, Small, quarters, small};
use song::Step;

fn found(made: &Made, name: &str) -> Id {
    let thing = Names::new(made.song().records()).find(name);
    let thing = thing.unwrap_or_else(|no| panic!("{name}: {no}"));
    assert_eq!(thing.part, None, "{name}");
    thing.id
}

fn refused(made: &Made, name: &str) -> String {
    let thing = Names::new(made.song().records()).find(name);
    thing.unwrap_err().to_string()
}

#[test]
fn every_way_to_name_a_thing() {
    let song = small();
    let Small { made, bass, .. } = &song;
    for (name, id) in [
        ("bass", *bass),
        (" BASS ", *bass),
        ("Row 1", song.row),
        ("energy", song.energy),
        ("bass/filter", song.filter),
        ("bass / Filter", song.filter),
        ("bass/voice/filter", song.filter),
        ("bass/answer", song.answer),
        ("bass/Idea", song.idea),
        ("bass@1", song.answer),
        ("bass@1|1", song.answer),
        // It starts in bar 1 and still plays in bar 8.
        ("bass@8", song.answer),
        ("song", Id::SONG),
        ("main", Id::MAIN),
        ("Master", Id::MAIN),
    ] {
        assert_eq!(found(made, name), id, "{name}");
    }
    assert_eq!(found(made, "section@5").kind(), Kind::Section);
    assert_eq!(found(made, "tempo@1").kind(), Kind::Tempo);
    assert_eq!(found(made, "signature@1").kind(), Kind::Signature);
}

#[test]
fn an_id_always_works() {
    let song = small();
    let records = song.made.song().records();
    for (id, _) in records.iter() {
        assert_eq!(found(&song.made, &id.to_string()), id);
    }
    // Also after its track, but not after another.
    assert_eq!(
        found(&song.made, &format!("bass/{}", song.filter)),
        song.filter
    );
    let no = refused(&song.made, &format!("pads/{}", song.filter));
    assert!(no.starts_with("There's no"), "{no}");
}

#[test]
fn every_part_of_a_thing() {
    let song = small();
    let names = Names::new(song.made.song().records());
    let own = |part| song.made.own(song.bass, part);
    let tempo = found(&song.made, "tempo@1");
    let signature = found(&song.made, "signature@1");
    for (name, id, part) in [
        ("bass/filter.cutoff", song.filter, Of::Setting("cutoff")),
        ("bass/filter.on", song.filter, Of::Field("on")),
        ("bass.level", own(Part::Level), Of::Setting("level")),
        ("bass.pan", own(Part::Level), Of::Setting("pan")),
        ("BASS.Mute", own(Part::Mute), Of::Setting("mute")),
        ("bass.name", song.bass, Of::Field("name")),
        ("bass.colour", song.bass, Of::Field("colour")),
        ("bass/voice.rows", song.voice, Of::List("rows")),
        ("energy.value", song.energy, Of::Setting("value")),
        ("song.tempo", tempo, Of::Field("bpm")),
        ("song.signature", signature, Of::Signature),
        ("song.key", Id::SONG, Of::Field("key")),
        ("bass@1.for", song.answer, Of::Field("for")),
        ("bass@1|1.loop", song.answer, Of::Field("loop")),
        ("bass/idea.signature", song.idea, Of::Signature),
        ("bass/answer.from", song.answer, Of::Field("from")),
    ] {
        let part = Some(part);
        assert_eq!(names.find(name), Ok(Thing { id, part }), "{name}");
    }
    let no = refused(&song.made, "bass/filter.cutof");
    let says = "Bass/Filter has no \"cutof\". Perhaps you mean cutoff or resonance. It has kind, cutoff, name, on, x, y.";
    assert_eq!(no, says);
    // What something belongs to can't be named.
    assert!(refused(&song.made, "bass/filter.in").contains("has no \"in\""));
}

#[test]
fn a_name_that_fits_two_things_lists_both() {
    let mut song = small();
    let made = &mut song.made;
    let row = made.make(Kind::Row, [("name", "bass".into()), ("order", 2.0.into())]);
    let says = format!(
        "\"Bass\" could be two things. Use the id of one: the track Bass ({}), the row bass ({row}).",
        song.bass
    );
    assert_eq!(refused(made, "Bass"), says);
    // And both can still be told apart.
    let names = Names::new(made.song().records());
    assert_eq!(names.name(row), row.to_string());
    assert_eq!(found(made, &names.name(song.filter)), song.filter);

    let second = made.node(song.bass, "filter", "FILTER");
    let no = refused(made, &format!("{}/filter", song.bass));
    assert!(
        no.contains(&format!("the filter Filter ({}) in Voice", song.filter)),
        "{no}"
    );
    assert!(
        no.contains(&format!("the filter FILTER ({second})")),
        "{no}"
    );
}

/// A section of the small song with another name, and where it starts.
fn section(made: &mut Made, name: &str, at: f64) -> Id {
    made.make(Kind::Section, [("name", name.into()), ("at", quarters(at))])
}

#[test]
fn a_section_goes_by_its_name_too() {
    let mut song = small();
    let made = &mut song.made;
    let hook = section(made, "Hook", 32.0);
    assert_eq!(found(made, "hook"), hook);
    let names = Names::new(made.song().records());
    let part = Some(Of::Field("at"));
    assert_eq!(names.find("Hook.at"), Ok(Thing { id: hook, part }));
    assert_eq!(names.name(hook), "section@9");

    let row = made.make(Kind::Row, [("name", "Hook".into()), ("order", 2.0.into())]);
    let says = format!(
        "\"Hook\" could be two things. Use the id of one: the section Hook ({hook}) at 9|1, the row Hook ({row})."
    );
    assert_eq!(refused(made, "Hook"), says);
    // Only a section has a place.
    let names = Names::new(made.song().records());
    assert_eq!(names.find("hook.at"), Ok(Thing { id: hook, part }));
    assert!(refused(made, "hook.name").contains("could be two things"));

    let first = section(made, "Break", 64.0);
    let second = section(made, "Break", 96.0);
    let says = format!(
        "\"Break\" could be two things. Use the id of one: the section Break ({first}) at 17|1, \
         the section Break ({second}) at 25|1."
    );
    assert_eq!(refused(made, "Break"), says);
    assert_eq!(found(made, "section@17"), first);
    assert_eq!(found(made, "section@25"), second);
}

#[test]
fn only_what_can_stand_there_makes_a_name_unclear() {
    let mut song = small();
    let made = &mut song.made;
    let drums = made.track("Drums", 4.0);
    let kick = made.node(drums, "filter", "Kick");
    let clip = made.clip(drums, "Fill", 0.0, 4.0, 4.0);
    section(made, "Drums", 32.0);
    made.make(Kind::Row, [("name", "Drums".into()), ("order", 2.0.into())]);
    let names = Names::new(made.song().records());
    let level = Thing {
        id: made.own(drums, Part::Level),
        part: Some(Of::Setting("level")),
    };
    assert_eq!(found(made, "drums/kick"), kick);
    assert_eq!(found(made, "drums@1"), clip);
    assert_eq!(names.find("drums.level"), Ok(level));
    for name in ["drums", "drums.name"] {
        assert!(refused(made, name).contains("could be 3 things"), "{name}");
    }
    // The track goes by its id, and what's on it still goes by the track's name.
    assert_eq!(names.name(drums), drums.to_string());
    assert_eq!(names.name(kick), "Drums/Kick");
    assert_eq!(names.name(clip), "Drums/Fill");

    // Another track with the name is what makes those unclear.
    let other = made.track("Drums", 5.0);
    let names = Names::new(made.song().records());
    assert_eq!(names.name(kick), format!("{drums}/Kick"));
    let no = refused(made, "drums/kick");
    assert!(
        no.contains("could be two things") && no.contains(&format!("({other})")),
        "{no}"
    );
}

#[test]
fn a_section_can_share_a_name_with_a_track_a_row_or_a_section() {
    let mut song = small();
    let made = &mut song.made;
    let hook = section(made, "Hook", 32.0);
    let verse = section(made, "Verse", 64.0);
    let names = Names::new(made.song().records());
    let row = Some(song.row);
    let can = |is, name: &str| names.can_call(is, None, name);
    assert_eq!(names.can_call_a_new(Kind::Row, "Hook"), Ok(()));
    assert_eq!(can(row, "Hook"), Ok(()));
    assert_eq!(can(Some(verse), "Hook"), Ok(()));
    assert_eq!(can(Some(verse), "Row 1"), Ok(()));
    assert!(names.can_call_a_new(Kind::Row, "Row 1").is_err());
    assert_eq!(names.can_call_a_new(Kind::Section, "Row 1"), Ok(()));
    // A track, new or renamed. Another track's name stays taken.
    assert_eq!(names.can_call_a_new(Kind::Track, "hook"), Ok(()));
    assert_eq!(can(Some(song.bass), "hook"), Ok(()));
    assert_eq!(can(Some(verse), "Bass"), Ok(()));
    assert!(names.can_call_a_new(Kind::Track, "Bass").is_err());
    assert!(names.can_call_a_new(Kind::Track, "Row 1").is_err());
    // A new macro, player or sample.
    for is in [None, Some(song.energy)] {
        let no = can(is, "hook").unwrap_err().to_string();
        let says =
            format!("There's already a section called Hook ({hook}) at 9|1. Use another name.");
        assert_eq!(no, says);
    }
    assert!(can(Some(verse), "Energy").is_err());
}

#[test]
fn a_name_alone_is_the_track_though_sections_have_it_too() {
    let mut song = small();
    let made = &mut song.made;
    let (first, second) = (section(made, "Bass", 32.0), section(made, "bass", 64.0));
    assert_eq!(found(made, "Bass"), song.bass);
    assert_eq!(found(made, "bass/filter"), song.filter);
    assert_eq!(found(made, "bass@1"), song.answer);
    let names = Names::new(made.song().records());
    assert_eq!(names.name(song.bass), "Bass");
    assert_eq!(names.name(first), "section@9");
    assert_eq!(names.name(song.filter), "Bass/Filter");
    assert_eq!(
        names.too(&[first, second]),
        "There are sections Bass too: section@9, section@17"
    );
    // After a dot, what has that part counts.
    let at = Some(Of::Field("at"));
    let one = Names::new(made.song().records()).find("bass.level");
    assert_eq!(one.unwrap().id, made.own(song.bass, Part::Level));
    assert!(refused(made, "bass.name").contains("could be 3 things"));
    assert_eq!(names.find("section@9.at").unwrap().part, at);

    // A row, or a second track, with the name is as unclear as before.
    made.make(Kind::Row, [("name", "Bass".into()), ("order", 2.0.into())]);
    assert!(refused(made, "bass").contains("could be 4 things"));
}

#[test]
fn clips_with_one_name() {
    let mut song = small();
    let made = &mut song.made;
    let later = made.clip(song.bass, "Answer", 32.0, 16.0, 16.0);
    let no = refused(made, "bass/answer");
    assert!(
        no.contains(&format!("the clip Answer ({later}) at 9|1")),
        "{no}"
    );
    let names = Names::new(made.song().records());
    assert_eq!(names.name(later), "Bass@9");
    // One in the grid too: that's the one the name means, and the others go by their bars.
    made.edit(vec![Step::Remove(song.idea)], "Robin");
    let grid = made.grid_clip(song.bass, "Hook", song.row);
    made.set(grid, "name", "Answer", "Robin");
    assert_eq!(found(made, "bass/answer"), grid);
    let names = Names::new(made.song().records());
    assert_eq!(names.name(grid), "Bass/Answer");
    assert_eq!(names.name(song.answer), "Bass@1");
    for clip in [song.answer, later, grid] {
        assert_eq!(found(made, &names.name(clip)), clip);
    }
    // With two of them in the grid it's refused again.
    let row = made.make(Kind::Row, [("name", "Row 2".into()), ("order", 2.0.into())]);
    let second = made.grid_clip(song.bass, "Other", row);
    made.set(second, "name", "Answer", "Robin");
    let no = refused(made, "bass/answer");
    assert!(no.contains("could be 4 things"), "{no}");
    assert!(
        no.contains(&format!("the clip Answer ({grid}) in Row 1")),
        "{no}"
    );
}

#[test]
fn two_clips_in_one_bar() {
    let mut song = small();
    let made = &mut song.made;
    let first = made.clip(song.bass, "a", 64.0, 2.0, 2.0);
    let second = made.clip(song.bass, "b", 66.0, 1.5, 2.0);
    let no = refused(made, "bass@17");
    assert!(no.starts_with("\"bass@17\" could be two things"), "{no}");
    assert_eq!(found(made, "bass@17|1"), first);
    assert_eq!(found(made, "bass@17|3"), second);
    // A place with a dot in it, and a part after that.
    let third = made.clip(song.bass, "c", 67.5, 0.5, 2.0);
    assert_eq!(found(made, "bass@17|4.5"), third);
    let names = Names::new(made.song().records());
    let part = Some(Of::Field("for"));
    assert_eq!(names.find("bass@17|4.5.for"), Ok(Thing { id: third, part }));
    let no = refused(made, "bass@30");
    assert!(
        no.starts_with("Bass has no clip on the timeline at 30"),
        "{no}"
    );
}

#[test]
fn slices_go_by_their_number() {
    let mut song = small();
    let made = &mut song.made;
    let sample = made.make(
        Kind::Sample,
        [
            ("name", "break".into()),
            ("file", "a.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", 1_000i64.into()),
            ("channels", 2i64.into()),
        ],
    );
    let mut slice = |at: i64| {
        let fields = [
            ("in", sample.into()),
            ("list", "slices".into()),
            ("set.at", at.into()),
        ];
        made.make(Kind::Entry, fields)
    };
    let (late, early) = (slice(500), slice(0));
    assert_eq!(found(made, "break/1"), early);
    assert_eq!(found(made, "break/2"), late);
    assert_eq!(
        refused(made, "break/3"),
        "There's no slice \"3\" of break. It has 2 slices: break/1 to break/2."
    );
    assert!(refused(made, "break/0").starts_with("There's no slice"));
}

#[test]
fn what_is_not_there_lists_what_is() {
    let mut song = small();
    assert_eq!(
        refused(&song.made, "drums"),
        "There's nothing called \"drums\". The tracks are Bass, Pads, Reverb and Master."
    );
    assert_eq!(
        refused(&song.made, "filter"),
        "There's nothing called \"filter\". On a track there's Bass/Filter and Pads/Filter."
    );
    // What isn't the song's at all.
    let no = refused(&song.made, " Volume");
    assert!(no.contains("only they can move it. How loud"), "{no}");
    // But what's called that in the song comes first.
    song.made.node(song.bass, "filter", "Volume");
    let no = refused(&song.made, "volume");
    assert!(no.contains("On a track there's Bass/Volume"), "{no}");
    let row = [("name", "Volume".into()), ("order", 2.0.into())];
    let row = song.made.make(Kind::Row, row);
    assert_eq!(found(&song.made, "volume"), row);
    let no = refused(&song.made, "pads/answer");
    assert!(
        no.starts_with("There's no \"answer\" on Pads. It has Pads/"),
        "{no}"
    );
    assert!(refused(&song.made, "n999").starts_with("There's no n999 in the song"));
    assert!(refused(&song.made, "").starts_with("There's nothing called"));
    assert!(refused(&song.made, "energy/x").contains("isn't a track"));
    assert!(refused(&song.made, "energy@1").contains("isn't a track"));
    assert!(
        refused(&song.made, "section@2").starts_with("No section starts at 2. There's section@5")
    );
}

#[test]
fn a_name_dawai_uses_means_dawais() {
    let mut song = small();
    let made = &mut song.made;
    let odd = [
        "song",
        "main",
        "t3",
        "a/b",
        "x.y",
        "me@9",
        "4|4",
        "tempo",
        "",
        "n12",
        "two\u{a0}words",
    ];
    let tracks: Vec<Id> = odd.iter().map(|name| made.track(name, 9.0)).collect();
    assert_eq!(found(made, "song"), Id::SONG);
    // But for this one, because people do call things that.
    assert!(refused(made, "main").contains(&format!("the track main ({})", tracks[1])));
    let names = Names::new(made.song().records());
    for (track, name) in tracks.iter().zip(odd) {
        let said = names.name(*track);
        assert_eq!(found(made, &said), *track, "{name} is called {said}");
    }
    assert_eq!(found(made, "two words"), tracks[10]);
}

/// Whatever is in the song, the name a reply gives for a thing finds that thing.
#[test]
fn every_name_finds_its_thing_again() {
    names_find_their_things(3);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn every_name_finds_its_thing_again_in_full() {
    names_find_their_things(100);
}

fn names_find_their_things(times: usize) {
    let mut dice = song::random::Dice::new(3);
    for _ in 0..times {
        let mut made = Made::new();
        let some = ["a", "A", "b", "t9", "x/y", "Level"];
        let words = DAWAIS_WORDS.map(|(word, _)| word);
        let row = made.make(Kind::Row, [("name", "a".into()), ("order", 1.0.into())]);
        for n in 0..4 {
            let mut name = || match dice.pick([true, false]) {
                Some(true) => dice.pick(some).unwrap(),
                _ => dice.pick(words).unwrap(),
            };
            let track = made.track(name(), f64::from(n));
            for _ in 0..3 {
                made.node(track, "filter", name());
            }
            made.grid_clip(track, name(), row);
            for at in [0.0, 2.0, 7.0] {
                made.clip(track, name(), at, 2.0, 2.0);
            }
            let macros = made.node(Id::SONG, "macro", name());
            assert_eq!(found(&made, &macros.to_string()), macros);
        }
        // Sections that share names with the row, with tracks and with each other.
        made.make(Kind::Row, [("name", "b".into()), ("order", 2.0.into())]);
        for (name, at) in [("a", 0.0), ("a", 1.0), ("b", 16.0), ("Level", 24.0)] {
            made.make(Kind::Section, [("name", name.into()), ("at", quarters(at))]);
        }
        let names = Names::new(made.song().records());
        for (id, _) in made.song().records().iter() {
            let name = names.name(id);
            assert_eq!(found(&made, &name), id, "{name}");
        }
    }
}

#[test]
fn main_is_the_final_mix_until_something_else_is_called_that() {
    let mut song = small();
    let made = &mut song.made;
    let (section, row) = (
        made.make(
            Kind::Section,
            [("name", "Main".into()), ("at", quarters(32.0))],
        ),
        made.make(Kind::Row, [("name", "MAIN".into()), ("order", 2.0.into())]),
    );
    for name in ["main", "Main", "main.name"] {
        let no = refused(made, name);
        let says = format!(
            "could be 3 things. Use the id of one: the section Main ({section}) at 9|1, the row MAIN ({row}); for the final mix, write Master."
        );
        assert!(no.ends_with(&says), "{no}");
    }
    // The others have no level.
    let level = |name| Names::new(made.song().records()).find(name).unwrap();
    assert_eq!(level("main.level"), level("master.level"));
    assert_eq!(found(made, "master"), Id::MAIN);
    assert_eq!(Names::new(made.song().records()).name(Id::MAIN), "Master");

    // Only a track can come before these.
    let limiter = made.node(Id::MAIN, "filter", "Limiter");
    assert_eq!(found(made, "main/limiter"), limiter);
    assert!(refused(made, "main@1").contains("has no clip on the timeline"));
    let track = made.track("Main", 4.0);
    for name in ["main/limiter", "main@1"] {
        let no = refused(made, name);
        let says = format!("the track Main ({track}); for the final mix, write Master.");
        assert!(
            no.contains("could be two things") && no.ends_with(&says),
            "{no}"
        );
    }

    // Whatever it's called, that's what to write.
    made.set(Id::MAIN, "name", "Loud", "Robin");
    assert!(refused(made, "main").ends_with("write Loud."));
    // If that isn't clear either, this has to do.
    for name in ["Main", "Bass", "a/b", ""] {
        made.set(Id::MAIN, "name", name, "Robin");
        assert_eq!(found(made, "main"), Id::MAIN, "{name}");
        assert_eq!(found(made, "main/limiter"), limiter, "{name}");
        let names = Names::new(made.song().records());
        assert_eq!(found(made, &names.name(Id::MAIN)), Id::MAIN, "{name}");
    }

    // Inside a track it's only ever a name.
    made.set(Id::MAIN, "name", "Master", "Robin");
    assert!(refused(made, "master/main").starts_with("There's no \"main\" on Master"));
    let node = made.node(Id::MAIN, "filter", "Main");
    assert_eq!(found(made, "master/main"), node);
}

/// It's always written with its track, so it makes nothing unclear.
#[test]
fn whats_on_a_track_can_be_called_by_dawais_words() {
    let mut song = small();
    let made = &mut song.made;
    let track = made.track("Strings", 4.0);
    for (word, _) in DAWAIS_WORDS {
        let node = made.node(track, "filter", word);
        let names = Names::new(made.song().records());
        let is_on_every_track = ["in", "out"].contains(&word);
        let can = |on, is| names.can_call(is, on, word).is_ok();
        // Not a second time on this track, but it can keep it.
        assert!(!can(Some(track), None) && !can(None, None), "{word}");
        assert_eq!(can(Some(track), Some(node)), !is_on_every_track, "{word}");
        assert_eq!(can(Some(song.bass), None), !is_on_every_track, "{word}");
        if !is_on_every_track {
            assert_eq!(names.name(node), format!("Strings/{word}"));
            assert_eq!(found(made, &format!("strings/{word}")), node);
        }
    }
    assert_eq!(found(made, "main"), Id::MAIN);
    assert_eq!(found(made, "song"), Id::SONG);
}

/// `song` finds free names too, for whoever puts an edit together there. Both have to give the same one.
#[test]
fn a_free_name_is_the_same_wherever_its_asked_for() {
    let song = small();
    let records = song.made.song().records();
    let names = Names::new(records);
    let mut taken = 0;
    for (id, _) in records.of(Kind::Track) {
        for (_, record) in records.iter() {
            let Some(name) = record.get("name").and_then(|name| name.text()) else {
                continue;
            };
            for name in [name.to_string(), name.to_uppercase(), format!(" {name}")] {
                let free = names.free(id, &name);
                taken += usize::from(free != name);
                assert_eq!(records.free_name(id, &name), free, "{name} on {id}");
            }
        }
        assert_eq!(
            records.free_name(id, "Quite new"),
            names.free(id, "Quite new")
        );
    }
    assert!(taken > 10, "{taken}");
}

/// Every place that takes a name either takes the one that can stand there, or asks.
#[test]
fn a_clip_and_a_node_of_one_name_are_never_guessed_between() {
    let mut song = small();
    let made = &mut song.made;
    // A node with the name of a clip on the timeline, and of one in the grid.
    let at = made.node(song.bass, "filter", "Answer");
    let row = made.node(song.bass, "filter", "Idea");
    for (name, clip, node) in [
        ("bass/answer", song.answer, at),
        ("bass/idea", song.idea, row),
    ] {
        let names = Names::new(made.song().records());
        let part = |part| Thing {
            id: node,
            part: Some(part),
        };
        assert_eq!(
            names.find(&format!("{name}.cutoff")),
            Ok(part(Of::Setting("cutoff")))
        );
        let of_clip = names.find(&format!("{name}.loop"));
        assert_eq!(of_clip.map(|thing| thing.id), Ok(clip));
        for asked in [name.to_string(), format!("{name}.name")] {
            let no = names.find(&asked).unwrap_err().to_string();
            assert!(no.contains("could be two things"), "{no}");
            assert!(no.contains(&format!("({clip})")), "{no}");
            assert!(no.contains(&format!("({node})")), "{no}");
        }
        let only = |kind| names.find_one_of(name, &[kind]).map(|thing| thing.id);
        assert_eq!(only(Kind::Clip), Ok(clip));
        assert_eq!(only(Kind::Node), Ok(node));
        for id in [clip, node] {
            assert_eq!(
                names.find(&names.name(id)).map(|thing| thing.id),
                Ok(id),
                "{id}"
            );
        }
    }
}
