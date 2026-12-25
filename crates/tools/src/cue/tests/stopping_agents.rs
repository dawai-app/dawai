//! What `stop_agents` says, to whoever asks for it and to the others.
use super::*;
use stage::{Long, Loops};

const BAR: i64 = 3_840;

/// Everything before the words that are always there.
fn stops(song: &mut Pretend) -> String {
    let said = song.cues(json!({"do": [{"stop_agents": true}]}));
    let lock = "What agents ask for from now on counts as always, so if the person asked you to stop, don't ask for more until they want you to go on.";
    let rest = said.strip_suffix(lock).unwrap_or_else(|| panic!("{said}"));
    rest.trim_end().into()
}

impl Pretend {
    fn has_asked(&mut self, act: Act, name: &str, when: When) -> u64 {
        let ask = Ask::agent(by(name)).at(when);
        self.cue("it", vec![act], ask).unwrap().number
    }

    /// Another cutoff, which waits for the next bar.
    fn sets_cutoff(&mut self, to: f64, name: &str) -> u64 {
        let step = Step::set(self.song.filter, "set.cutoff", to);
        let ask = Ask::agent(by(name)).at(When::Bar);
        self.edit(vec![step], ask).unwrap().unwrap().number
    }

    fn ramps(&mut self, name: &str) {
        let act = Act::Ramp {
            node: self.song.filter,
            setting: "cutoff".into(),
            to: 4_000.0,
            over: Long::Bars(4),
        };
        self.has_asked(act, name, When::Now);
    }
}

#[test]
fn it_counts_what_ended_and_says_what_goes_on() {
    let mut song = playing();
    let says = "Agents had nothing running. The song plays on.";
    assert_eq!(stops(&mut song), says);

    song.ramps("Fern");
    assert_eq!(stops(&mut song), "Stopped 1 ramp. The song plays on.");

    let launch = Act::Launch {
        clip: song.song.idea,
    };
    song.has_asked(launch, "Fern", When::Now);
    song.ramps("Fern");
    song.sets_cutoff(300.0, "Fern");
    song.sets_cutoff(400.0, "me");
    song.has_asked(Act::Stop, "Fern", When::Bar);
    let said = stops(&mut song);
    let newest = song.stage().song().since(0).next_back().unwrap().number;
    let says = format!(
        "Stopped 1 ramp and cancelled 3 changes. In the song that's one change, #{newest}. The song plays on. Clips keep playing."
    );
    assert_eq!(said, says);
    assert_eq!(song.waits(), 0);

    let bars = Loops::These {
        from: Ticks(0),
        to: Ticks(2 * BAR),
    };
    song.has_asked(Act::Loop(bars), "Fern", When::Now);
    let says = "Agents had nothing running. The song plays on. Clips keep playing, and bars 1-2 keep looping.";
    assert_eq!(stops(&mut song), says);
}

#[test]
fn a_song_that_nobody_asked_to_hear_stops_too() {
    let mut song = playing();
    song.is_wanted = false;
    song.ramps("Fern");
    let says = "Stopped 1 ramp. Stopped the song too. It was playing with the sound off.";
    assert_eq!(stops(&mut song), says);
    assert!(!song.stage().is_playing());
    song.song.made.stage.play();
    let says = "Stopped the song. It was playing with the sound off.";
    assert_eq!(stops(&mut song), says);
}

#[test]
fn it_names_what_stays_for_a_person() {
    let mut song = playing();
    let clip = song
        .song
        .made
        .stage
        .make_steps(|song| song.new_id(Kind::Clip));
    let fields = [
        ("in", song.song.bass.into()),
        ("name", "New".into()),
        ("loop", song::Value::Time(Ticks(BAR))),
        ("from", song::Value::Time(Ticks(0))),
        ("at", song::Value::Time(Ticks(40 * BAR))),
        ("for", song::Value::Time(Ticks(BAR))),
    ];
    let steps = vec![
        Step::make(clip, fields),
        Step::set(song.song.energy, "on", false),
    ];
    let made = song.edit(steps, Ask::agent(by("Fern")).at(When::Bar));
    let made = made.unwrap().unwrap().number;
    // By itself another name would land at once.
    let named = vec![
        Step::set(clip, "name", "Newer"),
        Step::set(song.song.filter, "on", false),
    ];
    let mine = song.edit(named, Ask::person(by("person")).at(When::FourBars));
    mine.unwrap();
    song.sets_cutoff(300.0, "Fern");
    let said = stops(&mut song);
    let says = format!("1 change stays, because a later edit or cue builds on it: #{made}.");
    assert!(said.ends_with(&says), "{said}");
    assert!(said.starts_with("Cancelled 1 change. "), "{said}");
}

#[test]
fn another_agent_is_told_what_of_its_own_ended_and_by_whom() {
    let mut song = playing();
    song.ramps("me");
    let mine = song.sets_cutoff(300.0, "me");
    song.sets_cutoff(400.0, "Fern");
    let person = by("person");
    song.stop_agents(person).unwrap();
    let who = who("me");
    let fields = Map::new();
    let mut call = Call {
        by: &who,
        name: "Juniper",
        is_new: false,
        fields: &fields,
        here: &[],
        dawai: &mut song,
    };
    let said = news(&mut call);
    let says = format!(
        "stopped all agents. Of yours: #{mine} won't happen; 1 ramp ended where it was. Don't ask for it again until the person wants you to go on."
    );
    assert!(said.contains(&says), "{said}");
    assert_eq!(said.matches("won't").count(), 1, "{said}");
}
