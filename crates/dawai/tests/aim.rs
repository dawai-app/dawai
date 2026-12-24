//! `hear` with `aim`, as an agent's calls. A wrong push is suddenly loud.
use dawai::{Moves, OpenSong, test_song};
use serde_json::{Value as Json, json};
use song::{Id, Kind, Part, Song, Who};
use tools::{Call, Refusal, edit, look};

struct Desk {
    song: OpenSong,
}

impl Desk {
    /// The bass and the tune as they are, well under the limiter's ceiling.
    fn new() -> Desk {
        Desk::with(test_song(1).unwrap())
    }

    fn with(song: Song) -> Desk {
        let song = OpenSong::new(song, Moves::Steps);
        let mut desk = Desk { song };
        desk.with_call(json!({}), look).unwrap();
        desk
    }

    fn with_call<T>(
        &mut self,
        fields: Json,
        tool: impl FnOnce(&mut Call) -> Result<T, Refusal>,
    ) -> Result<T, String> {
        let mut call = Call {
            by: &Who::new("Juniper"),
            name: "Juniper",
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: &mut self.song,
        };
        tool(&mut call).map_err(|no| no.to_string())
    }

    fn hear(&mut self, fields: Json) -> Result<String, String> {
        let answer = self.with_call(fields, tools::hear)?;
        answer(&|| Ok(())).map_err(|no| no.to_string())
    }

    #[track_caller]
    fn aims(&mut self, aim: &str) -> String {
        self.hear(json!({"bars": "1", "aim": aim})).unwrap()
    }

    /// The one line about the push.
    #[track_caller]
    fn line(&mut self, aim: &str) -> String {
        let said = self.aims(aim);
        let mut lines = said.lines().filter(|line| line.contains(".push "));
        let line = lines.next().unwrap_or_else(|| panic!("no push in {said}"));
        assert_eq!(lines.next(), None, "{said}");
        line.into()
    }

    #[track_caller]
    fn refused(&mut self, fields: Json) -> String {
        self.hear(fields).expect_err("it's refused")
    }

    #[track_caller]
    fn does(&mut self, steps: Json) {
        self.with_call(json!({"steps": steps}), edit).unwrap();
    }

    fn loudness(&mut self) -> f64 {
        let said = self.hear(json!({"bars": "1"})).unwrap();
        let mix = said.lines().find(|l| l.starts_with("Together")).unwrap();
        let (_, rest) = mix.split_once("loudness ").unwrap();
        rest.split_whitespace().next().unwrap().parse().unwrap()
    }

    fn own(&self, track: Id, part: Part) -> Id {
        let records = self.song.stage().song().records();
        records.own_node(track, part).unwrap()
    }
}

/// The word after this one.
#[track_caller]
fn after<'a>(line: &'a str, word: &str) -> &'a str {
    let (_, rest) = line
        .split_once(word)
        .unwrap_or_else(|| panic!("no {word} in {line}"));
    rest.split_whitespace().next().unwrap()
}

#[test]
fn the_push_it_says_is_set_as_written_and_heard() {
    let mut desk = Desk::new();
    let now = desk.loudness();
    let aim = (now + 6.0).round();
    let line = desk.line(&format!("{aim} LUFS"));
    assert!(line.starts_with("Master/Limiter.push "), "{line}");
    assert!(line.contains(" (now 0 dB, "), "{line}");
    assert!(line.contains(&format!("{now:.1} LUFS)")), "{line}");
    let push = after(&line, "Master/Limiter.push ");
    desk.does(json!([{"set": {"Master/Limiter.push": format!("{push} dB")}}]));
    let heard = desk.loudness();
    assert!((heard - aim).abs() <= 0.15, "{line} and then {heard}");
    // Asked again, there's nothing to do.
    let again = desk.line(&format!("{aim}"));
    assert!(again.contains(" is right as it is: "), "{again}");
}

