//! What happens to the song while a copy of it is being made, which can take a while.
use super::*;
use crate::{Cant, Listed, No, Other, Saved, Songs};
use song::By;
use std::path::Path;

/// One song. Its copy takes as long as it takes someone else to change it, if they do.
struct Shelf {
    stand: Arc<Mutex<Stand>>,
    is_changed: bool,
}

impl Songs for Shelf {
    fn all(&self) -> Result<Vec<Listed>, String> {
        Ok(vec![Listed {
            name: "Rain".into(),
            at: "Rain.dawai".into(),
            is_open: true,
            known_as: None,
        }])
    }

    fn opens(&self, _: &Path) -> Result<Other, No> {
        Err(No::Cant(Cant::from("nothing else is there".to_string())))
    }

    fn copies(&self, _: &str, _: &dyn Fn() -> bool) -> Result<Other, No> {
        Err(No::Cant(Cant::from("only a window copies".to_string())))
    }

    fn saves_as(&self, name: &str, goes_on: &dyn Fn() -> bool) -> Result<Vec<String>, No> {
        assert!(goes_on());
        // Here it's someone else who changes it at the same time.
        self.makes(name).map(|_| vec!["rain.wav".into()])
    }

    fn makes(&self, _: &str) -> Result<Other, No> {
        // The song isn't held while this runs, or this would wait for ever.
        let mut stand = self.stand.lock().unwrap();
        let newest = stand.stage.song().since(0).next_back();
        let newest = newest.map_or(0, |change| change.number);
        if self.is_changed {
            let step = Step::set(Id::SONG, "name", "Rainier");
            let ask = Ask::person(By::new(&Who::new("fern"), 0, 1));
            stand.stage.edit(vec![step], ask).unwrap();
        }
        Ok(Other {
            notes: vec![],
            made_after: Some(newest),
            song: Box::new(()),
        })
    }
}

/// Or somebody's last change would seem to be gone.
#[test]
fn a_copy_that_lacks_the_newest_change_isnt_opened() {
    for is_changed in [false, true] {
        let (desk, stand) = desk();
        look(&desk, json!({"me": "Juniper"}));
        let its = stand.clone();
        stand.lock().unwrap().songs = Some(Box::new(move || {
            let stand = its.clone();
            Box::new(Shelf { stand, is_changed })
        }));
        let new = json!({"me": "Juniper", "do": "new", "name": "Try"});
        let (text, is_error) = call(&desk, "project", new);
        let run = stand.lock().unwrap().run;
        // So that it's let go of: the shelf has the stand, and the stand the shelf.
        stand.lock().unwrap().songs = None;
        assert_eq!(
            (is_error, run),
            (is_changed, u64::from(!is_changed)),
            "{text}"
        );
        if is_changed {
            let says = "\"Try\" is made, but it isn't open. The original was changed meanwhile";
            assert!(text.starts_with(says), "{text}");
            assert!(
                text.contains("\"do\": \"open\", \"name\": \"Try\""),
                "{text}"
            );
        }
    }
}

/// Whatever somebody does meanwhile, and also while it plays: it's the same song for everybody, and no other is opened.
#[test]
fn to_copy_is_to_go_on_under_another_name() {
    let (desk, stand) = desk();
    look(&desk, json!({"me": "Juniper"}));
    let its = stand.clone();
    stand.lock().unwrap().songs = Some(Box::new(move || {
        let (stand, is_changed) = (its.clone(), true);
        Box::new(Shelf { stand, is_changed })
    }));
    let copy = json!({"me": "Juniper", "do": "copy", "name": "Try"});
    let (text, is_error) = call(&desk, "project", copy);
    let run = stand.lock().unwrap().run;
    stand.lock().unwrap().songs = None;
    assert_eq!((is_error, run), (false, 0), "{text}");
    assert!(text.starts_with("\"Try\" is open now, with everything that \"Rain\" has"));
    assert!(text.contains("so it isn't in it: \"rain.wav\"."), "{text}");
}

/// The song before is closed by this, so whatever isn't on the disk then would be gone.
#[test]
fn nothing_opens_before_the_last_song_is_saved() {
    let slow = [Saved::All, Saved::NotYet, Saved::NotYet];
    let fails = [
        Saved::All,
        Saved::NotYet,
        Saved::Cant("The disk is full".into()),
    ];
    for (saves, opens) in [(slow, true), (fails, false)] {
        let (desk, stand) = desk();
        look(&desk, json!({"me": "Juniper"}));
        let its = stand.clone();
        {
            let mut stand = stand.lock().unwrap();
            stand.saves = saves.into();
            stand.songs = Some(Box::new(move || {
                let (stand, is_changed) = (its.clone(), false);
                Box::new(Shelf { stand, is_changed })
            }));
        }
        let new = json!({"me": "Juniper", "do": "new", "name": "Try"});
        let (text, is_error) = call(&desk, "project", new);
        let mut stand = stand.lock().unwrap();
        stand.songs = None;
        // It asked until it heard that all of it is, or that it can't be.
        assert_eq!(
            (stand.saves.len(), stand.run),
            (0, u64::from(opens)),
            "{text}"
        );
        assert_eq!(is_error, !opens, "{text}");
    }
}
