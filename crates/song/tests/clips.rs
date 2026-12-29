//! Putting, moving, copying and cutting whole clips. "Clips" in plan/song-format.md has the rules.
use common::desk::Desk;
use common::{all_nodes, by};
use song::random::Dice;
use song::*;
use std::collections::BTreeSet;
use time::Ticks;

mod common;

fn on(track: Id, at: i64, long: i64) -> ClipAt {
    let (at, long) = (Ticks(at), Some(Ticks(long)));
    ClipAt::Song { track, at, long }
}

fn new(name: &str, repeats: i64, to: ClipAt) -> NewClip {
    NewClip {
        name: name.into(),
        repeats: Ticks(repeats),
        from: Ticks(0),
        notes: vec![NewNote {
            at: Ticks(1),
            pitch: 40,
            len: Ticks(3),
            vel: 90,
        }],
        curves: vec![],
        signature: None,
        to,
    }
}

fn time(records: &Records, clip: Id, field: &str) -> Option<i64> {
    Some(records.value(clip, field)?.time()?.0)
}

/// What a track plays at each moment: the name of the clip, and how far that is into its loop. A copy has the name of the first.
type Plays = Vec<Option<(String, i64)>>;

const LONG: i64 = 90;

fn plays(records: &Records, track: Id) -> Plays {
    let mut plays = vec![None; LONG as usize];
    for clip in records.naming_of(track, Kind::Clip) {
        let time = |field| time(records, clip, field);
        let (Some(at), Some(long)) = (time("at"), time("for")) else {
            continue;
        };
        let (from, repeats) = (time("from").unwrap(), time("loop").unwrap());
        for now in at..at + long {
            let name = records.name(clip).unwrap().to_string();
            let there = plays[now as usize].replace((name, (from + now - at) % repeats));
            assert_eq!(there, None, "two clips at {now}");
        }
    }
    plays
}

