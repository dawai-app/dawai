//! dawai starts with no window or sound device, in a folder and on ports it's given, and stops cleanly.
//!
//! Every folder here is made for the test, and so is the home folder. Nothing opens the other app's folders or ports.

mod common;

use std::fs;
use std::io::pipe;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use common::{Dawai, Place, both, refused, send, until};

fn answers(port: u16) -> bool {
    TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok()
}

/// Tries another address of this same computer, which a port opened for everyone would answer on.
fn others_can_reach(port: u16) -> bool {
    let other = if cfg!(target_os = "macos") {
        // A Mac has only one address of its own, so this is the one others would use. Asking which it is sends nothing.
        let ask = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).expect("a port");
        if ask.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).is_err() {
            return false; // it isn't on any network
        }
        ask.local_addr().expect("its address").ip()
    } else {
        Ipv4Addr::new(127, 0, 0, 2).into()
    };
    let other = SocketAddr::new(other, port);
    TcpStream::connect_timeout(&other, Duration::from_secs(1)).is_ok()
}

/// Everything in it. Links aren't followed.
fn all(place: &Place) -> Vec<PathBuf> {
    let mut all = vec![];
    let mut to_go = vec![place.at("")];
    while let Some(folder) = to_go.pop() {
        for found in fs::read_dir(folder).expect("a folder") {
            let found = found.expect("it's there");
            if found.file_type().expect("it's there").is_dir() {
                to_go.push(found.path());
            }
            all.push(found.path());
        }
    }
    all.sort();
    all
}

#[test]
fn two_run_side_by_side_and_one_stops_and_starts_again() {
    // Between stopping and starting again, any program on this computer could be given a port that's just been let go.
    // That's rare, so three times in a row is a fault of ours.
    let went = (0..3).any(|_| {
        let place = Place::new();
        let mut one = Dawai::start(&place, "one", (0, 0));
        let mut two = Dawai::start(&place, "two", (0, 0));
        let ports = [one.agents, one.window, two.agents, two.window];
        for (i, port) in ports.iter().enumerate() {
            assert!(!ports[..i].contains(port), "{ports:?}");
            assert!(answers(*port), "{port}");
        }

        // Someone is still connected when it stops.
        let _connected = TcpStream::connect((Ipv4Addr::LOCALHOST, one.agents)).expect("it answers");
        one.stops("TERM");
        assert!(two.is_running());
        assert!(answers(two.agents) && answers(two.window));

        let again = both(&place.at("one"), (one.agents, one.window));
        let Ok(mut again) = Dawai::try_start(&place, &again) else {
            return false;
        };
        // Without the agents' port it starts all the same, and says 0.
        if again.agents == 0 {
            return false;
        }
        assert_eq!((again.agents, again.window), (one.agents, one.window));
        assert!(!others_can_reach(again.agents) && !others_can_reach(again.window));
        assert!(two.is_running());
        again.stops("TERM");
        two.stops("TERM");
        true
    });
    assert!(went, "it couldn't start again on the ports it had");
}

#[test]
fn it_stops_however_the_system_asks() {
    let place = Place::new();
    for signal in ["TERM", "INT"] {
        Dawai::start(&place, "data", (0, 0)).stops(signal);
    }
}

/// The system sends HUP when the terminal closes.
#[test]
fn it_plays_on_when_the_terminal_its_started_from_closes() {
    let place = Place::new();
    let mut dawai = Dawai::start(&place, "data", (0, 0));
    assert!(send("HUP", dawai.child.id()));
    // Long enough for it to have stopped, if it was going to.
    std::thread::sleep(Duration::from_millis(200));
    assert!(dawai.is_running());
    assert!(answers(dawai.agents) && answers(dawai.window));
    dawai.stops("TERM");
}

#[test]
fn only_this_computer_can_reach_it() {
    let place = Place::new();
    let dawai = Dawai::start(&place, "data", (0, 0));
    assert!(!others_can_reach(dawai.agents) && !others_can_reach(dawai.window));
}

#[test]
fn without_the_windows_port_it_doesnt_start_and_the_folder_is_free_again() {
    let place = Place::new();
    for whose in [Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED] {
        let held = TcpListener::bind((whose, 0)).expect("a port");
        let taken = held.local_addr().expect("its number").port();
        let why = refused(&place, &both(&place.at("data"), (0, taken)));
        let says = format!("port {taken} is taken by another program");
        assert!(why.contains(&says), "{why}");
    }
    Dawai::start(&place, "data", (0, 0)).stops("TERM");
}

