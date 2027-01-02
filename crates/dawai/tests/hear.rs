//! `hear` with real sound, as an agent's calls from the outside.
use dawai::{Moves, OpenSong, test_song};
use serde_json::{Value as Json, json};
use song::{By, Id, Kind, Part, Records, Song, Step, Value, Who};
use stage::Ask;
use time::Ticks;
use tools::{Call, Refusal, edit, look};

struct Desk {
    song: OpenSong,
}

impl Desk {
    fn new() -> Desk {
        Desk::of(test_song(1).unwrap())
    }

    fn of(song: Song) -> Desk {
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

    #[track_caller]
    fn hears(&mut self, fields: Json) -> String {
        let answer = self.with_call(fields, tools::hear).unwrap();
        answer(&|| Ok(())).unwrap_or_else(|no| panic!("{no}"))
    }

    #[track_caller]
    fn sets(&mut self, to: &str, set: Json) {
        let steps = json!({"steps": [{"set": {to: set}}]});
        self.with_call(steps, edit).unwrap();
    }
}

/// The line that begins with this name.
#[track_caller]
fn line<'a>(said: &'a str, name: &str) -> &'a str {
    let begins = format!("{name}: ");
    let mut lines = said.lines();
    // The mix's line is `Together, as it leaves Master: …`. A clash's also begins with a track's name.
    let mix = |line: &str| name == "Together" && line.starts_with(name);
    let line = lines.find(|line| line.starts_with(&begins) || mix(line));
    line.unwrap_or_else(|| panic!("no {name} in {said}"))
}

/// The number after this word.
#[track_caller]
fn number(line: &str, word: &str) -> f64 {
    let (_, rest) = line
        .split_once(word)
        .unwrap_or_else(|| panic!("no {word} in {line}"));
    let first = rest.split_whitespace().next().unwrap();
    first.parse().unwrap_or_else(|_| panic!("{line}"))
}

/// Without how it moves, which is only told of one track by itself, and never of the mix.
#[track_caller]
fn but_for_moves(line: &str) -> String {
    let (before, after) = line.split_once(", moves ").expect("it says how it moves");
    let (_, after) = after.split_once(" dB").unwrap();
    format!("{before}{after}")
}

/// The mix's line without how far its peak is above its loudness, which no track's line says.
#[track_caller]
fn but_for_above(line: &str) -> String {
    let (before, after) = line.split_once(" dB (").expect("it says how far above");
    let (_, after) = after.split_once(" that)").expect("it says above what");
    format!("{before} dB{after}")
}

#[test]
fn turning_a_track_down_is_heard_by_as_much() {
    let mut desk = Desk::new();
    let bars = json!({"bars": "1-2"});
    let before = desk.hears(bars.clone());
    let [mix, bass] = ["Together", "Bass"].map(|name| line(&before, name).to_string());
    assert!(line(&before, "Tune").contains(" notes "), "{before}");
    let records = desk.song.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let track = tracks.find(|id| records.name(*id) == Some("Bass"));
    let level = records.own_node(track.unwrap(), Part::Level).unwrap();
    drop(tracks);
    desk.sets(&format!("{level}.level"), json!("-12 dB"));

    let after = desk.hears(bars);
    let quieter = line(&after, "Bass");
    for word in ["loudness ", "peak "] {
        let less = number(&bass, word) - number(quieter, word);
        assert!((less - 12.0).abs() < 0.11, "{bass} and then {quieter}");
    }
    // Its sound is the same, only quieter. So is everything else.
    let rest = |line: &str| line.split_once(", brightness ").unwrap().1.to_string();
    assert_eq!(rest(&bass), rest(quieter));
    assert_eq!(line(&before, "Tune"), line(&after, "Tune"));
    assert_ne!(mix, line(&after, "Together"));
}

#[test]
fn a_squashed_mix_is_closer_to_its_peak_than_an_open_one() {
    let mut desk = Desk::new();
    let bars = json!({"bars": "1-2"});
    let above = |said: &str| {
        let mix = line(said, "Together");
        let mut above = number(mix, " dB (");
        if mix.contains(" below that)") {
            above = -above;
        }
        // It's the two numbers before it, apart from how each is rounded.
        let apart = number(mix, "peak ") - number(mix, "loudness ");
        assert!((above - apart).abs() < 0.11, "{mix}");
        above
    };
    let open = desk.hears(bars.clone());
    desk.sets("Master/Limiter.push", json!("24 dB"));
    let squashed = desk.hears(bars);
    assert!(above(&open) - above(&squashed) > 1.0, "{open}\n{squashed}");
    // A track's line stays as short as it was.
    assert!(!line(&squashed, "Bass").contains("that)"), "{squashed}");
}

#[test]
fn a_track_by_itself_is_all_there_is_together() {
    let mut desk = Desk::new();
    let said = desk.hears(json!({"bars": "1", "what": ["bass"]}));
    assert!(said.contains(" of Bass after #"), "{said}");
    let numbers = |line: &str| {
        let all = line.split_once(": ").unwrap().1;
        all.split(", ").take(5).collect::<Vec<_>>().join(", ")
    };
    // Master has only a limiter, and a bass by itself is far below that. Only the mix says how far its peak is above.
    assert_eq!(
        numbers(&but_for_above(line(&said, "Together"))),
        numbers(line(&said, "Bass"))
    );
    let all = desk.hears(json!({"bars": "1"}));
    assert_eq!(line(&all, "Bass"), but_for_moves(line(&said, "Bass")));
    assert_ne!(line(&all, "Together"), line(&said, "Together"));
}

#[test]
fn a_reverb_and_a_chorus_are_not_said_to_move_until_the_pan_does() {
    // First song's pad: two saws far to each side, so already wide.
    let mut song = Song::new(translator::nodes());
    dawai::first_song(&mut song, "First song").unwrap();
    let mut desk = Desk::of(song);
    let edits = |desk: &mut Desk, steps: Json| {
        desk.with_call(json!({"steps": steps}), edit).unwrap();
    };
    edits(
        &mut desk,
        json!([
            {"add": "node", "is": "chorus", "name": "Twice", "to": "pad"},
            {"add": "node", "is": "room", "name": "Hall", "to": "pad"},
        ]),
    );
    let pad = json!({"bars": "33-34", "what": ["pad"]});
    let still = desk.hears(pad.clone());
    let says = line(&still, "Pad");
    for moves in [", moves between ", ", goes from "] {
        assert!(!says.contains(moves), "{still}");
    }
    edits(
        &mut desk,
        json!([
            {"set": {"pad.pan": "-80 %"}},
            {"add": "node", "is": "lfo", "name": "Side", "to": "pad", "set": {"cycle": 4}},
            {"connect": "pad/side", "to": "pad.pan", "by": "+160 %"},
        ]),
    );
    let moved = desk.hears(pad);
    assert!(line(&moved, "Pad").contains(", moves between "), "{moved}");
    assert!(moved.contains("\nSide by beat: 33|1 "), "{moved}");
    let under = "or once a second in a wide sound, doesn't show.";
    assert!(moved.ends_with(under), "{moved}");
}

