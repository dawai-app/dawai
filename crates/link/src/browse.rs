//! The folders that a person picked, with the sounds and songs in them, for the browser in a window. Each window has a connection
//! of its own for them. So nothing here goes to the thread with the song, or stands in front of anything that does, and it goes
//! on when another song is opened.
//!
//! The connection's own thread answers what's asked, and searches. A second one says what's new without being asked. Whoever has
//! the folders is behind [`Browses`]. There's no room for a path in anything it gives, so none can get into a message.
use crate::door::{Reads, next};
use crate::files::NotTaken;
use crate::inside::{self, FoundInside, NotInside, WantsInside};
use crate::line::Text;
use crate::picks::CantPick;
use crate::{Line, messages};
use serde_json::{Map, Value, json};
use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread;
use std::time::Duration;
use tungstenite::WebSocket;

/// How many sounds are in one answer, and how many can be on a screen.
pub const ROWS: usize = 200;
/// The longest message, and the longest text that's searched for.
const MOST: usize = 64 << 10;
const LONGEST: usize = 80;
/// Between two pieces of news.
const PAUSE: Duration = Duration::from_millis(100);

/// The list as it is now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    pub folders: Vec<ListedFolder>,
    /// Goes up whenever a song in them may have got another name.
    pub named: u64,
    /// What's wrong with the list, and what to do, for a person.
    pub trouble: Option<(&'static str, &'static str)>,
}

/// One that was picked, or the songs folder, which is always there.
#[derive(Clone, Debug, PartialEq)]
pub struct ListedFolder {
    pub number: u64,
    pub name: String,
    /// It's the songs folder.
    pub is_own: bool,
    /// Somebody picked it, maybe as well. Any other is only for a window that shows songs.
    pub is_picked: bool,
    pub is: FolderIs,
    /// What was in it when it was last read. Nothing if it wasn't yet, or can't be.
    pub has: Option<Has>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Has {
    pub sounds: usize,
    pub songs: usize,
    /// That were left out.
    pub links: usize,
    /// There are more sounds or songs, and they were left out.
    pub only_the_first: bool,
    /// Folders in it that weren't looked through, because they couldn't be or are too deep in it.
    pub left_out: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderIs {
    /// Not since dawai started.
    NotRead,
    /// Others are read first.
    Waiting,
    /// And they're all stuck.
    OthersHang,
    /// With so many sounds so far.
    Reading(usize),
    /// Nothing has come for a while, so the Mac may be asking the person something.
    Quiet(usize),
    NotAnswering,
    Read,
    Cant(CantRead),
}

/// Why a folder can't be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CantRead {
    Gone,
    NotAllowed,
    OnlyOnline,
    /// The disk gave up by itself.
    NotAnswering,
    /// Something is there now that wouldn't be taken if it were picked.
    MayNot(CantPick),
    Failed,
}

impl CantRead {
    /// As messages.ts has them.
    fn word(self) -> &'static str {
        match self {
            CantRead::Gone => "gone",
            CantRead::NotAllowed => "not_allowed",
            CantRead::OnlyOnline => "only_online",
            CantRead::NotAnswering => "not_answering",
            CantRead::MayNot(why) => why.word(),
            CantRead::Failed => "failed",
        }
    }
}

/// Which sounds are asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WantsSounds {
    /// Each word of it is in the sound's name or in that of the folder it lies in. Without any it's all of them.
    pub text: String,
    /// Only in this one of the picked folders.
    pub folder: Option<u64>,
    /// How many to leave out at the start.
    pub from: usize,
}

/// [`ROWS`] of them at most.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FoundSounds {
    pub sounds: Vec<FoundSound>,
    /// How many there are in all.
    pub all: usize,
    /// How many of the folders that were asked for weren't read since dawai started.
    pub not_read: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FoundSound {
    pub number: u64,
    pub name: String,
    /// The folder that was picked.
    pub folder: u64,
    /// The one in it where this lies, by a number and a name of its own. Nothing if it's right in the one that was picked.
    pub lies_in: Option<(u64, String)>,
    pub is_only_online: bool,
    /// In seconds, once it's known.
    pub length: Option<f64>,
}

/// A song in a picked folder. The same one can be in several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundSong {
    /// The one it has everywhere.
    pub number: u64,
    /// What its folder is called.
    pub name: String,
    /// As for a [`FoundSound`].
    pub folder: u64,
    pub lies_in: Option<(u64, String)>,
}

/// [`ROWS`] of them at most, and each once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoundSongs {
    pub songs: Vec<FoundSong>,
    /// How many there are in all.
    pub all: usize,
    /// How many of the folders weren't read since dawai started.
    pub not_read: usize,
}

