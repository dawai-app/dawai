
#[test]
fn zz_a_note_that_was_added_is_told_when_its_heard_early() {
    let mut t = tried();
    t.stage.play_to(2 * SAMPLES + 1_000);
    let clip = t.stage.sound().get(t.notes[0]).unwrap().owner().unwrap();
    let id = t.stage.make_steps(|song| song.new_id(Kind::Note));
    let mut fields: Vec<(String, Value)> = vec![];
    fields.extend(t.stage.sound().get(t.notes[0]).unwrap().fields().map(|(f, v)| (f.to_string(), if f.to_string() == "pitch" { 72i64.into() } else { v.clone() })));
    let added = t.stage.edit(vec![Step::make(id, fields)], agent(When::FourBars)).unwrap().unwrap().number;
    let gone = t.stage.edit(vec![Step::Remove(clip)], agent(When::Bar)).unwrap().unwrap();
    t.stage.play_to(3 * SAMPLES + 1_000);
    println!("NOTE added #{added} waits {:?}", t.stage.waiting());
    t.stage.take_news();
    let back = t.stage.undo(gone.number, person()).unwrap();
    println!("NOTE back {:?}", back.landed);
    println!("NOTE heard now: {}", t.stage.sound().get(id).is_some());
    println!("NOTE told {:?}", t.stage.take_news());
    println!("NOTE waits {:?}", t.stage.waiting());
}
