//! Several edits on top of a song that others go on changing: an agent's private try.
use song::random::{Dice, allowed};
use song::*;
use std::collections::BTreeSet;

mod common;

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

fn slices(edits: &[Vec<Step>]) -> Vec<OneEdit<'_>> {
    edits.iter().map(|steps| steps[..].into()).collect()
}

/// An edit as a try keeps it, with the song as it was when it was added.
struct Kept {
    steps: Vec<Step>,
    replaced: Replaced,
    song: Records,
    /// With the try in it, up to this edit.
    tried: Option<Records>,
}

impl Kept {
    fn new(song: &mut Song, before: &[Kept], steps: Vec<Step>) -> Kept {
        let mut all = kept(before);
        let replaced = song.replaced_by(&all, &steps);
        all.push(steps[..].into());
        let (_, tried) = song.on_top(&all, |song| song.records().clone());
        Kept {
            steps,
            replaced,
            song: song.records().clone(),
            tried,
        }
    }

    /// One edit after the other, with the song standing still.
    fn all(song: &mut Song, edits: impl IntoIterator<Item = Vec<Step>>) -> Vec<Kept> {
        let mut all = vec![];
        for steps in edits {
            all.push(Kept::new(song, &all, steps));
        }
        all
    }
}

fn kept(edits: &[Kept]) -> Vec<OneEdit<'_>> {
    let edits = edits.iter().map(|edit| OneEdit {
        steps: &edit.steps,
        replaced: Some(&edit.replaced),
        made_for: None,
    });
    edits.collect()
}

const ENDS: [&str; 4] = ["from", "tap", "to", "into"];

/// Whether an edit makes a cable or gives one another end.
fn joins(steps: &[Step]) -> bool {
    steps.iter().any(|step| match step {
        Step::Set { id, field, .. } => id.kind() == Kind::Cable && ENDS.contains(&&**field),
        Step::Make { id, .. } => id.kind() == Kind::Cable,
        Step::Remove(_) => false,
    })
}

/// Whether an edit takes away something with cables, or gives a cable another end.
fn takes(steps: &[Step]) -> bool {
    steps.iter().any(|step| match step {
        Step::Set { .. } => joins(std::slice::from_ref(step)),
        Step::Make { .. } => false,
        Step::Remove(id) => [Kind::Cable, Kind::Node, Kind::Track].contains(&id.kind()),
    })
}

/// Every cable of this song that this edit is in the way of: those it removes, gives another end, or takes along with a node or
/// track, and what's beside a cable it removes, makes or gives another end. Found by reading all cables, and where the edit's
/// own go is read in the song with the try in it, so in another way than the song does it.
fn round(records: &Records, edit: &Kept) -> Vec<(Id, [Option<Value>; 4])> {
    let ends = |cable: &Record| ENDS.map(|end| cable.get(end).cloned());
    let is_gone = |id: Id| edit.steps.contains(&Step::Remove(id));
    let own: BTreeSet<Id> = { edit.steps.iter() }
        .filter(|step| joins(std::slice::from_ref(step)) || matches!(step, Step::Remove(_)))
        .filter_map(|step| step.names().next())
        .filter(|id| id.kind() == Kind::Cable)
        .collect();
    let songs = [Some(&edit.song), edit.tried.as_ref()];
    let songs = songs.into_iter().flatten();
    let places: Vec<_> = songs
        .flat_map(|song| own.iter().filter_map(|id| Some(ends(song.get(*id)?))))
        .collect();
    let is_beside = |cable: &[Option<Value>; 4]| {
        places.iter().any(|place| {
            let to = place[2].as_ref().and_then(Value::id);
            let is_track = to.is_some_and(|to| to.kind() == Kind::Track);
            cable[0] == place[0] || !is_track && cable[2..] == place[2..]
        })
    };
    let all = records.of(Kind::Cable).map(|(id, cable)| (id, ends(cable)));
    all.filter(|(id, cable)| {
        let nodes = [&cable[0], &cable[2]].into_iter().flatten();
        let is_round = { nodes }.any(|end| end.id().is_some_and(is_gone));
        own.contains(id) || is_round || is_beside(cable)
    })
    .collect()
}

