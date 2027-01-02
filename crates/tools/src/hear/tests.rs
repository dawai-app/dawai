use super::*;
use crate::test_song::{Small, by, small, who};
use crate::{Dawai, Playback, Seen, Someone};
use serde_json::{Value as Json, json};
use song::{Kind, Part, Step, Who};
use stage::{Ask, Asked, Refused, Stage, When};

/// Plays the same tone everywhere, at once and without any other thread.
struct Pretend {
    song: Small,
    was_asked: Option<ToHear>,
    /// The pitches each track plays, or why nothing can be played.
    plays: Result<Vec<Vec<i64>>, String>,
    /// The first of these places is the final mix. They're silent.
    silent: Vec<usize>,
    /// It forgets to answer, as after a fault.
    is_broken: bool,
    is_loaded: bool,
    /// So many seconds of sound, rendered so many times slower than it's played. Nothing: half a second, at once.
    slow: Option<(usize, f64)>,
    starts: Vec<(Id, Vec<(Ticks, i64)>)>,
    /// These go wrong while it plays.
    broken: Vec<Id>,
}

struct Tone {
    left: usize,
    /// How many there are, and how many a second.
    long: usize,
    rate: u32,
    /// So many seconds of work for each second of sound, as a Mac that's too slow would take. 0: the clock says.
    slow: f64,
    starts: Vec<(Id, Vec<(Ticks, i64)>)>,
    pitches: Vec<Vec<i64>>,
    silent: Vec<usize>,
    pieces: Vec<Vec<[f32; 2]>>,
    broken: Vec<Id>,
    song: Records,
}

const LONG: usize = 24_000;

impl Sound for Tone {
    fn rate(&self) -> u32 {
        self.rate
    }
    fn samples(&self) -> usize {
        self.long
    }
    fn took(&self) -> Option<Duration> {
        let done = (self.long - self.left) as f64 / f64::from(self.rate);
        (self.slow > 0.0).then(|| Duration::from_secs_f64(done * self.slow))
    }
    fn piece(&mut self) -> Option<&[Vec<[f32; 2]>]> {
        if self.left == 0 {
            return None;
        }
        let from = self.long - self.left;
        let tone = |i: usize| [((from + i) as f32 * 0.13).sin() * 0.5; 2];
        let places = 0..=self.pitches.len();
        self.pieces = places
            .map(|place| match self.silent.contains(&place) {
                true => vec![[0.0; 2]; 500],
                false => (0..500).map(tone).collect(),
            })
            .collect();
        self.left -= 500;
        Some(&self.pieces)
    }
    fn still_sounding(&self) -> bool {
        false
    }
    fn broken(&mut self) -> Vec<Id> {
        self.broken.clone()
    }
    fn song(&self) -> &Records {
        &self.song
    }
    fn pitches(&self) -> Vec<Vec<i64>> {
        self.pitches.clone()
    }
    fn starts(&self) -> Vec<(Id, Vec<(Ticks, i64)>)> {
        self.starts.clone()
    }
}

impl Dawai for Pretend {
    fn stage(&self) -> &Stage {
        &self.song.made.stage
    }
    fn playback(&self) -> Playback {
        Playback {
            is_playing: self.stage().is_playing(),
            at: self.stage().now().song,
        }
    }
    fn people(&self) -> Vec<Someone> {
        vec![]
    }
    fn joins(&mut self, _: &Who, _: &str) {}
    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.song.made.stage.make_steps(make)
    }
    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.song.made.stage.edit(steps, ask)
    }
    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.song.made.stage.undo(number, ask)
    }
    fn is_loaded(&self, _: Id) -> bool {
        self.is_loaded
    }
    fn recording(&self, _: &str) -> Result<crate::Recording, crate::NotHere> {
        Err(crate::NotHere::Missing)
    }

    fn works(&mut self, _: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        Err("nothing slow is done here".into())
    }

    fn render(&mut self, song: Records, what: ToHear, listens: Listens) -> Result<(), String> {
        self.was_asked = Some(what);
        if self.is_broken {
            return Ok(());
        }
        let (rate, long, slow) = match self.slow {
            // A low rate, so that many seconds of it are measured quickly.
            Some((seconds, slow)) => (8_000, 8_000 * seconds, slow),
            None => (48_000, LONG, 0.0),
        };
        match self.plays.clone() {
            Ok(pitches) => listens(Ok(&mut Tone {
                left: long,
                long,
                rate,
                slow,
                starts: self.starts.clone(),
                pitches,
                silent: self.silent.clone(),
                pieces: vec![],
                broken: self.broken.clone(),
                song,
            })),
            Err(why) => listens(Err(why)),
        }
        Ok(())
    }
    fn take_seen(&mut self, _: &Who) -> Option<Seen> {
        None
    }
    fn keep_seen(&mut self, _: &Who, _: Seen) {}
}

