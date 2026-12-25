//! What a window wants of the other songs there are. The disk is slow, so whoever has the song does it elsewhere, and the answer
//! comes later. The rules are there too: here it's only read, and nobody waits for more than one thing at a time.
use serde_json::{Map, Value as Json};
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
            "open_song" => Some(name().map(OfSongs::Open)),
            "new_song" => Some(name().map(OfSongs::New)),
            _ => None,
        }
    }

    /// What's said once it has taken too long. `open`: the song that's open. The words are chief-designer-1's (#1003).
    pub(crate) fn too_slow(&self, open: &str) -> String {
        let stays = format!("The disk isn't answering, so “{open}” stays open.");
        match self {
            OfSongs::List => "The disk isn't answering, so dawai can't list your songs.".into(),
            OfSongs::Open(_) => stays,
            // It may just have been made.
            OfSongs::New(name) => format!("{stays} “{name}” may turn up in your songs later."),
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
    /// In whole sentences, for a person.
    Refused { wrong: String, is_name: bool },
}

pub struct SongsAnswer {
    pub(crate) line: u64,
    pub(crate) ask: u64,
    pub(crate) went: SongsWent,
}
