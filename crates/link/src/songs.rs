//! What a window wants of the other songs there are, to have this one exported or shown where a file of it is, or a new key for
//! agents. The disk is slow, so whoever has the song does it elsewhere, and the answer comes later. The rules are there too: here
//! it's only read, and nobody waits for more than one thing at a time.
use crate::Address;
use crate::racks::{OfRacks, RackSaved};
use crate::versions::OfVersions;
use serde_json::{Map, Value as Json};
use song::{Id, Kind};
use std::sync::{Arc, Weak};
use std::time::Duration;

/// How long a window waits before it's told that the disk is slow. After that nothing it asked for can happen any more.
pub(crate) const MOST: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfSongs {
    /// Their names.
    List,
    /// Another one in place of the one that's open, by its name in the list.
    Open(String),
    /// `at`: None for the folder used last.
    New { name: String, at: Option<InFolder> },
    /// By its number, wherever it is. `instead`: the one that it takes the place of among the newest songs. `version`: the one of its
    /// versions that it's opened at.
    OpenNumber {
        song: u64,
        instead: Option<u64>,
        version: Option<u64>,
    },
    /// The songs that were open last, and the folder used last.
    Recent,
    /// A name that no song has in this folder, or in the one used last. `save_as`: for another one of the open song.
    FreeName { save_as: bool, at: Option<InFolder> },
    /// "Save as": the one that's open goes on under this name, in this folder or the one used last. It's answered at the end, however long
    /// that takes.
    SaveAs { name: String, at: Option<InFolder> },
    /// Whoever wants that doesn't any more.
    StopSaveAs,
    /// A copy of the one that's open, under this name. It opens in place of it.
    Copy(String),
    /// A file of the one that's open.
    Export(WantsExport),
    /// The file or folder that this export made, by its number, shown in Finder.
    ShowExport(u64),
    /// "Turn into a sample": these bars of a track or a node become a new sample, by the numbers of the first and the last. Or
    /// without bars a clip or a row of the grid, once round.
    MakeSample {
        of: Id,
        bars: Option<(i64, i64)>,
        /// `keep` or `wrap`: what becomes of what rings after them. Whoever makes it looks whether it's one of those.
        tail: Option<String>,
    },
    /// A sample's slices, set all at once.
    Cut { sample: Id, into: CutInto },
    /// For agents, in place of the one they have. It isn't about a song, but waits for the disk too.
    NewKey,
    /// The name that goes with the person's songs from now on. Not about one song either.
    YourName(String),
    /// The racks that are saved for every song.
    Racks(OfRacks),
    /// The versions of the one that's open.
    Versions(OfVersions),
}

/// Where a new song goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InFolder {
    /// The number of a folder that was picked for songs.
    SaveIn(u64),
    /// A folder in Files, or one in that.
    InFiles { folder: u64, inner: Option<u64> },
}

impl InFolder {
    fn read(at: &Json) -> Option<InFolder> {
        let number = |field: &str| at.get(field).map(Json::as_u64);
        match (number("save_in"), number("folder"), number("in")) {
            (Some(Some(number)), None, None) => Some(InFolder::SaveIn(number)),
            (None, Some(Some(folder)), None) => Some(InFolder::InFiles {
                folder,
                inner: None,
            }),
            (None, Some(Some(folder)), Some(Some(inner))) => Some(InFolder::InFiles {
                folder,
                inner: Some(inner),
            }),
            _ => None,
        }
    }
}

/// Where a sample is to be cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutInto {
    /// So many equal parts.
    Equal(i64),
    Hits,
}

/// As a window says it: see messages.ts. Whoever makes the file looks whether it can be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantsExport {
    /// Such as `24-bit`.
    pub depth: String,
    pub rate: u32,
    pub name: Option<String>,
    /// The numbers of the first bar and the last. All of the song without it.
    pub bars: Option<(i64, i64)>,
    pub stems: bool,
    /// The number of a folder that was picked for exports. In `Exports` without it.
    pub folder: Option<u64>,
}

