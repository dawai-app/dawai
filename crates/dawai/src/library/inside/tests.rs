//! A made-up song on a real disk, with a link wherever one could be, and a pretend disk that hangs.
use super::super::tests::{Place, Try, tree, until};
use super::super::{Library, State};
use super::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::sync::mpsc::channel;
use std::time::Duration;

/// Only so that a test that's wrong ends.
const LONG: Duration = Duration::from_secs(30);
/// What a recording is called with `abc` in it.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.wav";

/// `Rain.dawai` in the sounds folder, with a recording and something in `versions/1`.
fn a_song(place: &Place) -> PathBuf {
    let at = place.sounds().join("Rain.dawai");
    fs::create_dir_all(at.join("samples")).unwrap();
    fs::create_dir_all(at.join("versions/1")).unwrap();
    fs::write(at.join("song.jsonl"), "the song").unwrap();
    fs::write(at.join("versions/1/version.json"), "one").unwrap();
    fs::write(at.join("samples").join(ABC), "abc").unwrap();
    at
}

fn folder(at: &Path) -> SongFolder {
    SongFolder::new(at.into(), Folder::of_songs())
}

/// Does this with what's in that song.
fn inside<T: Send + 'static>(
    at: &Path,
    does: impl FnOnce(&mut Inside) -> T + Send + 'static,
) -> Result<T, Why> {
    let library = Library::start().unwrap();
    let (tells, told) = channel();
    let _asked = library.looks_inside(&folder(at), move |inside| {
        drop(tells.send(inside.map(|mut inside| does(&mut inside))));
    });
    told.recv_timeout(LONG).unwrap()
}

/// What's in this file of it. Nothing if it isn't there.
fn content(at: &Path, name: &'static str) -> Option<String> {
    let went = inside(at, move |inside| -> Result<Option<String>, Why> {
        let found = inside.open(name)?;
        let size = inside.size(name)?;
        assert_eq!(found.as_ref().map(|(_, bytes)| *bytes), size, "{name}");
        Ok(found.map(|(file, _)| io::read_to_string(file).unwrap()))
    });
    went.unwrap().unwrap()
}

/// Reads a recording, and says whether it's still the same.
fn recording(at: &Path, file: &str) -> Result<(String, bool), Why> {
    let library = Library::start().unwrap();
    let (tells, told) = channel();
    let (what, its) = (ToRead::Recording(folder(at), file.into()), file.to_string());
    let _asked = library.open(&what, move |open| {
        let went = open.and_then(|mut open| {
            let is_still = open.is_still(&its, || true)?.unwrap();
            // It's at its start again.
            Ok((io::read_to_string(open.file).unwrap(), is_still))
        });
        drop(tells.send(went));
    });
    told.recv_timeout(LONG).unwrap()
}

#[test]
fn what_is_in_a_song_is_read_and_nothing_changes() {
    let place = Place::new();
    let at = a_song(&place);
    let (before, _) = tree(&place.sounds());
    assert_eq!(content(&at, "song.jsonl").as_deref(), Some("the song"));
    assert_eq!(
        content(&at, "versions/1/version.json").as_deref(),
        Some("one")
    );
    assert_eq!(content(&at, "versions/2/version.json"), None);
    // A folder isn't a file, and the other way round.
    assert_eq!(content(&at, "samples"), None);
    let names = |folder: &'static str, of| {
        let went = inside(&at, move |inside| inside.names(folder, of));
        went.unwrap().unwrap()
    };
    assert_eq!(names("samples", Of::Files), [ABC]);
    assert_eq!(names("samples", Of::Folders), [""; 0]);
    assert_eq!(names("versions", Of::Folders), ["1"]);
    assert_eq!(names("song.jsonl", Of::Files), [""; 0]);
    assert_eq!(names("nowhere", Of::Files), [""; 0]);
    assert_eq!(recording(&at, ABC), Ok(("abc".into(), true)));
    assert_eq!(tree(&place.sounds()).0, before);

    // It has another ending now, and then something else in it.
    let samples = at.join("samples");
    let aiff = samples.join(ABC.replace(".wav", ".aiff"));
    fs::rename(samples.join(ABC), &aiff).unwrap();
    assert_eq!(recording(&at, ABC), Ok(("abc".into(), true)));
    fs::write(&aiff, "abd").unwrap();
    assert_eq!(recording(&at, ABC), Ok(("abd".into(), false)));
    fs::remove_file(&aiff).unwrap();
    assert_eq!(recording(&at, ABC), Err(Why::Gone));
    assert!(inside(&place.sounds().join("Snow.dawai"), |_| ()).is_err());
}

