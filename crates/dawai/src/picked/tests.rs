use super::*;
use PickFor::{Browse, Exports};
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicU32, Ordering};

/// A made-up home folder, in a folder of its own. It's gone again after the test.
struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("dawai-picked-{}-{next}", std::process::id());
        let top = std::env::temp_dir().join(name);
        for folder in [
            "Drums/Kicks",
            "Library/Caches",
            "Library/Mobile Documents/com~apple~CloudDocs/Sounds",
            "dawai-safe-copies/Sounds",
        ] {
            fs::create_dir_all(top.join("me").join(folder)).unwrap();
        }
        fs::write(top.join("me/Drums/kick.wav"), "kick").unwrap();
        // The system's own folder for such things can be behind a link.
        Home(fs::canonicalize(top).unwrap())
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join("me").join(path)
    }

    fn picked(&self) -> Picked {
        Picked::new(Some(self.at("")))
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_folder_for_one_thing_is_none_for_the_other() {
    let home = Home::new();
    let (picked, drums) = (home.picked(), home.at("Drums"));
    let browse = picked.takes(Browse, &drums).unwrap();
    let exports = picked.takes(Exports, &drums).unwrap();
    assert_ne!(browse, exports);
    assert_eq!(picked.to_browse(browse).unwrap().path(), drums);
    assert_eq!(picked.for_exports(exports).unwrap().path(), drums);
    assert!(picked.for_exports(browse).is_none());
    assert!(picked.to_browse(exports).is_none());
    // Picked again, also by way of a link, it's still the same one.
    symlink("Drums", home.at("link")).unwrap();
    for same in ["Drums", "Drums/../Drums", "link"] {
        assert_eq!(picked.takes(Browse, &home.at(same)), Ok(browse));
        assert_eq!(picked.takes(Exports, &home.at(same)), Ok(exports));
    }
    let kicks = picked.takes(Browse, &home.at("Drums/Kicks")).unwrap();
    assert!(kicks > browse.max(exports));
}

#[test]
fn what_isnt_taken_says_why_and_gets_no_number() {
    let home = Home::new();
    let picked = home.picked();
    symlink("/", home.at("disk")).unwrap();
    symlink("Library", home.at("lib")).unwrap();
    let refused = [
        (PathBuf::from("/"), CantPick::WholeDisk),
        (home.at("disk"), CantPick::WholeDisk),
        (home.at(""), CantPick::Home),
        (home.at("Drums/.."), CantPick::Home),
        (home.0.clone(), CantPick::Home),
        (home.at("Library"), CantPick::Library),
        (home.at("Library/Caches"), CantPick::Library),
        (home.at("lib/Caches"), CantPick::Library),
        (home.at("gone"), CantPick::NotThere),
        (home.at("Drums/kick.wav"), CantPick::NotThere),
        ("Drums".into(), CantPick::NotThere),
        ("".into(), CantPick::NotThere),
    ];
    for (folder, why) in &refused {
        for what in [Browse, Exports] {
            assert_eq!(picked.takes(what, folder), Err(*why), "{folder:?}");
        }
    }
    let nobodys = Picked::new(None).takes(Browse, &home.at("Drums"));
    assert_eq!(nobodys, Err(CantPick::NotThere));
    // iCloud Drive is in Library, and is fine. These get the first numbers.
    let icloud = home.at("Library/Mobile Documents/com~apple~CloudDocs");
    assert_eq!(picked.takes(Browse, &icloud), Ok(1));
    assert_eq!(picked.takes(Exports, &icloud.join("Sounds")), Ok(2));
}

/// The owner allowed reading a sound file there. Nothing may ever be written there.
#[test]
fn the_other_apps_folders_are_only_to_look_through() {
    let home = Home::new();
    let picked = home.picked();
    symlink("dawai-safe-copies/Sounds", home.at("theirs")).unwrap();
    for theirs in ["dawai-safe-copies", "dawai-safe-copies/Sounds", "theirs"] {
        let theirs = home.at(theirs);
        assert_eq!(picked.takes(Exports, &theirs), Err(CantPick::AnotherApp));
        let number = picked.takes(Browse, &theirs).unwrap();
        assert!(picked.for_exports(number).is_none());
    }
}