impl WantsExport {
    /// What isn't as it should be is refused, and never left out: the file would be another one than was asked for.
    fn read(ask: &Map<String, Json>) -> Option<WantsExport> {
        let bars = |bars: &Json| bars["first"].as_i64().zip(bars["last"].as_i64());
        let name = |name: &Json| name.as_str().map(String::from);
        Some(WantsExport {
            depth: ask.get("depth")?.as_str()?.into(),
            rate: ask.get("rate")?.as_u64()?.try_into().ok()?,
            name: match ask.get("name") {
                Some(given) => Some(name(given)?),
                None => None,
            },
            bars: match ask.get("bars") {
                Some(given) => Some(bars(given)?),
                None => None,
            },
            stems: match ask.get("stems") {
                Some(given) => given.as_bool()?,
                None => false,
            },
            folder: match ask.get("folder") {
                Some(given) => Some(given.as_u64()?),
                None => None,
            },
        })
    }
}

impl OfSongs {
    /// `None` if it's about something else.
    pub(crate) fn read(ask: &Map<String, Json>) -> Option<Result<OfSongs, &'static str>> {
        let name = || {
            let name = ask.get("name").and_then(Json::as_str);
            name.map(String::from).ok_or("it doesn't say which song")
        };
        const WHICH_FOLDER: &str = "it doesn't say which folder";
        let at = || match ask.get("at") {
            Some(at) => InFolder::read(at).map(Some).ok_or(WHICH_FOLDER),
            None => Ok(None),
        };
        match ask.get("is")?.as_str()? {
            "recent_songs" => Some(Ok(OfSongs::Recent)),
            "free_name" => {
                let save_as = match ask.get("for").and_then(Json::as_str) {
                    Some("new") => false,
                    Some("save_as") => true,
                    _ => return Some(Err("it doesn't say what the name is for")),
                };
                Some(at().map(|at| OfSongs::FreeName { save_as, at }))
            }
            "open_song" if ask.contains_key("song") => {
                let number = |field: &str| match ask.get(field) {
                    Some(given) => given.as_u64().map(Some),
                    None => Some(None),
                };
                let both = number("instead").zip(number("version"));
                let wants = ask["song"].as_u64().zip(both);
                let wants = wants.map(|(song, (instead, version))| OfSongs::OpenNumber {
                    song,
                    instead,
                    version,
                });
                Some(wants.ok_or("it doesn't say which song"))
            }
            "songs" => Some(Ok(OfSongs::List)),
            "new_key" => Some(Ok(OfSongs::NewKey)),
            "your_name" => {
                let name = ask.get("name").and_then(Json::as_str);
                let wants = name.map(|name| OfSongs::YourName(name.into()));
                Some(wants.ok_or("it doesn't say which name"))
            }
            "open_song" => Some(name().map(OfSongs::Open)),
            "new_song" => Some(name().and_then(|name| Ok(OfSongs::New { name, at: at()? }))),
            "save_as" => Some(name().and_then(|name| Ok(OfSongs::SaveAs { name, at: at()? }))),
            "stop_save_as" => Some(Ok(OfSongs::StopSaveAs)),
            "copy_song" => Some(name().map(OfSongs::Copy)),
            "export" => {
                let wants = WantsExport::read(ask).map(OfSongs::Export);
                Some(wants.ok_or("it doesn't say what to export"))
            }
            "make_sample" => {
                let of = ask.get("of").and_then(Json::as_str);
                let of = of.and_then(|of| of.parse::<Id>().ok());
                let bars = ask.get("bars");
                let bars = bars.and_then(|bars| bars["first"].as_i64().zip(bars["last"].as_i64()));
                let tail = ask.get("tail").and_then(Json::as_str);
                let goes_round = |of: &Id| {
                    ask.get("bars").is_none() && matches!(of.kind(), Kind::Clip | Kind::Row)
                };
                let of = of.filter(|of| bars.is_some() || goes_round(of));
                let wants = of.map(|of| OfSongs::MakeSample {
                    of,
                    bars,
                    tail: tail.map(String::from),
                });
                Some(wants.ok_or("it doesn't say what to make a sample of"))
            }
            "cut" => {
                let sample = ask.get("sample").and_then(Json::as_str);
                let sample = sample.and_then(|sample| sample.parse::<Id>().ok());
                let into = ask.get("into").and_then(|into| match into.as_str() {
                    Some(word) => (word == "hits").then_some(CutInto::Hits),
                    None => into
                        .as_i64()
                        .filter(|parts| (2..=64).contains(parts))
                        .map(CutInto::Equal),
                });
                let wants = sample
                    .zip(into)
                    .map(|(sample, into)| OfSongs::Cut { sample, into });
                Some(wants.ok_or("it doesn't say what to cut, or how"))
            }
            "save_rack" => {
                let rack = ask.get("id").and_then(Json::as_str);
                let rack = rack.and_then(|rack| rack.parse::<Id>().ok());
                let rack = rack.filter(|rack| rack.kind() == Kind::Rack);
                let wants = rack.map(|rack| OfSongs::Racks(OfRacks::Save(rack)));
                Some(wants.ok_or("it doesn't say which rack"))
            }
            is @ ("remove_rack" | "bring_back_rack") => {
                let does = match is {
                    "remove_rack" => OfRacks::Remove,
                    _ => OfRacks::BringBack,
                };
                let saved = ask.get("saved").and_then(Json::as_u64);
                let wants = saved.map(|saved| OfSongs::Racks(does(saved)));
                Some(wants.ok_or("it doesn't say which rack"))
            }
            "rename_rack" => {
                let saved = ask.get("saved").and_then(Json::as_u64);
                let name = ask.get("name").and_then(Json::as_str);
                let wants = saved.zip(name);
                let wants = wants.map(|(saved, name)| OfRacks::Rename(saved, name.into()));
                let wants = wants.map(OfSongs::Racks);
                Some(wants.ok_or("it doesn't say which rack, or its name"))
            }
            "replace_rack" => {
                let number = |field| ask.get(field).and_then(Json::as_u64);
                let both = number("saved").zip(number("beside"));
                let wants = both.map(|(new, old)| OfSongs::Racks(OfRacks::Replace { new, old }));
                Some(wants.ok_or("it doesn't say which two racks"))
            }
            "show_export" => {
                let export = ask.get("export").and_then(Json::as_u64);
                let wants = export.map(OfSongs::ShowExport);
                Some(wants.ok_or("it doesn't say which export"))
            }
            is => Some(OfVersions::read(is, ask)?.map(OfSongs::Versions)),
        }
    }

    /// Whether it takes as long as it takes, so that nobody is told that the disk is slow. It can be stopped.
    pub(crate) fn can_be_long(&self) -> bool {
        matches!(self, OfSongs::SaveAs { .. })
    }

    /// What's said once it has taken too long. `open`: the song that's open. The words are chief-designer-1's (#1003).
    pub(crate) fn too_slow(&self, open: &str) -> String {
        let stays = format!("The disk isn't answering, so “{open}” stays open.");
        match self {
            OfSongs::List | OfSongs::Recent => "The disk isn't answering, so dawai can't list your songs.".into(),
            OfSongs::Open(_) | OfSongs::OpenNumber { .. } => stays,
            // Nobody is ever told this of the first: it can take long.
            OfSongs::SaveAs { .. } | OfSongs::StopSaveAs => stays,
            OfSongs::FreeName { .. } => "The disk isn't answering, so dawai can't look in that folder.".into(),
            OfSongs::New { name, at: Some(_) } => format!("{stays} “{name}” may turn up in that folder later."),
            OfSongs::Export(_) => "The disk isn't answering, so nothing is exported.".into(),
            OfSongs::ShowExport(_) => "The disk isn't answering, so Finder can't show it.".into(),
            OfSongs::MakeSample { .. } => "That took too long, so there's no new sample. Try fewer bars.".into(),
            OfSongs::Cut { .. } => "That took too long, so nothing was cut.".into(),
            // It may still get there.
            OfSongs::NewKey => "The disk isn't answering, so the old one still works. The new one may still come later: open these steps again to see.".into(),
            OfSongs::YourName(_) => "The disk isn't answering. Your name may still change later.".into(),
            // The list says how it is, whenever that is.
            OfSongs::Racks(OfRacks::Save(_)) => "The disk isn't answering. The rack may still turn up in the browser later.".into(),
            OfSongs::Racks(OfRacks::Remove(_)) => "The disk isn't answering. The rack may still go from the browser later.".into(),
            OfSongs::Racks(OfRacks::BringBack(_)) => "The disk isn't answering. The rack may still come back later.".into(),
            OfSongs::Racks(OfRacks::Rename(..)) => "The disk isn't answering. The rack may still get its new name later.".into(),
            OfSongs::Racks(OfRacks::Replace { .. }) => "The disk isn't answering. The rack may still be replaced later.".into(),
            // So does the list of these.
            OfSongs::Versions(OfVersions::New(_)) => "The disk isn't answering. The new version may still turn up later.".into(),
            OfSongs::Versions(OfVersions::Open(_)) => "The disk isn't answering. The version isn't opened, but your latest work may turn up as one later.".into(),
            OfSongs::Versions(OfVersions::Name(..)) => "The disk isn't answering. The version may still get its new name later.".into(),
            // It may just have been made.
            OfSongs::New { name, at: None } | OfSongs::Copy(name) => format!("{stays} “{name}” may turn up in your songs later."),
        }
    }
}

