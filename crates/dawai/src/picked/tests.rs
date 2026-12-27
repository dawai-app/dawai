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
            "Library/CloudStorage/Dropbox/Sounds",
            "Library/Audio/Apple Loops",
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

fn its(picked: &Picked, number: u64) -> Option<Arc<ToBrowse>> {
    let mut all = picked.all_to_browse().into_iter();
    all.find(|(its, _)| *its == number).map(|(_, one)| one)
}

#[test]
fn a_folder_for_one_thing_is_none_for_the_other() {
    let home = Home::new();
    let (picked, drums) = (home.picked(), home.at("Drums"));
    let browse = picked.takes(Browse, &drums).unwrap();
    let exports = picked.takes(Exports, &drums).unwrap();
    assert_ne!(browse, exports);
    assert_eq!(its(&picked, browse).unwrap().path(), drums);
    assert_eq!(picked.for_exports(exports).unwrap().path(), drums);
    assert!(picked.for_exports(browse).is_none());
    assert!(its(&picked, exports).is_none());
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

/// Musicians keep sounds in both. Nothing is written there: #186 decides on that.
#[test]
fn other_clouds_and_the_macs_loops_are_only_to_look_through() {
    let home = Home::new();
    let picked = home.picked();
    for fine in [
        "Library/CloudStorage/Dropbox/Sounds",
        "Library/Audio",
        "Library/Audio/Apple Loops",
    ] {
        let fine = home.at(fine);
        assert!(picked.takes(Browse, &fine).is_ok(), "{fine:?}");
        assert_eq!(picked.takes(Exports, &fine), Err(CantPick::Library));
    }
}

fn data(home: &Home) -> Folder {
    crate::folder::open(&home.at("data")).unwrap()
}

#[test]
fn the_list_is_there_again_and_no_number_is_given_twice() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let folder = data(&home);
    let starts = || Picked::kept(Some(home.at("")), &folder);
    let (picked, said) = starts();
    assert_eq!((picked.all_to_browse().len(), said), (0, None));
    assert_eq!(picked.takes(Browse, &home.at("Drums")), Ok(1));
    assert_eq!(picked.takes(Browse, &home.at("Drums/Kicks")), Ok(2));
    assert_eq!(picked.takes(Exports, &home.at("Drums")), Ok(3));
    assert!(picked.takes_out(1) && !picked.takes_out(3));
    picked.save();
    let file = home.at("data").join(FOLDERS);
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "someone else can read it");

    // Also if the folder is gone meanwhile: nothing is looked at.
    fs::rename(home.at("Drums/Kicks"), home.at("Kicks")).unwrap();
    let (again, said) = starts();
    let all = again.all_to_browse();
    let [(2, kicks)] = &all[..] else {
        panic!("{} are there", all.len());
    };
    assert_eq!((kicks.name(), said), ("Kicks", None));
    assert!(matches!(kicks.may_be_read(), Err(Cant::Disk(_))));
    // Now it would lead to the whole home folder.
    symlink(home.at(""), home.at("Drums/Kicks")).unwrap();
    let cant = kicks.may_be_read();
    assert!(matches!(cant, Err(Cant::May(CantPick::Home))));
    assert_eq!(again.takes(Browse, &home.at("Kicks")), Ok(4));
}

#[test]
fn a_broken_list_is_set_aside_and_says_so_without_a_path() {
    let home = Home::new();
    let folder = data(&home);
    let file = home.at("data").join(FOLDERS);
    let one = json!({"number": 1, "name": "Drums", "path": home.at("Drums")});
    let mut relative = one.clone();
    relative["path"] = "Drums".into();
    for broken in [
        "{".to_string(),
        "[]".into(),
        json!({"last": 1}).to_string(),
        json!({"last": 1, "folders": [one, one]}).to_string(),
        json!({"last": 1, "folders": [relative]}).to_string(),
    ] {
        fs::write(&file, &broken).unwrap();
        let (picked, said) = Picked::kept(Some(home.at("")), &folder);
        let said = said.expect("it's said");
        assert!(!said.contains("Drums") && !said.contains('/'), "{said}");
        assert_eq!(picked.trouble(), Some(Trouble::Damaged));
        assert!(picked.all_to_browse().is_empty());
        let aside = home.at("data").join(format!("{FOLDERS}.damaged"));
        assert_eq!(fs::read_to_string(aside).unwrap(), broken);
        assert!(picked.takes(Browse, &home.at("Drums")).is_ok());
        assert_eq!(picked.trouble(), None);
    }
}
