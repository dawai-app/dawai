use super::*;
use std::sync::Arc;

type Disk = Arc<Mutex<String>>;

/// With what's on its disk.
fn agents(saved: Option<&str>) -> (Agents, Disk) {
    let disk = Disk::default();
    let to = disk.clone();
    let keep = move |text: &str| {
        *to.lock().unwrap() = text.into();
        Ok(())
    };
    (Agents::new(saved, keep).unwrap(), disk)
}

fn someone(id: &str, name: &str, before: &[&str]) -> Someone {
    Someone {
        who: Who::new(id),
        name: name.into(),
        before: before.iter().map(|name| name.to_string()).collect(),
        is_person: id.starts_with('p'),
    }
}

fn names(all: Vec<Asker>) -> Vec<String> {
    all.into_iter().map(|one| one.name).collect()
}

fn minutes(many: u64) -> Duration {
    Duration::from_secs(60 * many)
}

#[test]
fn names_are_free_or_asked_for_and_go_on_working() {
    let (agents, disk) = agents(None);
    let now = Instant::now();
    let you = [someone("p1", "Anna", &["Moss"])];
    assert!(!agents.any());
    let (juniper, came) = agents.come(None, &you, now).unwrap();
    assert_eq!((juniper.name.as_str(), came), ("Juniper", Came::New));
    let (bassist, came) = agents.come(Some(" Bassist "), &you, now).unwrap();
    assert_eq!((bassist.name.as_str(), came), ("Bassist", Came::New));
    assert_ne!(juniper.who, bassist.who);
    // Juniper is still who it was.
    assert_eq!(agents.known("JUNIPER", &you, now), Ok(juniper.clone()));
    assert_eq!(names(agents.here(now)), ["Juniper", "Bassist"]);
    // Every one is on disk, and is the same when read back.
    let saved = disk.lock().unwrap().clone();
    let (again, _) = super::tests::agents(Some(&saved));
    assert_eq!(again.known("Juniper", &you, now), Ok(juniper));
    assert!(again.any() && names(again.here(now)) == ["Juniper"]);
}

#[test]
fn it_says_when_a_name_was_used_lately() {
    let (agents, _) = agents(None);
    let start = Instant::now();
    agents.come(Some("Moss"), &[], start).unwrap();
    let came = |after| agents.come(Some("Moss"), &[], start + after).unwrap().1;
    assert_eq!(came(minutes(4)), Came::Back(Some(minutes(4))));
    assert_eq!(came(minutes(13)), Came::Back(Some(minutes(9))));
    assert_eq!(came(minutes(23)), Came::Back(None));
    assert_eq!(names(agents.here(start + minutes(32))), ["Moss"]);
    assert!(agents.here(start + minutes(33)).is_empty());
}

#[test]
fn what_cant_be_a_name_is_refused_and_leaves_nothing() {
    let (agents, disk) = agents(None);
    let now = Instant::now();
    let you = [someone("p1", "Anna", &[])];
    for name in ["anna", "you", "", "  ", "two\nlines", &"x".repeat(41)] {
        let refusal = agents.come(Some(name), &you, now).unwrap_err();
        assert!(refusal.fix.contains("`look`"), "{refusal}");
        agents.known(name, &you, now).unwrap_err();
    }
    let refusal = agents.known("Fern", &you, now).unwrap_err();
    assert_eq!(refusal.wrong, "No agent has the name \"Fern\"");
    assert!(!agents.any() && disk.lock().unwrap().is_empty());
}

#[test]
fn an_agent_from_the_song_goes_first_and_joins_the_list() {
    let (agents, _) = agents(None);
    let now = Instant::now();
    let (ours, _) = agents.come(Some("Juniper"), &[], now).unwrap();
    let song = [
        someone("a7", "Bassist", &["Juniper"]),
        someone("p1", "Bassist", &[]),
    ];
    // In that song the name is somebody else's. A person who takes it later doesn't take it away.
    for name in ["Juniper", "Bassist", "bassist"] {
        assert_eq!(agents.known(name, &song, now).unwrap().who.id(), "a7");
    }
    assert_eq!(agents.known("Juniper", &[], now), Ok(ours));
    // And with another song, it's still there.
    assert_eq!(agents.known("Bassist", &[], now).unwrap().who.id(), "a7");
    let (new, _) = agents.come(None, &song, now).unwrap();
    assert_eq!(new.name, "Marlow");
}