/// Cuts and moves clips at random, and works out moment by moment what should play then.
#[test]
fn only_what_was_asked_for_plays_differently() {
    for seed in 0..1_500 {
        let mut dice = Dice::new(seed);
        let mut song = Song::new(all_nodes());
        let mut draft = song.draft();
        let mut track = || draft.add_track(AddTrack::default()).unwrap();
        let tracks = [track(), track()];
        for (n, track) in tracks.into_iter().cycle().take(6).enumerate() {
            let to = on(track, dice.whole(0, 40), dice.whole(1, 20));
            let mut clip = new(&format!("Clip {n}"), dice.whole(1, 12), to);
            clip.from = Ticks(dice.whole(0, 14));
            draft.put_clip(clip).unwrap();
        }
        let steps = draft.done().0;
        song.edit(steps, by("anna")).unwrap();

        let before = song.records().clone();
        let mut should = tracks.map(|track| plays(&before, track));
        let of = |track| tracks.iter().position(|one| *one == track).unwrap();
        // The clips that are asked about, where each of them is, and what it plays from then on, however long.
        let all = before.of(Kind::Clip).map(|(id, _)| id);
        let all: Vec<Id> = all.collect();
        let clip = dice.pick(all.clone()).unwrap();
        let its = |clip, field| time(&before, clip, field).unwrap();
        let on_track = |clip| before.get(clip).unwrap().owner().unwrap();
        let at_place = |clip, into: i64| {
            let place = (its(clip, "from") + into).rem_euclid(its(clip, "loop"));
            Some((before.name(clip).unwrap().to_string(), place))
        };
        let (from, until) = (dice.whole(0, 30), dice.whole(31, 60));
        let mut draft = song.draft();
        let what = dice.whole(1, 6);
        match what {
            1 | 2 => {
                let some: BTreeSet<Id> = (0..3).filter_map(|_| dice.pick(all.clone())).collect();
                let later = dice.whole(0, 20);
                let other = dice.one_in(2);
                let to = |clip| match other {
                    true => tracks[1 - of(on_track(clip))],
                    false => on_track(clip),
                };
                let places = some.iter().map(|clip| {
                    let at = Ticks(its(*clip, "at") + later);
                    let (track, long) = (to(*clip), None);
                    (*clip, ClipAt::Song { track, at, long })
                });
                let places: Vec<_> = places.collect();
                if what == 1 {
                    for clip in &some {
                        for into in 0..its(*clip, "for") {
                            should[of(on_track(*clip))][(its(*clip, "at") + into) as usize] = None;
                        }
                    }
                    draft.move_clips(&places).unwrap();
                } else {
                    let copies = draft.copy_clips(&places).unwrap();
                    assert_eq!(copies.len(), some.len());
                }
                for clip in &some {
                    for into in 0..its(*clip, "for") {
                        let now = its(*clip, "at") + later + into;
                        should[of(to(*clip))][now as usize] = at_place(*clip, into);
                    }
                }
            }
            3 => {
                let on = &mut should[of(on_track(clip))];
                let was = its(clip, "at");
                for into in 0..its(clip, "for") {
                    on[(was + into) as usize] = None;
                }
                for now in from..until {
                    on[now as usize] = at_place(clip, now - was);
                }
                draft.trim_clip(clip, Ticks(from), Ticks(until)).unwrap();
            }
            4 => {
                if its(clip, "for") == 1 {
                    continue;
                }
                let at = Ticks(its(clip, "at") + dice.whole(1, its(clip, "for") - 1));
                let second = draft.split_clip(clip, at).unwrap();
                assert_eq!(time(draft.records(), second, "at"), Some(at.0));
            }
            5 => {
                // Half the time the second part of this clip is to stay the clip.
                let stays = dice.one_in(2).then_some(clip);
                let was = its(clip, "at");
                let is_cut = was < from && until < was + its(clip, "for");
                let bars = (Ticks(from), Ticks(until));
                let second = stays.map(|clip| SecondStays {
                    clip,
                    first_waits: true,
                });
                draft.clear_around(&tracks, bars.0, bars.1, second).unwrap();
                if is_cut {
                    let at = if stays.is_some() { until } else { was };
                    assert_eq!(time(draft.records(), clip, "at"), Some(at));
                }
                for on in &mut should {
                    on[from as usize..until as usize].fill(None);
                }
            }
            _ => {
                let to = dice.whole(0, 25);
                let copy = CopyBars {
                    tracks: tracks.into(),
                    from: Ticks(from),
                    until: Ticks(until),
                    to: Ticks(to),
                    along: Along::Nothing,
                    fills: vec![],
                };
                draft.copy_bars(copy).unwrap();
                for on in &mut should {
                    let was = on.clone();
                    for now in from..until {
                        if let Some(plays) = &was[now as usize] {
                            on[(to + now - from) as usize] = Some(plays.clone());
                        }
                    }
                }
            }
        }
        let steps = draft.done().0;
        song.edit(steps, by("anna"))
            .unwrap_or_else(|no| panic!("seed {seed}, {what}: {no}"));
        let after = song.records();
        for (track, should) in tracks.into_iter().zip(should) {
            assert_eq!(plays(after, track), should, "seed {seed}, {what}");
        }
        for (clip, _) in after.of(Kind::Clip) {
            let notes = after.naming_of(clip, Kind::Note).count();
            assert_eq!(notes, 1, "seed {seed}, {what}: each has its notes");
        }
    }
}