fn row(song: &mut Song, name: &str) -> (Id, Step) {
    let id = song.new_id(Kind::Row);
    let fields = [
        ("name", name.into()),
        ("order", (id.number() as f64).into()),
    ];
    (id, Step::make(id, fields))
}

/// What came up in the sessions, so that a test can ask for it.
#[derive(Debug, Default)]
struct Counts {
    applied: usize,
    left_out: usize,
    already_gone: usize,
    not_as_one: usize,
    rewired: usize,
    still_as_it_was: usize,
}

/// An agent puts edits in a try while others work on the song. Nothing of the try is in the song until all of it is made, and
/// then it's what one edit of the same steps gives.
fn session(seed: u64, counts: &mut Counts) {
    let mut dice = Dice::new(seed.wrapping_mul(0xd134_2543_de82_ef95));
    let mut song = Song::new(common::all_nodes());
    for _ in 0..25 {
        let steps = allowed(&mut song, &mut dice);
        song.edit(steps, by("person")).unwrap();
    }
    let mut edits: Vec<Kept> = vec![];
    let mut gone: BTreeSet<Id> = BTreeSet::new();
    for turn in 0..12 {
        let said = format!("seed {seed}, turn {turn}");
        if dice.one_in(3) {
            let steps = allowed(&mut song, &mut dice);
            let before: Vec<Id> = song.records().iter().map(|(id, _)| id).collect();
            song.edit(steps, by("person")).unwrap();
            let lost = before.into_iter();
            gone.extend(lost.filter(|id| song.records().get(*id).is_none()));
        }
        let was = song.records().clone();
        let newest = song.next_number();
        let (fit, new) = song.on_top(&kept(&edits), |song| allowed(song, &mut dice));
        assert!(was == *song.records(), "{said}");
        if let Some(new) = new {
            let all = [fit.steps, new.clone()].concat();
            let (together, _) = song.on_top(&[all[..].into()], |_| ());
            match together.left_out.is_empty() {
                true => {
                    let new = Kept::new(&mut song, &edits, new);
                    edits.push(new);
                }
                false => counts.not_as_one += 1,
            }
        }
        let (fit, then) = song.on_top(&kept(&edits), |song| song.records().clone());
        assert!(was == *song.records(), "{said}");
        assert!(song.records().lookups_are_right(), "{said}");
        assert_eq!(song.next_number(), newest, "{said}: a try takes no number");
        let Some(then) = then else {
            assert!(fit.not_together.is_some(), "{said}");
            continue;
        };
        then.check().unwrap_or_else(|no| panic!("{said}: {no}"));
        let back = gone.iter().find(|id| then.get(**id).is_some());
        assert_eq!(back, None, "{said}: it came back");
        counts.left_out += fit.left_out.len();
        let rewired = fit.left_out.iter().filter(|out| !out.rewired.is_empty());
        counts.rewired += rewired.count();
        // If the try both takes away and joins, the cables round whatever is in it are just what they were when it was added.
        let is_rewiring = edits.iter().any(|edit| joins(&edit.steps))
            && edits.iter().any(|edit| takes(&edit.steps));
        for (n, edit) in edits.iter().enumerate() {
            if !is_rewiring || fit.left_out.iter().any(|out| out.edit == n) {
                continue;
            }
            let cables = round(&edit.song, edit);
            assert_eq!(cables, round(&was, edit), "{said}, edit {n}");
            counts.still_as_it_was += usize::from(!cables.is_empty());
        }
        let given: usize = edits.iter().map(|edit| edit.steps.len()).sum();
        if fit.left_out.is_empty() {
            counts.already_gone += given - fit.steps.len();
            // The same as making the steps, by hand and with the song's own edit.
            let steps = edits.iter().flat_map(|edit| edit.steps.clone());
            let made: BTreeSet<Id> = { edits.iter().flat_map(|edit| &edit.steps) }
                .filter_map(|step| match step {
                    Step::Make { id, .. } => Some(*id),
                    _ => None,
                })
                .collect();
            let steps = steps.filter(|step| {
                !matches!(step, Step::Remove(id) if was.get(*id).is_none() && !made.contains(id))
            });
            let mut copy = song.clone();
            copy.edit(steps.collect(), by("agent")).unwrap();
            assert!(then == *copy.records(), "{said}");
        }
    }
    let (fit, _) = song.on_top(&kept(&edits), |_| ());
    if fit.left_out.is_empty() && fit.not_together.is_none() && !fit.is_nothing {
        let before = song.records().clone();
        let number = song.edit(fit.steps, by("agent")).unwrap().unwrap();
        song.undo(number, by("agent")).unwrap();
        assert!(before == *song.records(), "seed {seed}: one undo");
        counts.applied += 1;
    }
}

