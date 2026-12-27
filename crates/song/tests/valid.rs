//! Each rule in "What's valid" in plan/song-format.md: a song that breaks it, with the words a person
//! reads, and one that only just doesn't.
use song::*;

mod common;
use common::{by, make, set};

/// Bass (t30) and Pads (t40), which both go to the final mix, each with its own nodes. Bass has a
/// clip (c50) with a note (x51), a wobbler (n52) and a box (n53). There's a control (n54) in the song
/// and a row (r55).
fn song() -> Song {
    let mut song = Song::new(common::all_nodes());
    while song.new_id(Kind::Note).number() < 29 {}
    for (name, starts) in [("Bass", 30), ("Pads", 40)] {
        let (track, steps) = song.new_track(name, 4, starts as f64);
        assert_eq!(track.number(), starts);
        song.edit(steps, by("anna")).unwrap();
        while song.new_id(Kind::Note).number() < starts + 9 {}
    }
    does(
        &mut song,
        &[
            "c50 in=t30 name=Answer loop=16q from=0q at=16q for=16q",
            "x51 in=c50 at=2.5q pitch=44 len=0.5q vel=96",
            "n52 in=t30 is=wobbler name=Dirt on=yes",
            "n53 in=t30 is=case name=Kick on=yes",
            "n54 in=song is=hand name=Energy on=yes",
            "r55 name=Drop order=1.0",
        ],
    );
    song
}