/// Why nothing was done with a closed song, in words for a person, and what messages.ts has for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotDone {
    pub wrong: String,
    pub fix: Option<&'static str>,
    pub why: Option<&'static str>,
    pub field: Option<&'static str>,
}

/// Which folder's own rows are asked for: its songs, the folders right in it, and then its own sounds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WantsRows {
    /// One of the picked folders.
    pub folder: u64,
    /// The one in it that's meant. Without it, it's the picked one itself.
    pub within: Option<u64>,
    /// How many to leave out at the start.
    pub from: usize,
    /// Whether the window shows songs. Without that there are none, nor folders with nothing but songs.
    pub songs: bool,
}

/// [`ROWS`] of them at most, in this order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FoundRows {
    pub songs: Vec<FoundSong>,
    pub folders: Vec<InnerFolder>,
    pub sounds: Vec<FoundSound>,
    /// How many there are in all.
    pub all: usize,
}

/// A folder in a picked one. There's none without any sound or song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InnerFolder {
    pub number: u64,
    pub name: String,
    /// With all that's in the folders in it. While it's being read, those that were found so far.
    pub sounds: usize,
    pub songs: usize,
}

/// Whoever has the folders. Nothing here waits for a disk with sounds on it. `line` is the number of a window's connection.
pub trait Browses: Send + Sync {
    fn folders(&self) -> Listed;
    /// Reads this folder, unless it's being read. If the Mac didn't let dawai read it, only `again` tries once more. Says whether
    /// there's such a folder.
    fn reads(&self, folder: u64, again: bool) -> bool;
    /// Takes it out of the list. Nothing in it is touched. Says whether it was there.
    fn takes_out(&self, folder: u64) -> bool;
    /// Nothing if there's no such folder.
    fn finds(&self, wants: &WantsSounds) -> Option<FoundSounds>;
    /// Nothing if there's no such folder, or none like that in it.
    fn rows(&self, wants: &WantsRows) -> Option<FoundRows>;
    /// The songs in all of them whose name, or their folder's, has each word of this. Without any it's all of them.
    fn finds_songs(&self, text: &str) -> FoundSongs;
    /// Gives a song that's closed another name. It's done elsewhere, as long as its disk takes, and `then` is told.
    fn renames(&self, song: u64, name: String, then: Box<dyn FnOnce(Result<(), NotDone>) + Send>);
    /// Puts a song that's closed into the Mac's Bin, in the same way.
    fn bins(&self, song: u64, then: Box<dyn FnOnce(Result<(), NotDone>) + Send>);
    /// Shows a song in Finder, in the same way. The open one too.
    fn shows_song(&self, song: u64, then: Box<dyn FnOnce(Result<(), NotDone>) + Send>);
    /// Looks into a song that needn't be open. It's done elsewhere, as long as its disk takes, and `then` is told. Nothing in the song
    /// is changed.
    fn looks_inside(
        &self,
        wants: WantsInside,
        then: Box<dyn FnOnce(Result<FoundInside, NotInside>) + Send>,
    );
    /// These are on that window's screen now, in place of those before, and it wants to know how long they are.
    fn shows(&self, line: u64, sounds: Vec<u64>);
    /// What that window doesn't know yet of how long they are, in seconds. Each is given once.
    fn lengths(&self, line: u64) -> Vec<(u64, f64)>;
    /// Waits until something may be new since `seen`, which is 0 at first, and gives what to say next time.
    fn waits(&self, seen: u64) -> u64;
    /// That window's connection is over. Whoever waits is woken.
    fn leaves(&self, line: u64);
    /// The sound with this number, in a folder or in a song, to be used in the song that's open. Nothing if it isn't listed any more.
    /// It isn't opened yet.
    fn sound(&self, number: u64) -> Option<Box<dyn BringsSound>>;
}

/// A sound in a picked folder, or in another song, that comes into a song. Once this is gone, nobody reads it any more.
pub trait BringsSound: Send {
    /// Without where it is.
    fn name(&self) -> String;
    /// Waits for the next of it, but no longer than this. The first time it's opened.
    fn next(&mut self, within: Duration) -> Result<Coming, NotTaken>;
}

/// What comes of such a sound, in this order.
#[derive(Debug, PartialEq, Eq)]
pub enum Coming {
    /// Nothing yet.
    Waits,
    /// It's open, and so long.
    Begins(u64),
    Piece(Vec<u8>),
    End,
}