fn sessions(count: u64) {
    let mut counts = Counts::default();
    for seed in 1..=count {
        session(seed, &mut counts);
    }
    println!("{counts:?}");
    let Counts {
        applied,
        left_out,
        already_gone,
        rewired,
        still_as_it_was,
        ..
    } = counts;
    assert!(applied > 0 && left_out > 0, "{counts:?}");
    let rare = [already_gone, rewired, still_as_it_was];
    assert!(count < 500 || !rare.contains(&0), "{counts:?}");
}

#[test]
fn a_try_is_never_in_the_song_and_goes_in_as_one_edit() {
    sessions(30);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_try_is_never_in_the_song_and_goes_in_as_one_edit_in_full() {
    sessions(500);
}

#[test]
fn an_edit_that_no_longer_fits_is_left_out_whole_with_what_hangs_on_it() {
    let mut song = Song::new(common::nodes());
    let [(one, make_one), (_, make_two), (_, make_three)] =
        ["One", "Two", "Three"].map(|name| row(&mut song, name));
    song.edit(vec![make_one], by("person")).unwrap();
    let new = song.new_id(Kind::Track);
    let track = |name: &str| {
        let fields = [
            ("name", name.into()),
            ("colour", 1i64.into()),
            ("order", 1.0.into()),
        ];
        Step::make(new, fields)
    };
    let edits = vec![
        // Its first step would still fit.
        vec![track("New"), Step::set(one, "name", "Uno")],
        vec![make_two],
        vec![Step::set(new, "name", "Newer")],
        vec![make_three],
    ];
    assert!(song.on_top(&slices(&edits), |_| ()).0.left_out.is_empty());

    song.edit(vec![Step::Remove(one)], by("person")).unwrap();
    let names = |song: &mut Song| -> Vec<String> {
        let rows = song.records().of(Kind::Row).map(|(id, _)| id);
        let all = rows.chain(song.records().of(Kind::Track).map(|(id, _)| id));
        all.filter_map(|id| song.records().name(id).map(String::from))
            .collect()
    };
    let without = names(&mut song);
    let (fit, there) = song.on_top(&slices(&edits), names);
    let left: Vec<_> = { fit.left_out.iter() }
        .map(|out| (out.edit, out.hangs_on))
        .collect();
    assert_eq!(left, [(0, None), (2, Some(0))]);
    let there = there.unwrap();
    assert_eq!(there.len(), without.len() + 2, "{there:?}");
    assert!(!there.contains(&"New".to_string()), "{there:?}");
}

#[test]
fn taking_away_what_is_gone_already_is_done() {
    let mut song = Song::new(common::nodes());
    let (one, make_one) = row(&mut song, "One");
    let (two, make_two) = row(&mut song, "Two");
    song.edit(vec![make_one], by("person")).unwrap();
    let edits = vec![vec![Step::Remove(one), make_two]];
    song.edit(vec![Step::Remove(one)], by("person")).unwrap();
    let (fit, there) = song.on_top(&slices(&edits), |song| song.records().get(two).is_some());
    assert!(fit.left_out.is_empty() && there == Some(true));
    assert_eq!(fit.steps.len(), 1);
}

#[test]
fn the_song_is_put_back_even_if_the_work_on_top_goes_wrong() {
    let mut song = Song::new(common::nodes());
    let (_, make) = row(&mut song, "One");
    let before = song.records().clone();
    let work = std::panic::AssertUnwindSafe(|| {
        song.on_top(&[[make][..].into()], |_| panic!("on purpose"))
    });
    assert!(std::panic::catch_unwind(work).is_err());
    assert!(before == *song.records());
}

/// An edit takes a send away once it goes nowhere. In one change with the next edit, it never does.
#[test]
fn edits_are_worked_out_as_one_change() {
    let mut song = Song::new(common::nodes_with_a_final_mix());
    let (from, make_from) = song.new_track("From", 1, 1.0);
    let (to, make_to) = song.new_track("To", 1, 2.0);
    let send = song.new_id(Kind::Node);
    let fields = [
        ("in", from.into()),
        ("is", "sender".into()),
        ("name", "Send".into()),
        ("on", true.into()),
    ];
    let make_send = Step::make(send, fields);
    let mut cable = |from: Id, to: Id, into: Option<&'static str>| {
        let id = song.new_id(Kind::Cable);
        let into = into.map(|into| ("into", into.into()));
        let ends = [("from", from.into()), ("to", to.into())];
        (id, Step::make(id, ends.into_iter().chain(into)))
    };
    let (first, goes) = cable(send, to, None);
    let (_, again) = cable(send, to, None);
    let all = [make_from, make_to, vec![make_send, goes]].concat();
    song.edit(all, by("person")).unwrap();
    let there = |song: &mut Song| song.records().get(send).is_some();
    let edits = [vec![Step::Remove(first)], vec![again]];
    assert_eq!(song.on_top(&slices(&edits[..1]), there).1, Some(false));
    let (fit, there) = song.on_top(&slices(&edits), there);
    assert!(fit.left_out.is_empty(), "{:?}", fit.left_out);
    assert_eq!(there, Some(true));
}

