//! What dawai is told when it's started. Nothing has a built-in value, so a test that forgets one is refused, and never
//! lands in the real folder or on the real port, and is never heard.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use crate::{ports, songs};
use link::Door;
use speakers::Out;

const HOW: &str = "Start it with: dawai --stepped --data <folder> --agents-port <port> --window-port <port> --songs <folder>. Port 0 means any free one. It opens the song that was open last, or with --first-song our own first one. To open or make a certain song, give --song <its folder> and not --songs. A web page may only connect as the window if its address is given with --window-page <address>. It starts 24 dB quieter than the song, and Volume in the window turns it up. Only the owner's own app says --aloud, never a test. For tests there's also --test-song <number> and not --songs, and --time-for-sound <part>, from 0 to 1: then it warns that the Mac can't keep up as if only that part of the time were there.";
const HOW_TO_RENDER: &str = "Write: dawai render --first-song --to <file.wav>. For a small song for tests, put --test-song <number> in place of --first-song.";
const NO_WORD: &str = "it has to be told whether it may be heard: --stepped (no sound device), --muted (only silence) or --aloud (only for the owner's own app)";
const NOT_BOTH: &str = "--first-song and --test-song don't go together";

/// What Volume begins at, each time dawai starts, in dB from the song's own level. Nobody knows how loud the Mac is turned
/// up when someone presses Play for the first time, so no word can make it louder.
pub const QUIET: f32 = -24.0;

/// Words there were before Volume was in the window. An old command that has one still starts dawai, as quietly as any.
const GONE: [&str; 2] = ["--louder", "--full-level"];

#[derive(Debug)]
pub struct Launch {
    pub data: PathBuf,
    /// Where agents connect.
    pub agents_port: u16,
    /// Where the app's window connects.
    pub window_port: u16,
    /// The addresses of the web pages that may connect as the window.
    pub window_pages: Vec<String>,
    /// There's no sound device, and the song's clock only moves when it's told to, on standard input. With neither this nor
    /// `muted` it was started with `--aloud`: nobody is heard who didn't say so.
    pub stepped: bool,
    /// The sound device gets nothing but silence, whoever starts the song. Everything else is as usual, and it takes the same
    /// requests on standard input.
    pub muted: bool,
    /// It warns that the Mac can't keep up as if there were only this part of the time. For trying that warning. Nothing else
    /// goes by it.
    pub time_for_sound: Option<f64>,
    /// The first of the words it was given that doesn't do anything any more.
    pub gone: Option<&'static str>,
    pub opens: Opens,
}

/// The song it starts with. There's always one of these given.
#[derive(Debug, PartialEq, Eq)]
pub enum Opens {
    /// One that's kept in a folder, and saved there.
    Kept(songs::Asked),
    /// One of the built-in songs for tests. Nobody saves it.
    Test(u32),
}

impl Launch {
    /// What the sound device is given. It gets this loud during the silence before the
    /// first beat, so that's whole. Only the first second that's heard on a device is quieter.
    pub fn out(&self) -> Out {
        Out {
            db: QUIET,
            rises: Duration::ZERO,
            eases: Duration::from_secs(1),
            muted: self.muted,
        }
    }

    /// Whether it takes requests on standard input. The person's own dawai never does.
    pub fn listens(&self) -> bool {
        self.stepped || self.muted
    }

    /// For whoever starts it to read, if anything is heard.
    pub fn quieter(&self) -> Option<String> {
        if self.muted {
            return None;
        }
        Some(format!(
            "The sound starts {} dB quieter than the song, so the first Play isn't loud. To hear it louder, turn up Volume, at the bottom left of the window.",
            -QUIET
        ))
    }

    /// For whoever starts it with a word that did something once, whether or not anything is heard.
    pub fn gone(&self) -> Option<String> {
        let word = self.gone?;
        Some(format!(
            "{word} is gone: Volume, at the bottom left of the window, does that now."
        ))
    }
}

