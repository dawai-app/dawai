//! What dawai is told when it's started. Nothing has a built-in value, so a test that forgets one is refused, and never
//! lands in the real folder or on the real port.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::ports;

const HOW: &str = "Start it with: dawai --data <folder> --agents-port <port> --window-port <port>. Port 0 means any free one.";

#[derive(Debug)]
pub struct Launch {
    pub data: PathBuf,
    /// Where agents connect.
    pub agents_port: u16,
    /// Where the app's window connects.
    pub window_port: u16,
}

pub fn read(words: impl IntoIterator<Item = OsString>) -> Result<Launch, String> {
    let (mut data, mut agents, mut window) = (None, None, None);
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        let name = word.to_string_lossy().into_owned();
        let place = match name.as_str() {
            "--data" => &mut data,
            "--agents-port" => &mut agents,
            "--window-port" => &mut window,
            _ => return Err(format!("it doesn't know \"{name}\". {HOW}")),
        };
        let value = words
            .next()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("{name} has nothing after it. {HOW}"))?;
        if place.replace(value).is_some() {
            return Err(format!("{name} is there twice. {HOW}"));
        }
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
    Ok(Launch {
        data,
        agents_port,
        window_port,
    })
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
        let launch = read("--window-port 0 --data /a/b --agents-port 5001").expect("it's right");
        assert_eq!(launch.data, PathBuf::from("/a/b"));
        assert_eq!((launch.agents_port, launch.window_port), (5001, 0));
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
