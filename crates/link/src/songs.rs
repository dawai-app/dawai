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
    New(String),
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
    Cut {
        sample: Id,
        into: CutInto,
    },
    /// For agents, in place of the one they have. It isn't about a song, but waits for the disk too.
    NewKey,
    /// The name that goes with the person's songs from now on. Not about one song either.
    YourName(String),
    /// The racks that are saved for every song.
    Racks(OfRacks),
    /// The versions of the one that's open.
    Versions(OfVersions),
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
        match ask.get("is")?.as_str()? {
            "songs" => Some(Ok(OfSongs::List)),
            "new_key" => Some(Ok(OfSongs::NewKey)),
            "your_name" => {
                let name = ask.get("name").and_then(Json::as_str);
                let wants = name.map(|name| OfSongs::YourName(name.into()));
                Some(wants.ok_or("it doesn't say which name"))
            }
            "open_song" => Some(name().map(OfSongs::Open)),
            "new_song" => Some(name().map(OfSongs::New)),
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

    /// What's said once it has taken too long. `open`: the song that's open. The words are chief-designer-1's (#1003).
    pub(crate) fn too_slow(&self, open: &str) -> String {
        let stays = format!("The disk isn't answering, so “{open}” stays open.");
        match self {
            OfSongs::List => "The disk isn't answering, so dawai can't list your songs.".into(),
            OfSongs::Open(_) => stays,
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
            OfSongs::New(name) | OfSongs::Copy(name) => format!("{stays} “{name}” may turn up in your songs later."),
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

pub enum SongsWent {
    /// Each name, and whether it's the one that's open.
    Listed(Vec<(String, bool)>),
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

pub struct SongsAnswer {
    pub(crate) line: u64,
    pub(crate) ask: u64,
    pub(crate) went: SongsWent,
}