/// Three nodes in a row on a track, with a filter after the first: `first > filter > second > third`.
struct Wired {
    song: Song,
    track: Id,
    first: Id,
    filter: Id,
    second: Id,
    third: Id,
}

impl Wired {
    fn new() -> Wired {
        let mut song = Song::new(common::nodes());
        let (track, make) = song.new_track("Bass", 1, 1.0);
        song.edit(make, by("person")).unwrap();
        let [first, filter, second, third] = [(); 4].map(|()| song.new_id(Kind::Node));
        let mut wired = Wired {
            song,
            track,
            first,
            filter,
            second,
            third,
        };
        let all = [first, filter, second, third];
        let mut steps: Vec<Step> = all.map(|id| wired.node(id)).into();
        for ends in all.windows(2) {
            steps.push(wired.cable(ends[0], ends[1]));
        }
        wired.person(steps);
        wired
    }

    fn person(&mut self, steps: Vec<Step>) {
        self.song.edit(steps, by("person")).unwrap();
    }

    fn node(&self, id: Id) -> Step {
        let fields = [
            ("in", self.track.into()),
            ("is", "wobbler".into()),
            ("name", id.to_string().into()),
            ("on", true.into()),
        ];
        Step::make(id, fields)
    }

    fn cable(&mut self, from: Id, to: Id) -> Step {
        let ends = [
            ("from", from.into()),
            ("to", to.into()),
            ("into", "sound".into()),
        ];
        Step::make(self.song.new_id(Kind::Cable), ends)
    }

    fn joining(&self, from: Id, to: Id) -> Id {
        let records = self.song.records();
        let is = |id: Id, end, node: Id| records.value(id, end) == Some(node.into());
        let mut cables = records.naming_of(from, Kind::Cable);
        let found = cables.find(|id| is(*id, "from", from) && is(*id, "to", to));
        found.expect("they're joined")
    }