fn pretend() -> Pretend {
    Pretend {
        song: small(),
        was_asked: None,
        plays: Ok(vec![vec![36, 48, 43], vec![], vec![60]]),
        silent: vec![],
        is_broken: false,
        is_loaded: true,
        slow: None,
        starts: vec![],
        broken: vec![],
    }
}

fn hears(dawai: &mut Pretend, fields: Json) -> Result<String, String> {
    let mut call = Call {
        by: &who("Juniper"),
        name: "Juniper",
        is_new: true,
        fields: fields.as_object().unwrap(),
        here: &[],
        dawai,
    };
    let answer = hear(&mut call).map_err(|no| no.to_string())?;
    answer(&|| Ok(())).map_err(|no| no.to_string())
}

fn last(dawai: &Pretend) -> u64 {
    let last = dawai.stage().song().since(0).next_back();
    last.unwrap().number
}

#[test]
fn the_whole_mix_and_every_track() {
    let mut dawai = pretend();
    dawai.silent = vec![2];
    let said = hears(&mut dawai, json!({"bars": "2-3"})).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    let first = format!("Bars 2-3 of the song after #{}.", last(&dawai));
    assert_eq!(lines[0], first);
    let numbers = " that), brightness 993 Hz, width 0 %, balance ";
    assert!(
        lines[1].starts_with("Together, as it leaves Master: loudness -"),
        "{said}"
    );
    assert!(lines[1].contains(" LUFS, peak -6 dB ("), "{said}");
    assert!(lines[1].contains(numbers), "{said}");
    let apart = "Not compared for clashes, as other tracks go into it: Reverb.";
    assert_eq!(
        lines[2..5],
        [apart, "", "Each track by itself, after its level:"]
    );
    assert!(lines[5].starts_with("Bass: loudness ") && lines[5].ends_with(", 3 notes C2 to C3"));
    assert_eq!(lines[6], "Pads: silent. It has no clip in these bars");
    assert!(lines[7].starts_with("Reverb: loudness ") && lines[7].ends_with(", 1 note C4"));
    let means = lines[9..].concat();
    assert_eq!(lines[8], "");
    assert!(
        means.contains("to see how it moves within a sound, name one track in `what`"),
        "{means}"
    );

    let bar = |n: i64| Ticks::from_quarters(4.0 * (n - 1) as f64);
    let Some(ToHear::Bars {
        from,
        to,
        tracks,
        only_these,
        ..
    }) = dawai.was_asked
    else {
        panic!("it's bars");
    };
    assert_eq!((from, to), (bar(2), bar(4)));
    assert_eq!((tracks.len(), only_these), (3, false));
}

/// The same sound as in the two tests around it, but what was measured is asked for without words.
#[test]
fn what_was_measured_is_there_without_words() {
    let dawai = pretend();
    let (bass, voice) = (dawai.song.bass, dawai.song.voice);
    let records = dawai.stage().song().records();
    let mut all = in_order(records, Kind::Track);
    all.retain(|id| *id != Id::MAIN);
    let bar = |n: i64| Ticks::from_quarters(4.0 * (n - 1) as f64);
    let found = |silent: &[usize], broken: &[Id]| {
        let (names, bars) = (Names::new(records), (bar(2), bar(4)));
        let it = Measuring::new(&names, all.clone(), false, bars, None, vec![]);
        let mut sound = Tone {
            left: LONG,
            long: LONG,
            rate: 48_000,
            slow: 0.0,
            starts: vec![],
            pitches: vec![vec![36, 48, 43], vec![], vec![60]],
            silent: silent.to_vec(),
            pieces: vec![],
            broken: broken.to_vec(),
            song: records.clone(),
        };
        let now = Instant::now();
        let heard = in_time::all(&mut sound, it.cut, Some(&it.among), None, now, MOST, 1.0);
        (it.known.found(&heard.unwrap()).unwrap(), it.known)
    };

    let (loud, known) = found(&[], &[]);
    let ids: Vec<Id> = loud.tracks.iter().map(|track| track.id).collect();
    assert_eq!(ids, all);
    assert_eq!(loud.tracks[0].notes, Some((3, 36, 48)));
    assert!(loud.tracks.iter().all(|track| track.silent.is_none()));
    assert!(loud.mix.loudness.is_some() && loud.broken.is_empty());
    // Bass and Pads, on the first beat of bar 2. The reverb has their sound in it.
    let clashes = loud.clashes.unwrap();
    assert_eq!(clashes[0].tracks, [0, 1]);
    let (from, to) = clashes[0].beats[0];
    let beats = [known.at(from), known.at(to)];
    assert_eq!(beats, [4.0, 5.0].map(Ticks::from_quarters));

    let (quiet, _) = found(&[1, 2], &[voice]);
    let silent: Vec<_> = quiet.tracks.iter().map(|track| track.silent).collect();
    let why = [Some(Silence::Broke(voice)), Some(Silence::NoClip), None];
    assert_eq!(silent, why);
    assert_eq!(quiet.clashes, None, "there's only one left to compare");
    assert_eq!(
        (quiet.broken[0].node, quiet.broken[0].track),
        (voice, Some(bass))
    );
}