#[test]
fn a_clip_takes_the_curves_along_that_fit() {
    let mut desk = Desk::new(all_nodes());
    let (first, other) = (desk.track("Bass"), desk.track("Lead"));
    let [wobble, only_here] =
        ["Wobble", "Mine"].map(|name| desk.adds(Place::In(first), "wobbler", name));
    let there = desk.adds(Place::In(other), "wobbler", "Wobble");
    let own = |desk: &Desk, track| desk.song.records().own_node(track, Part::Level).unwrap();
    let levels = [own(&desk, first), own(&desk, other)];
    let curve = |node, setting: &str, value: f64| NewCurve {
        node,
        setting: setting.into(),
        points: vec![Timed {
            at: Ticks(5),
            value: value.into(),
            line: true,
        }],
    };
    let curves = || {
        vec![
            curve(wobble, "depth", 30.0),
            curve(only_here, "depth", 40.0),
            curve(levels[0], "level", -6.0),
        ]
    };
    let mut clip = new("Line", 20, on(first, 0, 40));
    clip.curves = curves();
    let (put, _) = desk.does(|draft| draft.put_clip(clip.clone()));
    assert_eq!(put.left_out, []);
    let player = desk.song.new_id(Kind::Player);
    let fields = [
        ("name", "Turns".into()),
        ("on", put.clip.into()),
        ("code", "".into()),
        ("seed", 1i64.into()),
        ("by", "anna".into()),
    ];
    let steps = vec![Step::make(player, fields)];
    desk.song.edit(steps, by("anna")).unwrap();
    let on_nodes = |desk: &Desk, clip| {
        let records = desk.song.records();
        let all = records.naming_of(clip, Kind::Curve).map(|curve| {
            assert_eq!(records.naming_of(curve, Kind::Point).count(), 1);
            records.value(curve, "node").unwrap().id().unwrap()
        });
        all.collect::<BTreeSet<_>>()
    };
    let mine = desk.song.records().naming_of(put.clip, Kind::Curve);
    let mine: Vec<Id> = mine
        .filter(|curve| desk.song.records().value(*curve, "node") == Some(only_here.into()))
        .collect();

    let (copies, outcome) = desk.does(|draft| draft.copy_clips(&[(put.clip, on(other, 0, 40))]));
    assert_eq!(
        on_nodes(&desk, copies[0]),
        BTreeSet::from([there, levels[1]])
    );
    assert_eq!(outcome.left_out, [mine[0], player]);
    assert_eq!(outcome.copied, [(put.clip, copies[0])]);
    // One that's given in full has the same rule, and says it by node, because its clip may be gone.
    clip.to = on(other, 100, 40);
    let (pasted, _) = desk.does(|draft| draft.put_clip(clip));
    assert_eq!(pasted.left_out, [(only_here, "depth".to_string())]);
    assert_eq!(
        on_nodes(&desk, pasted.clip),
        BTreeSet::from([there, levels[1]])
    );
    // Only the first part keeps the player.
    let (_, outcome) = desk.does(|draft| draft.split_clip(put.clip, Ticks(10)));
    assert_eq!(outcome.left_out, [player]);
    // It moves with its player.
    let moves = [(put.clip, on(other, 0, 40))];
    let (_, outcome) = desk.does(|draft| draft.move_clips(&moves));
    assert_eq!(outcome.left_out, mine);
    assert_eq!(
        on_nodes(&desk, put.clip),
        BTreeSet::from([there, levels[1]])
    );
    assert!(outcome.gone.contains(&copies[0]), "it was in the way");
    assert!(desk.song.records().get(player).is_some());
}

/// Cutting bars out and copying them is for clips. What the song's own curves do there stays, also where bars are put.
#[test]
fn the_songs_automation_stays_when_bars_are_copied_or_cleared() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let node = desk.adds(Place::In(track), "wobbler", "Wobble");
    let own = desk.song.records().own_node(track, Part::Level).unwrap();
    desk.does(|draft| draft.put_clip(new("Line", 20, on(track, 0, 40))));
    for (node, setting) in [(node, "depth"), (own, "level")] {
        let of = CurveOf {
            node,
            setting: setting.into(),
            clip: None,
        };
        let points = [5, 25, 50].map(|at| Timed {
            at: Ticks(at),
            value: (at as f64 / 10.0).into(),
            line: true,
        });
        let put = PutPoints {
            of,
            points: points.into(),
            jump: false,
        };
        desk.does(|draft| draft.put_points(put));
    }
    let curves = |desk: &Desk| {
        let records = desk.song.records();
        let all = [Kind::Curve, Kind::Point].map(|kind| {
            let all = records.of(kind).map(|(id, record)| (id, record.clone()));
            all.collect::<Vec<_>>()
        });
        all.concat()
    };
    let before = curves(&desk);
    assert_eq!(before.len(), 8);
    let copy = CopyBars {
        tracks: vec![track],
        from: Ticks(0),
        until: Ticks(30),
        to: Ticks(60),
        along: Along::Nothing,
        fills: vec![],
    };
    desk.does(|draft| draft.copy_bars(copy));
    assert_eq!(curves(&desk), before);
    desk.does(|draft| draft.clear(&[track], Ticks(0), Ticks(80)));
    assert_eq!(curves(&desk), before);
}