/// A window has asked for this, and waits.
pub struct SongsAsked {
    pub(crate) line: u64,
    pub(crate) ask: u64,
    pub wants: OfSongs,
    pub(crate) wanted: Weak<()>,
    /// As long as this is there, the disk is busy with it. No other request of its kind is taken until then, whatever the window
    /// was told, or a disk that hangs would gather threads.
    pub(crate) _busy: Arc<()>,
}

impl SongsAsked {
    /// Whether its window still waits. If this is looked at on the thread that has the song, it stays so for as long as that does
    /// nothing else.
    pub fn is_wanted(&self) -> impl Fn() -> bool + Send + Clone + 'static {
        let wanted = self.wanted.clone();
        move || wanted.strong_count() > 0
    }

    /// For [`Windows::save_as_is_at`](crate::Windows::save_as_is_at): how far the recordings are copied, from 0 to 1.
    pub fn is_at(&self) -> impl Fn(f64) -> SaveAsIsAt + Send + Sync + 'static {
        let (line, ask) = (self.line, self.ask);
        move |done| SaveAsIsAt { line, ask, done }
    }

    /// For [`Windows::answers`](crate::Windows::answers). There's no answer once another song is open: then every window comes to
    /// that one.
    pub fn went(self, went: SongsWent) -> SongsAnswer {
        SongsAnswer {
            line: self.line,
            ask: self.ask,
            went,
        }
    }
}