/// The music matters more than agents do.
#[test]
fn without_the_agents_port_it_starts_and_says_why_they_cant_connect() {
    let place = Place::new();
    for whose in [Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED] {
        let held = TcpListener::bind((whose, 0)).expect("a port");
        let taken = held.local_addr().expect("its number").port();
        let mut dawai = Dawai::start(&place, "data", (taken, 0));
        let says = format!(
            "port {taken} is taken by another program. Quit that program, then quit dawai and open it again."
        );
        // For whoever started it, and for a window that's opened later.
        let running = fs::read_to_string(place.at("data/running.json")).expect("it's there");
        for said in [&dawai.said, &running] {
            let said: serde_json::Value = serde_json::from_str(said).expect("JSON");
            assert!(said["agents_port"].is_null());
            assert_eq!(said["no_agents"], says.as_str());
        }
        assert!(answers(dawai.window));
        dawai.stops("TERM");
    }
}

#[test]
fn the_other_apps_ports_are_refused_before_anything_is_made() {
    let place = Place::new();
    for ports in [(8787, 0), (0, 8787), (4173, 0), (0, 4173)] {
        let why = refused(&place, &both(&place.at("data"), ports));
        assert!(why.contains("belongs to another app"), "{why}");
        assert!(all(&place).is_empty());
    }
}

#[test]
fn the_other_apps_folders_are_refused_however_theyre_written() {
    for name in [".dawai", "dawai-safe-copies"] {
        for its_there in [true, false] {
            let place = Place::new();
            let at = |path: &str| place.at(path);
            if its_there {
                fs::create_dir(at(name)).expect("a folder");
            }
            fs::create_dir(at("other")).expect("a folder");
            symlink(at(name), at("link")).expect("a link");
            symlink(format!("../{name}/in"), at("other/near")).expect("a link");
            symlink("link", at("link-to-link")).expect("a link");
            let before = all(&place);
            for path in [
                name.to_string(),
                format!("{name}/"),
                format!("{name}/in/side"),
                format!("other/../{name}"),
                format!("not-there/../{name}"),
                format!("./{name}/."),
                name.to_uppercase(),
                "link".into(),
                "link/in/side".into(),
                "link-to-link".into(),
                "other/near".into(),
                "other/near/../deeper".into(),
            ] {
                // In full, and from where it's started.
                for path in [at(&path), path.into()] {
                    let why = refused(&place, &both(&path, (0, 0)));
                    assert!(why.contains("belongs to another app"), "{path:?}: {why}");
                    assert_eq!(all(&place), before, "{path:?} made something");
                }
            }
        }
    }
}

/// The other app's folder may itself be a link to where its data really is.
#[test]
fn where_the_other_apps_folder_leads_is_refused_too() {
    for its_there in [true, false] {
        let place = Place::new();
        if its_there {
            fs::create_dir(place.at("disk")).expect("a folder");
        }
        symlink("disk", place.at(".dawai")).expect("a link");
        let before = all(&place);
        let mut paths = vec!["disk", "disk/in/side"];
        // On a Mac's disk, capitals make no difference.
        if place.at("DISK").exists() {
            paths.extend(["DISK", "DISK/in/side"]);
        }
        for path in paths {
            let why = refused(&place, &both(&place.at(path), (0, 0)));
            assert!(why.contains("belongs to another app"), "{path}: {why}");
            assert_eq!(all(&place), before);
        }
    }
}

#[test]
fn a_folder_with_nearly_the_same_name_is_fine() {
    let place = Place::new();
    fs::create_dir(place.at(".dawai")).expect("a folder");
    symlink(place.at("somewhere/new"), place.at("link")).expect("a link");
    for path in ["Song.dawai", ".dawai2", ".dawai/../beside", "link"] {
        Dawai::start(&place, path, (0, 0)).stops("TERM");
    }
    // At the end of the link, not in its place.
    assert!(place.at("somewhere/new").is_dir());
    assert!(place.at("link").is_symlink());
}