#[test]
fn a_clip_goes_to_the_grid_and_back() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let three = vec![("top", 3i64.into()), ("bottom", 4i64.into())];
    desk.does(|draft| draft.put_mark(Kind::Signature, Ticks(960 * 4), three));
    let [early, late] = [0, 960 * 4].map(|at| {
        let clip = new("Line", 960, on(track, at, 960));
        desk.does(|draft| draft.put_clip(clip)).0.clip
    });
    let to = |row| ClipAt::Grid { track, row };
    let free = || to(RowAt::Free("Row".into()));
    // No row is there yet, then the only one is taken.
    let copies = [(early, free()), (late, free())];
    let (copies, outcome) = desk.does(|draft| draft.copy_clips(&copies));
    let rows = outcome.made.iter().filter(|id| id.kind() == Kind::Row);
    assert_eq!(rows.count(), 2);
    let records = desk.song.records();
    let row = |clip| records.value(clip, "row").unwrap().id().unwrap();
    assert_ne!(row(copies[0]), row(copies[1]));
    let names = copies.iter().map(|clip| records.name(row(*clip)).unwrap());
    let names: Vec<&str> = names.collect();
    assert_eq!(names, ["Row", "Row 2"], "each gets a name of its own");
    assert_eq!(
        records.value(copies[0], "top"),
        None,
        "it's the song's first"
    );
    assert_eq!(records.value(copies[1], "top"), Some(3i64.into()));
    let first = row(copies[0]);

    // Onto one that's there, which makes way.
    let moves = [(copies[1], to(RowAt::In(first)))];
    let (_, outcome) = desk.does(|draft| draft.move_clips(&moves));
    assert!(outcome.gone.contains(&copies[0]));
    // Its loop goes round once if nobody says how long.
    let at = Ticks(480);
    let back = ClipAt::Song {
        track,
        at,
        long: None,
    };
    desk.does(|draft| draft.move_clips(&[(copies[1], back)]));
    let records = desk.song.records();
    assert_eq!(time(records, copies[1], "for"), Some(960));
    assert_eq!(records.value(copies[1], "top"), None);
    assert_eq!(time(records, early, "for"), Some(480), "it made way");
}

#[test]
fn what_makes_no_sense_is_refused() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let clip = new("Line", 20, on(track, 0, 40));
    let clip = desk.does(|draft| draft.put_clip(clip)).0.clip;
    for at in [0, 40, 50] {
        desk.refuses(|draft| draft.split_clip(clip, Ticks(at)));
    }
    desk.refuses(|draft| draft.trim_clip(clip, Ticks(10), Ticks(10)));
    desk.refuses(|draft| draft.clear(&[track], Ticks(10), Ticks(5)));
    let refusal = desk.refuses(|draft| draft.move_clips(&[(track, on(track, 0, 40))]));
    assert_eq!(refusal.why, Why::NotThere);
    let grid = ClipAt::Grid {
        track,
        row: RowAt::New("Row".into()),
    };
    desk.does(|draft| draft.move_clips(&[(clip, grid)]));
    desk.refuses(|draft| draft.split_clip(clip, Ticks(5)));
    // Two that would go to the same place don't push each other out: the rules refuse that.
    let other = new("Other", 20, on(track, 100, 40));
    let other = desk.does(|draft| draft.put_clip(other)).0.clip;
    let mut draft = desk.song.draft();
    let both = [(clip, on(track, 0, 40)), (other, on(track, 20, 40))];
    draft.move_clips(&both).unwrap();
    let steps = draft.done().0;
    assert!(desk.song.edit(steps, by("anna")).is_err());
}

