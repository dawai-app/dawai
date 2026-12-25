
#[test]
fn zz_a_cut_for_a_later_bar_and_a_cancel() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
    let whole = t.stage.sound().value(clip, "for");
    let (part, (steps, outcome)) = t.stage.make_steps(|song| {
        let mut draft = song.draft();
        let part = draft.split_clip(clip, Ticks(3 * BAR + 960)).unwrap();
        (part, draft.done())
    });
    let ask = agent(When::AtBar(9)).cutting(&outcome.cut);
    t.stage.edit(steps, ask).unwrap();
    let tempo = Id::new(Kind::Tempo, 1);
    let faster = |to: f64| Step::set(tempo, "bpm", to);
    let gone = vec![Step::Remove(clip), faster(130.0)];
    let gone = t.stage.edit(gone, agent(When::AtBar(5))).unwrap().unwrap();
    let persons = t.stage.edit(vec![faster(125.0)], person()).unwrap();
    t.stage.undo(persons.unwrap().number, person()).unwrap();
    t.stage.play_to(3 * SAMPLES + 1_000);
    println!("NOTE before {:?} part {}", t.stage.sound().value(clip, "for"), t.stage.sound().get(part).is_some());
    let back = t.stage.cancel(gone.number, by("person")).unwrap();
    println!("NOTE landed {:?}", back.landed.map(|l| l.edits));
    println!("NOTE whole {whole:?} after {:?} part {}", t.stage.sound().value(clip, "for"), t.stage.sound().get(part).is_some());
    println!("NOTE waits {:?}", t.stage.waiting().iter().map(|w| (w.number, w.lands.map(|l| l.sample / SAMPLES))).collect::<Vec<_>>());
}