#[test]
fn silence_says_why() {
    let mut desk = Desk::new();
    let said = desk.hears(json!({"bars": "9"}));
    assert_eq!(
        line(&said, "Together"),
        "Together, as it leaves Master: silent"
    );
    assert_eq!(
        line(&said, "Bass"),
        "Bass: silent. It has no clip in these bars. If something from before should still ring there, start at the bar \
         where it began: hear only starts a few seconds early"
    );
    let records = desk.song.stage().song().records();
    let tracks = records.of(Kind::Track).map(|(id, _)| id);
    let tracks: Vec<Id> = tracks.filter(|id| *id != Id::MAIN).collect();
    let own = |track, part| records.own_node(track, part).unwrap();
    let mute = own(tracks[0], Part::Mute);
    let level = own(tracks[1], Part::Level);
    let names = [0, 1].map(|n| records.name(tracks[n]).unwrap().to_string());
    desk.sets(&format!("{mute}.mute"), json!("on"));
    desk.sets(&format!("{level}.level"), json!("off"));
    let said = desk.hears(json!({"bars": "1"}));
    assert_eq!(
        line(&said, &names[0]),
        format!("{}: silent. It's muted", names[0])
    );
    let off = format!("{}: silent. Its level is off", names[1]);
    assert_eq!(line(&said, &names[1]), off);
}

/// It caught the kick on 1|1. `hear` of bars far in starts at bar 7, where beat 1 is quiet, and catches that.
#[test]
fn a_stutter_held_since_long_before_the_bars_is_not_blamed() {
    let notes = "1|1 C2 .25 v110\n2|3 C2 .25 v110\n3|3 C2 .25 v110\n4|3 C2 .25 v110";
    let mut desk = held_kick("4 bars", notes);
    let said = desk.hears(json!({"bars": "9-10"}));
    let unclear = "Drums: silent, and it isn't clear why";
    assert!(line(&said, "Drums").starts_with(unclear), "{said}");
}

/// A kick on a new track, with a Stutter that's held from the start of the song.
fn held_kick(long: &str, notes: &str) -> Desk {
    let mut desk = Desk::new();
    let steps = json!({"steps": [
        {"add": "track", "name": "Drums"},
        {"add": "node", "is": "notes", "name": "Kick", "to": "drums", "set": {"until": "The end"},
         "inside": [{"is": "kick", "name": "Body"}]},
        {"add": "node", "is": "stutter", "name": "Stutter", "to": "drums"},
        {"add": "clip", "to": "drums", "name": "Four", "at": "1|1", "loop": long, "for": "12 bars",
         "notes": notes},
        {"curve": "drums/stutter.hold", "are": "1|1 on"},
    ]});
    desk.with_call(steps, edit).unwrap();
    desk
}

#[test]
fn a_stutter_that_began_in_silence_is_why_its_silent() {
    // Its first slice is over long before the kick.
    let mut desk = held_kick("1 bar", "1|3 C2 .25 v110");
    let said = desk.hears(json!({"bars": "1-2"}));
    assert_eq!(
        line(&said, "Drums"),
        "Drums: silent. Drums/Stutter repeats silence: what it caught when it began had no sound in it. Let it begin \
         where something sounds"
    );
    // Far into the song too.
    let far = desk.hears(json!({"bars": "9-10"}));
    assert_eq!(line(&far, "Drums"), line(&said, "Drums"));
    // A switch's curve can only hold, so it isn't said. "on hold" reads like "paused".
    let curve = desk.with_call(json!({"at": ["Drums/Stutter.hold"]}), look);
    let curve = curve.unwrap();
    assert!(
        curve.contains("1|1 on") && !curve.contains("on hold"),
        "{curve}"
    );
}

#[test]
fn a_stutter_that_began_in_sound_is_not_blamed() {
    let mut desk = held_kick("1 bar", "1|1 C2 .25 v110");
    let said = desk.hears(json!({"bars": "1-2"}));
    assert!(!line(&said, "Drums").contains("silent"), "{said}");
    // Faded away to nothing it's silent too, and it did catch a sound.
    let steps = json!({"steps": [{"set": {"drums/stutter.fade": "100 %"}}]});
    desk.with_call(steps, edit).unwrap();
    let said = desk.hears(json!({"bars": "2"}));
    let unclear = "Drums: silent, and it isn't clear why";
    assert!(line(&said, "Drums").starts_with(unclear), "{said}");
}

/// Its clips go on for two bars. A note by itself is heard in full, wherever the song ends.
#[test]
fn after_an_end_that_is_set_it_is_silent_for_that_reason() {
    let mut desk = Desk::new();
    let one_note = json!({"what": ["bass"], "note": "C2 4"});
    // The first line says after which change it is.
    let numbers = |said: String| said.split_once('\n').unwrap().1.to_string();
    let note = numbers(desk.hears(one_note.clone()));
    desk.sets("song.end", json!("1|3"));
    assert_eq!(numbers(desk.hears(one_note)), note);
    let said = desk.hears(json!({"bars": "2"}));
    let bass = line(&said, "Bass");
    let why =
        "Bass: silent. The song's end is set at 1|3, and nothing on the timeline is heard after it";
    assert!(bass.starts_with(why), "{bass}");
}

/// An edit that waits is in the numbers. What plays goes on as if nobody had listened.
#[test]
fn what_plays_is_the_same_whether_or_not_somebody_hears_the_song() {
    let mut desks = [Desk::new(), Desk::new()];
    let mut heard = desks.iter_mut().enumerate().map(|(n, desk)| {
        let mut sound = vec![];
        desk.song.play().unwrap();
        let mut go_on = |desk: &mut Desk| {
            let take = |piece: &[[f32; 2]]| sound.extend_from_slice(piece);
            desk.song.go_on(30_000, take).unwrap();
        };
        go_on(desk);
        let before = desk.hears(json!({"bars": "2"}));
        desk.sets("bass/filter.cutoff", json!("200 Hz"));
        if n == 0 {
            let after = desk.hears(json!({"bars": "2"}));
            assert!(
                after
                    .lines()
                    .next()
                    .unwrap()
                    .ends_with(" hasn't landed yet, and is in it.")
            );
            assert_ne!(line(&after, "Bass"), line(&before, "Bass"));
            desk.hears(json!({}));
        }
        go_on(desk);
        sound
    });
    let [one, other] = [heard.next().unwrap(), heard.next().unwrap()];
    assert!(one == other);
    assert!(one[30_000..].iter().any(|x| x[0] != 0.0));
}

