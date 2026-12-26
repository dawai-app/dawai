//! Starting a group of edits again: a note tool's panel, whose knobs each work from the notes as they were when it opened.
use song::*;

mod common;
use common::{by, make, set};

/// A track with a clip of three notes, by Anna.
fn with_notes() -> (Song, [Id; 3]) {
    let mut song = Song::new(common::nodes());
    let [bass, clip] = [Kind::Track, Kind::Clip].map(|kind| song.new_id(kind));
    let notes = [(); 3].map(|()| song.new_id(Kind::Note));
    let mut steps = vec![
        make(bass, "name=Bass colour=1 order=1.0"),
        make(
            clip,
            &format!("in={bass} name=Line loop=4q from=0q at=0q for=4q"),
        ),
    ];
    for (n, id) in notes.iter().enumerate() {
        let fields = format!(
            "in={clip} at={}q len=0.25q pitch=45 vel=100",
            n as f64 * 0.5
        );
        steps.push(make(*id, &fields));
    }
    song.edit(steps, by("anna")).unwrap();
    (song, notes)
}

fn remove(id: Id) -> Step {
    Step::Remove(id)
}

fn vel(song: &Song, id: Id) -> Option<i64> {
    song.records().get(id)?.get("vel")?.whole()
}

#[test]
fn what_the_group_removed_comes_back_with_its_old_id() {
    let (mut song, [a, b, c]) = with_notes();
    let before = song.records().clone();
    let first = song.edit_group("panel", vec![remove(a)], by("anna"));
    let first = first.unwrap().unwrap();
    let second = song.edit_again("panel", vec![remove(b)], vec![], by("anna"));
    let second = second.unwrap().unwrap();
    assert_eq!(
        [a, b, c].map(|id| song.records().get(id).is_some()),
        [true, false, true]
    );

    // One ordinary change in the same group, with only what's different from just before.
    let change = song.change(second).unwrap();
    assert!(change.undoes.is_empty());
    let group = change.group.as_ref().unwrap();
    assert_eq!((group.first, group.place), (first, 2));
    let did: Vec<_> = change
        .facts
        .iter()
        .map(|fact| (fact.id(), matches!(fact, Fact::Made(..))))
        .collect();
    assert_eq!(did, [(b, false), (a, true)]);

    // The steps themselves still can't use an old id.
    let refused = song.edit_again("panel", vec![make(b, "at=0q")], vec![], by("anna"));
    assert!(refused.is_err());

    let undo = song.undo(second, by("anna")).unwrap();
    assert!(*song.records() == before);
    assert_eq!(song.change(undo).unwrap().undoes, [second, first]);
}

#[test]
fn it_works_from_the_notes_as_they_were_every_time() {
    let (mut song, [a, ..]) = with_notes();
    let anna = by("anna");
    for turned in [10, 20, 30] {
        let mut draft = song.draft_again(&anna.who, "panel").unwrap();
        let was = draft
            .records()
            .get(a)
            .unwrap()
            .get("vel")
            .unwrap()
            .whole()
            .unwrap();
        assert_eq!(was, 100);
        draft.step(Step::set(a, "vel", was - turned)).unwrap();
        let (steps, _) = draft.done();
        assert_eq!(
            vel(&song, a),
            Some(100 - if turned == 10 { 0 } else { turned - 10 })
        );
        song.edit_again("panel", steps, vec![], anna.clone())
            .unwrap();
        assert_eq!(vel(&song, a), Some(100 - turned));
    }
    // Turned back to where it began, it's as it was, and turned to that once more, nothing is new.
    assert!(
        song.edit_again("panel", vec![], vec![], anna.clone())
            .unwrap()
            .is_some()
    );
    assert_eq!(vel(&song, a), Some(100));
    assert_eq!(
        song.edit_again("panel", vec![], vec![], anna).unwrap(),
        None
    );
}

#[test]
fn it_is_refused_with_who_changed_the_same_since() {
    let (mut song, [a, b, _]) = with_notes();
    let quieter = |id: Id, to: i64| vec![Step::set(id, "vel", to)];
    song.edit_group("panel", quieter(a, 80), by("anna"))
        .unwrap();
    let bobs = song.edit(quieter(a, 60), by("bob")).unwrap().unwrap();
    let before = song.records().clone();
    let anna = by("anna");
    let refusals = [
        song.draft_again(&anna.who, "panel").map(drop).unwrap_err(),
        song.edit_again("panel", quieter(b, 70), vec![], anna.clone())
            .map(drop)
            .unwrap_err(),
    ];
    for refusal in refusals {
        assert_eq!(refusal.why, Why::ChangedSince);
        let [cause] = &refusal.causes[..] else {
            panic!("{refusal}");
        };
        assert_eq!((cause.id, cause.field.as_deref()), (Some(a), Some("vel")));
        assert_eq!(
            (cause.change, cause.who.as_ref()),
            (Some(bobs), Some(&Who::new("bob")))
        );
    }
    assert!(*song.records() == before);
    // Bob's group of the same name is Bob's own.
    song.edit_again("panel", quieter(b, 70), vec![], by("bob"))
        .unwrap();
    assert_eq!((vel(&song, a), vel(&song, b)), (Some(60), Some(70)));
}