    /// A new node in the place of the cable between these two.
    fn between(&mut self, from: Id, to: Id) -> (Id, Vec<Step>) {
        let id = self.song.new_id(Kind::Node);
        let old = Step::Remove(self.joining(from, to));
        let steps = [old, self.node(id), self.cable(from, id), self.cable(id, to)];
        (id, steps.into())
    }

    /// The filter goes, and its ends are joined.
    fn without_the_filter(&mut self) -> Vec<Step> {
        let joined = self.cable(self.first, self.second);
        vec![joined, Step::Remove(self.filter)]
    }
}

/// Whether the edit a try has of `tried` still fits after what the person does then. If not, it has to say so by the cables.
#[track_caller]
fn still_fits(
    tried: impl FnOnce(&mut Wired) -> Vec<Step>,
    person: impl FnOnce(&mut Wired),
) -> bool {
    let mut wired = Wired::new();
    let steps = tried(&mut wired);
    let edits = Kept::all(&mut wired.song, [steps]);
    let fit = |wired: &mut Wired| wired.song.on_top(&kept(&edits), |_| ()).0;
    assert!(
        fit(&mut wired).left_out.is_empty(),
        "nobody has crossed it yet"
    );
    let first = wired.song.next_number();
    person(&mut wired);
    let now = fit(&mut wired);
    assert!(now.not_together.is_none());
    let [out] = &now.left_out[..] else {
        return true;
    };
    assert!(now.steps.is_empty() && !out.rewired.is_empty(), "{out:?}");
    // Once that's undone, it fits again.
    for number in (first..wired.song.next_number()).rev() {
        wired.song.undo(number, by("person")).unwrap();
    }
    assert!(fit(&mut wired).left_out.is_empty());
    false
}

#[test]
fn an_edit_that_rewires_does_not_fit_once_somebody_rewired_the_same_place() {
    let another = |wired: &mut Wired, from: Id, to: Id| {
        let (_, steps) = wired.between(from, to);
        wired.person(steps);
    };
    // Another effect in the place of the one it removes.
    let fits = still_fits(Wired::without_the_filter, |wired| {
        let gone = wired.without_the_filter();
        wired.person(gone);
        another(wired, wired.first, wired.second);
    });
    assert!(!fits);
    // Another one right before it, or right after it.
    let fits = still_fits(Wired::without_the_filter, |wired| {
        another(wired, wired.first, wired.filter);
    });
    assert!(!fits);
    let fits = still_fits(Wired::without_the_filter, |wired| {
        another(wired, wired.filter, wired.second);
    });
    assert!(!fits);
    // Both put one in the same place.
    let fits = still_fits(
        |wired| wired.between(wired.second, wired.third).1,
        |wired| another(wired, wired.second, wired.third),
    );
    assert!(!fits);
    // It only gives a cable another end.
    let fits = still_fits(
        |wired| {
            let cable = wired.joining(wired.first, wired.filter);
            vec![Step::set(cable, "to", wired.second)]
        },
        |wired| another(wired, wired.first, wired.filter),
    );
    assert!(!fits);
}

/// Taking away in one edit and joining in another is as loud as both in one.
#[test]
fn an_edit_that_takes_away_does_not_fit_if_another_in_the_try_joins() {
    for is_joined_first in [true, false] {
        let mut wired = Wired::new();
        let (first, second) = (wired.first, wired.second);
        let mut steps = wired.without_the_filter();
        if !is_joined_first {
            steps.reverse();
        }
        let steps = steps.into_iter().map(|step| vec![step]);
        let edits = Kept::all(&mut wired.song, steps);
        let left = |wired: &mut Wired, edits: &[OneEdit]| -> Vec<(usize, bool)> {
            let out = wired.song.on_top(edits, |_| ()).0.left_out;
            { out.iter() }
                .map(|out| (out.edit, out.rewired.is_empty()))
                .collect()
        };
        assert_eq!(left(&mut wired, &kept(&edits)), []);
        let gone = wired.without_the_filter();
        wired.person(gone);
        let (_, another) = wired.between(first, second);
        wired.person(another);
        assert_eq!(left(&mut wired, &kept(&edits)), [(0, false), (1, false)]);
        // Taking away is done already, and by itself the other one only adds.
        for one in 0..2 {
            assert_eq!(left(&mut wired, &kept(&edits[one..=one])), []);
        }
    }
}