/// The connection is over, however its thread ends.
struct Leaves<'a> {
    to: &'a Line,
    line: u64,
    browses: &'a dyn Browses,
    is_over: Arc<AtomicBool>,
}

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        self.is_over.store(true, Relaxed);
        self.browses.leaves(self.line);
        self.to.cut();
    }
}

/// The rest of such a connection, once it has said hello with the right secret.
pub(crate) fn talk(
    mut socket: WebSocket<Reads>,
    to: &Line,
    line: u64,
    hello: &Map<String, Value>,
    browses: &Arc<dyn Browses>,
) -> Result<(), Box<dyn Error>> {
    socket.set_config(|config| {
        config.max_message_size = Some(MOST);
        config.max_frame_size = Some(MOST);
    });
    let is_over = Arc::<AtomicBool>::default();
    let _leaves = Leaves {
        to,
        line,
        browses: &**browses,
        is_over: is_over.clone(),
    };
    let (its, news) = (to.clone(), browses.clone());
    let shows_songs = hello.get("songs") == Some(&true.into());
    let tells = move || tells_news(&its, line, shows_songs, &*news, &is_over);
    let thread = thread::Builder::new().name("folders to a window".into());
    thread.spawn(tells)?;
    loop {
        let ask = next(&mut socket)?;
        let later = Later::of(to);
        if let Some(answer) = answers(&ask, line, shows_songs, &**browses, later)? {
            says(to, &answer).ok_or("it's too far behind")?;
        }
    }
}

fn says(to: &Line, message: &Value) -> Option<()> {
    let text = Text::new(messages::text(message).into());
    to.say(text).ok()
}

/// Says an answer that comes after others that were asked later. If nobody gives one, such as after a fault, it says that it failed.
struct Later {
    says: Box<dyn Fn(&Value) + Send>,
    /// What's said then, as long as there's no answer.
    failed: Option<Value>,
}

impl Later {
    fn of(to: &Line) -> Later {
        let to = to.clone();
        Later {
            says: Box::new(move |answer| {
                if says(&to, answer).is_none() {
                    to.cut();
                }
            }),
            failed: None,
        }
    }

    /// From here on there's an answer. `failed`: the one if nobody gives any.
    fn or(mut self, failed: Value) -> Later {
        self.failed = Some(failed);
        self
    }

    fn says(mut self, answer: &Value) {
        if self.failed.take().is_some() {
            (self.says)(answer);
        }
    }
}

impl Drop for Later {
    fn drop(&mut self) {
        if let Some(failed) = &self.failed {
            (self.says)(failed);
        }
    }
}

/// Answers whoever asked for something to be done with a song, once it is. `failed`: what it says if nobody gives an answer.
fn answers_done(
    later: Later,
    ask: u64,
    failed: &str,
) -> Box<dyn FnOnce(Result<(), NotDone>) + Send> {
    let failed = NotDone {
        wrong: failed.into(),
        fix: Some("Try again"),
        why: Some("failed"),
        field: None,
    };
    let later = later.or(not_done(ask, &failed));
    Box::new(move |went| {
        later.says(&match went {
            Ok(()) => json!({"is": "answer", "ask": ask}),
            Err(no) => not_done(ask, &no),
        });
    })
}

fn not_done(ask: u64, no: &NotDone) -> Value {
    let mut refused = messages::plain(ask, &no.wrong, no.fix);
    for (what, says) in [("why", no.why), ("field", no.field)] {
        if let Some(says) = says {
            refused[what] = says.into();
        }
    }
    refused
}

/// The list at once and whenever it's different, and lengths once they're known.
fn tells_news(
    to: &Line,
    line: u64,
    shows_songs: bool,
    browses: &dyn Browses,
    is_over: &AtomicBool,
) {
    let (mut seen, mut told) = (0, None);
    loop {
        seen = browses.waits(seen);
        if is_over.load(Relaxed) {
            return;
        }
        let listed = folders(&browses.folders(), shows_songs);
        let mut news = vec![];
        if told.as_ref() != Some(&listed) {
            news.push(listed.clone());
            told = Some(listed);
        }
        let known = browses.lengths(line);
        if !known.is_empty() {
            news.push(lengths(&known));
        }
        if news.is_empty() {
            continue;
        }
        if !news.iter().all(|one| says(to, one).is_some()) {
            return to.cut();
        }
        thread::sleep(PAUSE);
    }
}