/// How far a "Save as" is, for the window that asked.
#[derive(Clone, Copy, Debug)]
pub struct SaveAsIsAt {
    pub(crate) line: u64,
    pub(crate) ask: u64,
    pub(crate) done: f64,
}

pub enum SongsWent {
    /// Each name, and whether it's the one that's open.
    Listed(Vec<(String, bool)>),
    /// The newest first. `save_in`: the folder used last, by its number, and what it's called.
    Recent {
        songs: Vec<RecentSong>,
        save_in: Option<(u64, String)>,
    },
    /// `lies_in`: what the folder is called that it's free in.
    FreeName { name: String, lies_in: String },
    /// Nothing is open or made. `wrong`: in whole sentences, for a person. `why`: one of the words in messages.ts.
    CantOpen { wrong: String, why: &'static str },
    /// The song goes on in another folder, and has this number now. `left_out`: what couldn't be brought along, by name.
    SavedAs { song: u64, left_out: Vec<String> },
    /// The number of the export that was taken on.
    Exports(u64),
    /// No folder has the number that an export was to go in, or it wasn't picked for that.
    NoSuchFolder,
    /// This sample is in the song, made by the change with this number. `notes`: what there is to say of it.
    Made {
        sample: Id,
        number: u64,
        notes: Vec<String>,
    },
    /// Finder shows it.
    Shown,
    /// Where agents connect from now on.
    NewKey(Address),
    /// The rack was saved.
    Saved(RackSaved),
    /// This version has the song as it was when it was asked. `same`: nothing had changed since it was made, so it's no new one.
    Version { version: u64, same: bool },
    /// A version was opened, by the change with this number. `made`: the version that the work until then became, if it was in none.
    OpenedVersion { change: u64, made: Option<u64> },
    /// The rack was removed, renamed or replaced, or is back. Or the person has their new name.
    Done,
    /// A rack or a version can't have the name it was to get. `beside`: the one that has it.
    NotRenamed {
        wrong: String,
        fix: String,
        beside: Option<u64>,
    },
    /// What's wrong and what to do about it, for a person.
    NotDone { wrong: String, fix: String },
    /// In whole sentences, for a person. `field`: what of the request it's about, if it's about one thing.
    Refused {
        wrong: String,
        field: Option<&'static str>,
    },
}

/// One of the newest songs, as it was last known. Nothing of it was looked up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentSong {
    pub number: u64,
    pub name: String,
    /// What the folder is called that it's in.
    pub lies_in: String,
}

