//! What's in a song that isn't open, from its files alone.
use crate::common::all_nodes;
use crate::common::disk::Pretend;
use crate::versions::new;
use song::saving::inside::{
    CantLook, Fingerprint, InSong, Looks, Of, people_in, places, sounds_in, versions_in,
};
use song::saving::testing::Steps;
use song::saving::{CantUse, Ending};
use song::*;
use std::collections::BTreeMap;
use std::io::{self, Cursor};

/// The files of a song, and the names of those that were opened.
#[derive(Clone, Default)]
struct Files {
    all: BTreeMap<String, Vec<u8>>,
    opened: Vec<String>,
}

impl Looks for Files {
    type No = String;
    type File = Cursor<Vec<u8>>;

    fn open(&mut self, name: &str) -> Result<Option<(Cursor<Vec<u8>>, u64)>, String> {
        self.opened.push(name.into());
        let file = self.all.get(name).cloned();
        Ok(file.map(|all| (Cursor::new(all.clone()), all.len() as u64)))
    }

    fn size(&mut self, name: &str) -> Result<Option<u64>, String> {
        Ok(self.all.get(name).map(|all| all.len() as u64))
    }

    fn names(&mut self, folder: &str, of: Of) -> Result<Vec<String>, String> {
        let folder = format!("{folder}/");
        let inside = self
            .all
            .keys()
            .filter_map(|name| name.strip_prefix(&folder));
        let mut found: Vec<String> = match of {
            Of::Files => inside
                .filter(|name| !name.contains('/'))
                .map(String::from)
                .collect(),
            Of::Folders => inside
                .filter_map(|name| Some(name.split_once('/')?.0.into()))
                .collect(),
        };
        found.dedup();
        Ok(found)
    }

    fn failed(&mut self, e: io::Error) -> String {
        e.to_string()
    }
}

impl Files {
    fn of(disk: &mut Pretend) -> Files {
        let mut all = BTreeMap::new();
        for folder in ["", "samples", "versions/1", "versions/2"] {
            for name in disk.files(folder) {
                let name = match folder {
                    "" => name,
                    folder => format!("{folder}/{name}"),
                };
                let what = disk.file(&name).clone();
                all.insert(name, what);
            }
        }
        Files {
            all,
            opened: vec![],
        }
    }

    fn sounds(&mut self, version: Option<u64>) -> Result<Vec<InSong>, CantLook<String>> {
        sounds_in(self, &all_nodes(), version)
    }

    /// Leaves out what a new song has after its samples, so that they end it.
    fn ends_with_its_samples(&mut self) {
        let text = String::from_utf8(self.all["song.jsonl"].clone()).unwrap();
        let (first, lines) = text.split_once('\n').unwrap();
        let lines: Vec<&str> = lines.lines().collect();
        let last = lines
            .iter()
            .rposition(|line| line.contains("\"kind\":\"sample\""));
        let kept = &lines[..=last.unwrap()];
        let records = |count: usize| format!("\"records\":{count}");
        assert!(first.contains(&records(lines.len())), "{first}");
        let first = first.replace(&records(lines.len()), &records(kept.len()));
        let text = format!("{first}\n{}\n", kept.join("\n"));
        self.all.insert("song.jsonl".into(), text.into());
    }

    /// Puts this at the end of the song.
    fn goes_on(&mut self, lines: &str) {
        let song = self.all.get_mut("song.jsonl").unwrap();
        song.extend(lines.as_bytes());
    }
}

fn takes_in(song: &mut Song, name: &str, file: &str, frames: i64) -> Id {
    let id = song.new_id(Kind::Sample);
    let fields = [
        ("name", Value::from(name)),
        ("file", file.into()),
        ("rate", 48_000i64.into()),
        ("frames", frames.into()),
        ("channels", 2i64.into()),
    ];
    let by = By::new(&Who::new("person"), 0, 1);
    song.edit(vec![Step::make(id, fields)], by).unwrap();
    id
}

/// A song with two recordings, as it's written when it's closed. The first version has only the first of them, under another name.
fn with_two() -> (Files, [String; 2]) {
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    let kick = steps.add_sample(b"a kick", Ending::Wav).unwrap();
    let rain = steps.add_sample(b"rain", Ending::Flac).unwrap();
    let id = takes_in(&mut song, "Take", &kick, 24_000);
    steps.add(&song).unwrap();
    steps.make_version(&new(Some("First"))).unwrap();
    let by = By::new(&Who::new("person"), 0, 1);
    song.edit(vec![Step::set(id, "name", Value::from("Kick"))], by)
        .unwrap();
    takes_in(&mut song, "Rain", &rain, 96_000);
    steps.add(&song).unwrap();
    steps.make_version(&new(None)).unwrap();
    let mut files = Files::of(steps.disk());
    // As the song's own file is once it's closed.
    files.all.insert(
        "song.jsonl".into(),
        files.all["versions/2/song.jsonl"].clone(),
    );
    (files, [kick, rain])
}

fn sound(name: &str, file: &str, length: f64) -> InSong {
    InSong {
        name: name.into(),
        file: file.into(),
        length,
        is_there: true,
    }
}