/// Nothing if it's something that has no answer, or if that comes by `later`. An error is something that no window of ours says.
fn answers(
    ask: &Map<String, Value>,
    line: u64,
    shows_songs: bool,
    browses: &dyn Browses,
    later: Later,
) -> Result<Option<Value>, &'static str> {
    let is = ask.get("is").and_then(Value::as_str).unwrap_or_default();
    if is == "on_screen" {
        let sounds = ask.get("sounds").and_then(Value::as_array);
        let sounds = sounds.ok_or("it doesn't say which sounds")?.iter();
        let sounds = sounds.filter_map(Value::as_u64).take(ROWS);
        browses.shows(line, sounds.collect());
        return Ok(None);
    }
    let number = ask.get("ask").and_then(Value::as_u64);
    let number = number.ok_or("it can't be answered")?;
    let folder = ask.get("folder").and_then(Value::as_u64);
    let no = |wrong: &str, fix: &str| messages::plain(number, wrong, Some(fix));
    let gone = || {
        let mut no = no("That folder isn't in the list any more", "Add it again");
        no["why"] = "not_there".into();
        no
    };
    let went = |went: bool| match went {
        true => json!({"is": "answer", "ask": number}),
        false => gone(),
    };
    Ok(Some(match is {
        "open_folder" => went(folder.is_some_and(|folder| browses.reads(folder, false))),
        "look_again" => went(folder.is_some_and(|folder| browses.reads(folder, true))),
        "remove_folder" if folder.is_some_and(|folder| is_own(browses, folder)) => no(
            "Your songs folder always stays in the list",
            "Only folders you added can be removed",
        ),
        "remove_folder" => went(folder.is_some_and(|folder| browses.takes_out(folder))),
        "sounds" => {
            let text = match searched(ask) {
                Ok(text) => text,
                Err(wrong) => return Ok(Some(no(&wrong, "Use a few words"))),
            };
            if folder.is_none() && ask.contains_key("folder") {
                return Ok(Some(gone()));
            }
            let from = ask.get("from").and_then(Value::as_u64).unwrap_or(0);
            let wants = WantsSounds {
                text: text.into(),
                folder,
                from: usize::try_from(from).unwrap_or(usize::MAX),
            };
            match browses.finds(&wants) {
                Some(found) => sounds(number, &found),
                None => gone(),
            }
        }
        "find_songs" => match searched(ask) {
            Ok(text) => songs_found(number, &browses.finds_songs(text)),
            Err(wrong) => no(&wrong, "Use a few words"),
        },
        "rename_song" => {
            let song = ask.get("song").and_then(Value::as_u64);
            let name = ask.get("name").and_then(Value::as_str);
            let (Some(song), Some(name)) = (song, name) else {
                return Err("it doesn't say which song, or its new name");
            };
            let then = answers_done(later, number, "The song couldn't be renamed");
            browses.renames(song, name.into(), then);
            return Ok(None);
        }
        "bin_song" | "show_song" => {
            let song = ask.get("song").and_then(Value::as_u64);
            let song = song.ok_or("it doesn't say which song")?;
            match is {
                "bin_song" => {
                    let failed = "The song couldn't be moved to the Bin";
                    browses.bins(song, answers_done(later, number, failed));
                }
                _ => {
                    let failed = "Finder couldn't show the song";
                    browses.shows_song(song, answers_done(later, number, failed));
                }
            }
            return Ok(None);
        }
        "inside" => {
            let wants = WantsInside::read(ask);
            let wants = wants.ok_or("it doesn't say which song, or what of it")?;
            let later = later.or(inside::told(number, &Err(NotInside::failed())));
            let then = move |went| later.says(&inside::told(number, &went));
            browses.looks_inside(wants, Box::new(then));
            return Ok(None);
        }
        "rows" => {
            let Some(folder) = folder else {
                return Ok(Some(gone()));
            };
            let within = ask.get("in");
            let from = ask.get("from").and_then(Value::as_u64).unwrap_or(0);
            let wants = WantsRows {
                folder,
                within: within.and_then(Value::as_u64),
                from: usize::try_from(from).unwrap_or(usize::MAX),
                songs: shows_songs,
            };
            let makes_sense = within.is_none() || wants.within.is_some();
            let found = makes_sense.then(|| browses.rows(&wants)).flatten();
            match found {
                Some(found) => rows(number, &found, shows_songs),
                None if within.is_none() => gone(),
                None => {
                    let mut no = no("That folder isn't there now", "Look again");
                    no["why"] = "not_there".into();
                    no
                }
            }
        }
        _ => no(
            "dawai doesn't know that request about folders",
            "Quit dawai and open it again",
        ),
    }))
}

/// What's searched for, or what's wrong with it.
fn searched(ask: &Map<String, Value>) -> Result<&str, String> {
    let text = ask.get("for").and_then(Value::as_str).unwrap_or_default();
    let text = text.trim();
    match text.chars().count() > LONGEST {
        true => Err(format!(
            "A search can't be longer than {LONGEST} characters"
        )),
        false => Ok(text),
    }
}