pub struct SongsAnswer {
    pub(crate) line: u64,
    pub(crate) ask: u64,
    pub(crate) went: SongsWent,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(ask: &str) -> Option<Result<OfSongs, &'static str>> {
        OfSongs::read(serde_json::from_str::<Json>(ask).unwrap().as_object()?)
    }

    #[test]
    fn songs_in_any_folder_are_asked_for_as_in_the_examples() {
        macro_rules! example {
            ($name:literal) => {
                read(include_str!(concat!("../messages/", $name, ".json")))
            };
        }
        let new = |at| OfSongs::New {
            name: "Night bus".into(),
            at: Some(at),
        };
        let inner = InFolder::InFiles {
            folder: 3,
            inner: Some(41),
        };
        let open = |instead| OfSongs::OpenNumber {
            song: 4,
            instead,
            version: None,
        };
        assert_eq!(example!("window-open_song-number"), Some(Ok(open(None))));
        assert!(matches!(
            example!("window-open_song-instead"),
            Some(Ok(OfSongs::OpenNumber {
                instead: Some(_),
                ..
            }))
        ));
        let at_second = OfSongs::OpenNumber {
            song: 12,
            instead: None,
            version: Some(2),
        };
        assert_eq!(example!("window-open_song-version"), Some(Ok(at_second)));
        let wrong = read(r#"{"is": "open_song", "ask": 1, "song": 4, "version": "2"}"#);
        assert!(matches!(wrong, Some(Err(_))), "{wrong:?}");
        let save_in = InFolder::SaveIn(2);
        assert_eq!(example!("window-new_song-save-in"), Some(Ok(new(save_in))));
        assert_eq!(example!("window-new_song-in-folder"), Some(Ok(new(inner))));
        assert_eq!(example!("window-recent_songs"), Some(Ok(OfSongs::Recent)));
        let free = |save_as, at| Some(Ok(OfSongs::FreeName { save_as, at }));
        assert_eq!(example!("window-free_name"), free(false, None));
        assert_eq!(example!("window-free_name-in"), free(true, Some(save_in)));
        // What makes no sense isn't taken for something else.
        for wrong in [
            r#"{"is": "open_song", "song": "4", "name": "Rain"}"#,
            r#"{"is": "open_song", "song": 4, "instead": -1}"#,
            r#"{"is": "new_song", "name": "Rain", "at": {}}"#,
            r#"{"is": "new_song", "name": "Rain", "at": {"save_in": 2, "folder": 3}}"#,
            r#"{"is": "free_name"}"#,
        ] {
            assert!(matches!(read(wrong), Some(Err(_))), "{wrong}");
        }
    }
}