/// What to put in a file, and where. It opens no folder or port.
#[derive(Debug)]
pub struct Render {
    /// The number of a song for tests, or nothing for our own first song.
    pub test_song: Option<u32>,
    pub to: PathBuf,
}

pub fn read(words: impl IntoIterator<Item = OsString>) -> Result<Launch, String> {
    let (mut data, mut agents, mut window, mut test_song) = (None, None, None, None);
    let (mut songs, mut song) = (None, None);
    let (mut stepped, mut muted, mut aloud) = (false, false, false);
    let (mut first, mut pages) = (false, vec![]);
    let (mut gone, mut part) = (None, None);
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let name = word.to_string_lossy().into_owned();
        let place = match name.as_str() {
            "--data" => &mut data,
            "--agents-port" => &mut agents,
            "--window-port" => &mut window,
            "--songs" => &mut songs,
            "--song" => &mut song,
            "--test-song" => &mut test_song,
            "--time-for-sound" => &mut part,
            "--window-page" => {
                let mut page = None;
                take(&mut page, &name, words.next(), HOW)?;
                let page = page.unwrap_or_default().to_string_lossy().into_owned();
                Door::allows(&page).map_err(|why| format!("{why}. {HOW}"))?;
                pages.push(page);
                continue;
            }
            "--stepped" | "--muted" | "--aloud" | "--first-song" => {
                let asked = match name.as_str() {
                    "--stepped" => &mut stepped,
                    "--muted" => &mut muted,
                    "--aloud" => &mut aloud,
                    _ => &mut first,
                };
                if std::mem::replace(asked, true) {
                    return Err(format!("{name} is there twice. {HOW}"));
                }
                continue;
            }
            word if GONE.contains(&word) => {
                gone = gone.or_else(|| GONE.into_iter().find(|one| *one == word));
                continue;
            }
            _ => return Err(format!("it doesn't know \"{name}\". {HOW}")),
        };
        take(place, &name, words.next(), HOW)?;
    }
    let given = |value: Option<OsString>, name: &str| {
        value.ok_or_else(|| format!("{name} is missing. {HOW}"))
    };
    let data = given(data, "--data")?.into();
    let agents_port = port("--agents-port", given(agents, "--agents-port")?)?;
    let window_port = port("--window-port", given(window, "--window-port")?)?;
    if agents_port == window_port && agents_port != 0 {
        return Err(format!(
            "agents and the window can't both have port {agents_port}. Give them different ones."
        ));
    }
    let wrong = match (stepped, muted, aloud) {
        (true, true, _) => {
            Some("--stepped has no sound device, so there's nothing for --muted to keep silent")
        }
        (true, _, true) => Some("--stepped has no sound device, so --aloud can't be heard"),
        (_, true, true) => Some("--muted and --aloud don't go together"),
        (false, false, false) => Some(NO_WORD),
        (_, _, true) if test_song.is_some() => Some(
            "--test-song is for tests, and no test may be heard, so it doesn't go with --aloud",
        ),
        _ => None,
    };
    if let Some(why) = wrong {
        return Err(format!("{why}. {HOW}"));
    }
    let part = part.map(|part: OsString| {
        let number = part.to_str().and_then(|part| part.parse::<f64>().ok());
        let fits = number.filter(|part| *part > 0.0 && *part <= 1.0);
        fits.ok_or_else(|| format!("--time-for-sound takes a number over 0 and up to 1. {HOW}"))
    });
    Ok(Launch {
        data,
        agents_port,
        window_port,
        window_pages: pages,
        stepped,
        muted,
        time_for_sound: part.transpose()?,
        gone,
        opens: opens(songs, song, test_song, first)?,
    })
}