fn is_own(browses: &dyn Browses, folder: u64) -> bool {
    let all = browses.folders().folders;
    all.iter().any(|one| one.number == folder && one.is_own)
}

/// `shows_songs`: whether the window does. Without that it's told nothing of them.
fn folders(listed: &Listed, shows_songs: bool) -> Value {
    let listed_here = listed.folders.iter();
    let listed_here = listed_here.filter(|one| one.is_picked || shows_songs);
    let each = listed_here.map(|one| {
        let mut folder = json!({"folder": one.number, "name": one.name});
        folder["how"] = match one.is {
            FolderIs::NotRead => "not_read",
            FolderIs::Waiting => "waiting",
            FolderIs::OthersHang => "others_hang",
            FolderIs::Reading(_) => "reading",
            FolderIs::Quiet(_) => "quiet",
            FolderIs::NotAnswering => "not_answering",
            FolderIs::Read => "read",
            FolderIs::Cant(_) => "cant",
        }
        .into();
        match one.is {
            FolderIs::Reading(so_far) | FolderIs::Quiet(so_far) => folder["so_far"] = so_far.into(),
            FolderIs::Cant(why) => folder["why"] = why.word().into(),
            _ => {}
        }
        if let Some(has) = &one.has {
            folder["sounds"] = has.sounds.into();
            if shows_songs {
                folder["songs"] = has.songs.into();
            }
            if has.links > 0 {
                folder["links"] = has.links.into();
            }
            if has.only_the_first {
                folder["only_the_first"] = true.into();
            }
            if has.left_out > 0 {
                folder["left_out"] = has.left_out.into();
            }
        }
        if shows_songs && one.is_own {
            folder["own"] = true.into();
        }
        folder
    });
    let mut all = json!({"is": "folders", "folders": each.collect::<Vec<_>>()});
    if shows_songs {
        all["named"] = listed.named.into();
    }
    if let Some((wrong, fix)) = listed.trouble {
        all["wrong"] = wrong.into();
        all["fix"] = fix.into();
    }
    all
}

fn sounds(ask: u64, found: &FoundSounds) -> Value {
    let each: Vec<Value> = found.sounds.iter().map(sound).collect();
    json!({"is": "sounds", "ask": ask, "sounds": each, "all": found.all, "not_read": found.not_read})
}

fn rows(ask: u64, found: &FoundRows, shows_songs: bool) -> Value {
    let folders = found.folders.iter().map(|one| {
        let mut folder = json!({"inner": one.number, "name": one.name, "sounds": one.sounds});
        if shows_songs {
            folder["songs"] = one.songs.into();
        }
        folder
    });
    let songs = found.songs.iter().map(song);
    let each = songs.chain(folders).chain(found.sounds.iter().map(sound));
    let each: Vec<Value> = each.collect();
    json!({"is": "rows", "ask": ask, "rows": each, "all": found.all})
}

fn songs_found(ask: u64, found: &FoundSongs) -> Value {
    let each: Vec<Value> = found.songs.iter().map(song).collect();
    json!({"is": "songs_found", "ask": ask, "songs": each, "all": found.all, "not_read": found.not_read})
}

fn song(one: &FoundSong) -> Value {
    let mut song = json!({"song": one.number, "name": one.name, "folder": one.folder});
    if let Some((number, name)) = &one.lies_in {
        song["in"] = json!({"id": number, "name": name});
    }
    song
}

fn sound(one: &FoundSound) -> Value {
    let mut sound = json!({"sound": one.number, "name": one.name, "folder": one.folder});
    if let Some((number, name)) = &one.lies_in {
        sound["in"] = json!({"id": number, "name": name});
    }
    if one.is_only_online {
        sound["only_online"] = true.into();
    }
    if let Some(length) = one.length {
        sound["length"] = length.into();
    }
    sound
}