#[test]
fn steps_that_do_not_fit_leave_the_group_as_it_is() {
    let (mut song, [a, b, _]) = with_notes();
    song.edit_group("panel", vec![remove(a)], by("anna"))
        .unwrap();
    let before = song.records().clone();
    // It's where the note is that comes back.
    let onto = vec![set(&b.to_string(), "at", "0q")];
    let refusal = song
        .edit_again("panel", onto.clone(), vec![], by("anna"))
        .unwrap_err();
    assert_eq!(refusal.why, Why::InTheWay);
    assert_eq!(refusal.causes[0].id, Some(a));
    assert!(*song.records() == before);
    assert!(song.edit(onto, by("anna")).is_ok(), "it isn't there now");
}

#[test]
fn without_a_group_it_is_an_ordinary_first_edit() {
    let (mut song, [a, b, c]) = with_notes();
    let first = song.edit_again("panel", vec![remove(a)], vec![], by("anna"));
    let first = first.unwrap().unwrap();
    let group = |song: &Song, n| song.change(n).unwrap().group.clone().unwrap();
    assert_eq!(
        (group(&song, first).first, group(&song, first).place),
        (first, 1)
    );
    song.undo(first, by("anna")).unwrap();
    let next = song.edit_again("panel", vec![remove(b)], vec![], by("anna"));
    let next = next.unwrap().unwrap();
    assert_eq!(
        (group(&song, next).first, group(&song, next).place),
        (next, 1)
    );
    // Cancelling its only edit doesn't end it. There's just nothing to take back.
    song.cancel(next, by("anna")).unwrap();
    let last = song.edit_again("panel", vec![remove(c)], vec![], by("anna"));
    let last = last.unwrap().unwrap();
    assert_eq!(
        (group(&song, last).first, group(&song, last).place),
        (next, 2)
    );
    assert!(song.records().get(b).is_some() && song.records().get(c).is_none());
}

/// Whoever hasn't seen that value has to be told, so it mustn't look like the older change is still what counts.
#[test]
fn a_note_that_comes_back_with_another_value_was_changed_by_that() {
    let (mut song, [a, ..]) = with_notes();
    let louder = |to: i64| vec![Step::set(a, "vel", to)];
    let agents = song.edit(louder(90), by("agent")).unwrap();
    let last = |song: &Song, field| song.last_changed(a, field).map(|c| c.number);
    assert_eq!(last(&song, "vel"), agents);
    let steps = [vec![Step::set(a, "pitch", 50i64)], louder(50)].concat();
    song.edit_group("panel", vec![remove(a)], by("anna"))
        .unwrap();
    let again = song.edit_again("panel", steps, vec![], by("anna")).unwrap();
    assert_eq!((vel(&song, a), last(&song, "vel")), (Some(50), again));
    // As it was before the panel, so the agent's is what counts again.
    song.undo(again.unwrap(), by("anna")).unwrap();
    assert_eq!((vel(&song, a), last(&song, "vel")), (Some(90), agents));
}

/// Bob's new track, and Anna's clip on another one, which the agent moves to Bob's. Gives the clip, both tracks, Bob's change
/// and the agent's.
fn a_clip_moved_to_bobs_track() -> (Song, Id, [Id; 2], [u64; 2]) {
    let mut song = Song::new(common::nodes());
    let [bass, bobs, clip] = [Kind::Track, Kind::Track, Kind::Clip].map(|kind| song.new_id(kind));
    let on_bass = format!("in={bass} name=Line loop=4q from=0q at=0q for=4q");
    let annas = vec![
        make(bass, "name=Bass colour=1 order=1.0"),
        make(clip, &on_bass),
    ];
    song.edit(annas, by("anna")).unwrap();
    let track = vec![make(bobs, "name=Keys colour=2 order=2.0")];
    let made = song.edit(track, by("bob")).unwrap().unwrap();
    let to_bobs = vec![Step::set(clip, "in", bobs)];
    let moved = song.edit(to_bobs, by("agent")).unwrap().unwrap();
    (song, clip, [bass, bobs], [made, moved])
}

/// Removes the clip in a group and starts that again, so that it's back as it was. Gives the change that brought it back.
fn removed_and_back(song: &mut Song, clip: Id) -> u64 {
    song.edit_group("panel", vec![remove(clip)], by("anna"))
        .unwrap();
    let back = song
        .edit_again("panel", vec![], vec![], by("anna"))
        .unwrap();
    assert!(song.records().get(clip).is_some());
    back.unwrap()
}