/// Test song 1 is two bars long, at 91 beats a minute.
#[test]
fn without_bars_it_says_what_plays_now_and_what_has_been_done_to_it() {
    let mut desk = Desk::new();
    let paused = desk.hears(json!({}));
    let first = |said: &str| said.lines().next().unwrap().to_string();
    assert!(
        first(&paused).starts_with("What Play would give now: bars 1-4, after #"),
        "{paused}"
    );
    // From the song's start with nothing done to it, that's the song.
    let written = desk.hears(json!({"bars": "1-4"}));
    assert!(written.starts_with("Bars 1-4 of the song"), "{written}");
    for name in ["Together", "Bass", "Tune"] {
        assert_eq!(line(&paused, name), line(&written, name));
    }

    desk.song.play().unwrap();
    desk.song.go_on(30_000, |_| {}).unwrap();
    let solo = json!({"do": [{"solo": "bass"}], "when": "now"});
    desk.with_call(solo, tools::cue).unwrap();
    let said = desk.hears(json!({}));
    assert!(
        first(&said).starts_with("What's playing now, for its next four bars: 2-5, after #"),
        "{said}"
    );
    assert!(first(&said).ends_with(" Soloed: Bass."), "{said}");
    // Only what's heard, unless it's named.
    assert!(!said.contains("Tune"), "{said}");
    let tune = desk.hears(json!({"what": ["tune"]}));
    let unheard = "Nobody hears Tune now, because Bass is soloed. It's measured all the same.";
    assert_eq!(tune.lines().nth(1), Some(unheard), "{tune}");
    assert!(line(&tune, "Tune").contains("loudness "), "{tune}");
    let bars = desk.hears(json!({"bars": "2"}));
    assert!(
        bars.contains("To hear what's playing now, leave out `bars`."),
        "{bars}"
    );
}

#[test]
fn two_who_ask_at_once_both_get_an_answer() {
    let mut desk = Desk::new();
    let first = desk.with_call(json!({"bars": "1-2"}), tools::hear).unwrap();
    let second = desk.with_call(json!({"bars": "1"}), tools::hear).unwrap();
    let second = std::thread::spawn(move || second(&|| Ok(())).unwrap());
    let first = first(&|| Ok(())).unwrap();
    assert!(first.starts_with("Bars 1-2 of the song"));
    assert!(second.join().unwrap().starts_with("Bar 1 of the song"));
}

#[test]
fn one_note_through_a_track_is_heard_as_its_played() {
    let mut desk = Desk::new();
    let note = |velocity| json!({"what": ["bass"], "note": format!("C2 1 v{velocity}")});
    let loud = desk.hears(note(127));
    assert!(loud.starts_with("C2 for 1 beat at v127, through Bass alone, after #"));
    assert!(loud.contains("\nIt's loudest "), "{loud}");
    // Alone it's the same after the limiter as before it.
    let numbers = |line: &str| line.split_once(": loudness ").unwrap().1.to_string();
    assert_eq!(
        numbers(&but_for_moves(line(&loud, "Bass"))),
        numbers(&but_for_above(line(&loud, "Together")))
    );
    let soft = desk.hears(note(40));
    let peak = |said: &str| number(line(said, "Bass"), "peak ");
    assert!(peak(&loud) > peak(&soft) + 6.0, "{loud} and {soft}");

    // A second longer once it's let go.
    let records = desk.song.stage().song().records();
    let mut nodes = records.of(Kind::Node).map(|(id, _)| id);
    let first = nodes.find(|id| records.value(*id, "is") == Some("notes".into()));
    let name = format!("{}.release", first.unwrap());
    drop(nodes);
    desk.sets(&name, json!("2 s"));
    let rings = desk.hears(note(127));
    let line = rings
        .lines()
        .find(|line| line.starts_with("It's loudest"))
        .unwrap();
    assert!(line.contains(" s after the note ends."), "{line}");
}

/// Over some bars both have nearly the same average, so an agent couldn't tell them apart.
#[test]
fn a_filter_that_opens_more_slowly_is_told_apart_by_one_note() {
    let mut desk = Desk::new();
    let steps = json!({"steps": [
        {"add": "track", "name": "Synth"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "synth", "inside": [
            {"is": "saw"},
            {"is": "filter", "set": {"cutoff": "300 Hz"}},
            {"is": "envelope", "set": {"attack": "10 ms", "decay": "300 ms", "sustain": "20 %"}}]},
        {"connect": "synth/envelope", "to": "synth/filter.cutoff", "by": "+36 st"}
    ]});
    desk.with_call(steps, edit).unwrap();
    // When it's brightest, in milliseconds. It's 0 for one that's brightest as it starts, or stays the same.
    let brightest = |desk: &mut Desk| {
        let said = desk.hears(json!({"what": ["synth"], "note": "C3 4 v100"}));
        let pitch = said.lines().find(|line| line.starts_with("Its pitch is "));
        assert!(pitch.is_some_and(|line| line.contains("C3")), "{said}");
        println!("{}", line(&said, "Synth"));
        let moves = said
            .lines()
            .find(|line| line.starts_with("Its brightness "));
        let moves = moves.unwrap_or_else(|| panic!("{said}"));
        println!("{moves}");
        let Some((_, at)) = moves.split_once(" at its brightest, ") else {
            return 0.0;
        };
        let (number, unit) = at
            .split_once(" in, and ")
            .unwrap()
            .0
            .split_once(' ')
            .unwrap();
        let number: f64 = number.parse().unwrap();
        if unit == "s" {
            number * 1_000.0
        } else {
            number
        }
    };
    // Closing again, and then open for as long as the note is held.
    for sustain in ["20 %", "100 %"] {
        desk.sets("synth/envelope.sustain", json!(sustain));
        desk.sets("synth/envelope.attack", json!("10 ms"));
        let fast = brightest(&mut desk);
        assert!(fast < 100.0, "{fast} ms, {sustain}");
        desk.sets("synth/envelope.attack", json!("600 ms"));
        let slow = brightest(&mut desk);
        assert!((400.0..700.0).contains(&slow), "{slow} ms, {sustain}");
    }
}

