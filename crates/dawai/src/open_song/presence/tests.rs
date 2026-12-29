//! What the windows are told each agent is doing, on a clock that's moved by hand.
use super::super::{Moves, OpenSong};
use link::Is::{self, Here, Quiet, Working};
use song::{By, Id, Kind, Step, Who};
use stage::{Act, Ask, Long, When};
use std::time::{Duration, Instant};
use time::Ticks;

const MINUTE: Duration = Duration::from_secs(60);
const SECOND: Duration = Duration::from_secs(1);

struct At {
    open: OpenSong,
    now: Instant,
}

impl At {
    /// With these two in the song, who haven't called.
    fn new() -> At {
        let mut song = crate::test_song(1).unwrap();
        // Far behind its clips, so that it plays on after them.
        let end = Step::set(Id::SONG, "end", Ticks::from_quarters(4_000.0));
        song.edit(vec![end], By::new(&who("p1"), 0, 1)).unwrap();
        let mut open = OpenSong::new(song, Moves::Steps);
        open.joins(&who("a1"), "Moss");
        open.joins(&who("a2"), "Fern");
        At {
            open,
            now: Instant::now(),
        }
    }

    fn begins(&mut self, id: &str) {
        self.open.called(&who(id), self.now);
    }

    fn ends(&mut self, id: &str) {
        self.open.call_ended(&who(id), self.now);
    }

    fn calls(&mut self, id: &str) {
        self.begins(id);
        self.ends(id);
    }

    /// So much later. Says whether there's anything new for the windows.
    fn later(&mut self, by: Duration) -> bool {
        self.now += by;
        self.open.looks_who_is_here(self.now)
    }

    /// As the windows get it.
    fn is(&self, id: &str) -> Option<Is> {
        let all = link::Dawai::people(&self.open);
        all.iter().find(|one| one.id == id).expect("it's there").is
    }
}

fn who(id: &str) -> Who {
    Who::new(id)
}

fn agent() -> Ask {
    Ask::agent(By::new(&who("a1"), 0, 1))
}

#[test]
fn an_agent_works_is_here_grows_quiet_and_is_left_out() {
    let mut at = At::new();
    assert_eq!(at.is("a1"), None);
    at.begins("a1");
    assert_eq!((at.is("a1"), at.is("a2")), (Some(Working), None));
    // However long it takes.
    assert!(!at.later(20 * MINUTE));
    assert_eq!(at.is("a1"), Some(Working));
    // Its ten minutes begin at the end.
    at.ends("a1");
    assert_eq!(at.is("a1"), Some(Here));
    assert!(!at.later(10 * MINUTE));
    assert_eq!(at.is("a1"), Some(Here));
    assert!(at.later(SECOND));
    assert_eq!(at.is("a1"), Some(Quiet));
    assert!(!at.later(50 * MINUTE - SECOND));
    assert_eq!(at.is("a1"), Some(Quiet));
    assert!(at.later(SECOND));
    assert_eq!(at.is("a1"), None);
    // And it can come back, from there and from being quiet.
    at.calls("a1");
    assert_eq!(at.is("a1"), Some(Here));
    at.later(11 * MINUTE);
    at.begins("a1");
    assert_eq!(at.is("a1"), Some(Working));
}

#[test]
fn with_two_calls_at_once_it_works_until_both_have_ended() {
    let mut at = At::new();
    at.begins("a1");
    at.begins("a1");
    at.begins("a2");
    at.ends("a1");
    assert_eq!((at.is("a1"), at.is("a2")), (Some(Working), Some(Working)));
    at.ends("a1");
    assert_eq!((at.is("a1"), at.is("a2")), (Some(Here), Some(Working)));
}

#[test]
fn whoever_has_an_edit_waiting_or_a_ramp_that_runs_is_here() {
    let mut at = At::new();
    at.calls("a1");
    at.calls("a2");
    at.open.play().unwrap();
    at.open.go_on(100, |_| {}).unwrap();
    // A name would land at once, because nobody hears it.
    let tempo = at.open.stage().song().records().of(Kind::Tempo).next();
    let faster = Step::set(tempo.unwrap().0, "bpm", 130.0);
    let ask = agent().at(When::AtBar(30));
    let waits = at.open.edit(vec![faster], ask).unwrap().unwrap().number;
    at.later(11 * MINUTE);
    assert_eq!((at.is("a1"), at.is("a2")), (Some(Here), Some(Quiet)));
    at.later(60 * MINUTE);
    assert_eq!((at.is("a1"), at.is("a2")), (Some(Here), None));
    at.open.cancel(waits, By::new(&who("a1"), 0, 1)).unwrap();
    assert!(at.later(SECOND));
    assert_eq!(at.is("a1"), None);

    let acts = vec![Act::RampTempo {
        to: 90.0,
        over: Long::Bars(4),
    }];
    at.open.cue("slower", acts, agent().at(When::Now)).unwrap();
    assert!(at.later(SECOND));
    assert_eq!(at.is("a1"), Some(Here));
    // Four bars are over long before that.
    at.open.go_on(48_000 * 30, |_| {}).unwrap();
    assert!(at.later(SECOND));
    assert_eq!(at.is("a1"), None);
}

#[test]
fn after_a_new_key_an_agent_has_the_old_one_until_it_calls_and_is_shown_as_before() {
    let mut at = At::new();
    let old = |at: &At| {
        let all = link::Dawai::people(&at.open);
        let old = all.iter().filter(|one| one.has_old_key);
        old.map(|one| one.name.clone()).collect::<Vec<_>>()
    };
    at.calls("a1");
    at.open.nobody_knows_the_key();
    // Fern hasn't called since dawai started, so nobody sees its name.
    assert_eq!(old(&at), ["Moss"]);
    assert_eq!(at.is("a1"), Some(Here));
    at.later(11 * MINUTE);
    assert_eq!((old(&at).len(), at.is("a1")), (1, Some(Quiet)));
    at.calls("a2");
    assert_eq!(old(&at), ["Moss"]);
    at.calls("a1");
    assert_eq!(old(&at).len(), 0);
}