fn lengths(known: &[(u64, f64)]) -> Value {
    let each = known.iter();
    let each = each.map(|(sound, length)| json!({"sound": sound, "length": length}));
    json!({"is": "lengths", "lengths": each.collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(name: &str) -> Value {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
        let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
        serde_json::from_str(&text.expect(name)).expect(name)
    }

    /// The songs folder.
    const OWN: u64 = 1 << 32;

    /// A window's answers that come later.
    type Came = Arc<std::sync::Mutex<Vec<Value>>>;

    fn later(came: &Came) -> Later {
        let came = came.clone();
        Later {
            says: Box::new(move |answer| came.lock().unwrap().push(answer.clone())),
            failed: None,
        }
    }

    /// Whoever asked for something, and what it says to that.
    #[derive(Default)]
    struct Pretend(std::sync::Mutex<Vec<String>>);

    impl Pretend {
        fn hears(&self, what: String) {
            self.0.lock().unwrap().push(what);
        }
    }

    impl Browses for Pretend {
        fn folders(&self) -> Listed {
            let folder = |number, name: &str, is, sounds: Option<usize>| ListedFolder {
                number,
                name: name.into(),
                is_own: false,
                is_picked: true,
                is,
                has: sounds.map(|sounds| Has {
                    sounds,
                    ..Has::default()
                }),
            };
            let mut folders = vec![
                folder(1, "Drums", FolderIs::Read, None),
                folder(3, "Loops", FolderIs::Reading(3200), None),
                folder(4, "Voices", FolderIs::Quiet(0), None),
                folder(5, "Drums", FolderIs::Cant(CantRead::NotAllowed), None),
                folder(6, "Stick", FolderIs::Cant(CantRead::Gone), None),
                folder(8, "Studio disk", FolderIs::NotAnswering, Some(12)),
                folder(9, "New", FolderIs::Waiting, None),
                folder(10, "Old", FolderIs::NotRead, None),
            ];
            folders[0].has = Some(Has {
                sounds: 50_000,
                songs: 0,
                links: 3,
                only_the_first: true,
                left_out: 1,
            });
            // No window hears of this one unless it shows songs.
            folders.insert(
                0,
                ListedFolder {
                    is_own: true,
                    is_picked: false,
                    ..folder(OWN, "dawai", FolderIs::Read, None)
                },
            );
            folders[0].has = Some(Has {
                songs: 12,
                ..Has::default()
            });
            Listed {
                folders,
                named: 2,
                trouble: None,
            }
        }
        fn reads(&self, folder: u64, again: bool) -> bool {
            self.hears(format!("reads {folder} {again}"));
            true
        }
        fn takes_out(&self, folder: u64) -> bool {
            self.hears(format!("takes out {folder}"));
            false
        }
        fn finds(&self, wants: &WantsSounds) -> Option<FoundSounds> {
            self.hears(format!("{wants:?}"));
            let sound = |number, name: &str, folder| FoundSound {
                number,
                name: name.into(),
                folder,
                lies_in: None,
                is_only_online: false,
                length: None,
            };
            let mut sounds = vec![
                sound(41, "Kick 2.wav", 1),
                sound(42, "Kick 2 soft.wav", 1),
                sound(57, "Kick 20.mp3", 3),
            ];
            sounds[0].length = Some(0.75);
            sounds[1].lies_in = Some((40, "Kicks".into()));
            sounds[2].lies_in = Some((56, "Kicks".into()));
            sounds[2].is_only_online = true;
            Some(FoundSounds {
                sounds,
                all: 3,
                not_read: 2,
            })
        }
        fn rows(&self, wants: &WantsRows) -> Option<FoundRows> {
            self.hears(format!("{wants:?}"));
            let lies_in = match wants.songs {
                true => (40, "Album".to_string()),
                false => (40, "Kicks".to_string()),
            };
            let rain = FoundSong {
                number: 12,
                name: "Rain".into(),
                folder: 1,
                lies_in: Some(lies_in.clone()),
            };
            Some(FoundRows {
                songs: wants.songs.then_some(rain).into_iter().collect(),
                folders: vec![InnerFolder {
                    number: 44,
                    name: "Soft".into(),
                    sounds: 36,
                    songs: 1,
                }],
                sounds: vec![FoundSound {
                    number: 42,
                    name: "Kick 2 soft.wav".into(),
                    folder: 1,
                    lies_in: Some(lies_in),
                    is_only_online: false,
                    length: None,
                }],
                all: 2 + usize::from(wants.songs),
            })
        }
        fn finds_songs(&self, text: &str) -> FoundSongs {
            self.hears(format!("songs {text:?}"));
            let song = |number, folder, lies_in| FoundSong {
                number,
                name: "Rain".into(),
                folder,
                lies_in,
            };
            FoundSongs {
                songs: vec![song(3, OWN, None), song(12, 1, Some((40, "Album".into())))],
                all: 2,
                not_read: 1,
            }
        }
        fn renames(
            &self,
            song: u64,
            name: String,
            then: Box<dyn FnOnce(Result<(), NotDone>) + Send>,
        ) {
            self.hears(format!("renames {song} {name:?}"));
            match &*name {
                "a fault" => drop(then),
                "Snow" => then(Ok(())),
                _ => then(Err(NotDone {
                    wrong: "“Rain” is open in another dawai. Quit that one, then rename it again."
                        .into(),
                    fix: None,
                    why: Some("in_use"),
                    field: None,
                })),
            }
        }
        fn bins(&self, song: u64, then: Box<dyn FnOnce(Result<(), NotDone>) + Send>) {
            self.hears(format!("bins {song}"));
            match song {
                12 => then(Ok(())),
                _ => drop(then),
            }
        }
        fn shows_song(&self, song: u64, then: Box<dyn FnOnce(Result<(), NotDone>) + Send>) {
            self.hears(format!("shows song {song}"));
            match song {
                12 => then(Ok(())),
                _ => drop(then),
            }
        }
        fn looks_inside(
            &self,
            wants: WantsInside,
            then: Box<dyn FnOnce(Result<FoundInside, NotInside>) + Send>,
        ) {
            self.hears(format!("{wants:?}"));
            match wants.version {
                None => then(Ok(FoundInside::default())),
                Some(_) => drop(then),
            }
        }
        fn shows(&self, line: u64, sounds: Vec<u64>) {
            self.hears(format!("{line} shows {sounds:?}"));
        }
        fn lengths(&self, _: u64) -> Vec<(u64, f64)> {
            vec![(42, 1.5)]
        }
        fn waits(&self, seen: u64) -> u64 {
            seen
        }
        fn leaves(&self, _: u64) {}
        fn sound(&self, _: u64) -> Option<Box<dyn BringsSound>> {
            None
        }
    }

    #[test]
    fn what_goes_over_it_is_as_in_the_examples() {
        let pretend = Pretend::default();
        let asks = |name: &str| {
            let ask = example(name);
            let ask = ask.as_object().unwrap();
            answers(ask, 9, false, &pretend, later(&Came::default())).expect(name)
        };
        assert_eq!(folders(&pretend.folders(), false), example("dawai-folders"));
        let nothing = Listed {
            folders: vec![],
            named: 0,
            trouble: Some((
                "The list of your folders was damaged, so dawai began without it",
                "Add your folders again",
            )),
        };
        assert_eq!(folders(&nothing, false), example("dawai-folders-wrong"));
        assert_eq!(lengths(&pretend.lengths(9)), example("dawai-lengths"));

        let done = |ask: u64| Some(json!({"is": "answer", "ask": ask}));
        assert_eq!(asks("window-open_folder"), done(1));
        assert_eq!(asks("window-look_again"), done(2));
        let gone = Some(example("dawai-refused-folder"));
        assert_eq!(asks("window-remove_folder"), gone);
        assert!(asks("window-sounds").is_some());
        let found = Some(example("dawai-sounds"));
        assert_eq!(asks("window-sounds-search"), found);
        assert!(asks("window-rows").is_some());
        assert_eq!(asks("window-rows-in"), Some(example("dawai-rows")));
        assert_eq!(asks("window-on_screen"), None);
        let heard = [
            "reads 3 false",
            "reads 4 true",
            "takes out 4",
            r#"WantsSounds { text: "", folder: Some(3), from: 200 }"#,
            r#"WantsSounds { text: "kick 2", folder: None, from: 0 }"#,
            "WantsRows { folder: 1, within: None, from: 200, songs: false }",
            "WantsRows { folder: 1, within: Some(40), from: 0, songs: false }",
            "9 shows [41, 42, 57]",
        ];
        assert_eq!(*pretend.0.lock().unwrap(), heard);
    }

    #[test]
    fn a_window_that_shows_songs_is_told_of_them() {
        let (pretend, came) = (Pretend::default(), Came::default());
        let asks = |ask: Value| {
            let ask = ask.as_object().unwrap();
            answers(ask, 9, true, &pretend, later(&came)).unwrap()
        };
        let all = folders(&pretend.folders(), true);
        let mut right = example("dawai-folders-songs");
        assert_eq!(all["folders"][0], right["folders"][0]);
        assert_eq!(all["named"], right["named"]);
        // One that's picked says how many songs it has too.
        assert_eq!(all["folders"][1]["songs"], 0);
        right["folders"] = all["folders"].clone();
        assert_eq!(all, right);

        let rows = asks(example("window-rows-in")).unwrap();
        assert_eq!(rows, example("dawai-rows-songs"));
        let found = asks(example("window-find_songs")).unwrap();
        assert_eq!(found, example("dawai-songs_found"));
        // It isn't picked, so it can't be taken out.
        let no = asks(json!({"is": "remove_folder", "ask": 1, "folder": OWN})).unwrap();
        assert_eq!((&no["is"], no.get("why")), (&json!("refused"), None));

        let mut rename = example("window-rename_song");
        assert_eq!(asks(rename.clone()), None);
        for name in ["Snow", "a fault"] {
            rename["name"] = name.into();
            assert_eq!(asks(rename.clone()), None);
        }
        let came = came.lock().unwrap();
        assert_eq!(came[0], example("dawai-refused-rename-song"));
        assert_eq!(came[1], json!({"is": "answer", "ask": 9}));
        assert_eq!((&came[2]["why"], came.len()), (&json!("failed"), 3));
        let heard = [
            "WantsRows { folder: 1, within: Some(40), from: 0, songs: true }",
            "songs \"rain\"",
            "renames 12 \"Rain at night\"",
            "renames 12 \"Snow\"",
            "renames 12 \"a fault\"",
        ];
        assert_eq!(*pretend.0.lock().unwrap(), heard);
    }

    #[test]
    fn a_song_goes_to_the_bin_or_is_shown_by_its_number_alone() {
        let (pretend, came) = (Pretend::default(), Came::default());
        for name in ["window-bin_song", "window-show_song"] {
            let mut ask = example(name);
            for song in [12, 3] {
                ask["song"] = song.into();
                let said = answers(ask.as_object().unwrap(), 9, true, &pretend, later(&came));
                assert_eq!(said, Ok(None));
            }
            let came = std::mem::take(&mut *came.lock().unwrap());
            assert_eq!(came[0], json!({"is": "answer", "ask": ask["ask"]}));
            let is = (&came[1]["is"], &came[1]["why"], came.len());
            assert_eq!(is, (&json!("refused"), &json!("failed"), 2));
        }
        let heard = ["bins 12", "bins 3", "shows song 12", "shows song 3"];
        assert_eq!(*pretend.0.lock().unwrap(), heard);
    }

    #[test]
    fn whoever_asks_whats_inside_a_song_hears_of_it_later() {
        let (pretend, came) = (Pretend::default(), Came::default());
        let asks = |name: &str| {
            let ask = example(name);
            let ask = ask.as_object().unwrap();
            assert_eq!(answers(ask, 9, true, &pretend, later(&came)), Ok(None));
        };
        asks("window-inside");
        asks("window-inside-version");
        let came = came.lock().unwrap();
        assert_eq!(
            (&came[0]["is"], &came[0]["ask"]),
            (&json!("inside"), &json!(10))
        );
        // Nobody answered, and it's said all the same.
        assert_eq!(
            (&came[1]["why"], &came[1]["ask"]),
            (&json!("failed"), &json!(11))
        );
        assert_eq!(came.len(), 2);
        let heard = [
            "WantsInside { song: 12, version: None, from: 0 }",
            "WantsInside { song: 12, version: Some(2), from: 200 }",
        ];
        assert_eq!(*pretend.0.lock().unwrap(), heard);
        let no = json!({"is": "inside", "ask": 1, "song": "Rain"});
        let no = answers(
            no.as_object().unwrap(),
            9,
            true,
            &pretend,
            later(&Came::default()),
        );
        assert!(no.is_err());
    }

    #[test]
    fn what_makes_no_sense_reaches_nobody() {
        let pretend = Pretend::default();
        let asks = |ask: Value| {
            let ask = ask.as_object().unwrap();
            answers(ask, 9, true, &pretend, later(&Came::default()))
        };
        for unknown in [
            json!({"is": "sounds", "ask": 1, "for": "x".repeat(81)}),
            json!({"is": "find_songs", "ask": 1, "for": "x".repeat(81)}),
            json!({"is": "sounds", "ask": 1, "folder": "3"}),
            json!({"is": "rows", "ask": 1}),
            json!({"is": "rows", "ask": 1, "folder": 1, "in": "Kicks"}),
            json!({"is": "open_folder", "ask": 1, "folder": "/x"}),
            json!({"is": "play", "ask": 1}),
        ] {
            let refused = asks(unknown).unwrap().unwrap();
            assert_eq!(refused["is"], "refused");
        }
        assert!(asks(json!({"is": "open_folder", "folder": 1})).is_err());
        assert!(asks(json!({"is": "on_screen"})).is_err());
        assert!(asks(json!({"is": "rename_song", "ask": 1, "song": 3})).is_err());
        for is in ["bin_song", "show_song"] {
            assert!(asks(json!({"is": is, "ask": 1, "song": "/songs/Rain.dawai"})).is_err());
            assert!(asks(json!({"is": is, "song": 3})).is_err());
        }
        assert!(pretend.0.lock().unwrap().is_empty());
    }
}