/// `x9 at=1q` makes it if it isn't there, and otherwise changes it. `x9 at` clears a field, and `-x9`
/// removes it.
fn steps(song: &mut Song, lines: &[&'static str]) -> Vec<Step> {
    let mut steps = vec![];
    for line in lines {
        if let Some(id) = line.strip_prefix('-') {
            steps.push(Step::Remove(id.parse().unwrap()));
            continue;
        }
        let (name, fields) = line.split_once(' ').unwrap();
        let id: Id = name.parse().unwrap();
        if song.records().get(id).is_none() {
            while song.clone().new_id(Kind::Note).number() <= id.number() {
                song.new_id(Kind::Note);
            }
            steps.push(make(id, fields));
            continue;
        }
        steps.extend(fields.split(' ').map(|field| match field.split_once('=') {
            Some((field, to)) => set(name, field, to),
            None => Step::clear(id, field),
        }));
    }
    steps
}

#[track_caller]
fn does(song: &mut Song, lines: &[&'static str]) -> u64 {
    let steps = steps(song, lines);
    let done = song.edit(steps, by("anna"));
    song.records().check().unwrap();
    done.unwrap_or_else(|refusal| panic!("{refusal}")).unwrap()
}

/// It's refused with these words, and nothing changes.
#[track_caller]
fn refuses(song: &mut Song, lines: &[&'static str], words: &str) -> Refusal {
    let before = song.records().clone();
    let steps = steps(song, lines);
    let refusal = song.edit(steps, by("anna")).unwrap_err();
    assert_eq!(refusal.to_string(), words);
    assert!(before == *song.records() && song.records().lookups_are_right());
    refusal
}

#[test]
fn clips_on_a_timeline_dont_overlap() {
    let mut song = song();
    let refusal = refuses(
        &mut song,
        &["c60 in=t30 name=Late loop=4q from=0q at=31.999q for=4q"],
        "c60.at: it overlaps \"Answer\" (c50), which goes from 16 to 32. Move or shorten one of them, in the same edit if you like.",
    );
    assert_eq!(refusal.why, Why::InTheWay);
    assert_eq!(refusal.causes[0].id, "c50".parse().ok());
    // Right before, right after, and at the same time on another track.
    does(
        &mut song,
        &[
            "c60 in=t30 name=Late loop=4q from=0q at=32q for=4q",
            "c61 in=t30 name=Early loop=4q from=0q at=0q for=16q",
            "c62 in=t40 name=Pads loop=4q from=0q at=16q for=16q",
        ],
    );
    let refusal = refuses(
        &mut song,
        &["c61 for=40q"],
        "c61.at: it overlaps \"Answer\" (c50), which goes from 16 to 32, and 1 more. Move or shorten one of them, in the same edit if you like.",
    );
    assert_eq!(refusal.causes_in_all, 2);
    // Two can change places, in one edit.
    does(&mut song, &["c50 at=0q", "c61 at=16q"]);
}

#[test]
fn a_row_has_one_clip_for_each_track() {
    let mut song = song();
    does(
        &mut song,
        &[
            "c60 in=t30 name=One loop=4q from=0q row=r55",
            "c61 in=t40 name=Two loop=4q from=0q row=r55",
        ],
    );
    refuses(
        &mut song,
        &["c62 in=t30 name=Three loop=4q from=0q row=r55"],
        "c62.row: \"Bass\" (t30) already has a clip in \"Drop\" (r55): \"One\" (c60). Change c60, or choose another scene.",
    );
}

#[test]
fn a_clip_has_one_note_at_each_start_and_pitch() {
    let mut song = song();
    refuses(
        &mut song,
        &["x60 in=c50 at=2.5q pitch=44 len=1q vel=1"],
        "x60.at: x51 is already at 2.5 with pitch 44. Change x51, or choose another time or pitch.",
    );
    does(
        &mut song,
        &[
            "x60 in=c50 at=2.5q pitch=45 len=1q vel=1",
            "x61 in=c50 at=2.501q pitch=44 len=1q vel=1",
        ],
    );
    refuses(
        &mut song,
        &["x60 pitch=44"],
        "x60.at: x51 is already at 2.5 with pitch 44. Change x51, or choose another time or pitch.",
    );
}

#[test]
fn a_setting_has_one_curve_in_each_place_and_a_curve_one_point_at_a_time() {
    let mut song = song();
    does(
        &mut song,
        &[
            "v60 node=n52 setting=depth",
            "v61 in=c50 node=n52 setting=depth",
            "v62 node=n52 setting=hold",
            "p63 in=v60 at=1q value=10.0 then=line",
            "p64 in=v61 at=1q value=10.0 then=line",
        ],
    );
    refuses(
        &mut song,
        &["v65 node=n52 setting=depth"],
        "v65.setting: v60 is already the curve for \"depth\" of \"Dirt\" (n52) in the arrangement. Add its points to that one.",
    );
    refuses(
        &mut song,
        &["p65 in=v60 at=1q value=20.0 then=hold"],
        "p65.at: p63 is already the point at 1. Change p63, or choose another time.",
    );
    // A switch is on or off, with nothing in between.
    refuses(
        &mut song,
        &["p65 in=v62 at=1q value=yes then=line"],
        "p65.then: it can't be \"line\". It can only be hold.",
    );
    does(&mut song, &["p65 in=v62 at=1q value=yes then=hold"]);
}

#[test]
fn no_two_cables_go_from_one_place_into_another() {
    let mut song = song();
    does(&mut song, &["n60 in=t30 is=wobbler name=Echo on=yes"]);
    let cables = [
        "w61 from=n52 to=n60 into=sound",
        "w62 from=n52 to=n60 into=trigger",
        "w63 from=n54 to=n60 into=speed amount=2.0",
        "w64 from=t30 tap=before to=main",
        "w65 from=t30 tap=raw to=main",
    ];
    does(&mut song, &cables);
    let refusal = refuses(
        &mut song,
        &["w66 from=n52 to=n60 into=sound"],
        "w66.to: w61 already goes from \"Dirt\" (n52) to sound of \"Echo\" (n60). Use w61 instead, or remove it first.",
    );
    assert_eq!(refusal.why, Why::InTheWay);
    assert_eq!(refusal.causes[0].id, "w61".parse().ok());
    // How far it moves things makes no difference, and neither does turning another cable to the same place.
    refuses(
        &mut song,
        &["w66 from=n54 to=n60 into=speed amount=5.0"],
        "w66.to: w63 already goes from \"Energy\" (n54) to speed of \"Echo\" (n60). Change the amount of w63 instead.",
    );
    refuses(
        &mut song,
        &["w66 from=t30 tap=raw to=main"],
        "w66.to: w65 already goes from \"Bass\" (t30) to \"Master\" (main). Use w65 instead, or remove it first.",
    );
    let turned = song.edit(vec![set("w65", "tap", "before")], by("anna"));
    assert_eq!(turned.unwrap_err().why, Why::InTheWay);
    // Once one is gone, its place is free.
    song.edit(vec![Step::Remove("w61".parse().unwrap())], by("anna"))
        .unwrap();
    does(&mut song, &["w66 from=n52 to=n60 into=sound"]);
    assert!(song.records().lookups_are_right());
}

#[test]
fn a_clips_curve_only_moves_its_own_track() {
    let mut song = song();
    refuses(
        &mut song,
        &["v60 in=c50 node=n54 setting=value"],
        "v60.node: \"Answer\" (c50) only moves settings on \"Bass\" (t30), and \"Energy\" (n54) isn't there. Choose a device on that track, or put the curve in the arrangement.",
    );
    // In a box on the track is on the track, and the arrangement moves anything.
    does(
        &mut song,
        &[
            "n60 in=n53 is=sway name=Sway on=yes",
            "v61 in=c50 node=n60 setting=depth",
            "v62 node=n54 setting=value",
        ],
    );
    let refusal = refuses(
        &mut song,
        &["c50 in=t40"],
        "v61.node: \"Answer\" (c50) only moves settings on \"Pads\" (t40), and \"Sway\" (n60) isn't there. Choose a device on that track, or put the curve in the arrangement.",
    );
    assert_eq!(refusal.causes[0].id, "c50".parse().ok());
    // Moving a track's own node is what's wrong, whatever a clip on that track does with it.
    does(&mut song, &["v63 in=c50 node=n34 setting=level"]);
    refuses(
        &mut song,
        &["n34 in=t40"],
        "n34.in: it's one of the devices \"Bass\" (t30) always has. Change its settings instead. It only goes when its track does.",
    );
}

#[test]
fn nothing_feeds_itself_and_the_path_says_how() {
    let mut song = song();
    // Energy moves Dirt, and something on Bass moves Energy.
    does(
        &mut song,
        &[
            "n60 in=t30 is=sway name=Sway on=yes",
            "w61 from=n54 to=n60 into=depth amount=10.0",
            "w62 from=n54 to=n52 into=depth amount=10.0",
        ],
    );
    let refusal = refuses(
        &mut song,
        &["w63 from=n60 to=n54 into=value amount=1.0"],
        "w63: this would feed back into itself: Sway > Energy > Sway. Leave out one of these connections.",
    );
    assert_eq!(refusal.why, Why::Loop);
    // Only what's on the path: not Dirt.
    let causes: Vec<_> = refusal.causes.iter().map(|c| (c.id, c.change)).collect();
    assert_eq!(causes, [("w61".parse().ok(), Some(4))]);
    // The other way round in the same edit, it's fine.
    does(
        &mut song,
        &["w63 from=n60 to=n54 into=value amount=1.0", "-w61"],
    );
    refuses(
        &mut song,
        &["w64 from=n60 to=n60 into=depth amount=1.0"],
        "w64: this would feed back into itself: Sway > Sway. Leave out one of these connections.",
    );
}

#[test]
fn a_loop_through_tracks_names_the_tracks() {
    let mut song = song();
    does(&mut song, &["w60 from=t30 tap=after to=t40"]);
    refuses(
        &mut song,
        &["w61 from=t40 tap=raw to=t30"],
        "w61: this would feed back into itself: Pads > Bass > Pads. Put a Delay on the way round, or leave out one of these connections.",
    );
    // Pads triggers something on Bass that Bass's sound goes through, so that's a loop too.
    let bass = |song: &Song, part| {
        song.records()
            .own_node("t30".parse().unwrap(), part)
            .unwrap()
    };
    let mute = bass(&song, Part::Mute);
    let cable = song.new_id(Kind::Cable);
    let steps = vec![make(cable, &format!("from=n52 to={mute} into=sound"))];
    song.edit(steps, by("anna")).unwrap();
    let words = "Pads > Dirt > Bass > Pads";
    let refusal = steps_refused(&mut song, &["w65 from=t40 tap=raw to=n52 into=trigger"]);
    assert!(refusal.wrong.ends_with(words), "{refusal}");
    // Leaving after the level and coming back before it is one, and leaving before it isn't.
    let level = bass(&song, Part::Level);
    for (tap, fits) in [("after", false), ("before", true)] {
        let cable = song.new_id(Kind::Cable);
        let fields = format!("from=t30 tap={tap} to={level} into=sound");
        let done = song.edit(vec![make(cable, &fields)], by("anna"));
        assert_eq!(done.is_ok(), fits, "{done:?}");
        if let Err(refusal) = done {
            assert!(refusal.wrong.ends_with(": Bass > Bass"), "{refusal}");
        }
    }
}

#[test]
fn sound_may_go_round_through_the_sound_input_of_a_delay() {
    let mut song = song();
    does(
        &mut song,
        &[
            "n60 in=t30 is=pause name=Delay on=yes",
            "n61 in=t30 is=wobbler name=Drive on=yes",
            "w62 from=n60 to=n61 into=sound",
        ],
    );
    // Through the sound of a Delay it may, and through its `time` it may not.
    let refusal = refuses(
        &mut song,
        &["w63 from=n61 to=n60 into=time amount=1.0"],
        "w63: this would feed back into itself: Drive > Delay.time > Drive. The sound itself has to go into a Delay on the way round. Otherwise leave out one of these connections.",
    );
    assert_eq!(refusal.round, Some(Round::OnlyMovesADelay));
    does(&mut song, &["w63 from=n61 to=n60 into=sound"]);
    // One way round is there now, and another without a Delay is still refused.
    refuses(
        &mut song,
        &["w64 from=n61 to=n61 into=trigger"],
        "w64: this would feed back into itself: Drive > Drive. Put a Delay on the way round, or leave out one of these connections.",
    );
    // It works on switched off, or whoever presses the switch would lose a cable.
    does(&mut song, &["n60 on=no", "w64 from=n60 to=n60 into=sound"]);
    // Something else in its place, or nothing.
    refuses(
        &mut song,
        &["-w64", "n60 is=wobbler"],
        "w62: without a Delay in Delay's place, this would feed back into itself: Delay > Drive > Delay. Keep it, or take away one of these connections in the same edit.",
    );
    refuses(
        &mut song,
        &["-w64", "n60 is=wobbler", "n60 name=Fuzz"],
        "w62: without Delay, this would feed back into itself: Fuzz > Drive > Fuzz. Keep it, or take away one of these connections in the same edit.",
    );
}

#[test]
fn what_goes_round_stays_in_one_box_or_outside_all_of_them() {
    let mut song = song();
    does(
        &mut song,
        &[
            "n60 in=n53 is=pause name=Delay on=yes",
            "n61 in=n53 is=wobbler name=Voice on=yes",
            "n62 in=t30 is=pause name=Far on=yes",
            "w63 from=n61 to=n53 into=out",
            "w64 from=n60 to=n61 into=sound",
            "w65 from=n61 to=n60 into=sound",
            "w66 from=n53 to=n62 into=sound",
            "w67 from=n62 to=n62 into=sound",
        ],
    );
    let refusal = refuses(
        &mut song,
        &["w68 from=n62 to=n61 into=sound"],
        "w68: this would feed back across the edge of Kick: Far > Kick > Far. Keep the whole way round inside that Notes box, or outside it.",
    );
    assert_eq!(refusal.round, Some(Round::Across("Kick".into())));
    // Also when the last cable is the one that goes into the Delay, or a new one far from the edge.
    does(&mut song, &["-w66", "w68 from=n62 to=n61 into=sound"]);
    for last in [
        &["w69 from=n53 to=n62 into=sound"][..],
        &[
            "n70 in=t30 is=wobbler name=Dirt on=yes",
            "w71 from=n70 to=n62 into=sound",
            "w72 from=n53 to=n70 into=sound",
        ],
    ] {
        let refusal = steps_refused(&mut song, last);
        assert_eq!(
            refusal.round,
            Some(Round::Across("Kick".into())),
            "{refusal}"
        );
    }
}

fn steps_refused(song: &mut Song, lines: &[&'static str]) -> Refusal {
    let steps = steps(song, lines);
    song.edit(steps, by("anna")).unwrap_err()
}

#[test]
fn some_nodes_cant_go_in_a_box() {
    let mut song = song();
    for (node, id) in [("sender", "n60"), ("hand", "n61"), ("case", "n62")] {
        let id: Id = id.parse().unwrap();
        while song.clone().new_id(Kind::Note).number() <= id.number() {
            song.new_id(Kind::Note);
        }
        let step = make(id, &format!("in=n53 is={node} name=Mine on=yes"));
        let refusal = song.edit(vec![step], by("anna")).unwrap_err();
        let words = format!(
            "{id}.in: \"{node}\" runs once, and n53 runs what's in it for each note. Put it on the track, or in the song."
        );
        assert_eq!(refusal.to_string(), words);
    }
    does(
        &mut song,
        &[
            "n60 in=t30 is=sender name=Send on=yes",
            "n61 in=n53 is=loud name=Louder on=yes",
            "n62 in=n53 is=sway name=Sway on=yes",
        ],
    );
}

#[test]
fn sound_only_leaves_a_box_through_the_box() {
    let mut song = song();
    does(
        &mut song,
        &[
            "n60 in=n53 is=wobbler name=Saw on=yes",
            "n61 in=n53 is=sway name=Sway on=yes",
            "w62 from=n60 to=n53 into=out",
            "w63 from=n53 to=n52 into=sound",
            // A control can leave, and anything can come in.
            "w64 from=n61 to=n54 into=value amount=1.0",
            "w65 from=t40 tap=raw to=n60 into=trigger",
        ],
    );
    refuses(
        &mut song,
        &["w66 from=n60 to=n52 into=sound"],
        "w66.from: sound only leaves \"Kick\" (n53) through it. Connect n60 into \"out\" of n53, and n53 to n52.",
    );
    refuses(
        &mut song,
        &["w66 from=n52 to=n53 into=out"],
        "w66.from: only what's directly in \"Kick\" (n53) can go in there. Connect a device that's in n53.",
    );
    // A box is one thing: what's in it can't move it, or go out through something and come back.
    refuses(
        &mut song,
        &["w66 from=n61 to=n53 into=level amount=1.0"],
        "w66: this would feed back into itself: Sway > Kick > Sway. Leave out one of these connections.",
    );
    refuses(
        &mut song,
        &["w66 from=n54 to=n60 into=speed amount=1.0"],
        "w66: this would feed back into itself: Energy > Kick > Energy. Leave out one of these connections.",
    );
    does(&mut song, &["w66 from=n61 to=n60 into=speed amount=1.0"]);
}

#[test]
fn sound_goes_where_sound_goes_and_controls_move_settings() {
    let mut song = song();
    refuses(
        &mut song,
        &["w60 from=n54 to=n52 into=sound"],
        "w60.into: \"Energy\" (n54) is a control, and only sound can go in there. Connect it to a setting, such as speed, depth, count.",
    );
    refuses(
        &mut song,
        &["w60 from=n54 to=t30"],
        "w60.into: \"Energy\" (n54) is a control, and only sound can go in there. Connect it to a setting instead.",
    );
    refuses(
        &mut song,
        &["w60 from=t40 tap=after to=n52 into=speed amount=1.0"],
        "w60.into: \"Pads\" (t40) is a sound, and can't move \"speed\". Use a control to move it.",
    );
    // One that's made for it can be moved by a sound.
    does(
        &mut song,
        &[
            "w60 from=t40 tap=after to=n52 into=depth amount=1.0",
            "w61 from=n54 to=n52 into=speed amount=1.0",
        ],
    );
}

#[test]
fn values_in_a_list_cant_be_automated_or_moved() {
    let mut song = song();
    does(&mut song, &["i60 in=n53 list=rows order=1.0 set.note=40"]);
    let only_set = "Values in a list can be set, but nothing can automate or move them.";
    refuses(
        &mut song,
        &["v61 node=n53 setting=rows.note"],
        &format!("v61.setting: \"rows.note\" is in a list. {only_set}"),
    );
    refuses(
        &mut song,
        &["w61 from=n54 to=n53 into=note"],
        &format!("w61.into: \"note\" is in a list. {only_set}"),
    );
    refuses(
        &mut song,
        &["i60 set.note=128"],
        "i60.set.note: it can't be 128. It can be a whole number from 0 to 127.",
    );
    refuses(
        &mut song,
        &["i60 set.level=1.0"],
        "i60.set.level: \"rows\" has no such setting. It can only be note.",
    );
    does(&mut song, &["i60 set.note=127"]);
}

#[test]
fn a_track_keeps_its_own_nodes() {
    let mut song = song();
    let track: Id = "t30".parse().unwrap();
    let before = song.records().clone();
    for part in Part::ALL {
        let id = before.own_node(track, part).unwrap();
        for step in [
            Step::Remove(id),
            Step::set(id, "in", Id::MAIN),
            Step::set(id, "is", "wobbler"),
            Step::set(id, "on", false),
            Step::clear(id, "own"),
        ] {
            let refusal = song.edit(vec![step.clone()], by("anna")).unwrap_err();
            assert_eq!(refusal.id, Some(id), "{step:?}: {refusal}");
        }
        assert!(before.own_node(Id::MAIN, part).is_some());
    }
    let level = before.own_node(track, Part::Level).unwrap();
    let refusal = song
        .edit(vec![Step::Remove(level)], by("anna"))
        .unwrap_err();
    assert_eq!(
        refusal.to_string(),
        format!(
            "{level}: it's one of the devices \"Bass\" (t30) always has. Change its settings instead. It only goes when its track does."
        )
    );
    refuses(
        &mut song,
        &["t60 name=Bare colour=1 order=9.0"],
        "t60: a track needs its own \"arrive\". Make a track's own devices in the same edit, with 'own' on.",
    );
    refuses(
        &mut song,
        &["n60 in=t30 is=leave name=Another on=yes"],
        "n60.is: \"leave\" is only for a track's own devices, which are made with it. Use the one the track has.",
    );
    refuses(
        &mut song,
        &["n60 in=t30 is=loud own=yes name=Louder on=yes"],
        "n60.own: \"Bass\" (t30) already has its own Level: n34. Leave 'own' out to add another.",
    );
    // Another level is fine, and so is changing what its own is set to.
    does(
        &mut song,
        &["n60 in=t30 is=loud name=Louder on=yes set.level=-6.0"],
    );
    song.edit(vec![Step::set(level, "set.level", -3.0)], by("anna"))
        .unwrap();
    // They go with the track, and come back with it.
    let before = song.records().clone();
    let gone = song.edit(vec![Step::Remove(track)], by("anna")).unwrap();
    assert!(song.records().get(level).is_none());
    song.undo(gone.unwrap(), by("anna")).unwrap();
    assert!(before == *song.records());
}

#[test]
fn a_key_is_a_note_and_a_mode() {
    let mut song = song();
    for wrong in [
        "F",
        "H minor",
        "f minor",
        "F Minor",
        "F#b major",
        "F minor ",
        "very sad",
    ] {
        let step = Step::set(Id::SONG, "key", wrong);
        let refusal = song.edit(vec![step], by("anna")).unwrap_err();
        assert_eq!(
            refusal.to_string(),
            format!(
                "song.key: it can't be {wrong:?}. It's a note and a mode, such as F minor. The modes are major, minor, dorian, phrygian, lydian, mixolydian, locrian."
            )
        );
    }
    for right in ["F minor", "D dorian", "Bb lydian", "A# locrian"] {
        let step = Step::set(Id::SONG, "key", right);
        song.edit(vec![step], by("anna")).unwrap();
        // It keeps its spelling.
        assert_eq!(song.records().value(Id::SONG, "key"), Some(right.into()));
    }
    song.edit(vec![Step::clear(Id::SONG, "key")], by("anna"))
        .unwrap();
}

/// A sample (a60) of 1000 frames with slices at 0 (i61), 400 (i62) and 900 (i63). A tape (n64) plays
/// i62 in a setting, and i62 (i65) and i61 (i66) in its list.
fn with_slices(song: &mut Song) {
    does(
        song,
        &[
            "a60 name=Break file=ab12.wav rate=1000 frames=1000 channels=2 loop_from=100 loop_to=1000",
            "i61 in=a60 list=slices",
            "i62 in=a60 list=slices set.at=400",
            "i63 in=a60 list=slices set.at=900",
            "n64 in=t30 is=tape name=Grains on=yes set.reel=i62",
            "i65 in=n64 list=reels order=1.0 set.reel=i62",
            "i66 in=n64 list=reels order=2.0 set.reel=i61",
        ],
    );
}

fn there(song: &Song, id: &str) -> bool {
    song.records().get(id.parse().unwrap()).is_some()
}

fn at(song: &Song, id: &str, field: &str) -> Option<Value> {
    song.records().value(id.parse().unwrap(), field)
}

#[test]
fn slices_are_inside_their_sample_and_apart() {
    let mut song = song();
    with_slices(&mut song);
    refuses(
        &mut song,
        &["i67 in=a60 list=slices set.at=1000"],
        "i67.set.at: it can't be 1000. It can be a whole number from 0 to 999.",
    );
    // One that isn't set is at 0.
    refuses(
        &mut song,
        &["i67 in=a60 list=slices set.at=0"],
        "i67.set.at: i61 is already the slice at 0. Change i61, or choose another place.",
    );
    does(&mut song, &["i67 in=a60 list=slices set.at=999"]);
    refuses(
        &mut song,
        &["a60 loop_to=1001"],
        "a60.loop_to: it can't loop from 100 to 1001. It has to end after it starts, and by 1000, where the sample ends.",
    );
    refuses(
        &mut song,
        &["i65 set.reel=i66"],
        "i65.set.reel: it can't be i66, an entry. It can be a sample, or a slice of one.",
    );
    // A slice that goes wrong in the edit that uses it: that's told, and not that it can't be played.
    let refusal = song.edit(
        vec![set("n64", "set.reel", "i61"), set("i61", "in", "n999")],
        by("anna"),
    );
    assert_eq!(refusal.unwrap_err().id, "i61".parse().ok());
}

#[test]
fn a_sample_stays_while_a_slice_of_it_is_used() {
    let mut song = song();
    with_slices(&mut song);
    let refusal = refuses(
        &mut song,
        &["-a60"],
        "a60: \"Break\" can't be removed while Grains on Bass plays it. Remove or change those too, in the same edit if you like.",
    );
    assert_eq!((refusal.why, refusal.causes_in_all), (Why::InUse, 3));
    does(&mut song, &["-i65", "-i66"]);
    // A plain setting counts too.
    refuses(
        &mut song,
        &["-a60"],
        "a60: \"Break\" can't be removed while Grains on Bass plays it. Remove or change those too, in the same edit if you like.",
    );
    does(&mut song, &["-a60", "n64 set.reel"]);
    assert!(!there(&song, "i61"));
}

#[test]
fn a_sample_in_use_says_what_plays_it() {
    let mut song = song();
    with_slices(&mut song);
    let says = |song: &mut Song, lines: &[&'static str], who: &str| {
        let words = format!(
            "a60: \"Break\" can't be removed while {who} it. Remove or change those too, in the same edit if you like."
        );
        refuses(song, lines, &words)
    };
    does(
        &mut song,
        &["n70 in=t40 is=tape name=Tape on=yes set.reel=a60"],
    );
    says(&mut song, &["-a60"], "Grains on Bass and Tape on Pads play");
    // One that's on no track, and one without a name.
    does(
        &mut song,
        &["n71 in=song is=tape name=Loose on=yes set.reel=i63"],
    );
    says(
        &mut song,
        &["-a60"],
        "Grains on Bass, Tape on Pads and Loose play",
    );
    does(
        &mut song,
        &[
            "n64 name=",
            "n72 in=t40 is=tape name=Fourth on=yes set.reel=a60",
            "n73 in=t40 is=tape name=Fifth on=yes",
            "i74 in=n73 list=reels order=1.0 set.reel=a60",
        ],
    );
    let refusal = says(
        &mut song,
        &["-a60"],
        "Untitled on Bass, Tape on Pads, Loose and 2 more play",
    );
    // Every line is still a cause of its own.
    assert_eq!((refusal.why, refusal.causes_in_all), (Why::InUse, 7));
    // What the refused edit renames keeps its name.
    does(&mut song, &["-n64", "-n71", "-n72", "-n73"]);
    says(&mut song, &["n70 name=Other", "-a60"], "Tape on Pads plays");
}

#[test]
fn taking_a_cut_away_takes_its_lines_and_empties_settings() {
    let mut song = song();
    with_slices(&mut song);
    let before = song.records().clone();
    let gone = before.taken_with("i62".parse().unwrap());
    assert_eq!(gone, ["i62", "i65"].map(|id| id.parse().unwrap()));
    let change = does(&mut song, &["-i62"]);
    assert!(!there(&song, "i62") && !there(&song, "i65") && there(&song, "i66"));
    assert_eq!(at(&song, "n64", "set.reel"), None);
    // One undo brings it all back.
    song.undo(change, by("anna")).unwrap();
    assert!(before == *song.records());
}

#[test]
fn cutting_again_keeps_the_slices_that_are_still_there() {
    let mut song = song();
    with_slices(&mut song);
    let before = song.records().clone();
    let sample = "a60".parse().unwrap();
    let steps = song.cut(sample, &[0, 200, 900]);
    let change = song.edit(steps, by("anna")).unwrap().unwrap();
    assert!(there(&song, "i61") && there(&song, "i63") && !there(&song, "i62"));
    assert_eq!(
        at(&song, "i66", "set.reel"),
        Some("i61".parse::<Id>().unwrap().into())
    );
    assert_eq!(at(&song, "n64", "set.reel"), None);
    assert_eq!(song.records().naming_of(sample, Kind::Entry).count(), 3);
    song.undo(change, by("anna")).unwrap();
    assert!(before == *song.records());
    // The same cuts change nothing, and two at one place are refused.
    let steps = song.cut(sample, &[900, 400, 0]);
    assert_eq!(song.edit(steps, by("anna")), Ok(None));
    let steps = song.cut(sample, &[0, 200, 200]);
    assert_eq!(song.edit(steps, by("anna")).unwrap_err().why, Why::InTheWay);
}

#[test]
fn another_recording_keeps_the_time_of_slices_and_loop() {
    let recording = |rate, frames| Recording {
        file: "cd34.wav".into(),
        source: None,
        rate,
        frames,
        channels: 1,
    };
    let sample = "a60".parse().unwrap();
    // Twice the rate and just as long.
    let mut song = song();
    with_slices(&mut song);
    let before = song.records().clone();
    let steps = song.replace_recording(sample, recording(2000, 2000));
    let change = song.edit(steps, by("anna")).unwrap().unwrap();
    let places = ["i61", "i62", "i63"].map(|id| at(&song, id, "set.at").unwrap());
    assert_eq!(places, [0, 800, 1800].map(Value::Whole));
    assert_eq!(at(&song, "a60", "loop_from"), Some(Value::Whole(200)));
    assert_eq!(at(&song, "a60", "loop_to"), Some(Value::Whole(2000)));
    song.undo(change, by("anna")).unwrap();
    assert!(before == *song.records());
    // The same sound at another rate, and its length rounded down: the loop still ends where it does.
    let mut kept = song.clone();
    does(&mut kept, &["a60 loop_to=999 frames=999"]);
    let steps = kept.replace_recording(sample, recording(2001, 1998));
    kept.edit(steps, by("anna")).unwrap();
    assert_eq!(at(&kept, "a60", "loop_to"), Some(Value::Whole(1998)));
    // Too short for the last slice and the loop.
    let steps = song.replace_recording(sample, recording(1000, 401));
    song.edit(steps, by("anna")).unwrap();
    assert!(there(&song, "i62") && !there(&song, "i63"));
    assert_eq!(at(&song, "a60", "loop_to"), None);
    // One frame shorter, and the second is past the end.
    let steps = song.replace_recording(sample, recording(1000, 400));
    song.edit(steps, by("anna")).unwrap();
    assert!(!there(&song, "i62") && !there(&song, "i65"));
}

#[test]
fn what_is_odd_is_told_and_not_refused() {
    let mut song = song();
    assert_eq!(song.records().odd(), []);
    let change = does(
        &mut song,
        &[
            "x60 in=c50 at=15.999q pitch=1 len=1q vel=1",
            "x61 in=c50 at=16q pitch=1 len=1q vel=1",
            "v62 in=c50 node=n52 setting=depth",
            "p63 in=v62 at=16q value=1.0 then=line",
            "p64 in=v62 at=17q value=1.0 then=line",
            "t70 name=Lost colour=1 order=9.0",
            "n71 in=t70 is=arrive own=yes name=In on=yes",
            "n72 in=t70 is=hush own=yes name=Mute on=yes",
            "n73 in=t70 is=loud own=yes name=Level on=yes",
            "n74 in=t70 is=leave own=yes name=Out on=yes",
        ],
    );
    let words = |odd: Vec<Odd>| odd.iter().map(Odd::to_string).collect::<Vec<_>>();
    let all = [
        "\"Lost\" (t70) goes nowhere, so it's silent",
        "\"Answer\" (c50) has 1 note past the end of its loop",
        "v62 has 2 points past the end of its clip's loop",
    ];
    assert_eq!(words(song.records().odd()), all);
    let facts = &song.change(change).unwrap().facts;
    assert_eq!(words(song.records().odd_after(facts)), all);
    // An edit elsewhere isn't told about it again.
    let change = does(&mut song, &["n52 set.speed=900.0"]);
    let facts = &song.change(change).unwrap().facts;
    assert_eq!(song.records().odd_after(facts), []);
}

#[test]
fn only_a_track_that_went_somewhere_now_goes_nowhere() {
    let mut song = song();
    does(
        &mut song,
        &[
            "n60 in=t30 is=wobbler name=Echo on=yes",
            "w61 from=n52 to=n60 into=sound",
        ],
    );
    let bass: Id = "t30".parse().unwrap();
    let way_out = song.records().naming_of(bass, Kind::Cable).next().unwrap();
    let change = song.edit(vec![Step::Remove(way_out)], by("anna")).unwrap();
    let did = |song: &Song, change| song.change(change).unwrap().lines.clone();
    assert_eq!(
        did(&song, change.unwrap()).last().unwrap(),
        "Bass now goes nowhere"
    );
    // It was going nowhere already.
    let change = does(&mut song, &["-n60"]);
    assert_eq!(did(&song, change), ["removed Echo from Bass, with 1 cable"]);

    // Its cable is turned to somewhere on the track, or its only way out goes to another track.
    let silent = |song: &Song, change| {
        let facts = &song.change(change).unwrap().facts;
        let odd = song.records().odd_after(facts);
        let odd: Vec<_> = odd.iter().map(|odd| odd.id).collect();
        assert_eq!(odd, [bass]);
        assert_eq!(did(song, change).last().unwrap(), "Bass now goes nowhere");
    };
    does(&mut song, &["w62 from=t30 tap=after to=main"]);
    let change = does(&mut song, &["w62 to=n52 into=sound"]);
    silent(&song, change);
    does(
        &mut song,
        &[
            "n63 in=t30 is=sender name=Send on=yes",
            "w64 from=n63 to=main",
        ],
    );
    let change = does(&mut song, &["n63 in=t40"]);
    silent(&song, change);
}

#[test]
fn an_undo_that_wouldnt_fit_says_whose_change_is_in_the_way() {
    let mut song = song();
    let someone = |song: &mut Song, lines: &[&'static str]| {
        let steps = steps(song, lines);
        song.edit(steps, by("bob")).unwrap().unwrap()
    };
    // Anna moves her clip away, and Bob moves one that was there already into its place.
    does(
        &mut song,
        &["c60 in=t30 name=Later loop=4q from=0q at=100q for=4q"],
    );
    let moved = does(&mut song, &["c50 at=40q"]);
    let bobs = someone(&mut song, &["c60 at=20q"]);
    // Moving it again and undoing that leaves it where Bob put it.
    let again = does(&mut song, &["c60 at=60q"]);
    song.undo(again, by("anna")).unwrap();
    let refusal = song.undo(moved, by("anna")).unwrap_err();
    assert_eq!(
        refusal.to_string(),
        format!(
            "c50.at: it overlaps \"Later\" (c60), which goes from 20 to 24. Undo change {bobs} first."
        )
    );
    let cause = Cause {
        id: "c60".parse().ok(),
        name: Some("\"Later\" on Bass".into()),
        field: Some("at".into()),
        change: Some(bobs),
        who: Some(Who::new("bob")),
    };
    assert_eq!((refusal.why, refusal.causes), (Why::InTheWay, vec![cause]));
    // What it says to do works.
    song.undo(bobs, by("bob")).unwrap();
    song.undo(moved, by("anna")).unwrap();

    // The same for what a setting can be: Bob made the sample shorter.
    with_slices(&mut song);
    let removed = does(&mut song, &["-i63", "a60 loop_from", "a60 loop_to"]);
    let bobs = someone(&mut song, &["a60 frames=500"]);
    let refusal = song.undo(removed, by("anna")).unwrap_err();
    let causes: Vec<_> = refusal.causes.iter().map(|c| (c.id, c.change)).collect();
    assert_eq!(causes, [("a60".parse().ok(), Some(bobs))], "{refusal}");

    // Anna took a cable away, and Bob turned another back to where it had gone. She turned that one
    // again since. Her undo puts back both, and only Bob's end makes it a loop.
    does(
        &mut song,
        &[
            "n70 in=t30 is=wobbler name=A on=yes",
            "n71 in=t30 is=wobbler name=B on=yes",
            "n72 in=t30 is=wobbler name=C on=yes",
            "w73 from=n70 to=n71 into=sound",
            "w74 from=n71 to=n72 into=sound",
        ],
    );
    let gone = song.edit_group(
        "wires",
        vec![Step::Remove("w73".parse().unwrap())],
        by("anna"),
    );
    let gone = gone.unwrap().unwrap();
    let bobs = someone(&mut song, &["w74 to=n70"]);
    let turned = [set("w74", "from", "n70"), set("w74", "to", "n72")].to_vec();
    song.edit_group("wires", turned, by("anna")).unwrap();
    let refusal = song.undo(gone, by("anna")).unwrap_err();
    assert_eq!(refusal.why, Why::Loop);
    let causes: Vec<_> = refusal.causes.iter().map(|c| (c.id, c.change)).collect();
    assert_eq!(causes, [("w74".parse().ok(), Some(bobs))], "{refusal}");

    // And for what's no longer a slice: Bob made it a line of a list.
    does(&mut song, &["n64 set.reel=i61", "-i66"]);
    let first = does(&mut song, &["n64 set.reel=a60"]);
    let line = &["i61 in=n64 list=reels order=3.0"];
    let bobs = someone(&mut song, line);
    let refusal = song.undo(first, by("anna")).unwrap_err();
    let causes: Vec<_> = refusal.causes.iter().map(|c| (c.id, c.change)).collect();
    assert_eq!(causes, [("i61".parse().ok(), Some(bobs))], "{refusal}");
}

#[test]
fn a_copy_can_be_asked_whether_a_change_fits() {
    let mut song = song();
    let mut sounding = song.records().clone();
    // An agent clears the place, and a person puts a note there. Only the second has landed.
    let clears = does(&mut song, &["x51 at=3q"]);
    let puts = does(&mut song, &["x60 in=c50 at=2.5q pitch=44 len=1q vel=1"]);
    let facts = |song: &Song, change| song.change(change).unwrap().facts.clone();
    let before = sounding.clone();
    let refusal = sounding.would_apply(&facts(&song, puts)).unwrap_err();
    assert!(before == sounding);
    assert_eq!(
        (refusal.why, refusal.causes[0].id),
        (Why::InTheWay, "x51".parse().ok())
    );
    assert_eq!(sounding.would_apply(&facts(&song, clears)), Ok(()));
    assert!(before == sounding);
    // Together they fit, in either order.
    let both = [facts(&song, puts), facts(&song, clears)].concat();
    sounding.apply(both).unwrap();
    assert!(sounding == *song.records());
    // Something that isn't there yet is named.
    let change = does(&mut song, &["r60 name=New order=2.0"]);
    let clip = does(&mut song, &["c61 in=t30 name=Clip loop=4q from=0q row=r60"]);
    let refusal = sounding.would_apply(&facts(&song, clip)).unwrap_err();
    assert_eq!(
        (refusal.why, refusal.causes[0].id),
        (Why::NotThere, "r60".parse().ok())
    );
    sounding.apply(facts(&song, change)).unwrap();
    sounding.apply(facts(&song, clip)).unwrap();
}

#[test]
fn a_node_that_moves_still_fits_with_what_comes_with_it() {
    let mut song = song();
    does(
        &mut song,
        &[
            "n60 in=t30 is=sway name=Sway on=yes",
            "v61 in=c50 node=n60 setting=depth",
            "n62 in=t30 is=wobbler name=Saw on=yes",
            "w63 from=n62 to=n52 into=sound",
        ],
    );
    refuses(
        &mut song,
        &["n60 in=t40"],
        "v61.node: \"Answer\" (c50) only moves settings on \"Bass\" (t30), and \"Sway\" (n60) isn't there. Choose a device on that track, or put the curve in the arrangement.",
    );
    refuses(
        &mut song,
        &["n62 in=n53"],
        "w63.from: sound only leaves \"Kick\" (n53) through it. Connect n62 into \"out\" of n53, and n53 to n52.",
    );
    // Energy moves Sway, and Tilt moves Energy. That's a loop once both are in one box.
    does(
        &mut song,
        &[
            "-v61",
            "n64 in=t30 is=sway name=Tilt on=yes",
            "w65 from=n54 to=n60 into=depth amount=1.0",
            "w66 from=n64 to=n54 into=value amount=1.0",
            "n60 in=n53",
        ],
    );
    let refusal = refuses(
        &mut song,
        &["n64 in=n53"],
        "w66: this would feed back into itself: Kick > Energy > Kick. Leave out one of these connections.",
    );
    // The cables were there before, and so was what's in the box.
    let causes: Vec<_> = refusal.causes.iter().filter_map(|c| c.id).collect();
    assert_eq!(
        causes,
        ["w66", "w65", "n64", "n60"].map(|id| id.parse().unwrap())
    );
    does(&mut song, &["n64 in=t40"]);
}

#[test]
fn whats_in_the_way_goes_by_its_full_name() {
    let mut song = song();
    let named = |refusal: Refusal| refusal.causes[0].name.clone().unwrap();
    // A setting that someone has changed since.
    does(&mut song, &["n60 in=t30 is=wobbler name=Filter on=yes"]);
    let mine = does(&mut song, &["n60 set.speed=500.0"]);
    let theirs = does(&mut song, &["n60 set.speed=600.0"]);
    let refusal = song.undo(mine, by("anna")).unwrap_err();
    assert_eq!(named(refusal), "Bass Filter Speed");
    // Someone deleted the node, and with it the way to say what it's on.
    let gone = does(&mut song, &["-n60"]);
    let refusal = song.undo(theirs, by("anna")).unwrap_err();
    assert_eq!(refusal.causes[0].change, Some(gone));
    assert_eq!(named(refusal), "Bass Filter");
    // A clip, and one that goes with its track.
    let refusal = refuses(
        &mut song,
        &["c60 in=t30 name=New loop=4q from=0q at=20q for=4q"],
        "c60.at: it overlaps \"Answer\" (c50), which goes from 16 to 32. Move or shorten one of them, in the same edit if you like.",
    );
    assert_eq!(named(refusal), "\"Answer\" on Bass");
    let mine = does(&mut song, &["c50 name=Riff"]);
    does(&mut song, &["-t30"]);
    let refusal = song.undo(mine, by("anna")).unwrap_err();
    assert_eq!(named(refusal), "\"Riff\" on Bass");
}

/// Steps can't do this, but what's read from a file could.
#[test]
fn a_tracks_own_node_only_comes_back_as_that_tracks_own() {
    let mut song = song();
    does(&mut song, &["n61 in=t40 is=loud name=Second on=yes"]);
    let bass: Id = "t30".parse().unwrap();
    let other = song.records().get("n61".parse().unwrap()).unwrap().clone();
    let level = song.records().own_node(bass, Part::Level).unwrap();
    let was = song.records().get(level).unwrap().clone();
    let gone = Fact::Gone(level, was.clone());
    let mut same = song.records().clone();
    same.apply(vec![gone.clone(), Fact::Made(level, was)])
        .unwrap();
    assert!(same == *song.records());
    let elsewhere = Fact::Made(level, other);
    let refusal = same.apply(vec![gone, elsewhere]).unwrap_err();
    assert_eq!((refusal.why, refusal.id), (Why::NotAllowed, Some(level)));
    assert!(same == *song.records());
}