/// Exactly one of them, so that nobody works on a song that isn't saved without having asked for that.
fn opens(
    songs: Option<OsString>,
    song: Option<OsString>,
    test_song: Option<OsString>,
    first: bool,
) -> Result<Opens, String> {
    use songs::Asked;
    if first && songs.is_none() {
        let why = "--first-song needs --songs, the folder it goes in";
        return Err(format!("{why}. {HOW}"));
    }
    match (songs, song, test_song) {
        (Some(songs), None, None) if first => Ok(Opens::Kept(Asked::First(songs.into()))),
        (Some(songs), None, None) => Ok(Opens::Kept(Asked::Last(songs.into()))),
        (None, Some(song), None) => Ok(Opens::Kept(Asked::This(song.into()))),
        (None, None, Some(test)) => Ok(Opens::Test(number(test, HOW)?)),
        (None, None, None) => Err(format!("--songs is missing. {HOW}")),
        _ => Err(format!(
            "--songs, --song and --test-song don't go together. {HOW}"
        )),
    }
}

/// What comes after `dawai render`.
pub fn read_render(words: impl IntoIterator<Item = OsString>) -> Result<Render, String> {
    let (mut song, mut to, mut first) = (None, None, false);
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let name = word.to_string_lossy().into_owned();
        let place = match name.as_str() {
            "--test-song" => &mut song,
            "--to" => &mut to,
            "--first-song" if !first => {
                first = true;
                continue;
            }
            "--first-song" => return Err(format!("{name} is there twice. {HOW_TO_RENDER}")),
            _ => return Err(format!("it doesn't know \"{name}\". {HOW_TO_RENDER}")),
        };
        take(place, &name, words.next(), HOW_TO_RENDER)?;
    }
    let given = |value: Option<OsString>, name: &str| {
        value.ok_or_else(|| format!("{name} is missing. {HOW_TO_RENDER}"))
    };
    let test_song = match (first, song) {
        (true, None) => None,
        (true, Some(_)) => return Err(format!("{NOT_BOTH}. {HOW_TO_RENDER}")),
        (false, Some(song)) => Some(number(song, HOW_TO_RENDER)?),
        (false, None) => return Err(format!("no song is named. {HOW_TO_RENDER}")),
    };
    Ok(Render {
        test_song,
        to: given(to, "--to")?.into(),
    })
}

/// Puts what comes after a name in its place.
fn take(
    place: &mut Option<OsString>,
    name: &str,
    value: Option<OsString>,
    how: &str,
) -> Result<(), String> {
    let value = value
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("{name} has nothing after it. {how}"))?;
    match place.replace(value) {
        Some(_) => Err(format!("{name} is there twice. {how}")),
        None => Ok(()),
    }
}

fn number(value: OsString, how: &str) -> Result<u32, String> {
    let value = value.to_string_lossy();
    let wrong = |_| format!("--test-song should be a whole number, not \"{value}\". {how}");
    value.parse().map_err(wrong)
}

