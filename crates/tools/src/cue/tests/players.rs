//! What an agent is told of a player that it starts, and how it is with one that runs. What each loop gives, and when, is said here.
//! Bass/Answer plays from bar 1 to 8, and goes round every four bars, which are eight seconds.
use super::*;
use crate::players::how_it_is;
use stage::Gave;

const SECOND: i64 = 48_000;

impl Pretend {
    fn player(&mut self, name: &str, clip: Id) -> Id {
        let of_it = [
            ("name", name.into()),
            ("on", clip.into()),
            ("code", "function loop({notes}) { return notes }".into()),
            ("seed", 1i64.into()),
            ("by", "Juniper".into()),
        ];
        self.song.made.make(Kind::Player, of_it)
    }

    /// What it says after when it lands.
    fn starts(&mut self, name: &str, when: &str) -> String {
        let said = self.cues(json!({"do": [{"start": name}], "when": when}));
        let (_, rest) = said.split_once(&format!("start {name}. ")).expect(&said);
        rest.into()
    }

    /// Plays on, and gives no notes for any loop up to this one. Those after it never come.
    fn plays_on(&mut self, to: i64, last: u64) {
        let stage = &mut self.song.made.stage;
        while stage.played() < to {
            assert!(stage.is_playing(), "the song has stopped");
            let next = (stage.played() + 480).min(to);
            loop {
                for (id, ask) in stage.loops_to_run() {
                    if ask.n <= last {
                        let gave = Gave {
                            notes: Some(vec![]),
                            ..Gave::default()
                        };
                        stage.loop_came(id, Ok(gave), &crate::settings_called);
                    }
                }
                if stage.play_to_next(next).is_none() {
                    break;
                }
            }
        }
    }

    fn how_is(&self, player: Id) -> String {
        let names = Names::new(self.stage().song().records());
        how_it_is(self.stage(), &names, player, &|who| who.to_string())
    }
}

#[test]
fn a_start_says_whether_its_clip_plays_then() {
    let mut song = playing();
    let answer = song.song.answer;
    song.player("gaps", answer);
    let says = "gaps plays on Bass/Answer from 2|1.";
    assert_eq!(song.starts("gaps", "bar"), says);
    let said = song.cues(json!({"do": [{"start": "gaps"}], "when": "bar 10"}));
    let says = "waits for bar 10. The song ends before that, at bar 9: start gaps.";
    assert_eq!(after_number(&said), says);
    // So that it plays on behind the clip.
    let made = &mut song.song.made;
    made.set(Id::SONG, "end", quarters(4_000.0), "Robin");
    let says = "Bass/Answer isn't playing then, so gaps begins when it does.";
    assert_eq!(song.starts("gaps", "bar 10"), says);
}

#[test]
fn on_a_loop_thats_too_short_its_said_that_the_player_waits() {
    let mut song = playing();
    let answer = song.song.answer;
    let gaps = song.player("gaps", answer);
    song.song.made.set(answer, "loop", quarters(0.05), "Robin");
    // So that it plays on behind the clip.
    song.song
        .made
        .set(Id::SONG, "end", quarters(4_000.0), "Robin");
    let says = "The loop of Bass/Answer is shorter than a sixteenth of a beat, so what's written plays, and gaps waits until the loop is longer.";
    assert_eq!(song.starts("gaps", "now"), says);
    song.plays_on(SECOND, 99);
    let says = "running, but the loop of Bass/Answer is shorter than a sixteenth of a beat, so what's written plays";
    assert_eq!(song.how_is(gaps), says);
    // Behind the end of the clip its loop doesn't matter.
    song.plays_on(17 * SECOND, 99);
    let says = "running, but Bass/Answer isn't playing now";
    assert_eq!(song.how_is(gaps), says);
}

#[test]
fn a_start_says_what_it_does_to_players_that_run() {
    let mut song = playing();
    let answer = song.song.answer;
    let gaps = song.player("gaps", answer);
    song.player("more", answer);
    assert!(song.how_is(gaps).starts_with("not running. "));
    song.starts("gaps", "now");
    song.plays_on(SECOND, 99);
    assert_eq!(song.how_is(gaps), "running, in loop 1, at bar 1");
    let said = song.starts("gaps", "bar");
    let says = " It was running, so it starts again, with n from 1.";
    assert!(said.ends_with(says), "{said}");
    let said = song.starts("more", "now");
    let says = " It takes over from gaps, which stops then.";
    assert!(said.ends_with(says), "{said}");
    song.plays_on(SECOND + 4_800, 99);
    let says = "stopped at bar 1: more took over on its clip";
    // Its start on the bar still waits.
    assert_eq!(song.how_is(gaps), "starts at 2|1");
    let start = song.stage().waiting()[0].number;
    song.cues(json!({"do": [{"cancel": start}]}));
    assert_eq!(song.how_is(gaps), says);
}

#[test]
fn a_loop_that_isnt_there_says_why() {
    // Its second loop begins a third of a second after the start, so that couldn't be asked for in time.
    let mut song = playing();
    let answer = song.song.answer;
    let gaps = song.player("gaps", answer);
    song.plays_on(8 * SECOND - 16_000, 0);
    song.starts("gaps", "now");
    song.plays_on(8 * SECOND + 4_800, 1);
    let says = "running, but loop 2 isn't ready yet, so what's written plays";
    assert_eq!(song.how_is(gaps), says);

    // Two are asked for well ahead, and the first of them never comes.
    let mut song = playing();
    let (answer, pads) = (song.song.answer, song.stage().song().records());
    let is_pads = |track: &Id| pads.name(*track) == Some("Pads");
    let pads = { pads.of(Kind::Track).map(|(id, _)| id) }.find(is_pads);
    let wash = song.song.made.clip(pads.unwrap(), "Wash", 0.0, 32.0, 16.0);
    let (gaps, more) = (song.player("gaps", answer), song.player("more", wash));
    song.cues(json!({"do": [{"start": "gaps"}, {"start": "more"}], "when": "now"}));
    song.plays_on(8 * SECOND + 4_800, 1);
    let says = "running, but loop 2 wasn't ready in time, so what's written plays";
    assert_eq!(song.how_is(gaps), says);
    let says = "running, but loop 2 had to wait for other players, so what's written plays until it's ready";
    assert_eq!(song.how_is(more), says);
}