/// Otherwise the track would be heard through the other group and past it.
#[test]
fn an_edit_that_takes_a_track_out_of_the_way_does_not_fit_once_that_is_rewired() {
    let mut song = Song::new(common::nodes());
    let tracks = [("Bass", 1.0), ("Group", 2.0), ("Other", 3.0)];
    let [bass, group, other] = tracks.map(|(name, order)| {
        let (id, steps) = song.new_track(name, 1, order);
        song.edit(steps, by("person")).unwrap();
        id
    });
    let cable = song.records().naming_of(bass, Kind::Cable).next().unwrap();
    let to = |track: Id| vec![Step::set(cable, "to", track)];
    song.edit(to(group), by("person")).unwrap();
    let ends = [
        ("from", bass.into()),
        ("tap", "after".into()),
        ("to", Id::MAIN.into()),
    ];
    let joined = Step::make(song.new_id(Kind::Cable), ends);
    let edits = Kept::all(&mut song, [vec![Step::Remove(group), joined]]);
    assert!(song.on_top(&kept(&edits), |_| ()).0.left_out.is_empty());
    // Everybody's new tracks go to the final mix, so those aren't in the way.
    let (_, steps) = song.new_track("New", 1, 4.0);
    song.edit(steps, by("person")).unwrap();
    assert!(song.on_top(&kept(&edits), |_| ()).0.left_out.is_empty());
    song.edit(to(other), by("person")).unwrap();
    let (fit, _) = song.on_top(&kept(&edits), |_| ());
    assert_eq!(fit.left_out[0].rewired, [cable]);
}

#[test]
fn an_edit_that_rewires_fits_as_long_as_its_cables_are_as_they_were() {
    let fits = still_fits(Wired::without_the_filter, |wired| {
        let (_, elsewhere) = wired.between(wired.second, wired.third);
        wired.person(elsewhere);
        let set = |field, to: Value| Step::set(wired.filter, field, to);
        wired.person(vec![
            set("set.speed", 500.0.into()),
            set("name", "Darker".into()),
        ]);
        // It moves a setting of what the new cable goes into, and isn't sound.
        let knob = wired.song.new_id(Kind::Node);
        let fields = [
            ("in", wired.track.into()),
            ("is", "knob".into()),
            ("name", "Knob".into()),
            ("on", true.into()),
        ];
        let ends = [
            ("from", knob.into()),
            ("to", wired.second.into()),
            ("into", "speed".into()),
            ("amount", 3.0.into()),
        ];
        let moves = Step::make(wired.song.new_id(Kind::Cable), ends);
        wired.person(vec![Step::make(knob, fields), moves]);
    });
    assert!(fits);
    // Both only add a sound to the same place.
    let sound = |wired: &mut Wired| {
        let id = wired.song.new_id(Kind::Node);
        vec![wired.node(id), wired.cable(id, wired.second)]
    };
    assert!(still_fits(sound, |wired| {
        let steps = sound(wired);
        wired.person(steps);
    }));
    // One that only removes is done if that's gone.
    let gone = |wired: &mut Wired| vec![Step::Remove(wired.filter)];
    assert!(still_fits(gone, |wired| {
        let steps = gone(wired);
        wired.person(steps);
    }));
}