/// It's told which notes have one, and that automation isn't in what's heard.
#[test]
fn a_track_by_itself_says_how_it_moves_while_a_note_is_held() {
    let mut desk = Desk::new();
    let steps = json!({"steps": [
        {"add": "track", "name": "Hum"},
        {"add": "node", "is": "notes", "to": "hum", "name": "Voice", "inside": [
            {"is": "tone", "name": "Sine"},
            {"is": "free_lfo", "name": "Wobble", "set": {"speed": "3 Hz"}}]},
        {"connect": "hum/wobble", "to": "hum/sine.level", "by": "+6 dB"},
        {"add": "clip", "to": "hum", "name": "Long", "at": "2|1", "loop": "2 bars", "for": "2 bars",
         "notes": "1|1 A4 4\n2|1 E4 4"}]});
    desk.with_call(steps, edit).unwrap();
    // A4 and E4 are both in its third range.
    let moves = |said: &str| {
        let (_, moves) = line(said, "Hum").split_once(", moves ").expect("it moves");
        let all: Vec<&str> = moves.split(' ').collect();
        assert_eq!([all[0], all[1], all[3]], ["-"; 3], "{moves}");
        (all[2].parse::<f64>().unwrap(), moves.to_string())
    };
    let bars = json!({"what": ["hum"], "bars": "2-3"});
    for asked in [&bars, &json!({"what": ["hum"], "note": "A4 6"})] {
        let said = desk.hears(asked.clone());
        let (by, moves) = moves(&said);
        assert!(by > 4.0, "{said}");
        let often = number(&moves, "(the most about ");
        assert!((often - 3.0).abs() <= 0.2, "{said}");
        assert!(moves.contains(" times a second)"), "{said}");
        assert!(said.contains("Moves is how many dB each"), "{said}");
    }
    // Among others, and with nothing held for long enough, it says how to see it.
    let all = desk.hears(json!({"bars": "2-3"}));
    assert!(!line(&all, "Hum").contains(", moves "), "{all}");
    assert!(all.contains("name one track in `what`, or measure one long `note`"));
    let short = json!([{"notes": "hum/long", "are": "1|1 A4 1\n1|2 A4 1\n1|3 A4 1\n1|4 A4 .5\n1|4.5 A4 .5"}]);
    let short = desk.hears(json!({"what": ["hum"], "bars": "2", "steps": short}));
    assert!(!short.contains(", moves "), "{short}");
    assert!(short.contains("measure one long `note`, such as \"C2 16\""));
    // The same line shows that the movement is gone.
    desk.sets("hum/wobble.on", json!("off"));
    let still = desk.hears(bars);
    assert!(moves(&still).0 < 0.5, "{still}");
}

/// A quarter of an LFO's round, so it only goes up.
#[test]
fn a_filter_that_opens_along_the_bars_is_said_to_get_brighter() {
    let mut desk = Desk::new();
    let steps = json!({"steps": [
        {"add": "track", "name": "Sweep"},
        {"add": "node", "is": "notes", "to": "sweep", "name": "Voice", "inside": [
            {"is": "saw", "name": "Saw"},
            {"is": "filter", "name": "Tone", "set": {"cutoff": "400 Hz"}},
            {"is": "free_lfo", "name": "Rise", "set": {"speed": "0.06 Hz"}}]},
        {"connect": "sweep/rise", "to": "sweep/tone.cutoff", "by": "+24 st"},
        {"add": "clip", "to": "sweep", "name": "Long", "at": "1|1", "loop": "2 bars", "for": "2 bars",
         "notes": "1|1 A2 8"}]});
    desk.with_call(steps, edit).unwrap();
    let bars = json!({"what": ["sweep"], "bars": "1-2"});
    let said = desk.hears(bars.clone());
    let opens = line(&said, "Sweep");
    assert!(opens.ends_with(" times brighter along the bars"), "{said}");
    assert!(number(opens, ", gets ") >= 1.2, "{said}");
    desk.sets("sweep/rise.on", json!("off"));
    let still = desk.hears(bars);
    assert!(!still.contains(" along the bars"), "{still}");
}

#[test]
fn a_note_without_a_recording_says_so() {
    let mut desk = Desk::new();
    let kit = json!({"steps": [
        {"add": "track", "name": "Kit"},
        {"add": "node", "is": "notes", "name": "Hits", "to": "kit", "inside": [{"is": "sampler", "name": "Pads"}]}
    ]});
    desk.with_call(kit, edit).unwrap();
    let e2 = json!({"what": ["kit"], "note": "E2 1"});
    let said = desk.hears(e2.clone());
    let none = "Kit: silent. Kit/Pads has no samples at all";
    assert_eq!(line(&said, "Kit"), none);
    assert!(!said.contains("automation"));

    let records = desk.song.stage().song().records();
    let mut nodes = records.of(Kind::Node).map(|(id, _)| id);
    let pads = nodes.find(|id| records.name(*id) == Some("Pads")).unwrap();
    drop(nodes);
    let mut steps = vec![];
    desk.song.make_steps(|song| {
        let sample = song.new_id(Kind::Sample);
        let fields: [(&str, Value); 5] = [
            ("name", "break".into()),
            ("file", "break.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", 1_000i64.into()),
            ("channels", 2i64.into()),
        ];
        steps.push(Step::make(sample, fields));
        for (order, [low, high]) in [[36i64, 36], [50, 52]].into_iter().enumerate() {
            let line = song.new_id(Kind::Entry);
            let fields: [(&str, Value); 6] = [
                ("in", pads.into()),
                ("list", "samples".into()),
                ("order", (order as f64).into()),
                ("set.sample", sample.into()),
                ("set.lowest", low.into()),
                ("set.highest", high.into()),
            ];
            steps.push(Step::make(line, fields));
        }
        let level = song
            .records()
            .own_node(song.records().track_of(pads).unwrap(), Part::Level);
        let curve = song.new_id(Kind::Curve);
        let fields: [(&str, Value); 2] =
            [("node", level.unwrap().into()), ("setting", "pan".into())];
        steps.push(Step::make(curve, fields));
        let fields: [(&str, Value); 4] = [
            ("in", curve.into()),
            ("at", time::Ticks(0).into()),
            ("value", 50.0.into()),
            ("then", "hold".into()),
        ];
        steps.push(Step::make(song.new_id(Kind::Point), fields));
    });
    let by = By::new(&Who::new("p1"), 0, 1);
    desk.song.edit(steps, stage::Ask::person(by)).unwrap();
    let said = desk.hears(e2);
    let some = "Kit: silent. Kit/Pads has no sample for E2. It has some for C2 and D3 to E3";
    assert_eq!(line(&said, "Kit"), some);
    let left_out = "\n\nKit has automation, and it's left out here: each setting is as it's set. To hear it with that, use `bars`.\n\n";
    assert!(said.contains(left_out), "{said}");
    // It has one for this note, so that isn't why.
    let said = desk.hears(json!({"what": ["kit"], "note": "C2 1"}));
    let missing = "Kit: silent. The sample \"break\", which its notes play, is missing";
    assert_eq!(line(&said, "Kit"), missing);
    assert!(said.contains("\n\nThe sample \"break\" is missing, so it's silent here.\n\n"));
    // Its box is asked first: there's a recording for this one, and the box doesn't play it.
    let steps = json!({"steps": [{"set": {"kit/hits.lowest": "D3"}}]});
    desk.with_call(steps, edit).unwrap();
    let said = desk.hears(json!({"what": ["kit"], "note": "C2 1"}));
    let outside = "Kit: silent. Kit/Hits only plays D3 to G9, not C2";
    assert_eq!(line(&said, "Kit"), outside);
    // And if that box and the recordings have no notes in common, it says both.
    let steps = json!({"steps": [{"set": {"kit/hits.lowest": "C4", "kit/hits.highest": "C5"}}]});
    desk.with_call(steps, edit).unwrap();
    let said = desk.hears(json!({"what": ["kit"], "note": "E2 1"}));
    let outside = "Kit: silent. Kit/Hits only plays C4 to C5, not E2";
    assert_eq!(line(&said, "Kit"), outside);
    let said = desk.hears(json!({"what": ["kit"], "note": "C4 1"}));
    let apart = "Kit: silent. Kit/Pads only has samples for C2 and D3 to E3, and Kit/Hits only plays C4 to C5";
    assert_eq!(line(&said, "Kit"), apart);
}