#[test]
fn a_reverb_doesnt_clash_with_what_goes_into_it() {
    let mut dawai = pretend();
    let said = hears(&mut dawai, json!({"bars": "2-3"})).unwrap();
    let clashes: Vec<&str> = said.lines().skip(2).take(2).collect();
    assert_eq!(clashes[0], "Clashes, the worst first:");
    // The same tone everywhere. The sound is only as long as the first beat.
    assert!(clashes[1].starts_with("Bass and Pads: "), "{said}");
    assert!(clashes[1].contains(" dB, at 2|1 to 2|2"), "{said}");
    assert!(!said.contains("and Reverb: "), "{said}");

    // Pads and what they go into is one sound to compare.
    let fields = json!({"bars": "2", "what": ["pads", "reverb"]});
    dawai.plays = Ok(vec![vec![], vec![]]);
    let said = hears(&mut dawai, fields).unwrap();
    assert!(!said.contains("lash"), "{said}");
}

#[test]
fn millions_of_bars_are_refused_before_anything_is_played() {
    let mut dawai = pretend();
    let said = hears(&mut dawai, json!({"bars": "1-9999999"})).unwrap_err();
    assert_eq!(
        said,
        "That's more than hear can do at once. Ask for fewer bars, such as \"1-8\". If that's still too much, the answer says how many fit."
    );
    assert_eq!(dawai.was_asked, None);
}

#[test]
fn some_tracks_are_heard_by_themselves() {
    let mut dawai = pretend();
    dawai.plays = Ok(vec![vec![], vec![]]);
    let said = hears(&mut dawai, json!({"bars": "1", "what": ["pads", "bass"]})).unwrap();
    let first = format!(
        "Bar 1 of Pads and Bass after #{}. The other tracks played too, unheard.\n",
        last(&dawai)
    );
    assert!(said.starts_with(&first), "{said}");
    assert!(said.find("\nPads: ") < said.find("\nBass: ") && !said.contains("Reverb: "));
    let Some(ToHear::Bars {
        tracks, only_these, ..
    }) = dawai.was_asked
    else {
        panic!("it's bars");
    };
    assert!(only_these);
    assert_eq!(tracks[1], dawai.song.bass);
}

#[test]
fn one_note_alone_through_a_track() {
    let mut dawai = pretend();
    dawai.plays = Ok(vec![vec![36]]);
    let fields = json!({"what": ["bass"], "note": "C2 .5 v90"});
    let said = hears(&mut dawai, fields.clone()).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    let after = last(&dawai);
    let first = format!("C2 for 0.5 beats at v90, through Bass alone, after #{after}.");
    assert_eq!(lines[0], first);
    assert!(lines[1].starts_with("Bass: loudness ") && lines[1].contains(", peak -6 dB, "));
    assert!(lines[2].starts_with("Together, as it leaves Master: loudness "));
    // Half a second of sound, and the note takes a quarter of one.
    assert!(
        lines[3].starts_with("It's loudest ") && lines[3].contains(" after the note ends."),
        "{said}"
    );
    // The pretend sound is one steady tone.
    assert!(
        lines[4].starts_with("Its brightness stays at about 9"),
        "{said}"
    );
    assert!(lines[5].starts_with("Its pitch is "), "{said}");
    assert_eq!(lines[6..], ["", say::MEANS]);
    let note = ToHear::Note {
        track: dawai.song.bass,
        pitch: 36,
        velocity: 90,
        long: Ticks::from_quarters(0.5),
    };
    assert_eq!(dawai.was_asked, Some(note));

    dawai.silent = vec![0, 1];
    let said = hears(&mut dawai, fields).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    assert!(lines[1].starts_with("Bass: silent, and it isn't clear why."));
    assert_eq!(lines[2], "Together, as it leaves Master: silent");
    assert_eq!(lines[3..], ["", say::MEANS]);
}

#[test]
fn over_two_sections_each_gets_a_line_before_the_tracks() {
    let mut dawai = pretend();
    // "Verse" starts at bar 5. The pretend sound is over before that.
    let said = hears(&mut dawai, json!({"bars": "1-8"})).unwrap();
    let (_, along) = said.split_once("\n\nAlong the bars:\n").expect(&said);
    let lines: Vec<&str> = along.lines().take(4).collect();
    assert!(lines[0].starts_with("1-4: -"), "{said}");
    assert!(lines[0].contains(" LUFS, peak -6 dB ("), "{said}");
    assert!(lines[0].ends_with(" that). Clips of Bass"), "{said}");
    assert_eq!(
        lines[1..],
        [
            "5-8, Verse: silent. Clips of Bass",
            "",
            "Each track by itself, after its level:"
        ]
    );
    assert!(said.ends_with(along::MEANS), "{said}");
    // Clips of the grid have no sections.
    dawai.plays = Ok(vec![vec![36]]);
    let said = hears(&mut dawai, json!({"what": ["Row 1"]})).unwrap();
    assert!(!said.contains("Along the bars"), "{said}");
}

