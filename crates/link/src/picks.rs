//! A folder or a song that a person picked in the Mac's own dialog. Only the Mac app brings one, on a connection of its own: its first
//! message has the app's secret and the folder, dawai answers with a number and the folder's name, and then it's
//! closed. So that secret opens nothing else, and neither a window's nor an agent's brings a folder.
//!
//! None of it goes to the thread with the song: looking at a folder can take as long as its disk does.
use crate::messages;
use serde_json::{Map, Value};
use std::path::Path;

/// What a folder was picked for. It stays that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickFor {
    Browse,
    Exports,
    /// To keep songs in.
    SaveIn,
    /// It's a song, to be opened. On the disk that's a folder too.
    Song,
}

/// Why a picked folder isn't taken. There's no room in it for the folder's path, so none gets into what's said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CantPick {
    /// It's gone, it isn't a folder, or it can't be looked at.
    NotThere,
    WholeDisk,
    /// The home folder, or one that has it in it.
    Home,
    Library,
    /// It's the other app's, and nothing of ours may be written there.
    AnotherApp,
    /// It was picked as a song, and it's an ordinary folder.
    NotASong,
    /// It was picked to keep songs in, and it's a song's own folder, or in one.
    IsASong,
    /// It was picked to keep songs in, and dawai keeps its own files there.
    DawaisOwn,
}

impl CantPick {
    /// As messages.ts has them.
    pub(crate) fn word(self) -> &'static str {
        match self {
            CantPick::NotThere => "not_there",
            CantPick::WholeDisk => "whole_disk",
            CantPick::Home => "home",
            CantPick::Library => "library",
            CantPick::AnotherApp => "another_app",
            CantPick::NotASong => "not_a_song",
            CantPick::IsASong => "is_a_song",
            CantPick::DawaisOwn => "dawais_own",
        }
    }

    /// What's wrong and what to do, for a person.
    pub fn says(self) -> (&'static str, &'static str) {
        match self {
            CantPick::NotThere => (
                "dawai can't find that folder",
                "See whether it's still there, and choose it again",
            ),
            CantPick::WholeDisk => (
                "That's the Mac's whole disk, and the Mac would ask you about one place after another",
                "Choose a folder on it",
            ),
            CantPick::Home => (
                "That has your whole home folder in it, and the Mac would ask you about one place after another",
                "Choose a folder in it",
            ),
            CantPick::Library => (
                "That's in the Library folder, where the Mac and its apps keep their own files",
                "Choose another folder. iCloud Drive is fine",
            ),
            CantPick::AnotherApp => (
                "That folder belongs to another app on this Mac",
                "Choose another folder",
            ),
            CantPick::NotASong => (
                "There's no song in that folder",
                "Choose the song's own folder. Its name ends in .dawai",
            ),
            CantPick::IsASong => ("That folder is a song", "Choose the folder that it's in"),
            CantPick::DawaisOwn => (
                "That's where dawai keeps its own files",
                "Choose another folder",
            ),
        }
    }
}

type Takes = dyn Fn(PickFor, &Path) -> Result<(u64, String), CantPick> + Send + Sync;

/// The Mac app that dawai is in.
pub struct App {
    /// New each time dawai starts. It's only in the folder's `running.json`, and never given to a page.
    pub secret: String,
    /// Takes a folder or a song, and gives its number and what it's called. It's called on the connection's own thread.
    pub takes: Box<Takes>,
}

impl App {
    /// The answer to the app's one message. Nothing if it isn't about a folder.
    pub(crate) fn answers(&self, hello: &Map<String, Value>) -> Option<Vec<u8>> {
        let picked = hello.get("picked")?;
        let what = match picked.get("for")?.as_str()? {
            "browse" => PickFor::Browse,
            "exports" => PickFor::Exports,
            "save_in" => PickFor::SaveIn,
            "song" => PickFor::Song,
            _ => return None,
        };
        let path = Path::new(picked.get("path")?.as_str()?);
        Some(match (self.takes)(what, path) {
            Ok((number, name)) => messages::picked(what, number, &name),
            Err(why) => messages::not_picked(why),
        })
    }
}