impl Desk {
    /// Only these notes: the bass plays C2 on every quarter note, and the tune the same on the third. Both go round every
    /// four of them, for eight.
    fn with_one_clash() -> Desk {
        let mut desk = Desk::new();
        let records = desk.song.stage().song().records();
        let old = records.of(Kind::Note).map(|(id, _)| Step::Remove(id));
        let mut steps: Vec<Step> = old.collect();
        let clips = ["Bass", "Tune"].map(|name| {
            let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
            let track = tracks.find(|id| records.name(*id) == Some(name)).unwrap();
            records.naming_of(track, Kind::Clip).next().unwrap()
        });
        for (clip, quarters) in clips.into_iter().zip([&[0, 1, 2, 3][..], &[2]]) {
            for &quarter in quarters {
                let id = desk.song.make_steps(|song| song.new_id(Kind::Note));
                let fields: [(&str, Value); 5] = [
                    ("in", clip.into()),
                    ("at", Ticks(quarter * 960).into()),
                    ("len", Ticks(768).into()),
                    ("pitch", 36i64.into()),
                    ("vel", 100i64.into()),
                ];
                steps.push(Step::make(id, fields));
            }
        }
        desk.does(steps);
        desk
    }

    /// As a person would, so it lands at once.
    #[track_caller]
    fn does(&mut self, steps: Vec<Step>) {
        let by = By::new(&Who::new("p1"), 0, 1);
        self.song.edit(steps, Ask::person(by)).unwrap();
    }
}

#[test]
fn a_clash_is_told_at_its_bars_and_beats_and_is_gone_when_one_is_muted() {
    let mut desk = Desk::with_one_clash();
    let said = desk.hears(json!({"bars": "1-2"}));
    let clash = line(&said, "Bass and Tune");
    assert!(clash.contains(" at 1|3 to "), "{said}");
    assert!(clash.contains(", 2|3 to "), "{said}");

    let records = desk.song.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let tune = tracks.find(|id| records.name(*id) == Some("Tune")).unwrap();
    let mute = records.own_node(tune, Part::Mute).unwrap();
    drop(tracks);
    desk.sets(&format!("{mute}.mute"), json!("on"));
    let said = desk.hears(json!({"bars": "1-2"}));
    assert!(!said.contains("lash"), "{said}");
}

#[test]
fn clashes_are_counted_in_the_songs_signature() {
    let mut desk = Desk::with_one_clash();
    let signature = Id::new(Kind::Signature, 2);
    desk.does(vec![
        Step::set(signature, "top", 7i64),
        Step::set(signature, "bottom", 8i64),
    ]);
    // Three bars of 7/8 are ten quarter notes and a half.
    let said = desk.hears(json!({"bars": "1-3"}));
    let clash = line(&said, "Bass and Tune");
    assert!(clash.contains(" at 1|5 to "), "{said}");
    assert!(clash.contains(", 2|6 to "), "{said}");
}

#[test]
fn clashes_are_placed_by_a_tempo_that_glides() {
    let mut desk = Desk::with_one_clash();
    let faster = desk.song.make_steps(|song| song.new_id(Kind::Tempo));
    let fields: [(&str, Value); 3] = [
        ("at", Ticks(8 * 960).into()),
        ("bpm", 200.0.into()),
        ("then", "hold".into()),
    ];
    desk.does(vec![
        Step::set(Id::new(Kind::Tempo, 1), "then", "line"),
        Step::make(faster, fields),
    ]);
    let said = desk.hears(json!({"bars": "1-2"}));
    let clash = line(&said, "Bass and Tune");
    assert!(clash.contains(" at 1|3 to "), "{said}");
    assert!(clash.contains(", 2|3 to "), "{said}");
}

#[test]
fn clashes_are_placed_by_a_tempo_that_still_waits_to_land() {
    let mut desk = Desk::with_one_clash();
    desk.song.play().unwrap();
    desk.song.go_on(1_000, |_| {}).unwrap();
    let faster = Step::set(Id::new(Kind::Tempo, 1), "bpm", 200.0);
    let by = By::new(&Who::new("agent"), 0, 1);
    let asked = desk.song.edit(vec![faster], Ask::agent(by)).unwrap();
    assert!(asked.unwrap().landed.is_none(), "it waits for the next bar");
    let said = desk.hears(json!({"bars": "1-2"}));
    let clash = line(&said, "Bass and Tune");
    assert!(clash.contains(" at 1|3 to "), "{said}");
    assert!(clash.contains(", 2|3 to "), "{said}");
}

#[test]
fn notes_that_begin_with_the_kick_are_counted_on_each_track() {
    let mut desk = Desk::with_one_clash();
    let without = desk.hears(json!({"bars": "1-2"}));
    assert!(!without.contains("on a kick"), "{without}");

    // The bass is now the kick. The tune's note begins with its third in each bar.
    let records = desk.song.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let bass = tracks.find(|id| records.name(*id) == Some("Bass")).unwrap();
    drop(tracks);
    desk.does(vec![Step::set(bass, "name", "Kick")]);
    let said = desk.hears(json!({"bars": "1-2"}));
    assert!(line(&said, "Tune").ends_with(", 2 on a kick"), "{said}");
    assert!(!line(&said, "Kick").contains("on a kick"), "{said}");
    // It's counted against the kick also when that one isn't listened to.
    let alone = desk.hears(json!({"bars": "1-2", "what": ["tune"]}));
    assert!(line(&alone, "Tune").ends_with(", 2 on a kick"), "{alone}");
}

/// Everything a person could see of the song: what's in it, what was done to it, and what's still to land.
fn all_of(desk: &Desk) -> (Records, Option<u64>, usize) {
    let stage = desk.song.stage();
    let newest = stage.song().since(0).next_back();
    let newest = newest.map(|change| change.number);
    (
        stage.song().records().clone(),
        newest,
        stage.waiting().len(),
    )
}

