//! What another agent removes at a later bar is still heard until then, so `cue` still finds it by its name.
use super::*;

impl Pretend {
    /// Fern's removal of this waits for bar 9.
    fn is_removed_later(&mut self, what: Id) {
        let ask = Ask::agent(by("Fern")).at(When::AtBar(9));
        let asked = self.song.made.stage.edit(vec![Step::Remove(what)], ask);
        assert!(asked.unwrap().unwrap().waiting.is_some());
        assert!(self.stage().song().records().get(what).is_none());
    }

    fn does_now(&mut self, what: Value) -> String {
        self.cues(json!({"do": [what], "when": "now"}))
    }

    fn plays(&self, track: Id) -> OnTrack {
        let mut all = self.stage().tracks().into_iter();
        all.find(|line| line.track == track).unwrap().plays
    }
}

#[test]
fn a_track_is_stopped_soloed_and_given_back_by_its_name() {
    let mut song = playing();
    let bass = song.song.bass;
    song.is_removed_later(bass);

    let said = song.does_now(json!({"stop": "bass"}));
    assert!(said.contains(" is done: stop Bass."), "{said}");
    assert!(matches!(song.plays(bass), OnTrack::Nothing { .. }));
    let said = song.does_now(json!({"stop": "bass"}));
    assert_eq!(said, "Bass is stopped already, so nothing was done.");
    let said = song.does_now(json!({"back": "bass"}));
    assert!(said.contains(" is done: give Bass back"), "{said}");
    assert_eq!(song.plays(bass), OnTrack::Timeline);

    let said = song.does_now(json!({"solo": "bass"}));
    assert!(
        said.contains("Soloed now: Bass by Juniper (you)."),
        "{said}"
    );
    assert_eq!(song.stage().heard_alone(), [bass]);
    let said = song.does_now(json!({"unsolo": "bass"}));
    assert!(said.contains(" is done: unsolo Bass."), "{said}");
    assert_eq!(song.stage().heard_alone(), []);
}

#[test]
fn a_knob_is_given_back_by_its_name() {
    let mut song = playing();
    let (bass, filter) = (song.song.bass, song.song.filter);
    let ramp = json!({"ramp": "bass/filter.cutoff", "to": "500 Hz", "over": "1 bar"});
    let said = song.does_now(ramp);
    assert!(said.contains(" is done"), "{said}");
    song.is_removed_later(bass);
    let said = song.does_now(json!({"back": "bass/filter.cutoff"}));
    assert!(said.contains("give Bass/Filter.cutoff back"), "{said}");
    let settings = song.stage().settings();
    assert!(settings.iter().all(|line| line.node != filter));
}

#[test]
fn a_new_thing_with_the_name_is_the_one_thats_meant() {
    let mut song = playing();
    let old = song.song.bass;
    song.is_removed_later(old);
    let new = song.song.made.track("Bass", 4.0);
    let said = song.does_now(json!({"stop": "bass"}));
    assert!(said.contains(" is done: stop Bass."), "{said}");
    assert!(matches!(song.plays(new), OnTrack::Nothing { .. }));
    // The old one goes by its id now, also in the reply.
    let said = song.does_now(json!({"solo": old.to_string()}));
    assert!(said.contains(&format!("solo {old}.")), "{said}");
    assert_eq!(song.stage().heard_alone(), [old]);
}

#[test]
fn what_would_start_it_or_isnt_there_is_refused_as_before() {
    let mut song = playing();
    let bass = song.song.bass;
    let nothing = song.does_now(json!({"stop": "tuba"}));
    song.is_removed_later(bass);
    for what in [json!({"launch": "bass/idea"}), json!({"stop": "tuba"})] {
        let said = song.does_now(what);
        assert!(said.starts_with("There's nothing called"), "{said}");
    }
    assert!(nothing.starts_with("There's nothing called"), "{nothing}");
    assert_eq!(song.plays(bass), OnTrack::Timeline);
}
