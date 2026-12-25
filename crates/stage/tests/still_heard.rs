//! What's to be removed later is heard until then, so until then it can be stopped, silenced, soloed and given back.
use common::{by, movers::*};
use nodes as _;
use song::{Id, Step};
use stage::{Act, Ask, Asked, Long, OnTrack, SettingTaken, Told, When};

mod common;

/// The first track plays, its player runs and has the cutoff, and an agent's removal of this waits for bar 5. That's its number.
fn removed_later(what: impl Fn(&Tried) -> Id) -> (Tried, u64) {
    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| cutoff(500.0));
    let removal = (vec![Step::Remove(what(&t))], Ask::agent(by("a2")));
    let removal = t.stage.edit(removal.0, removal.1.at(When::AtBar(5)));
    let removal = removal.unwrap().unwrap();
    assert!(removal.waiting.is_some());
    t.stage.take_news();
    (t, removal.number)
}

fn asks(t: &mut Tried, act: Act) -> Asked {
    let asked = t.stage.cue("it", vec![act], Ask::person(by("p1")));
    let asked = asked.unwrap();
    assert!(asked.waiting.is_none());
    asked
}

fn plays(t: &Tried) -> OnTrack {
    let all = t.stage.tracks().into_iter();
    let mut of = all.filter(|plays| plays.track == t.tracks[0]);
    of.next().map_or(OnTrack::Timeline, |of| of.plays)
}

fn is_silent(t: &Tried) -> bool {
    matches!(plays(t), OnTrack::Nothing { .. })
}

#[test]
fn a_player_stops_and_stays_stopped_whatever_becomes_of_its_removal() {
    for lands in [true, false] {
        let (mut t, removal) = removed_later(|t| t.players[0]);
        let stop = t.ends(0);
        asks(&mut t, stop);
        assert!(!t.runs(0));
        let ended = |t: &mut Tried| {
            let news = t.stage.take_news().into_iter();
            news.filter(|news| matches!(news.what, Told::PlayerEnded { .. }))
                .count()
        };
        assert_eq!(ended(&mut t), 1, "whoever started it is told");
        if !lands {
            t.stage.cancel(removal, by("a2")).unwrap();
        }
        t.plays_on(5.5, |_, _| cutoff(900.0));
        assert_eq!(t.stage.sound().get(t.players[0]).is_none(), lands);
        assert!(!t.runs(0));
        assert_eq!((ended(&mut t), t.is()), (0, 500.0));
    }
}

#[test]
fn a_track_is_silenced_and_goes_back_to_the_song() {
    let (mut t, removal) = removed_later(|t| t.tracks[0]);
    let track = t.tracks[0];
    asks(&mut t, Act::Silence { track });
    assert!(is_silent(&t));
    let back = Act::Back { track: Some(track) };
    asks(&mut t, back);
    assert!(!is_silent(&t));
    asks(&mut t, Act::Silence { track });
    t.stage.cancel(removal, by("a2")).unwrap();
    t.plays_on(5.5, |_, _| cutoff(500.0));
    assert!(is_silent(&t));
}

#[test]
fn a_track_is_soloed_and_once_its_gone_the_others_are_heard_again() {
    let (mut t, _) = removed_later(|t| t.tracks[0]);
    let track = t.tracks[0];
    asks(&mut t, Act::Solo { track });
    assert_eq!(t.stage.heard_alone(), [track]);
    let off = Act::Unsolo { track: Some(track) };
    asks(&mut t, off);
    assert!(t.stage.heard_alone().is_empty());
    asks(&mut t, Act::Solo { track });
    assert_eq!(t.stage.unheard_by_solo(), [t.tracks[1]]);
    t.plays_on(5.5, |_, _| cutoff(500.0));
    assert!(t.stage.sound().get(track).is_none());
    assert!(t.stage.unheard_by_solo().is_empty());
}

#[test]
fn a_setting_is_given_back_and_a_ramp_on_it_ends() {
    let is_taken = |t: &Tried| {
        let mut all = t.stage.settings().into_iter();
        all.any(|SettingTaken { node, .. }| node == t.filter)
    };
    let (mut t, _) = removed_later(|t| t.filter);
    let back = t.gives_back();
    asks(&mut t, back);
    assert!(!is_taken(&t));
    let (mut t, _) = removed_later(|t| t.tracks[0]);
    let track = Some(t.tracks[0]);
    asks(&mut t, Act::AutomationOn { track });
    assert!(!is_taken(&t));

    // The ramp is asked for before the removal.
    let mut t = tried(false);
    t.plays_on(1.5, |_, _| None);
    let (node, setting) = (t.filter, "cutoff".to_string());
    let ramp = Act::Ramp {
        node,
        setting: setting.clone(),
        to: 2_000.0,
        over: Long::Bars(8),
    };
    t.cue(vec![ramp]);
    let later = Ask::agent(by("a2")).at(When::AtBar(5));
    t.stage.edit(vec![Step::Remove(node)], later).unwrap();
    t.plays_on(2.0, |_, _| None);
    asks(&mut t, Act::EndRamp { node, setting });
    let is = t.is();
    t.plays_on(3.0, |_, _| None);
    assert_eq!(t.is(), is);
}

#[test]
fn it_begins_anew() {
    let (mut t, _) = removed_later(|t| t.filter);
    let node = t.filter;
    let asked = asks(&mut t, Act::Restart { node });
    assert_eq!(asked.landed.unwrap().restarts.len(), 1);
}

/// Something that begins there would be about to go. That's for later (#1202).
#[test]
fn nothing_new_begins_on_it() {
    let (mut t, _) = removed_later(|t| t.tracks[0]);
    let clip = t.clips[0];
    for act in [Act::Launch { clip }, t.starts(0)] {
        let asked = t.stage.cue("it", vec![act], Ask::person(by("p1")));
        assert!(asked.is_err());
    }
}