/// Words such as `n46` or `c12`.
fn ids(said: &str) -> Vec<&str> {
    let words = said.split(|c: char| !c.is_ascii_alphanumeric());
    let is_id = |word: &&str| {
        let mut letters = word.chars();
        let first = letters.next().is_some_and(|c| c.is_ascii_lowercase());
        first && word.len() > 1 && letters.all(|c| c.is_ascii_digit())
    };
    words.filter(is_id).collect()
}

#[test]
fn steps_are_measured_and_nothing_changes() {
    let mut desk = Desk::new();
    let macro_on_a_filter = json!({"steps": [
        {"add": "node", "is": "filter", "name": "Tone", "to": "bass", "set": {"cutoff": "200 Hz"}},
        {"add": "macro", "name": "Bite"},
        {"connect": "bite", "to": "bass/tone.cutoff", "by": "+48 st"}
    ]});
    desk.with_call(macro_on_a_filter, edit).unwrap();
    let before = all_of(&desk);
    let mut all_tried = vec![];
    // With the same `what`, steps give the same lines as the song.
    for what in [
        json!({"bars": "1-2", "what": ["main", "bass", "tune"]}),
        json!({"what": ["bass"], "note": "C2 1 v100"}),
    ] {
        let as_it_is = desk.hears(what.clone());
        let mut tried = what.clone();
        tried["steps"] = json!([{"set": {"bite": "100 %"}}]);
        let tried = desk.hears(tried);
        let first = tried.lines().next().unwrap();
        assert!(
            first.ends_with(" Your step is in it too, but not in the song."),
            "{tried}"
        );
        let [closed, open] =
            [&as_it_is, &tried].map(|said| number(line(said, "Bass"), "brightness "));
        assert!(open > closed * 1.2, "{as_it_is}\n\n{tried}");
        assert!(before == all_of(&desk));
        assert_eq!(desk.hears(what.clone()), as_it_is);
        all_tried.push((what, tried));
    }
    // Once it's made, it measures just as it did when it was tried.
    let steps = json!({"steps": [{"set": {"bite": "100 %"}}]});
    desk.with_call(steps, edit).unwrap();
    for (what, tried) in all_tried {
        let made = desk.hears(what);
        let numbers = |said: &str| said.split_once('\n').unwrap().1.to_string();
        assert_eq!(numbers(&made), numbers(&tried));
    }
}

/// `main` alone measures only the final mix (#2165), and says the same of it.
#[test]
fn main_alone_gives_the_numbers_of_the_mix() {
    let mut desk = Desk::new();
    let all = desk.hears(json!({"bars": "1-2"}));
    let alone = desk.hears(json!({"bars": "1-2", "what": ["main"]}));
    assert_eq!(line(&alone, "Together"), line(&all, "Together"));
    assert!(
        alone.contains(" weren't measured by themselves,"),
        "{alone}"
    );
    assert!(!alone.contains("Each track by itself"), "{alone}");
}

#[test]
fn a_track_that_is_only_tried_is_heard_by_its_name() {
    let mut desk = Desk::new();
    let before = all_of(&desk);
    let steps = json!([
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "lead", "name": "Line", "at": "9|1", "loop": "1 bar", "for": "2 bars", "notes": "1|1 C4 2"}
    ]);
    let said = desk.hears(json!({"bars": "9", "what": ["lead"], "steps": steps}));
    assert!(line(&said, "Lead").contains(", 1 note C4"), "{said}");
    assert!(number(line(&said, "Lead"), "loudness ") > -40.0, "{said}");
    let says = " Your 3 steps are in it too, but not in the song.";
    assert!(said.lines().next().unwrap().ends_with(says), "{said}");
    assert_eq!(ids(&said), [""; 0], "{said}");
    assert!(before == all_of(&desk));
}

#[test]
fn a_private_try_measures_just_as_it_does_once_it_is_applied() {
    let mut desk = Desk::new();
    let filter = json!({"add": "node", "is": "filter", "name": "Tone", "to": "bass", "set": {"cutoff": "200 Hz"}});
    let lead = json!([
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "lead", "name": "Line", "at": "1|1", "loop": "1 bar", "for": "2 bars", "notes": "1|1 C4 2"}
    ]);
    let what = json!({"bars": "1-2"});
    let as_it_is = desk.hears(what.clone());
    let before = all_of(&desk);
    for steps in [json!([filter]), lead] {
        desk.with_call(json!({"try": "a", "steps": steps}), edit)
            .unwrap();
    }
    let with = |more: Json| {
        let mut fields = what.clone();
        let all = more.as_object().unwrap().clone();
        fields.as_object_mut().unwrap().extend(all);
        fields
    };
    // With the same `what`, a try gives the same lines as the song once it's applied.
    let all = json!(["main", "bass", "tune", "lead"]);
    let tried = desk.hears(with(json!({"try": "a", "what": all})));
    let first = tried.lines().next().unwrap();
    assert!(
        first.ends_with(" Your try \"a\" is in it too, but not in the song."),
        "{tried}"
    );
    assert!(number(line(&tried, "Lead"), "loudness ") > -40.0, "{tried}");
    // Steps go on top of it.
    let open = json!([{"set": {"bass/tone.cutoff": "2 kHz"}}]);
    let opened = desk.hears(with(json!({"try": "a", "steps": open})));
    let says = " Your try \"a\" and your step are in it too, but not in the song.";
    assert!(opened.lines().next().unwrap().ends_with(says), "{opened}");
    let [closed, open] = [&tried, &opened].map(|said| number(line(said, "Bass"), "brightness "));
    assert!(open > closed * 1.2, "{tried}\n\n{opened}");
    assert!(before == all_of(&desk));
    assert_eq!(desk.hears(what.clone()), as_it_is);

    desk.with_call(json!({"apply": "a"}), edit).unwrap();
    let numbers = |said: &str| said.split_once('\n').unwrap().1.to_string();
    let applied = desk.hears(with(json!({"what": all})));
    assert_eq!(numbers(&applied), numbers(&tried));

    // What no longer fits is named, and isn't measured.
    for steps in [
        json!([{"set": {"bass/tone.cutoff": "2 kHz"}}]),
        json!([{"set": {"lead.level": "-6 dB"}}]),
    ] {
        desk.with_call(json!({"try": "b", "steps": steps}), edit)
            .unwrap();
    }
    desk.with_call(json!({"steps": [{"remove": "bass/tone"}]}), edit)
        .unwrap();
    let tried = desk.hears(with(json!({"try": "b"})));
    let first = tried.lines().next().unwrap();
    assert!(first.contains("Edit 1 of \"b\""), "{tried}");
    assert!(
        first.ends_with(". What doesn't fit isn't in this."),
        "{tried}"
    );
}