#[test]
fn a_muted_track_isnt_named_along_the_bars() {
    let mut dawai = pretend();
    let (bass, made) = (dawai.song.bass, &mut dawai.song.made);
    let records = made.song().records();
    let pads = (records.of(Kind::Track).map(|(id, _)| id))
        .find(|id| records.name(*id) == Some("Pads"))
        .unwrap();
    made.clip(pads, "Held", 0.0, 32.0, 4.0);
    let mutes = [bass, pads].map(|track| made.own(track, Part::Mute));
    let lines = |dawai: &mut Pretend| {
        let said = hears(dawai, json!({"bars": "1-8"})).unwrap();
        let (_, along) = said.split_once("Along the bars:\n").expect(&said);
        let lines = along.lines().take(2).map(String::from);
        lines.collect::<Vec<_>>()
    };
    let said = lines(&mut dawai);
    assert!(said[1].ends_with(". Clips of Bass and Pads"), "{said:?}");
    dawai.song.made.set(mutes[0], "set.mute", true, "Robin");
    let said = lines(&mut dawai);
    assert!(said[1].ends_with(". Clips of Pads"), "{said:?}");
    // Pads sends to the reverb from before its mute, so it can still be heard.
    dawai.song.made.set(mutes[1], "set.mute", true, "Robin");
    let said = lines(&mut dawai);
    assert!(said[1].ends_with(". Clips of Pads"), "{said:?}");
}

#[test]
fn what_waits_to_land_is_named() {
    let mut dawai = pretend();
    dawai.song.made.stage.play();
    dawai.song.made.stage.play_to(36_000);
    let level = dawai.song.made.own(dawai.song.bass, Part::Level);
    let mut numbers = vec![];
    for to in [-3.0, -6.0] {
        let ask = Ask::agent(by("Juniper"));
        let steps = vec![Step::set(level, "set.level", to)];
        numbers.push(dawai.edit(steps, ask).unwrap().unwrap().number);
        let said = hears(&mut dawai, json!({"bars": "2"})).unwrap();
        let first = said.lines().next().unwrap();
        let waits = match numbers[..] {
            [one] => format!("#{one} hasn't landed yet, and is in it."),
            [one, two] => format!("#{one} and #{two} haven't landed yet, and are in it."),
            _ => unreachable!(),
        };
        assert!(first.ends_with(&waits), "{first}");
    }
}

