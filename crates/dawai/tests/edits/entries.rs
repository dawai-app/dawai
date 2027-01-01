//! One entry of a sampler's `samples` or a Notes box's `rows`, set by its id.
use super::*;

/// A box with two rows and a sampler with two entries, each playing a slice of "Break".
fn kit() -> Desk {
    let mut desk = Desk::new();
    let sample = desk.song.make_steps(|song| song.new_id(Kind::Sample));
    let slices = [(); 3].map(|()| desk.song.make_steps(|song| song.new_id(Kind::Entry)));
    let mut steps = vec![Step::make(
        sample,
        [
            ("name", Value::from("Break")),
            ("file", "break.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", 48_000i64.into()),
            ("channels", 1i64.into()),
        ],
    )];
    for (n, slice) in slices.into_iter().enumerate() {
        let fields = [
            ("in", Value::from(sample)),
            ("list", "slices".into()),
            ("set.at", (n as i64 * 16_000).into()),
        ];
        steps.push(Step::make(slice, fields));
    }
    let robin = Ask::person(By::new(&Who::new("Robin"), 0, 1));
    desk.song.edit(steps, robin).unwrap();
    // A slice's number means nothing to an agent that hasn't seen the slices.
    desk.call("Juniper", look, json!({})).unwrap();
    let rows = json!([{"name": "low", "note": "C2"}, {"name": "high", "note": "D2"}]);
    let samples = json!([line("break/1", "C2"), line("break/3", "D2")]);
    desk.does(json!([
        {"add": "track", "name": "Kit"},
        {"add": "node", "is": "notes", "name": "Hits", "to": "kit", "set": {"until": "The end", "rows": rows},
         "inside": [{"is": "sampler", "set": {"samples": samples}}]}
    ]));
    desk
}

fn line(slice: &str, note: &str) -> Json {
    json!({"sample": slice, "lowest": note, "highest": note, "follow": "off"})
}

/// The entries of a node's list, in order.
fn entries(desk: &Desk, node: &str, list: &str) -> Vec<Id> {
    let records = desk.records();
    let all = records.naming_of(desk.id(Kind::Node, node), Kind::Entry);
    let is = |id: &Id, field| records.value(*id, field);
    let mut all: Vec<Id> = all
        .filter(|id| is(id, "list").as_ref().and_then(Value::text) == Some(list))
        .collect();
    all.sort_by(|a, b| {
        let order = |id| is(id, "order").and_then(|order| order.number());
        order(a).partial_cmp(&order(b)).unwrap()
    });
    all
}

/// Robin's edit, sent again if it's first told what it hadn't seen.
fn robin(desk: &mut Desk, steps: Json) {
    let fields = json!({"steps": steps});
    if desk.call("Robin", edit, fields.clone()).is_err() {
        desk.call("Robin", edit, fields).unwrap();
    }
}

#[test]
fn only_what_is_named_of_one_entry_changes_and_an_undo_takes_it_back() {
    let mut desk = kit();
    let samples = entries(&desk, "Sampler", "samples");
    let rows = entries(&desk, "Hits", "rows");
    let (first, second) = (samples[0], rows[1]);
    let before = desk.records().clone();
    let says = desk.does(json!([{"set": {
        format!("{first}.sample"): "break/2",
        format!("kit/{first}.pan"): "-20",
        format!("{second}.note"): "E2",
    }}]));
    for part in ["(Kit/Sampler.samples 1) is ", "(Hits.rows 2) is E2"] {
        let named = part.replace("Hits", "Kit/Hits");
        assert!(says.contains(&named), "{named}: {says}");
    }
    let after = desk.records();
    assert_eq!(after.iter().count(), before.iter().count());
    for (id, record) in before.iter() {
        let is_named = id == first || id == second;
        assert_eq!(after.get(id) == Some(record), !is_named, "{id}");
    }
    for field in ["set.lowest", "set.highest", "set.follow", "order"] {
        assert_eq!(after.value(first, field), before.value(first, field));
    }
    assert_ne!(
        after.value(first, "set.sample"),
        before.value(first, "set.sample")
    );
    assert_ne!(
        after.value(first, "set.pan"),
        before.value(first, "set.pan")
    );
    desk.undoes(None);
    assert!(before == *desk.records());
}

#[test]
fn an_entry_is_never_mistaken_for_another() {
    let mut desk = kit();
    let old = entries(&desk, "Sampler", "samples");
    let (first, second) = (old[0], old[1]);
    let no = desk.refuses(json!([{"set": {format!("{first}.cutoff"): "1"}}]));
    assert!(no.contains("has no \"cutoff\". An entry has "), "{no}");
    let no = desk.refuses(json!([{"set": {format!("{first}.sample"): "thud"}}]));
    assert!(no.contains("There's no sample called \"thud\""), "{no}");

    // The whole list and one of its entries, either way round.
    let one = json!({"set": {format!("{first}.pan"): "-20"}});
    let whole = json!({"set": {"kit/sampler.samples": [line("break/2", "C2")]}});
    for steps in [json!([one, whole]), json!([whole, one])] {
        let no = desk.refuses(steps);
        let says = "sets the whole of Kit/Sampler.samples and also one of its entries";
        assert!(no.contains(says), "{no}");
    }

    // What someone else changed is refused until it's been seen, and the other entry isn't.
    robin(&mut desk, json!([{"set": {format!("{second}.pan"): "30"}}]));
    desk.does(json!([{"set": {format!("{first}.pan"): "-10"}}]));
    let steps = json!([{"set": {format!("{second}.pan"): "-30"}}]);
    let no = desk.refuses(steps.clone());
    assert!(no.contains("Someone else changed this"), "{no}");
    desk.does(steps);

    // Someone sets the whole list: the old ids are gone, and the refusal shows what's there now.
    let samples = json!([line("break/3", "C2"), line("break/2", "D2")]);
    robin(
        &mut desk,
        json!([{"set": {"kit/sampler.samples": samples}}]),
    );
    let no = desk.refuses(json!([{"set": {format!("{first}.pan"): "40"}}]));
    let says = format!("There's no entry {first} in Kit/Sampler.samples any more");
    assert!(no.contains(&says), "{no}");
    assert!(no.contains("samples 2: sample Break/2"), "{no}");
    // Having been shown it, the new id goes through at once.
    let new = entries(&desk, "Sampler", "samples");
    assert!(!new.contains(&first));
    desk.does(json!([{"set": {format!("{}.pan", new[0]): "40"}}]));
}