/// The song only looks at all of an edit once its steps are done, so an agent could otherwise measure what it can't make.
#[test]
fn what_an_edit_would_be_refused_for_is_refused_in_the_same_words() {
    let mut desk = Desk::new();
    let clip = |name| json!({"add": "clip", "to": "bass", "name": name, "at": "17|1", "loop": "1 bar", "for": "2 bars", "notes": "1|1 C2 1"});
    let before = all_of(&desk);
    for (steps, wrong) in [
        (
            json!([{"set": {"bass.level": "-6 dB"}}, {"set": {"bass.nothing": 1}}]),
            "Step 2: ",
        ),
        (
            json!([clip("One"), clip("Two")]),
            " is in the way: it goes from 17|1 to 19|1. ",
        ),
        (
            json!([{"connect": "bass", "to": "tune", "by": "-12 dB"}, {"connect": "tune", "to": "bass", "by": "-12 dB"}]),
            "This would feed back into itself: ",
        ),
        (json!([]), "`steps` is empty"),
    ] {
        let tried = json!({"bars": "17", "steps": steps});
        let no = desk.with_call(tried, |call| tools::hear(call).map(|_| ()));
        let no = no.unwrap_err();
        assert!(no.contains(wrong), "{no}");
        let edits = desk.with_call(json!({"steps": steps}), edit).unwrap_err();
        // Each takes new ids, and says one where a name could mean two things.
        let plain = |said: &str| {
            let ids = ids(said).into_iter();
            ids.fold(said.to_string(), |said, id| said.replace(id, "id"))
        };
        assert_eq!(plain(&edits), plain(&no) + " Nothing was changed.");
        assert!(before == all_of(&desk));
    }
}

/// Nothing of theirs is written over by measuring. The agent still hasn't seen it, so the edit itself waits for that.
#[test]
fn what_someone_else_changed_is_only_in_the_way_of_the_edit() {
    let mut desk = Desk::new();
    let records = desk.song.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let bass = tracks.find(|id| records.name(*id) == Some("Bass"));
    let level = records.own_node(bass.unwrap(), Part::Level).unwrap();
    drop(tracks);
    let theirs = Ask::agent(By::new(&Who::new("Marlow"), 0, 1));
    let turned = vec![Step::set(level, "set.level", -3.0)];
    desk.song.edit(turned, theirs).unwrap();
    let steps = json!([{"set": {"bass.level": "-20 dB"}}]);
    desk.hears(json!({"bars": "1", "steps": steps}));
    let no = desk.with_call(json!({"steps": steps}), edit).unwrap_err();
    let first = "Someone else changed this, and you hadn't seen it yet:\n";
    assert!(no.starts_with(first), "{no}");
}

/// The tempo glides from 90 at the start to 150 at bar 5.
fn glides_up(desk: &mut Desk) {
    let faster = desk.song.make_steps(|song| song.new_id(Kind::Tempo));
    let fields: [(&str, Value); 3] = [
        ("at", Ticks(16 * 960).into()),
        ("bpm", 150.0.into()),
        ("then", "hold".into()),
    ];
    let first = Id::new(Kind::Tempo, 1);
    desk.does(vec![
        Step::set(first, "bpm", 90.0),
        Step::set(first, "then", "line"),
        Step::make(faster, fields),
    ]);
}

#[test]
fn a_loop_with_nothing_wrong_has_no_line_about_timing_while_the_tempo_glides() {
    let mut desk = Desk::with_one_clash();
    glides_up(&mut desk);
    let said = desk.hears(json!({"bars": "1-4"}));
    assert!(!said.contains("Notes that don't sound"), "{said}");
}

/// The same loop on a recording, which begins with 40 ms of silence or none.
#[test]
fn every_hit_of_a_recording_that_begins_with_silence_is_late_by_as_much() {
    let mut desk = Desk::new();
    let kit = json!({"steps": [
        {"add": "track", "name": "Kit"},
        {"add": "node", "is": "notes", "name": "Hits", "to": "kit", "inside": [{"is": "sampler", "name": "Pads"}]},
        {"add": "clip", "to": "kit", "name": "Beat", "at": "1|1", "loop": "1 bar", "for": "4 bars",
         "notes": "1|1 C2 1 v100\n1|2 C2 1 v100\n1|3 C2 1 v100\n1|4 C2 1 v100"}
    ]});
    desk.with_call(kit, edit).unwrap();
    glides_up(&mut desk);

    let records = desk.song.stage().song().records();
    let mut nodes = records.of(Kind::Node).map(|(id, _)| id);
    let pads = nodes.find(|id| records.name(*id) == Some("Pads")).unwrap();
    drop(nodes);
    let mut steps = vec![];
    desk.song.make_steps(|song| {
        let sample = song.new_id(Kind::Sample);
        let fields: [(&str, Value); 5] = [
            ("name", "late".into()),
            ("file", "late.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", 4_320i64.into()),
            ("channels", 2i64.into()),
        ];
        steps.push(Step::make(sample, fields));
        let fields: [(&str, Value); 5] = [
            ("in", pads.into()),
            ("list", "samples".into()),
            ("order", 0.0.into()),
            ("set.sample", sample.into()),
            ("set.follow", false.into()),
        ];
        steps.push(Step::make(song.new_id(Kind::Entry), fields));
    });
    desk.does(steps);
    // 40 ms of nothing, and then a short burst.
    let mut sound = vec![[0.0f32; 2]; 4_320];
    for (i, sample) in sound[1_920..].iter_mut().enumerate() {
        let level = 0.5 * (-(i as f32) / 400.0).exp();
        *sample = [level * (i as f32 * 0.9).cos(); 2];
    }
    desk.song.loaded(vec![("late.wav", 48_000, sound)]);

    let said = desk.hears(json!({"what": ["kit"], "bars": "1-2"}));
    let off = line(said.split_once("count as one):").expect(&said).1, "Kit");
    assert_eq!(
        off,
        "Kit: 8 of 8 start 40 ms late, at 1|1, 1|2, 1|3 and 5 more"
    );
}

impl Desk {
    #[track_caller]
    fn edits(&mut self, steps: Json) {
        self.with_call(json!({"steps": steps}), edit).unwrap();
    }

    /// Test song 1 with another track: one note that fills the first bar of every four, from a saw.
    fn with_one_long_note() -> Desk {
        let mut desk = Desk::new();
        desk.edits(json!([
            {"add": "track", "name": "Try"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "try", "inside": [{"is": "saw"}]},
            {"add": "clip", "to": "try", "name": "Long", "at": "1|1", "loop": "4 bars", "for": "8 bars",
             "notes": "1|1 C2 4 v100"},
        ]));
        desk
    }
}