#[test]
fn what_it_cannot_reach_and_the_songs_own_aim() {
    let mut desk = Desk::new();
    let line = desk.line("0 LUFS");
    assert!(
        line.starts_with("Master/Limiter.push can't reach 0.0 LUFS. The closest is +24 dB, "),
        "{line}"
    );
    let no = desk.refused(json!({"bars": "1", "aim": "song"}));
    assert_eq!(
        no,
        r#"The song has no aim. Give one here, such as "-9 LUFS", or set it: {"set": {"song.aim": "-9 LUFS"}}."#
    );
    desk.does(json!([{"set": {"song.aim": "-9 LUFS"}}]));
    let line = desk.line("song");
    assert!(line.contains("-9"), "{line}");
}

#[test]
fn silence_has_no_line() {
    let mut desk = Desk::new();
    desk.does(json!([{"set": {"Master.mute": "on"}}]));
    let said = desk.aims("-9 LUFS");
    assert!(!said.contains(".push"), "{said}");
}

#[test]
fn each_thing_that_makes_no_sense_says_what_to_do() {
    let mut desk = Desk::new();
    let no = desk.refused(json!({"aim": "-9"}));
    assert!(
        no.starts_with(r#""aim" needs "bars""#) && no.contains(r#"The whole song is "bars": "1-"#),
        "{no}"
    );
    let no = desk.refused(json!({"bars": "1", "aim": "-9", "what": ["bass"]}));
    assert_eq!(
        no,
        r#""aim" is for the whole mix, so it can't go with "what". Leave one of them out."#
    );
    let no = desk.refused(json!({"note": "C2 1", "aim": "-9", "what": ["bass"]}));
    assert!(no.contains(r#"can't go with "note""#), "{no}");
    let no = desk.refused(json!({"bars": "1", "aim": "loud"}));
    assert_eq!(
        no,
        r#""loud" isn't a loudness. Use "aim": "-9 LUFS", or "song" for the song's aim."#
    );
    let no = desk.refused(json!({"bars": "1", "aim": "3 LUFS"}));
    assert!(no.contains("It can be from -60 to 0"), "{no}");
}

#[test]
fn a_limiter_that_cannot_answer_says_why_and_what_it_offers_works() {
    let mut desk = Desk::new();
    let ask = json!({"bars": "1", "aim": "-20"});

    desk.does(json!([{"set": {"Master/Limiter.on": "off"}}]));
    let no = desk.refused(ask.clone());
    assert_eq!(
        no,
        r#"Master's limiter is off. Turn it on first: {"set": {"Master/Limiter.on": "on"}}."#
    );
    desk.does(json!([{"set": {"Master/Limiter.on": "on"}}]));
    desk.line("-20");

    desk.does(json!([{"curve": "Master/Limiter.push", "are": "1|1 0 dB\n2|1 3 dB"}]));
    let no = desk.refused(ask.clone());
    assert!(no.starts_with("Master/Limiter.push is automated"), "{no}");
    desk.does(json!([{"curve": "Master/Limiter.push", "are": ""}]));
    desk.line("-20");

    desk.does(json!([{"remove": "Master/Limiter"}]));
    let no = desk.refused(ask.clone());
    assert!(
        no.starts_with("Master has no limiter, so there's no push to find. Add one: "),
        "{no}"
    );
    let offer = no.split_once("Add one: ").unwrap().1;
    let offer: Json = serde_json::from_str(offer.trim_end_matches('.')).unwrap();
    desk.does(json!([offer]));
    desk.line("-20");
}

#[test]
fn a_way_round_the_limiter_means_no_number() {
    let mut desk = Desk::new();
    let level = desk.own(Id::MAIN, Part::Level);
    let out = desk.own(Id::MAIN, Part::Out);
    desk.does(json!([{"connect": level.to_string(), "to": out.to_string()}]));
    let no = desk.refused(json!({"bars": "1", "aim": "-20"}));
    assert!(
        no.starts_with("Master has a limiter, but not where it decides how loud the song is"),
        "{no}"
    );
}

#[test]
fn a_call_nobody_waits_for_stops() {
    let mut desk = Desk::new();
    let ask = json!({"bars": "1", "aim": "-20"});
    let answer = desk.with_call(ask, tools::hear).unwrap();
    let gone = answer(&|| {
        Err(Refusal::new(
            "Nobody is there any more",
            "Call `look` again",
        ))
    });
    // It may be done before it's asked whether anyone is there.
    if let Err(no) = gone {
        assert!(no.to_string().starts_with("Nobody is there"), "{no}");
    }
    desk.line("-20");
}