/// It got another name in this song, on another Mac.
#[test]
fn an_agent_renamed_in_the_song_stays_one_agent() {
    let (agents, disk) = agents(None);
    let now = Instant::now();
    let was = [someone("a7", "Juniper", &[])];
    let (juniper, _) = agents.come(Some("Juniper"), &was, now).unwrap();
    let (moss, _) = agents.come(Some("Moss"), &[], now).unwrap();
    let song = [someone("a7", "Bassist", &["Juniper", "Moss"])];
    for name in ["Bassist", "Juniper", "bassist"] {
        let (asker, came) = agents.come(Some(name), &song, now).unwrap();
        assert_eq!(
            (asker.who, asker.name.as_str()),
            (juniper.who.clone(), "Bassist")
        );
        assert_ne!(came, Came::New);
    }
    // In any other song too, also after a restart. There it has the name dawai knows it by.
    let saved = disk.lock().unwrap().clone();
    let (again, _) = super::tests::agents(Some(&saved));
    for list in [&agents, &again] {
        assert_eq!(list.known("Bassist", &[], now), Ok(juniper.clone()));
        // It didn't take a name that's another's here.
        assert_eq!(list.known("Moss", &[], now), Ok(moss.clone()));
    }
    // With nothing new, nothing is written.
    disk.lock().unwrap().clear();
    agents.come(Some("Bassist"), &song, now).unwrap();
    assert!(disk.lock().unwrap().is_empty());
}

#[test]
fn one_that_couldnt_be_saved_isnt_there() {
    let full = |_: &str| Err(io::Error::other("the disk is full"));
    let agents = Agents::new(None, full).unwrap();
    let refusal = agents.come(None, &[], Instant::now()).unwrap_err();
    assert_eq!(
        refusal.wrong,
        "dawai couldn't save your name: the disk is full"
    );
    assert!(!agents.any());
}

#[test]
fn a_full_disk_only_keeps_out_an_agent_that_isnt_on_it() {
    let saved = r#"{"agents": [{"id": "a7", "name": "Juniper", "before": []}]}"#;
    let full = |_: &str| Err(io::Error::other("the disk is full"));
    let agents = Agents::new(Some(saved), full).unwrap();
    let now = Instant::now();
    let song = [
        someone("a7", "Bassist", &["Juniper"]),
        someone("a8", "Moss", &[]),
    ];
    assert_eq!(agents.known("Bassist", &song, now).unwrap().name, "Bassist");
    agents.known("Moss", &song, now).unwrap_err();
    assert_eq!(names(agents.here(now)), ["Juniper"]);
}

#[test]
fn names_never_run_out() {
    let (agents, _) = agents(None);
    let mut names: Vec<_> = (0..60)
        .map(|_| agents.come(None, &[], Instant::now()).unwrap().0.name)
        .collect();
    assert_eq!(
        (names[24].as_str(), names[48].as_str()),
        ("Juniper 2", "Juniper 3")
    );
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 60);
}

#[test]
fn a_damaged_list_is_told_apart() {
    for wrong in ["", "[]", r#"{"agents": [{"id": "a1", "name": "Moss"}]}"#] {
        assert!(Agents::new(Some(wrong), |_| Ok(())).is_err(), "{wrong}");
    }
}

#[test]
fn a_refused_edit_is_said_once_within_two_minutes() {
    let (agents, _) = agents(None);
    let now = Instant::now();
    let (juniper, _) = agents.come(None, &[], now).unwrap();
    let who = &juniper.who;
    let refused = Some("Your last edit was refused, so it isn't in this.");
    let working = Some("An edit of yours isn't done yet, so it isn't in this.");
    let first = agents.begins_edit(who);
    assert_eq!(agents.unheard(who, now), working);
    agents.ends_edit(who, first, Some(now));
    let later = now + minutes(2) + Duration::from_secs(1);
    assert_eq!(agents.unheard(who, later), None);
    assert_eq!(agents.unheard(who, now + minutes(2)), refused);
    // What came later counts, also if it ends first.
    let slow = agents.begins_edit(who);
    let quick = agents.begins_edit(who);
    agents.ends_edit(who, quick, Some(now));
    assert_eq!(agents.unheard(who, now), refused);
    agents.ends_edit(who, slow, None);
    // It's been told.
    assert_eq!(agents.unheard(who, now), None);
    let next = agents.begins_edit(who);
    agents.ends_edit(who, next, None);
    assert_eq!(agents.unheard(who, now), None);
}