/// The second edit is about what the first one made. Nobody else can touch that, so it only falls with the first.
#[test]
fn what_hangs_on_an_edit_that_somebody_crossed_is_left_out_too() {
    let mut wired = Wired::new();
    let (new, first) = wired.between(wired.first, wired.filter);
    let second = vec![Step::set(new, "name", "Newer")];
    let (_, other) = row(&mut wired.song, "One");
    let edits = Kept::all(&mut wired.song, [first, second, vec![other]]);
    assert_eq!(edits[1].replaced, Replaced::default());
    let fit = |wired: &mut Wired| wired.song.on_top(&kept(&edits), |_| ()).0;
    assert!(fit(&mut wired).left_out.is_empty());
    let (_, another) = wired.between(wired.first, wired.filter);
    wired.person(another);
    let now = fit(&mut wired);
    let left: Vec<_> = { now.left_out.iter() }
        .map(|out| (out.edit, out.hangs_on, out.rewired.is_empty()))
        .collect();
    assert_eq!(left, [(0, None, false), (1, Some(0), true)]);
    assert_eq!(now.steps.len(), 1);
}

/// A track with a clip in bars 1 to 8 and one in the grid, a section at bar 9, and automation with two points. The edit puts
/// two bars in at bar 5, which cuts the clip.
struct Bars {
    desk: common::desk::Desk,
    track: Id,
    clip: Id,
    grid: Id,
    section: Id,
    points: Vec<Id>,
    edit: Vec<Step>,
    made: u64,
    cut: Vec<(Id, Id)>,
}

fn bar(bar: i64) -> time::Ticks {
    time::Ticks((bar - 1) * 4 * time::TICKS_PER_QUARTER)
}