fn port(name: &str, value: OsString) -> Result<u16, String> {
    let value = value.to_string_lossy();
    let port = value.parse().map_err(|_| {
        format!("{name} should be a number from 0 to 65535, not \"{value}\". {HOW}")
    })?;
    ports::allowed(port)?;
    Ok(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &str) -> Result<Launch, String> {
        super::read(words.split(' ').map(OsString::from))
    }

    fn refused(words: &str) -> String {
        read(words).expect_err(words)
    }

    #[test]
    fn it_reads_the_folder_and_both_ports_in_any_order() {
        let launch = read("--window-port 0 --songs /c --data /a/b --agents-port 5001 --aloud");
        let launch = launch.expect("it's right");
        assert_eq!(launch.data, PathBuf::from("/a/b"));
        assert_eq!((launch.agents_port, launch.window_port), (5001, 0));
    }

    #[test]
    fn what_is_for_tests_is_only_there_when_its_asked_for() {
        let rest = "--data /a --agents-port 0 --window-port 0";
        let usual = read(&format!("{rest} --songs /b --aloud")).expect("it's right");
        let last = Opens::Kept(songs::Asked::Last("/b".into()));
        assert_eq!((usual.stepped, usual.opens), (false, last));
        let words = format!("--stepped --test-song 7 {rest}");
        let tests = read(&words).expect("it's right");
        assert_eq!((tests.stepped, tests.opens), (true, Opens::Test(7)));
        assert!(!usual.muted && !tests.muted);
        let words = format!("{rest} --muted --test-song 1");
        assert!(read(&words).expect("it's right").muted);
        assert_eq!(tests.data, PathBuf::from("/a"));
    }

    /// One that's forgotten is never a sound.
    #[test]
    fn it_has_to_be_told_whether_its_heard_and_only_once() {
        let rest = "--data /a --agents-port 0 --window-port 0";
        for (words, says) in [
            ("--songs /b", "it has to be told whether it may be heard"),
            ("--test-song 1", "it has to be told whether it may be heard"),
            (
                "--songs /b --stepped --muted",
                "nothing for --muted to keep silent",
            ),
            (
                "--songs /b --stepped --muted --aloud",
                "nothing for --muted to keep silent",
            ),
            ("--songs /b --stepped --aloud", "--aloud can't be heard"),
            ("--songs /b --muted --aloud", "don't go together"),
            ("--songs /b --aloud --aloud", "--aloud is there twice"),
            ("--test-song 1 --aloud", "no test may be heard"),
        ] {
            let why = refused(&format!("{rest} {words}"));
            assert!(why.contains(says), "{words}: {why}");
        }
    }

    /// What a test does from outside is never done to the person's own.
    #[test]
    fn it_only_listens_on_standard_input_when_its_stepped_or_muted() {
        let rest = "--data /a --agents-port 0 --window-port 0 --songs /b";
        for (word, listens) in [("--stepped", true), ("--muted", true), ("--aloud", false)] {
            let launch = read(&format!("{rest} {word}")).expect("it's right");
            assert_eq!(launch.listens(), listens, "{word}");
        }
    }

    #[test]
    fn it_has_to_be_told_which_song_and_only_one() {
        use songs::Asked;
        let rest = "--data /a --agents-port 0 --window-port 0 --stepped";
        for (words, asked) in [
            ("--songs /b", Asked::Last("/b".into())),
            ("--first-song --songs /b", Asked::First("/b".into())),
            ("--song /b/c", Asked::This("/b/c".into())),
        ] {
            let launch = read(&format!("{rest} {words}")).expect(words);
            assert_eq!(launch.opens, Opens::Kept(asked), "{words}");
        }
        assert!(refused(rest).starts_with("--songs is missing"));
        for (words, says) in [
            ("--songs /b --song /b/c", "don't go together"),
            ("--songs /b --test-song 1", "don't go together"),
            ("--song /b/c --test-song 1", "don't go together"),
            ("--first-song", "--first-song needs --songs"),
            ("--first-song --song /b/c", "--first-song needs --songs"),
            ("--songs /b --first-song --first-song", "is there twice"),
            ("--songs /b --songs /c", "is there twice"),
            ("--song", "--song has nothing after it"),
            ("--songs /b --time-for-sound 0", "over 0 and up to 1"),
        ] {
            let why = refused(&format!("{rest} {words}"));
            assert!(why.contains(says), "{words}: {why}");
        }
    }

    #[test]
    fn it_starts_quiet_whatever_its_told() {
        let silent = "--data /a --agents-port 0 --window-port 0 --songs /b --muted";
        let rest = &silent.replace("--muted", "--aloud");
        for (words, says) in [
            (rest.to_string(), None),
            (format!("{rest} --louder"), Some("--louder is gone: Volume")),
            (
                format!("--full-level {rest} --louder"),
                Some("--full-level is gone: Volume"),
            ),
        ] {
            let launch = read(&words).expect("it's right");
            let (rises, eases) = (Duration::ZERO, Duration::from_secs(1));
            assert_eq!(
                launch.out(),
                Out {
                    db: -24.0,
                    rises,
                    eases,
                    muted: false
                }
            );
            let said = launch.quieter().expect("it's heard");
            assert!(said.starts_with("The sound starts 24 dB quieter"), "{said}");
            assert!(said.contains("turn up Volume"), "{said}");
            let gone = launch.gone();
            assert_eq!(gone.is_some(), says.is_some());
            assert!(
                gone.unwrap_or_default()
                    .starts_with(says.unwrap_or_default())
            );
        }
        let muted = read(&format!("{silent} --louder")).expect("it's right");
        assert_eq!(muted.quieter(), None);
        assert!(muted.gone().is_some());
        // Up to the last step it's the same as what the owner hears.
        let usual = read(rest).expect("it's right").out();
        assert_eq!(
            muted.out(),
            Out {
                muted: true,
                ..usual
            }
        );
    }

    #[test]
    fn it_reads_what_to_render_and_where() {
        let read = |words: &str| read_render(words.split(' ').map(OsString::from));
        let render = read("--to /a/b.wav --test-song 3").expect("it's right");
        assert_eq!((render.test_song, render.to), (Some(3), "/a/b.wav".into()));
        let render = read("--first-song --to /a/b.wav").expect("it's right");
        assert_eq!((render.test_song, render.to), (None, "/a/b.wav".into()));
        for (words, says) in [
            (
                "--to /a.wav",
                "no song is named. Write: dawai render --first-song",
            ),
            ("--test-song 1", "--to is missing"),
            ("--test-song 1 --to", "--to has nothing after it"),
            ("--test-song x --to /a.wav", "should be a whole number"),
            ("--test-song 1 --test-song 2 --to /a", "is there twice"),
            ("--test-song 1 --first-song --to /a", "don't go together"),
            ("--first-song --first-song --to /a", "is there twice"),
            ("--data /a --test-song 1 --to /b", "doesn't know \"--data\""),
        ] {
            let why = read(words).expect_err(words);
            assert!(why.contains(says), "{words}: {why}");
        }
    }

    #[test]
    fn whatever_is_missing_is_named() {
        for name in ["--data", "--agents-port", "--window-port"] {
            let mut words = vec![];
            for (other, value) in [
                ("--data", "/a"),
                ("--agents-port", "0"),
                ("--window-port", "0"),
            ] {
                if other != name {
                    words.extend([other, value]);
                }
            }
            let why = refused(&words.join(" "));
            assert!(why.starts_with(&format!("{name} is missing")), "{why}");
        }
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        let rest = "--agents-port 0 --window-port 0";
        for (words, says) in [
            (
                format!("--data /a --data /b {rest}"),
                "--data is there twice",
            ),
            (format!("{rest} --data"), "--data has nothing after it"),
            (format!("--data  {rest}"), "--data has nothing after it"),
            (
                format!("--data /a {rest} --loud yes"),
                "doesn't know \"--loud\"",
            ),
            (
                "--data /a --agents-port 0 --window-port 65536".into(),
                "--window-port should be a number",
            ),
            (
                "--data /a --agents-port -1 --window-port 0".into(),
                "--agents-port should be a number",
            ),
            (
                "--data /a --agents-port 5000 --window-port 5000".into(),
                "can't both have port 5000",
            ),
            (
                format!("--data /a {rest} --stepped --stepped"),
                "--stepped is there twice",
            ),
            (
                format!("--data /a {rest} --muted --muted"),
                "--muted is there twice",
            ),
            (
                format!("--data /a {rest} --muted --stepped"),
                "--stepped has no sound device",
            ),
            (
                format!("--data /a {rest} --stepped --test-song -1"),
                "--test-song should be a whole number",
            ),
        ] {
            let why = refused(&words);
            assert!(why.contains(says), "{words}: {why}");
        }
    }

    /// Only the numbers are looked at here. Nothing is opened, so this can't touch the app that uses them.
    #[test]
    fn the_other_apps_ports_are_refused_for_agents_and_for_the_window() {
        for port in [8787, 4173] {
            for words in [
                format!("--data /a --agents-port {port} --window-port 0"),
                format!("--data /a --agents-port 0 --window-port {port}"),
            ] {
                let why = refused(&words);
                assert!(
                    why.contains(&format!("port {port} belongs to another app")),
                    "{why}"
                );
            }
        }
    }
}