/// The one place that says where the song ends, and what's played of a clip then.
#[test]
fn a_song_ends_where_its_last_clip_does_or_where_somebody_set_it() {
    let quarters = Ticks::from_quarters;
    let mut song = Song::new(all_nodes());
    assert_eq!(song.records().ends_at(), None);
    let ends = |song: &mut Song, at: Option<Ticks>| {
        let step = match at {
            Some(at) => Step::set(Id::SONG, "end", at),
            None => Step::clear(Id::SONG, "end"),
        };
        song.edit(vec![step], by("anna"))
    };
    for wrong in [Ticks(0), Ticks(-960)] {
        assert!(ends(&mut song, Some(wrong)).is_err());
    }
    let mut draft = song.draft();
    let track = AddTrack {
        name: "Bass".into(),
        ..AddTrack::default()
    };
    let track = draft.add_track(track).unwrap();
    let steps = draft.done().0;
    song.edit(steps, by("anna")).unwrap();
    let clips = [(0.0, 8.0), (8.0, 8.0), (16.0, 4.0)].map(|(at, long)| {
        let id = song.new_id(Kind::Clip);
        let fields: [(&str, Value); 6] = [
            ("in", track.into()),
            ("name", "Line".into()),
            ("loop", quarters(4.0).into()),
            ("from", Ticks(0).into()),
            ("at", quarters(at).into()),
            ("for", quarters(long).into()),
        ];
        let made = song.edit(vec![Step::make(id, fields)], by("anna"));
        made.unwrap();
        id
    });
    let plays = |song: &Song| {
        let place = |id| song.records().plays_at(id);
        let all = clips.map(|id| place(id).map(|(from, to)| (from.quarters(), to.quarters())));
        let after = clips.map(|id| song.records().is_after_the_end(id));
        (song.records().ends_at().unwrap().quarters(), all, after)
    };
    let all = [Some((0.0, 8.0)), Some((8.0, 16.0)), Some((16.0, 20.0))];
    assert_eq!(plays(&song), (20.0, all, [false; 3]));
    ends(&mut song, Some(quarters(10.0))).unwrap();
    let cut = [Some((0.0, 8.0)), Some((8.0, 10.0)), None];
    assert_eq!(plays(&song), (10.0, cut, [false, false, true]));
    assert_eq!(song.records().last_clip_ends(), Some(quarters(20.0)));
    // Exactly where one begins, nothing of it is left.
    ends(&mut song, Some(quarters(8.0))).unwrap();
    let cut = [Some((0.0, 8.0)), None, None];
    assert_eq!(plays(&song), (8.0, cut, [false, true, true]));
    ends(&mut song, Some(quarters(32.0))).unwrap();
    assert_eq!(plays(&song), (32.0, all, [false; 3]));
    ends(&mut song, None).unwrap();
    assert_eq!(plays(&song), (20.0, all, [false; 3]));
}

/// Undo, and two people who change it, as with any other field of the song.
#[test]
fn the_songs_end_is_undone_as_its_other_fields_are() {
    let goes = |field: &'static str, values: [Value; 2]| {
        let mut song = Song::new(all_nodes());
        let is = |song: &Song| {
            let is = song.records().value(Id::SONG, field);
            is.map(|is| values.iter().position(|one| *one == is).unwrap())
        };
        let sets = |song: &mut Song, to: usize, who: &str| {
            let step = Step::set(Id::SONG, field, values[to].clone());
            song.edit(vec![step], by(who)).unwrap().unwrap()
        };
        let mut seen = vec![is(&song)];
        let first = sets(&mut song, 0, "anna");
        let second = sets(&mut song, 1, "ben");
        // Ben has changed it since.
        let refused = song.undo(first, by("anna")).is_err();
        seen.push(is(&song));
        let undo = song.undo(second, by("ben")).unwrap();
        seen.push(is(&song));
        song.undo(undo, by("ben")).unwrap();
        seen.push(is(&song));
        let clear = song.edit(vec![Step::clear(Id::SONG, field)], by("anna"));
        seen.push(is(&song));
        song.undo(clear.unwrap().unwrap(), by("ben")).unwrap();
        seen.push(is(&song));
        (refused, seen)
    };
    let end = goes("end", [Ticks(3_840).into(), Ticks(7_680).into()]);
    assert_eq!(end, goes("aim", [(-9.0).into(), (-14.0).into()]));
    let seen = [None, Some(1), Some(0), Some(1), None, Some(1)];
    assert_eq!(end, (true, seen.into()));
}