/// The agent's own case (#2162): two busses with a compressor each, and on one of them makeup gain and a tape stage after it.
#[test]
fn how_far_a_compressor_turns_down_is_told_whatever_comes_after_it() {
    let mut desk = Desk::new();
    let glue = |bus: &str| {
        json!({"add": "node", "is": "compressor", "name": "Glue", "to": bus,
               "set": {"threshold": "-40 dB", "makeup": "0 dB"}})
    };
    desk.edits(json!([
        {"add": "track", "name": "Drum bus"},
        {"add": "track", "name": "Music bus"},
        glue("drum bus"),
        glue("music bus"),
        {"connect": "bass", "to": "drum bus", "by": "0 dB"},
        {"disconnect": "bass", "from": "main"},
        {"connect": "tune", "to": "music bus", "by": "0 dB"},
        {"disconnect": "tune", "from": "main"},
    ]));
    let asks = json!({"bars": "1-2", "what": ["main", "drum bus", "music bus"]});
    let plain = desk.hears(asks.clone());
    desk.edits(json!([
        {"set": {"drum bus/glue.makeup": "9 dB"}},
        {"add": "node", "is": "drive", "name": "Tape", "to": "drum bus", "after": "glue"},
    ]));
    let louder = desk.hears(asks);
    // What the agent had to guess from is another number now, and what it wanted to know is the same.
    assert_ne!(line(&plain, "Drum bus"), line(&louder, "Drum bus"));
    for bus in ["Drum bus", "Music bus"] {
        let name = format!("{bus}/Glue, turned down");
        let says = line(&louder, &name);
        assert_eq!(line(&plain, &name), says);
        assert!(number(says, "usually ") > 1.0, "{louder}");
    }
    assert!(
        louder.contains("\nMaster/Limiter, turned down: "),
        "{louder}"
    );
    assert!(louder.contains("\nUsually is the middle value"), "{louder}");
}

#[test]
fn only_the_time_with_sound_counts() {
    let mut desk = Desk::with_one_long_note();
    desk.edits(json!([
        {"add": "node", "is": "compressor", "name": "Glue", "to": "try", "set": {"threshold": "-40 dB"}},
    ]));
    let mut says = |bars: &str| {
        let said = desk.hears(json!({"bars": bars, "what": ["try"]}));
        line(&said, "Try/Glue, turned down").to_string()
    };
    // One bar of four has the note.
    let [alone, all] = [says("1"), says("1-4")].map(|line| number(&line, "usually "));
    assert!(alone > 1.0 && (alone - all).abs() < 0.11, "{alone}, {all}");
    // The run-in has it too, and isn't counted.
    let nothing = "Try/Glue, turned down: no sound came to it";
    assert_eq!(says("3"), nothing);
}

/// So whoever adds a device that shows something finds out here if `hear` doesn't tell it.
#[test]
fn every_number_that_a_node_shows_is_told() {
    let nodes = translator::nodes();
    let mut tried = 0;
    for info in nodes.all().iter().filter(|info| !info.shows.is_empty()) {
        let mut desk = Desk::with_one_long_note();
        let to = if info.plays_notes { "try/voice" } else { "try" };
        desk.edits(json!([{"add": "node", "is": info.id, "name": "Device", "to": to}]));
        let said = desk.hears(json!({"bars": "1", "what": ["try"]}));
        for number in &info.shows {
            let what = format!("Device, {}: ", song::setting_in_a_sentence(number));
            let says = said.lines().find(|line| line.contains(&what));
            let says = says.unwrap_or_else(|| panic!("no {what} of {} in {said}", info.id));
            assert!(!says.contains("no sound came"), "{says}");
            tried += 1;
        }
    }
    assert!(tried >= 5, "only {tried}");
}

#[test]
fn devices_are_told_of_what_was_asked_for() {
    let mut desk = Desk::with_one_long_note();
    desk.edits(json!([{"add": "node", "is": "compressor", "name": "Glue", "to": "try"}]));
    let [glue, master] = [
        "\nTry/Glue, turned down: ",
        "\nMaster/Limiter, turned down: ",
    ];
    let offer = "\nName a track in `what` to see what its devices did.";
    let has = |said: &str| [glue, master, offer].map(|line| said.contains(line));
    let whole = desk.hears(json!({"bars": "1"}));
    assert_eq!(has(&whole), [false, true, true], "{whole}");
    let both = desk.hears(json!({"bars": "1", "what": ["main", "try"]}));
    assert_eq!(has(&both), [true, true, false], "{both}");
    // Told or not, it's the same sound.
    assert_eq!(line(&whole, "Together"), line(&both, "Together"));
    let alone = desk.hears(json!({"bars": "1", "what": ["try"]}));
    assert_eq!(has(&alone), [true, false, false], "{alone}");
    let note = desk.hears(json!({"what": ["try"], "note": "C2 1 v100"}));
    assert_eq!(has(&note), [true, true, false], "{note}");
    let now = desk.hears(json!({"what": ["try"]}));
    assert_eq!(has(&now), [true, false, false], "{now}");
    // Steps tell of the tracks they touch, also of a device that's only in them.
    let extra = json!([{"add": "node", "is": "gate", "name": "Extra", "to": "try"}]);
    let tried = desk.hears(json!({"bars": "1", "steps": extra}));
    assert_eq!(has(&tried), [true, true, false], "{tried}");
    assert!(tried.contains("\nTry/Extra, shut: "), "{tried}");
    desk.edits(json!([{"set": {"try/glue.on": "off"}}]));
    let off = desk.hears(json!({"bars": "1", "what": ["try"]}));
    assert!(off.contains("\nTry/Glue: it's off"), "{off}");
}

/// The agent's own case (#2186): Drives in a row, and a macro that pushes the first one harder. Only `distortion` tells.
#[test]
fn drives_in_a_row_show_how_far_each_bends_the_sound() {
    let mut desk = Desk::with_one_long_note();
    let drive = |name: &str, amount: &str| json!({"add": "node", "is": "drive", "name": name, "to": "try", "set": {"amount": amount}});
    desk.edits(json!([
        drive("First", "0 dB"),
        drive("Second", "12 dB"),
        {"add": "macro", "name": "Push"},
        {"connect": "push", "to": "try/first.amount", "by": "+30 dB"},
    ]));
    let asks = json!({"bars": "1", "what": ["try"]});
    // The usual value, or the only one.
    let usual = |said: &str, name: &str| {
        let line = line(said, &format!("Try/{name}, distortion"));
        number(&line.replace("usually ", ""), ": ")
    };
    let before = desk.hears(asks.clone());
    desk.edits(json!([{"set": {"push": "100 %"}}]));
    let after = desk.hears(asks);
    let [first, pushed] = [&before, &after].map(|said| usual(said, "First"));
    assert!(pushed > first + 10.0, "{before}\n{after}");
    assert!(usual(&after, "Second") > 0.0, "{after}");
}