/// The change and the field that the refusal to undo this names.
fn in_the_way(song: &mut Song, number: u64) -> (u64, Option<String>) {
    let refusal = song.undo(number, by("bob")).unwrap_err();
    assert_eq!(refusal.why, Why::AddedToSince);
    let [cause] = &refusal.causes[..] else {
        panic!("{refusal}");
    };
    (cause.change.unwrap(), cause.field.clone())
}

/// From a random session (#1058). The group brought the clip back on the bass track, so it isn't what's in the way.
#[test]
fn a_refused_undo_names_the_move_and_not_what_brought_the_clip_back_elsewhere() {
    let (mut song, clip, _, [made, moved]) = a_clip_moved_to_bobs_track();
    let away = song.undo(moved, by("agent")).unwrap();
    removed_and_back(&mut song, clip);
    song.undo(away, by("agent")).unwrap();
    assert_eq!(in_the_way(&mut song, made), (moved, Some("in".into())));
    // And doing as it says works.
    song.undo(moved, by("agent")).unwrap();
    song.undo(made, by("bob")).unwrap();
}

/// The other way round: it was brought back on Bob's track, and an undo of something later only put it there again.
#[test]
fn a_refused_undo_names_what_brought_the_clip_back_there() {
    let (mut song, clip, [bass, _], [made, _]) = a_clip_moved_to_bobs_track();
    let back = removed_and_back(&mut song, clip);
    let away = vec![Step::set(clip, "in", bass)];
    let away = song.edit(away, by("agent")).unwrap().unwrap();
    song.undo(away, by("agent")).unwrap();
    assert_eq!(in_the_way(&mut song, made), (back, None));
}

/// The same, but an undo brought it back, as it was. So the agent's move is still why it's there.
#[test]
fn a_refused_undo_names_the_move_when_an_undo_brought_the_clip_back() {
    let (mut song, clip, [bass, _], [made, moved]) = a_clip_moved_to_bobs_track();
    let gone = song.edit(vec![remove(clip)], by("anna")).unwrap().unwrap();
    song.undo(gone, by("anna")).unwrap();
    let away = vec![Step::set(clip, "in", bass)];
    let away = song.edit(away, by("agent")).unwrap().unwrap();
    song.undo(away, by("agent")).unwrap();
    assert_eq!(in_the_way(&mut song, made), (moved, Some("in".into())));
}

/// From #1139. The group brought the note back somewhere else, so undoing that isn't what helps: the agent's move is why it's
/// where Bob's note goes back to.
#[test]
fn a_refused_undo_names_the_move_and_not_what_brought_the_note_back_elsewhere() {
    let (mut song, [a, b, _]) = with_notes();
    let to = |id: Id, at: &'static str| vec![set(&id.to_string(), "at", at)];
    let away = song.edit(to(a, "3q"), by("bob")).unwrap().unwrap();
    let moved = song.edit(to(b, "0q"), by("agent")).unwrap().unwrap();
    let back = song.undo(moved, by("agent")).unwrap();
    let group = removed_and_back(&mut song, b);
    song.undo(back, by("agent")).unwrap();

    let refusal = song.undo(away, by("bob")).unwrap_err();
    assert_eq!(refusal.why, Why::InTheWay);
    assert_eq!(refusal.fix, format!("Undo change {moved} first"));
    let causes: Vec<_> = refusal.causes.iter().map(|c| (c.id, c.change)).collect();
    assert_eq!(causes, [(Some(b), Some(moved))]);
    assert_eq!(refusal.causes[0].field.as_deref(), Some("at"));
    // The group's change can't be undone, and doing as it says works.
    song.cancel(group, by("anna")).unwrap_err();
    song.undo(moved, by("agent")).unwrap();
    song.undo(away, by("bob")).unwrap();
}

/// The other way round: the group brought it back right there, and an undo of something later only put it there again.
#[test]
fn a_refused_undo_names_what_brought_the_note_back_there() {
    let (mut song, [a, b, _]) = with_notes();
    let to = |id: Id, at: &'static str| vec![set(&id.to_string(), "at", at)];
    let away = song.edit(to(a, "3q"), by("bob")).unwrap().unwrap();
    song.edit_group("panel", vec![remove(b)], by("anna"))
        .unwrap();
    let group = song.edit_again("panel", to(b, "0q"), vec![], by("anna"));
    let group = group.unwrap().unwrap();
    let later = song.edit(to(b, "2q"), by("agent")).unwrap().unwrap();
    song.undo(later, by("agent")).unwrap();

    let refusal = song.undo(away, by("bob")).unwrap_err();
    assert_eq!(refusal.fix, format!("Undo change {group} first"));
    let causes: Vec<_> = refusal.causes.iter().map(|c| (c.id, c.change)).collect();
    assert_eq!(causes, [(Some(b), Some(group))]);
}