impl Bars {
    fn new() -> Bars {
        let mut desk = common::desk::Desk::new(common::all_nodes());
        let track = desk.track("Bass");
        let node = desk.adds(Place::In(track), "wobbler", "Wobble");
        let mut make = |kind, fields: Vec<(&'static str, Value)>| {
            let id = desk.song.new_id(kind);
            desk.song
                .edit(vec![Step::make(id, fields)], by("person"))
                .unwrap();
            id
        };
        let row = [("name", "One".into()), ("order", 1.0.into())];
        let row = make(Kind::Row, row.into());
        let clip = |place: [(&'static str, Value); 2]| {
            let is = [("in", track.into()), ("name", "Clip".into())];
            let loops = [("loop", bar(2).into()), ("from", bar(1).into())];
            is.into_iter().chain(loops).chain(place).collect::<Vec<_>>()
        };
        let on_it = make(
            Kind::Clip,
            clip([("at", bar(1).into()), ("for", bar(9).into())]),
        );
        let mut grid = clip([("row", row.into()), ("row", row.into())]);
        grid.pop();
        let grid = make(Kind::Clip, grid);
        let section = [("name", "Drop".into()), ("at", bar(9).into())];
        let section = make(Kind::Section, section.into());
        let curve = [("node", node.into()), ("setting", "speed".into())];
        let curve = make(Kind::Curve, curve.into());
        let point = |at, value: f64| {
            let is = [("in", curve.into()), ("at", bar(at).into())];
            let is = is
                .into_iter()
                .chain([("value", value.into()), ("then", "hold".into())]);
            is.collect::<Vec<(&'static str, Value)>>()
        };
        let points = [(1, 30.0), (7, 60.0)].map(|(at, value)| make(Kind::Point, point(at, value)));
        let mut draft = desk.song.draft();
        draft.insert_bars(bar(5), bar(3), &[]).unwrap();
        let (edit, outcome) = draft.done();
        assert_eq!(outcome.cut.len(), 1);
        let made = desk.song.since(0).next_back().unwrap().number;
        Bars {
            desk,
            track,
            clip: on_it,
            grid,
            section,
            points: points.into(),
            edit,
            made,
            cut: outcome.cut,
        }
    }

    /// The number of the change that's in the way, if there's one.
    fn in_the_way(&mut self, moves_bars: bool) -> Option<u64> {
        let edit = OneEdit {
            steps: &self.edit,
            replaced: None,
            made_for: Some(MadeFor {
                change: self.made,
                moves_bars,
                cut: &self.cut,
            }),
        };
        let (fit, _) = self.desk.song.on_top(&[edit], |_| ());
        assert!(fit.not_together.is_none());
        let [out] = &fit.left_out[..] else {
            return None;
        };
        assert!(fit.steps.is_empty(), "it's left out whole");
        out.changed
    }

    fn note(&mut self, clip: Id) -> Step {
        let id = self.desk.song.new_id(Kind::Note);
        let fields = [
            ("in", clip.into()),
            ("at", bar(1).into()),
            ("pitch", 40i64.into()),
            ("len", time::Ticks(240).into()),
            ("vel", 90i64.into()),
        ];
        Step::make(id, fields)
    }

    fn section(&mut self, at: i64) -> Step {
        let id = self.desk.song.new_id(Kind::Section);
        Step::make(id, [("name", "New".into()), ("at", bar(at).into())])
    }
}

#[test]
fn an_edit_with_bars_only_fits_while_the_timeline_is_as_it_was() {
    type Did = fn(&mut Bars) -> Step;
    let crossed: [(&str, Did); 9] = [
        ("a section after it", |all| all.section(12)),
        ("a section before it", |all| all.section(2)),
        ("a section moved", |all| {
            Step::set(all.section, "at", bar(11))
        }),
        ("a section gone", |all| Step::Remove(all.section)),
        ("a clip shorter", |all| Step::set(all.clip, "for", bar(8))),
        ("a clip gone", |all| Step::Remove(all.clip)),
        ("a point's value", |all| {
            Step::set(all.points[1], "value", 40.0)
        }),
        ("a point gone", |all| Step::Remove(all.points[1])),
        ("a note in the clip it cuts", |all| all.note(all.clip)),
    ];
    for (what, did) in crossed {
        let mut all = Bars::new();
        assert_eq!(all.in_the_way(true), None);
        let step = did(&mut all);
        let number = all.desk.song.edit(vec![step], by("person")).unwrap();
        assert_eq!(all.in_the_way(true), number, "{what}");
        // Undone again counts too.
        let undo = all.desk.song.undo(number.unwrap(), by("person")).unwrap();
        assert_eq!(all.in_the_way(true), Some(undo), "{what}, undone");
    }
    let beside: [(&str, Did); 5] = [
        ("a section's name", |all| {
            Step::set(all.section, "name", "Drip")
        }),
        ("the track's name", |all| {
            Step::set(all.track, "name", "Low")
        }),
        ("the song's name", |_| Step::set(Id::SONG, "name", "Night")),
        ("a note in the grid", |all| all.note(all.grid)),
        ("a clip of the grid gone", |all| Step::Remove(all.grid)),
    ];
    for (what, did) in beside {
        let mut all = Bars::new();
        let step = did(&mut all);
        all.desk.song.edit(vec![step], by("person")).unwrap();
        assert_eq!(all.in_the_way(true), None, "{what}");
    }
}

/// The second part of a clip that's cut is a copy, whatever cuts it.
#[test]
fn an_edit_that_cuts_a_clip_only_fits_while_that_clip_is_as_it_was() {
    let mut all = Bars::new();
    let step = all.section(12);
    all.desk.song.edit(vec![step], by("person")).unwrap();
    let step = all.note(all.grid);
    all.desk.song.edit(vec![step], by("person")).unwrap();
    assert_eq!(all.in_the_way(false), None);
    let note = all.note(all.clip);
    let id = note.names().next().unwrap();
    let number = all.desk.song.edit(vec![note], by("person")).unwrap();
    assert_eq!(all.in_the_way(false), number);
    // A note that was there and is gone would come back.
    all.made = number.unwrap();
    assert_eq!(all.in_the_way(false), None);
    let gone = vec![Step::Remove(id)];
    let number = all.desk.song.edit(gone, by("person")).unwrap();
    assert_eq!(all.in_the_way(false), number);
}