#[test]
fn links_that_go_round_in_a_circle_are_refused() {
    let place = Place::new();
    symlink("b", place.at("a")).expect("a link");
    symlink("a", place.at("b")).expect("a link");
    let why = refused(&place, &both(&place.at("a"), (0, 0)));
    assert!(why.contains("round in a circle"), "{why}");
}

#[test]
fn a_second_one_on_the_same_folder_is_refused_and_told_where_the_first_is() {
    let place = Place::new();
    let mut first = Dawai::start(&place, "data", (0, 0));
    symlink("data", place.at("link")).expect("a link");
    for path in ["data", "link", "data/../data"] {
        let why = refused(&place, &both(&place.at(path), (0, 0)));
        assert!(why.contains("another dawai is already using"), "{why}");
        let file = place.at("data/running.json");
        assert!(why.contains(&*file.to_string_lossy()), "{why}");
        // Being refused didn't spoil it for whoever looks there next.
        assert!(first.said_in(&fs::read_to_string(file).expect("it's there")));
    }
    first.stops("TERM");
}

#[test]
fn what_it_said_is_in_the_folder_while_it_runs_and_only_this_user_can_read_it() {
    let place = Place::new();
    let file = place.at("data/running.json");
    fs::create_dir(place.at("data")).expect("a folder");
    fs::write(&file, "x".repeat(1000)).expect("a file");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).expect("it's ours");

    let mut dawai = Dawai::start(&place, "data", (0, 0));
    let said = fs::read_to_string(&file).expect("it's there");
    assert!(dawai.said_in(&said));
    // With this a window that finds it still running can quit it.
    let said: serde_json::Value = serde_json::from_str(&said).expect("JSON");
    assert_eq!(said["pid"], dawai.child.id());
    let mode = fs::metadata(&file)
        .expect("it's there")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    dawai.stops("TERM");
    assert_eq!(fs::read_to_string(&file).expect("it's there"), "");
}

#[test]
fn it_doesnt_write_through_a_link_in_its_folder() {
    let place = Place::new();
    fs::create_dir(place.at("data")).expect("a folder");
    fs::write(place.at("theirs"), "theirs").expect("a file");
    symlink("../theirs", place.at("data/running.json")).expect("a link");
    let why = refused(&place, &both(&place.at("data"), (0, 0)));
    assert!(why.contains("is a link"), "{why}");
    let theirs = fs::read_to_string(place.at("theirs")).expect("it's there");
    assert_eq!(theirs, "theirs");
}

/// The window crashed, or whoever started dawai is gone. The music has to play on.
#[test]
fn it_runs_and_stops_when_nobody_can_hear_it() {
    let place = Place::new();
    let deaf = |ports| {
        let (_, out) = pipe().expect("a pipe");
        let (_, err) = pipe().expect("a pipe");
        let mut command = place.command(&both(&place.at("data"), ports));
        command.stdin(Stdio::null()).stdout(out).stderr(err);
        command.spawn().expect("it starts")
    };
    let mut dawai = Dawai::of(deaf((0, 0)));
    until("it's ready", || {
        assert!(dawai.is_running(), "it ended");
        let said = fs::read_to_string(place.at("data/running.json")).unwrap_or_default();
        said.ends_with('\n') && dawai.hears(&said)
    });
    assert!(answers(dawai.agents) && answers(dawai.window));
    dawai.stops("TERM");

    let refused = deaf((8787, 0)).wait().expect("it ends");
    assert_eq!(refused.code(), Some(2));
}

#[test]
fn after_a_crash_the_folder_is_free() {
    let place = Place::new();
    Dawai::start(&place, "data", (0, 0)).dies();
    let mut second = Dawai::start(&place, "data", (0, 0));
    let said = fs::read_to_string(place.at("data/running.json")).expect("it's there");
    assert!(second.said_in(&said), "{said}");
    second.stops("TERM");
}

#[test]
fn as_a_helper_it_takes_no_folder_whatever_else_its_told() {
    let place = Place::new();
    let mut words = both(&place.at("data"), (0, 0));
    words.insert(0, "run-players".into());
    let helper = place
        .command(&words)
        .stdin(Stdio::null())
        .output()
        .expect("it starts");
    assert_eq!(String::from_utf8_lossy(&helper.stdout), "ready\n");
    assert!(helper.status.success());
    assert!(all(&place).is_empty());
}