#[test]
fn a_recording_that_isnt_loaded_is_named() {
    let mut dawai = pretend();
    let made = &mut dawai.song.made;
    let sampler = made.node(dawai.song.voice, "sampler", "Sampler");
    let fields = [
        ("name", "break".into()),
        ("file", "break.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 1_000i64.into()),
        ("channels", 2i64.into()),
    ];
    let sample = made.make(Kind::Sample, fields);
    made.set(sampler, "set.recording", sample, "Robin");
    let said = |dawai: &mut Pretend| hears(dawai, json!({"bars": "1"})).unwrap();
    assert!(!said(&mut dawai).contains("loaded"));
    dawai.is_loaded = false;
    let one = "\n\nThe recording \"break\" isn't loaded, so it's silent here.\n\n";
    assert!(said(&mut dawai).contains(one));
    // It isn't on the pads.
    dawai.plays = Ok(vec![vec![]]);
    let pads = hears(&mut dawai, json!({"bars": "1", "what": ["pads"]}));
    assert!(!pads.unwrap().contains("loaded"));
}

#[test]
fn whatever_goes_wrong_is_said() {
    let mut dawai = pretend();
    dawai.plays = Err("a node is missing".into());
    let says = "dawai couldn't play that: a node is missing. Try other bars, or ask the person to look at dawai.";
    assert_eq!(hears(&mut dawai, json!({"bars": "1"})), Err(says.into()));
    dawai.is_broken = true;
    let says = "dawai couldn't play that: there was a fault in dawai. Try other bars, or ask the person to look at dawai.";
    assert_eq!(hears(&mut dawai, json!({"bars": "1"})), Err(says.into()));
}

/// Eight bars of two seconds, which take four times as long to render as to play: 64 s, and a call has 45.
fn slow_eight_bars(slow: f64) -> Pretend {
    let mut dawai = pretend();
    dawai.slow = Some((16, slow));
    let bar = |n: i64| Ticks::from_quarters(4.0 * (n - 1) as f64);
    // One note in bar 1, and one in bar 7.
    let bass = dawai.song.bass;
    dawai.starts = vec![(bass, vec![(bar(1), 36), (bar(7), 48)])];
    dawai
}

#[test]
fn with_no_time_for_all_the_bars_it_answers_with_the_first_of_them() {
    let mut dawai = slow_eight_bars(4.0);
    let fields = json!({"bars": "1-8", "what": ["bass"]});
    let said = hears(&mut dawai, fields).unwrap();
    let first =
        "Bars 1-4 of 1-8: there's no time for more in one call. Go on with \"bars\": \"5-8\".";
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], first, "{said}");
    assert!(lines[1].starts_with("Bars 1-4 of Bass after #"), "{said}");
    assert!(!said.contains(r#"["main"]"#), "{said}");
    // The note in bar 7 isn't among what was heard, and nor is the section that begins at bar 5.
    assert!(said.contains(", 1 note C2"), "{said}");
    assert!(!said.contains("Along the bars"), "{said}");

    // Quick enough, it's all of them and not a word about time.
    let mut dawai = slow_eight_bars(2.0);
    let said = hears(&mut dawai, json!({"bars": "1-8", "what": ["bass"]})).unwrap();
    assert!(said.starts_with("Bars 1-8 of Bass"), "{said}");
    assert!(said.contains(", 3 notes C2 to C3"), "{said}");
    assert!(said.contains("\n5-8, Verse: "), "{said}");
}

/// 43.5 s of the 45: too near to go on past the last place where it could still stop. 41.6 s isn't.
#[test]
fn with_hardly_any_time_to_spare_it_ends_early_too() {
    let mut dawai = slow_eight_bars(2.72);
    let said = hears(&mut dawai, json!({"bars": "1-8"})).unwrap();
    assert!(said.starts_with("Bars 1-6 of 1-8: "), "{said}");
    let more = "Go on with \"bars\": \"7-8\". With \"what\": [\"main\"] more bars fit.\n";
    assert!(said.contains(more), "{said}");
    let mut dawai = slow_eight_bars(2.6);
    let said = hears(&mut dawai, json!({"bars": "1-8"})).unwrap();
    assert!(said.starts_with("Bars 1-8 of the song"), "{said}");
}

#[test]
fn a_try_that_ends_early_compares_with_the_same_bars() {
    let mut dawai = slow_eight_bars(4.0);
    let steps = json!([{"set": {"bass.level": "-3 dB"}}]);
    let said = hears(&mut dawai, json!({"bars": "1-8", "steps": steps})).unwrap();
    let compare =
        "hear the song without the steps: \"what\": [\"main\", \"Bass\"], \"bars\": \"1-4\"";
    assert!(said.contains(compare), "{said}");
}

#[test]
fn what_would_say_nothing_by_halves_is_still_refused() {
    // Not even the first bar fits: 2 s of it would take 100 s.
    let mut dawai = slow_eight_bars(50.0);
    let said = hears(&mut dawai, json!({"bars": "1-8"})).unwrap_err();
    assert!(said.starts_with("Bars 1-8 would take too long."), "{said}");
    // Half of a row's loop says nothing about the row.
    let mut dawai = slow_eight_bars(4.0);
    let said = hears(&mut dawai, json!({"what": ["Row 1"]})).unwrap_err();
    assert!(said.starts_with("Row 1 would take too long"), "{said}");
}

#[test]
fn too_long_says_how_many_bars_would_do() {
    let ends: Vec<f64> = (1..=128).map(|bar| f64::from(bar) * 2.0).collect();
    let says = |bars, fits| too_long(bars, &ends, fits, None).to_string();
    assert_eq!(
        says((1, 128), 81.0),
        "Bars 1-128 would take too long. hear can do about 40 bars of this song at once. Measure it in parts: \"bars\": \"1-40\", then \"41-80\", and so on."
    );
    assert_eq!(
        says((17, 18), 0.5),
        "Bars 17-18 would take too long. hear can do about 1 bar of this song at once. Measure it in parts: \"bars\": \"17\", then \"18\", and so on."
    );
    // Never all that was asked for, whatever it's worked out from.
    assert!(says((1, 4), 500.0).contains("\"1-3\", then \"4\""));
}

#[test]
fn too_long_with_an_aim_says_how_to_find_the_push_for_all_of_it() {
    let ends: Vec<f64> = (1..=128).map(|bar| f64::from(bar) * 2.0).collect();
    let aimed = Aimed {
        limiter: (Id::MAIN, "push"),
        aim: -9.0,
        name: "Master/Limiter.push".into(),
        set: 0.0,
        written: song::Written::new(|x| format!("{x} dB")),
    };
    let says = |fits| too_long((1, 128), &ends, fits, Some(&aimed)).to_string();
    // A sixth of them fits with `aim`, so all of them fit without it.
    let all = says(50.0);
    assert!(all.contains(r#"them with "bars": "1-128""#), "{all}");
    assert!(all.contains("Master/Limiter.push is 0 dB now"), "{all}");
    assert!(all.contains("-9 LUFS"), "{all}");
    // Not even without it.
    let parts = says(10.0);
    assert!(parts.contains(r#""bars": "1-30", then "31-60""#), "{parts}");
}

#[test]
fn a_node_that_breaks_on_the_way_is_named() {
    let mut dawai = pretend();
    dawai.broken = vec![dawai.song.voice];
    dawai.silent = vec![1];
    let name = {
        let records = dawai.stage().song().records();
        Names::new(records).name(dawai.song.voice)
    };
    for fields in [
        json!({"bars": "1"}),
        json!({"what": ["bass"], "note": "C2 1"}),
    ] {
        if fields.get("note").is_some() {
            dawai.plays = Ok(vec![vec![36]]);
        }
        let said = hears(&mut dawai, fields).unwrap();
        let silent = format!("\nBass: silent. {name} broke while this played\n");
        assert!(said.contains(&silent), "{said}");
        let once = format!("\n\n{name} broke while this played and was switched off");
        assert_eq!(said.matches(&once).count(), 1, "{said}");
    }
}

/// What's rendered has every edit in it, so the note is as long as it will be then.
#[test]
fn a_note_ends_by_the_tempo_that_waits_to_land() {
    let mut dawai = pretend();
    dawai.plays = Ok(vec![vec![36]]);
    let records = dawai.stage().song().records();
    let tempo = records.of(Kind::Tempo).next().unwrap().0;
    let bpm = records.value(tempo, "bpm").unwrap().number().unwrap();
    dawai.song.made.stage.play();
    dawai.song.made.stage.play_to(36_000);
    let ask = Ask::agent(by("Juniper"));
    let asked = dawai.edit(vec![Step::set(tempo, "bpm", bpm / 2.0)], ask);
    assert_eq!(asked.unwrap().unwrap().landed, None);
    // The pretend sound lasts half a second.
    let beats = 0.25 / 60.0 * (bpm / 2.0);
    let fields = json!({"what": ["bass"], "note": format!("C2 {beats}")});
    let said = hears(&mut dawai, fields).unwrap();
    assert!(
        said.contains(" rings for 250 ms after the note ends."),
        "{said}"
    );
}

#[test]
fn what_is_only_tried_is_said_after_what_waits() {
    let mut dawai = pretend();
    dawai.song.made.stage.play();
    dawai.song.made.stage.play_to(36_000);
    let level = dawai.song.made.own(dawai.song.bass, Part::Level);
    let ask = Ask::agent(by("Juniper"));
    let steps = vec![Step::set(level, "set.level", -3.0)];
    let one = dawai.edit(steps, ask).unwrap().unwrap().number;
    let down = json!({"set": {"bass.level": "-9 dB"}});
    let same = json!({"set": {"bass.level": "-3 dB"}});
    for (steps, says) in [
        (
            json!([down]),
            "Your step is in it too, but not in the song.",
        ),
        (
            json!([down, {"set": {"pads.level": "-9 dB"}}]),
            "Your 2 steps are in it too, but not in the song.",
        ),
        (
            json!([same]),
            "Your step changes nothing, so this is the song as it is.",
        ),
        (
            json!([same, {"set": {"bass.mute": "off"}}]),
            "Your steps change nothing, so this is the song as it is.",
        ),
    ] {
        let said = hears(&mut dawai, json!({"bars": "2", "steps": steps})).unwrap();
        let first = format!(
            "Bar 2 of the song after #{one}. #{one} hasn't landed yet, and is in it. {says}"
        );
        assert_eq!(said.lines().next(), Some(&first[..]));
        assert_eq!(last(&dawai), one);
    }
}

#[test]
fn a_row_or_a_clip_of_the_grid_is_heard_once_round() {
    let mut dawai = pretend();
    dawai.plays = Ok(vec![vec![36]]);
    let (bass, idea) = (dawai.song.bass, dawai.song.idea);
    for (what, first) in [
        ("Row 1", "Row 1, once round from silence: 1 bar, after #"),
        (
            "bass/idea",
            "Bass/Idea, once round from silence: 1 bar, after #",
        ),
    ] {
        let said = hears(&mut dawai, json!({"what": [what]})).unwrap();
        assert!(said.starts_with(first), "{said}");
        let only = match what {
            "Row 1" => ". Only its clips play.",
            _ => ". Only it plays.",
        };
        assert!(said.lines().next().unwrap().ends_with(only), "{said}");
        assert!(!said.contains("timeline's automation"), "{said}");
        let Some(ToHear::Bars {
            from,
            to,
            ref tracks,
            only_these,
            ref launched,
            ..
        }) = dawai.was_asked
        else {
            panic!("it's bars");
        };
        assert_eq!((from, to), (Ticks(0), Ticks::from_quarters(4.0)));
        assert_eq!((&tracks[..], only_these), (&[bass][..], false));
        assert_eq!(launched[..], [idea]);
    }
    // A step that makes the loop longer counts.
    let longer = json!({"set": {"bass/idea.loop": "2 bars"}});
    let said = hears(&mut dawai, json!({"what": ["Row 1"], "steps": [longer]})).unwrap();
    assert!(said.contains("from silence: 2 bars, after #"), "{said}");
}

#[test]
fn a_row_says_that_the_timelines_automation_is_in_it() {
    let mut dawai = pretend();
    dawai.plays = Ok(vec![vec![36]]);
    // Pads isn't heard, so what moves it says nothing.
    let pads = json!({"curve": "pads.level", "are": "1|1 -9 dB"});
    let said = hears(&mut dawai, json!({"what": ["Row 1"], "steps": [pads]})).unwrap();
    assert!(!said.contains("timeline's automation"), "{said}");
    // Its first point comes after the bars that are played.
    let bass = json!({"curve": "bass.level", "are": "9|1 -9 dB"});
    let said = hears(&mut dawai, json!({"what": ["Row 1"], "steps": [bass]})).unwrap();
    let line = "The timeline's automation is in it, as at bar 1: it sets Bass.level there. Launched at another place in the song, this can sound different.";
    assert!(said.lines().any(|one| one == line), "{said}");
    // A macro that goes into Bass's filter.
    let energy = json!({"curve": "Energy", "are": "1|1 20 %"});
    let said = hears(&mut dawai, json!({"what": ["Row 1"], "steps": [energy]})).unwrap();
    assert!(said.contains(": it sets Energy there."), "{said}");
}

#[test]
fn bars_heard_while_something_is_launched_or_soloed_say_that_neither_is_in_them() {
    let mut dawai = pretend();
    let (bass, idea) = (dawai.song.bass, dawai.song.idea);
    let ask = || Ask::agent(by("Fern")).at(When::Now);
    let stage = &mut dawai.song.made.stage;
    let solo = stage::Act::Solo { track: bass };
    stage.cue("solo", vec![solo], ask()).unwrap();
    let said = hears(&mut dawai, json!({"me": "Juniper", "bars": "1-2"})).unwrap();
    let line = "This is the song's timeline. It's measured as if nothing were soloed.";
    assert!(said.contains(line), "{said}");
    let launch = stage::Act::Launch { clip: idea };
    let stage = &mut dawai.song.made.stage;
    stage.cue("launch", vec![launch], ask()).unwrap();
    let said = hears(&mut dawai, json!({"me": "Juniper", "bars": "1-2"})).unwrap();
    assert!(!said.contains("tempo is moved"), "{said}");
    dawai
        .song
        .made
        .stage
        .turns_the_tempo(90.0, &crate::test_song::who("Fern"));
    let said = hears(&mut dawai, json!({"me": "Juniper", "bars": "1-2"})).unwrap();
    let tempo = "\nThe tempo is moved now. This is measured at the song's own.";
    assert!(said.contains(tempo), "{said}");
    let line = "What's launched or stopped now isn't in it, and it's measured as if nothing were soloed. To hear what's playing now, leave out `bars`.";
    assert!(said.contains(line), "{said}");
}

/// The three tracks of the small song and 19 more that play a note each.
fn twenty_two_tracks() -> Pretend {
    let mut dawai = pretend();
    for n in 4..=22 {
        let track = dawai.song.made.track(&format!("Track {n}"), f64::from(n));
        dawai.song.made.bass(track);
    }
    dawai.plays = Ok(vec![vec![60]; 22]);
    dawai
}

/// The names that the lines under `Each track by itself` begin with.
fn lines_of(said: &str) -> Vec<&str> {
    let (_, tracks) = said.split_once("after its level:\n").unwrap_or_default();
    let lines = tracks.lines().take_while(|line| !line.is_empty());
    lines
        .filter_map(|line| Some(line.split_once(": loudness")?.0))
        .collect()
}

/// The mix's line, and all that's said of clashes.
fn the_mix(said: &str) -> &str {
    let from = said.find("Together, as it leaves").expect("the mix");
    let to = said
        .find("Each track by itself")
        .or_else(|| said.find("other track"));
    let to = to.expect("what's after it");
    said[from..to].trim_end_matches(|c: char| c.is_ascii_digit() || c == '\n')
}

#[test]
fn with_main_it_is_the_whole_mix_and_only_what_was_named_has_a_line() {
    let mut dawai = twenty_two_tracks();
    let all = hears(&mut dawai, json!({"bars": "2"})).unwrap();
    assert_eq!(lines_of(&all).len(), 22, "{all}");
    let played = dawai.was_asked.clone();

    // The same bars are played with everything in the mix, and only what was named is measured by itself.
    let asked_of = |dawai: &Pretend| match &dawai.was_asked {
        Some(ToHear::Bars {
            tracks, only_these, ..
        }) => (tracks.len(), *only_these),
        other => panic!("{other:?}"),
    };
    assert!(played.is_some());
    assert_eq!(asked_of(&dawai), (22, false));

    let said = hears(&mut dawai, json!({"bars": "2", "what": ["main", "bass"]})).unwrap();
    assert_eq!(asked_of(&dawai), (1, false));
    assert_eq!(lines_of(&said), ["Bass"], "{said}");
    let rest = "\n21 other tracks weren't measured by themselves, so nothing is said of them or of their clashes.";
    assert!(said.contains(rest), "{said}");
    assert!(!said.contains("To compare"), "{said}");

    let none = hears(&mut dawai, json!({"bars": "2", "what": ["main"]})).unwrap();
    assert_eq!(asked_of(&dawai), (0, false));
    assert_eq!(lines_of(&none), Vec::<&str>::new(), "{none}");
    assert!(
        none.contains("\n22 other tracks weren't measured by themselves,"),
        "{none}"
    );
    let mix = |said: &str| {
        let mut lines = said.lines();
        lines
            .find(|line| line.starts_with("Together, as it leaves"))
            .map(str::to_string)
    };
    assert_eq!(mix(&none), mix(&all));
    // What the song says of each section is still of every track.
    let along = |said: &str| {
        let lines = said.lines().skip_while(|line| *line != "Along the bars:");
        let of_a_section = |line: &&str| line.starts_with(|c: char| c.is_ascii_digit());
        // The line on what wasn't measured begins with a number too, and has no bars before a colon.
        let sections = lines
            .skip(1)
            .take_while(|line| of_a_section(line) && line.contains(" Clips"));
        sections.map(str::to_string).collect::<Vec<String>>()
    };
    let two = hears(&mut dawai, json!({"bars": "1-8"})).unwrap();
    let mix_of_two = hears(&mut dawai, json!({"bars": "1-8", "what": ["main"]})).unwrap();
    assert_eq!(along(&two).len(), 2, "{two}");
    assert_eq!(along(&mix_of_two), along(&two));
}

#[test]
fn what_is_soloed_is_what_main_alone_hears_of_what_plays() {
    let mut dawai = pretend();
    let bass = dawai.song.bass;
    let solo = stage::Act::Solo { track: bass };
    dawai
        .song
        .made
        .stage
        .cue("solo", vec![solo], Ask::agent(by("Fern")).at(When::Now))
        .unwrap();
    hears(&mut dawai, json!({"what": ["main"]})).unwrap();
    let Some(ToHear::Now { tracks, only, .. }) = &dawai.was_asked else {
        panic!("it's what plays");
    };
    assert_eq!((tracks, only), (&vec![], &vec![bass]));
}

#[test]
fn a_try_of_one_track_in_twenty_two_lists_that_one() {
    let mut dawai = twenty_two_tracks();
    let down = json!([{"set": {"bass.level": "-9 dB"}}]);
    let fields = json!({"bars": "2", "steps": down});
    let said = hears(&mut dawai, fields).unwrap();
    assert_eq!(lines_of(&said), ["Bass"], "{said}");
    let rest = "\n21 other tracks aren't listed: the steps don't touch them.\nTo compare, hear the \
                song without the steps: \"what\": [\"main\", \"Bass\"], \"bars\": \"2\"\n";
    assert!(said.contains(rest), "{said}");

    // Named, every one of them has its line, and the mix's figures are the same.
    let what: Vec<String> = lines_of(&hears(&mut dawai, json!({"bars": "2"})).unwrap())
        .iter()
        .map(|name| name.to_string())
        .chain(["main".to_string()])
        .collect();
    let fields = json!({"bars": "2", "steps": down, "what": what});
    let all = hears(&mut dawai, fields).unwrap();
    assert_eq!(lines_of(&all).len(), 22, "{all}");
    assert_eq!(the_mix(&said), the_mix(&all));
}

#[test]
fn a_silent_track_that_isnt_touched_still_has_its_line() {
    let mut dawai = twenty_two_tracks();
    // Pads has no clip, so there's nothing wrong with it. Reverb has notes here, and nothing is heard of it.
    let mut plays = vec![vec![60]; 22];
    plays[1] = vec![];
    dawai.plays = Ok(plays);
    dawai.silent = vec![2, 3];
    let fields = json!({"bars": "2", "steps": [{"set": {"bass.level": "-9 dB"}}]});
    let said = hears(&mut dawai, fields).unwrap();
    assert!(said.contains("\nReverb: silent"), "{said}");
    assert!(!said.contains("\nPads: "), "{said}");
    assert!(said.contains(" Pads has no clip in these bars."), "{said}");
}

#[test]
fn the_call_for_before_has_the_name_a_track_had_before_the_steps() {
    let mut dawai = twenty_two_tracks();
    let steps = json!([{"set": {"bass.name": "Low"}}, {"set": {"low.level": "-9 dB"}}]);
    let said = hears(&mut dawai, json!({"bars": "2", "steps": steps})).unwrap();
    assert_eq!(lines_of(&said), ["Low"], "{said}");
    assert!(
        said.contains(r#""what": ["main", "Bass"], "bars": "2""#),
        "{said}"
    );
}