#[test]
fn a_songs_sounds_are_read_from_its_first_part_alone() {
    let (mut files, [kick, rain]) = with_two();
    let both = vec![sound("Kick", &kick, 0.5), sound("Rain", &rain, 2.0)];
    assert_eq!(files.sounds(None), Ok(both.clone()));
    assert_eq!(files.opened, ["song.jsonl"]);
    files.ends_with_its_samples();
    assert_eq!(files.sounds(None), Ok(both.clone()));
    // Whatever comes after the first clip isn't looked at, and nor is how many there are.
    files.goes_on("{\"kind\":\"clip\",\"id\":\"c900\"}\nnonsense\n");
    assert_eq!(files.sounds(None), Ok(both));

    files.opened.clear();
    let first = vec![sound("Take", &kick, 0.5)];
    assert_eq!(files.sounds(Some(1)), Ok(first));
    assert_eq!(
        files.opened,
        ["versions/1/version.json", "versions/1/song.jsonl"]
    );
    assert_eq!(files.sounds(Some(2)).unwrap().len(), 2);
    assert_eq!(files.sounds(Some(3)), Err(CantLook::NotThere));
    files.all.remove("song.jsonl");
    assert_eq!(files.sounds(None), Err(CantLook::NotThere));
}

#[test]
fn a_damaged_song_says_so_and_never_shows_half_of_its_sounds() {
    let (mut right, _) = with_two();
    right.ends_with_its_samples();
    assert_eq!(right.sounds(None).unwrap().len(), 2);
    let is_damaged = |files: &mut Files, version| match files.sounds(version) {
        Err(CantLook::Damaged(why)) => why,
        went => panic!("{went:?}"),
    };
    let song = right.all["song.jsonl"].clone();
    // Cut off anywhere before its last line ends, as it is without a clip.
    for to in 0..song.len() - 1 {
        let mut files = right.clone();
        files.all.get_mut("song.jsonl").unwrap().truncate(to);
        is_damaged(&mut files, None);
    }
    let mut files = right.clone();
    files.goes_on("nonsense\n");
    is_damaged(&mut files, None);
    let mut files = right.clone();
    files.goes_on("{\"kind\":\"sample\",\"id\":\"a900\",\"name\":\"x\"}\n");
    assert!(is_damaged(&mut files, None).contains("a900"));
    // It has no end of a line for a long way, and isn't read on and on.
    let mut files = right.clone();
    files.goes_on(&"x".repeat(5 << 20));
    assert!(is_damaged(&mut files, None).contains("has no end"));

    let mut files = right.clone();
    files.goes_on("{\"kind\":\"wormhole\",\"id\":\"a900\"}\n");
    assert_eq!(files.sounds(None), Err(CantLook::Newer));

    // A version whose file has another length, or is of another change.
    let mut files = right.clone();
    files
        .all
        .get_mut("versions/1/song.jsonl")
        .unwrap()
        .push(b'\n');
    is_damaged(&mut files, Some(1));
    let mut files = right.clone();
    files.all.remove("versions/1/version.json");
    is_damaged(&mut files, Some(1));
}

#[test]
fn only_what_we_would_call_a_recording_is_ever_looked_for() {
    let (mut files, [kick, _]) = with_two();
    let its = kick.strip_suffix(".wav").unwrap();
    let all = places(&kick);
    assert_eq!(all[0], format!("samples/{its}.wav"));
    assert!(all.contains(&format!("samples/{its}.flac")) && all.len() == 5);
    let up = ["..", "..", "x.wav"].join("/");
    for strange in ["../secret", "/etc/hosts", &up, "", its] {
        assert_eq!(places(strange), [""; 0], "{strange}");
        let mut one = files.clone();
        one.all.insert(format!("samples/{strange}"), b"x".to_vec());
        let text = String::from_utf8(one.all["song.jsonl"].clone()).unwrap();
        let text = text.replace(&kick, strange);
        one.all.insert("song.jsonl".into(), text.into());
        let sounds = one.sounds(None).unwrap();
        assert!(!sounds[0].is_there && sounds[1].is_there, "{sounds:?}");
        assert_eq!(one.opened, ["song.jsonl"]);
    }
    // It can be there with another ending.
    let what = files.all.remove(&format!("samples/{kick}")).unwrap();
    assert!(!files.sounds(None).unwrap()[0].is_there);
    files.all.insert(format!("samples/{its}.aiff"), what);
    assert!(files.sounds(None).unwrap()[0].is_there);

    let is_it = |pieces: &[&[u8]]| {
        let mut print = Fingerprint::default();
        pieces.iter().for_each(|piece| print.add(piece));
        print.is_of(&kick)
    };
    assert!(is_it(&[b"a ", b"kick"]));
    assert!(!is_it(&[b"a kicK"]));
}

#[test]
fn a_songs_versions_are_listed_as_in_the_song_itself() {
    let (mut files, _) = with_two();
    let all = versions_in(&mut files).unwrap();
    let numbers: Vec<u64> = all.iter().map(|one| one.number).collect();
    assert_eq!(numbers, [2, 1]);
    assert!(all.iter().all(|one| one.cant.is_none()));
    let first = all[1].about.as_ref().unwrap();
    assert_eq!(first.name.as_deref(), Some("First"));
    assert_eq!(first.called.as_deref(), Some("Moss"));
    // Their songs weren't opened.
    let about = ["versions/2/version.json", "versions/1/version.json"];
    assert_eq!(files.opened, about);

    files.all.get_mut("versions/2/song.jsonl").unwrap().pop();
    files.all.remove("versions/1/version.json");
    files.all.insert("versions/new/song.jsonl".into(), vec![]);
    files.all.insert("versions/03/song.jsonl".into(), vec![]);
    let all = versions_in(&mut files).unwrap();
    let cant: Vec<_> = all.iter().map(|one| one.cant).collect();
    assert_eq!(cant, [Some(CantUse::Damaged); 2]);
    assert!(people_in(&mut files).is_some());
    files.all.insert("people.json".into(), b"nonsense".to_vec());
    assert!(people_in(&mut files).is_none());
}