#[test]
fn a_name_that_is_no_fingerprint_is_never_opened() {
    let place = Place::new();
    let at = a_song(&place);
    fs::write(place.sounds().join("secret.wav"), "a secret").unwrap();
    fs::write(at.join("samples/secret.wav"), "a secret").unwrap();
    let whole = place.sounds().join("secret.wav");
    let whole = whole.to_str().unwrap();
    let up = ["..", "..", "secret.wav"].join("/");
    for file in [&*up, "secret.wav", "../song.jsonl", "", whole] {
        assert_eq!(recording(&at, file), Err(Why::Gone), "{file}");
    }
}

/// Puts a link in the place of this, to the same thing somewhere else.
fn becomes_a_link(place: &Place, at: &Path) {
    let moved = place.sounds().join("moved");
    fs::rename(at, &moved).unwrap();
    symlink(&moved, at).unwrap();
}

#[test]
fn no_link_is_followed() {
    let with_a_link = |name: &str| {
        let place = Place::new();
        let at = a_song(&place);
        let what = if name.is_empty() {
            at.clone()
        } else {
            at.join(name)
        };
        becomes_a_link(&place, &what);
        (place, at)
    };
    let (_place, at) = with_a_link("song.jsonl");
    assert_eq!(content(&at, "song.jsonl"), None);
    let (_place, at) = with_a_link(&format!("samples/{ABC}"));
    assert_eq!(recording(&at, ABC), Err(Why::Gone));
    for (folder, of, file) in [
        ("samples", Of::Files, None),
        ("versions", Of::Folders, Some("versions/1/version.json")),
        ("versions/1", Of::Files, Some("versions/1/version.json")),
    ] {
        let (_place, at) = with_a_link(folder);
        let names = inside(&at, move |inside| inside.names(folder, of));
        assert_eq!(names, Ok(Ok(vec![])), "{folder}");
        if let Some(file) = file {
            assert_eq!(content(&at, file), None, "{folder}");
        }
        if folder == "samples" {
            assert_eq!(recording(&at, ABC), Err(Why::Gone));
        }
    }
    // The link itself isn't listed either.
    let (_place, at) = with_a_link("versions/1");
    let names = inside(&at, |inside| inside.names("versions", Of::Folders));
    assert_eq!(names, Ok(Ok(vec![])));
    // And the song is one.
    let (_place, at) = with_a_link("");
    assert_eq!(inside(&at, |_| ()), Err(Why::Gone));
    assert_eq!(recording(&at, ABC), Err(Why::Gone));
    // Or a folder further up, which was none when the song was listed.
    let place = Place::new();
    let album = place.sounds().join("Album");
    let at = album.join("2026/Rain.dawai");
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::rename(a_song(&place), &at).unwrap();
    assert_eq!(recording(&at, ABC), Ok(("abc".into(), true)));
    becomes_a_link(&place, &album);
    assert!(at.is_dir(), "the same song is behind it");
    assert_eq!(inside(&at, |_| ()), Err(Why::Gone));
    assert_eq!(recording(&at, ABC), Err(Why::Gone));
}

#[test]
fn a_song_on_a_disk_that_hangs_takes_one_thread_and_no_more() {
    let tries = Try::new();
    let on = Folder::of_songs();
    let looks = |on: &Folder| {
        let (tells, told) = channel();
        let song = SongFolder::new("/stuck/Rain".into(), on.clone());
        let says = move |inside: Result<Inside, Why>| {
            let _ = tells.send(inside.err());
        };
        (tries.library.looks_inside(&song, says), told)
    };
    let (first, _told) = looks(&on);
    until("it's stuck", || tries.disk.stuck() == 1);
    tries.passes(11);
    assert_eq!(first.state(), State::NotAnswering);
    let (_second, second) = looks(&on);
    assert_eq!(second.recv_timeout(LONG), Ok(Some(Why::NotAnswering)));
    assert_eq!(tries.disk.stuck(), 1);
    tries.disk.lets_go();
    until("it's over", || first.state() == State::Over);
}
