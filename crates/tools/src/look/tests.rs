use super::page::LONGEST;
use super::*;
use crate::WhyFailed;
use crate::about::timeline;
use crate::places::{Bars, Note, Rows};
use crate::test_song::{Made, Small, by, from_outside, name_of, quarters, small, who};
use song::{Id, Kind, Record, Step, Value};
use stage::{Ask, When};
use std::collections::BTreeSet;

mod everything;
mod keeps_up;
mod now;
mod same_notes;
#[cfg(debug_assertions)]
mod stays_fast;
mod still_heard;
mod too_long;
mod whats_chosen;

struct Desk {
    song: Small,
    seen: Seen,
    playing: bool,
    while_playing: bool,
}

fn desk() -> Desk {
    let song = small();
    let seen = Seen::from_now(song.made.song());
    Desk {
        song,
        seen,
        playing: false,
        while_playing: true,
    }
}

impl Desk {
    fn ask(&mut self, at: &[&str], bars: Option<&str>) -> Result<String, Refusal> {
        let made = &self.song.made;
        let playing = (self.playing, self.while_playing);
        read_with(made, &mut self.seen, playing, at, bars)
    }

    fn look(&mut self, at: &[&str]) -> String {
        self.ask(at, None).unwrap()
    }
}

fn read_song(
    made: &Made,
    seen: &mut Seen,
    is_playing: bool,
    at: &[&str],
    bars: Option<&str>,
) -> Result<String, Refusal> {
    read_with(made, seen, (is_playing, true), at, bars)
}

fn read_with(
    made: &Made,
    seen: &mut Seen,
    (is_playing, while_playing): (bool, bool),
    at: &[&str],
    bars: Option<&str>,
) -> Result<String, Refusal> {
    let room = Room {
        cant_save: None,
        busy: None,
        tries: None,
        versions: None,
        stage: &made.stage,
        is_playing,
        volume: None,
        while_playing,
        failed: &[],
        not_loaded: &[],
        chosen: None,
        at: made.stage.now().song,
        heard_up_to: made.stage.now().running,
        unheard: &[],
        here: &["me".into(), "Marlow".into()],
        name_of: &|who| match name_of(who) {
            me if me == "me" => "me (you)".into(),
            other => other,
        },
    };
    let asked = Asked {
        at: at.iter().map(|name| name.to_string()).collect(),
        bars: bars.map(str::to_string),
        is_first: false,
        with_news: false,
    };
    let reply = read(&room, &who("me"), seen, &asked)?;
    assert!(
        reply.chars().count() <= LONGEST,
        "{}",
        reply.chars().count()
    );
    assert!(!reply.contains('\u{a0}'));
    Ok(reply)
}

/// Ids are left out, so that a test says only what it's about.
fn no_ids(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find(" (") {
        let inside = &rest[open + 2..];
        let end = inside.find([')', ',']).unwrap_or(inside.len());
        let is_id = inside[..end].parse::<Id>().is_ok();
        let skip = if is_id && inside[end..].starts_with(')') {
            end + 1
        } else {
            0
        };
        out.push_str(&rest[..open]);
        if skip == 0 {
            out.push_str(" (");
        }
        rest = &inside[skip..];
    }
    out + rest
}

#[test]
fn the_outline_of_a_small_song() {
    let mut desk = desk();
    let says = "\
Night Bus: 120 bpm, 4/4, no key set
Not playing. It would start at 1|1. Its last clip ends at 9|1.
Agents here: me (you), Marlow

Nobody else has changed anything since you last looked.

Macros: Energy 0 %, moves Bass/Filter.cutoff +12 st
Sections: Verse from 5|1
Rows of the grid: Row 1. Nothing in the grid is playing.

Bass: level 0 dB
  Sound: Voice → level
  In Voice: Saw → Filter → out
  Clips: Answer 1|1 to 9|1, 3 notes; Idea in Row 1, 1 note
Pads: level 0 dB
  Sound: Voice → level
  In Voice: Saw → Filter → out
  Sends to Reverb at -12 dB: Pads/Reverb.level
  No clips
Reverb: level 0 dB
  Sound: in → level
  No clips
Master: level 0 dB
  Sound: in → level";
    assert_eq!(no_ids(&desk.look(&[])), says);
}

#[test]
fn how_a_track_is_mixed() {
    let mut desk = desk();
    let made = &mut desk.song.made;
    let bass = desk.song.bass;
    let level = made.own(bass, song::Part::Level);
    let mute = made.own(bass, song::Part::Mute);
    made.set(level, "set.level", -6.0, "Robin");
    made.set(level, "set.pan", 20.0, "Robin");
    made.set(mute, "set.mute", true, "Robin");
    let cable = made.song().records().naming_of(bass, Kind::Cable);
    let out: Vec<Id> = cable.collect();
    made.edit(out.into_iter().map(Step::Remove).collect(), "Robin");
    let outline = no_ids(&desk.look(&[]));
    let says = "Bass: muted, level -6 dB, pan 20 %, goes nowhere, so nobody hears it\n";
    let says_too = "Bass: level -6 dB, pan 20 %, muted, goes nowhere, so nobody hears it\n";
    assert!(
        outline.contains(says) || outline.contains(says_too),
        "{outline}"
    );
}

#[test]
fn an_empty_song_and_an_empty_track() {
    let mut made = Made::new();
    let mut seen = Seen::from_now(made.song());
    let outline = read_song(&made, &mut seen, false, &[], None).unwrap();
    assert!(outline.contains("Its timeline is empty"), "{outline}");
    let track = made.track("Bass", 1.0);
    let outline = read_song(&made, &mut seen, false, &[], None).unwrap();
    let says = format!("Bass ({track}): level 0 dB\n  Nothing on it makes a sound yet\n  No clips");
    assert!(outline.contains(&says), "{outline}");
}

#[test]
fn all_of_a_clip() {
    let mut desk = desk();
    let full = no_ids(&desk.look(&["bass/answer"]));
    let says = "\
Bass/Answer, a clip on Bass at 1|1, for 8 bars. It goes round every 4 bars. It counts in 4/4. 3 notes:
1|1 C2 .5 v96
1|3.5 G#2 .5 v96
3|2 G2 .5 v96";
    assert_eq!(full, says);
    let part = desk.ask(&["bass/answer"], Some("3-4")).unwrap();
    assert!(
        part.ends_with("1 of its 3 notes in bars 3-4:\n3|2 G2 .5 v96"),
        "{part}"
    );
}

#[test]
fn all_of_a_node_and_a_setting() {
    let mut desk = desk();
    let node = no_ids(&desk.look(&["bass/filter"]));
    let says =
        "Bass/Filter, Filter in Voice: kind Low, cutoff 1000 Hz [Energy moves it, +12 st at full]";
    assert_eq!(node, says);
    let setting = desk.look(&["bass/filter.cutoff"]);
    let says = "Bass/Filter.cutoff is 1000 Hz before anything moves it. Energy moves it, +12 st at full. \
                It goes from 20 Hz to 20000 Hz";
    assert_eq!(setting, says);
    let level = desk.look(&["bass.level"]);
    assert_eq!(level, "Bass.level is 0 dB. It goes from -60 dB to 6 dB");
    // A value in Hz that's within 3 cents of a note has it beside it, as the song's key spells it.
    for (key, hz, says) in [
        ("F minor", 43.6535, "43.6535 Hz (F1)"),
        ("Ab major", 103.826, "103.826 Hz (Ab2)"),
        ("E major", 103.83, "103.83 Hz (G#2)"),
        ("A minor", 440.7, "440.7 Hz (A4)"),
        ("D minor", 441.0, "441 Hz"),
    ] {
        desk.song.made.set(Id::SONG, "key", key, "me");
        let filter = desk.song.filter;
        desk.song.made.set(filter, "set.cutoff", hz, "me");
        for (at, before) in [
            ("bass/filter", ", cutoff"),
            ("bass/filter.cutoff", "cutoff is"),
        ] {
            let text = desk.look(&[at]);
            let is = format!("{before} {says} ");
            assert!(text.contains(&is), "{is}: {text}");
        }
    }
    let energy = no_ids(&desk.look(&["energy"]));
    assert_eq!(energy, "Energy 0 %, moves Bass/Filter.cutoff +12 st");
}

#[test]
fn all_of_a_track_has_its_nodes_and_its_clips() {
    let mut desk = desk();
    let full = desk.look(&["bass"]);
    for part in [
        "Bass/Voice (",
        "Bass/Saw (",
        "Bass/Filter (",
        "Bass/Answer (",
        "Bass/Idea (",
    ] {
        assert_eq!(
            full.matches(&format!("\n{part}")).count(),
            1,
            "{part} in {full}"
        );
    }
    assert!(full.contains("3|2 G2 .5 v96"), "{full}");
    // Only the clips that play there.
    let part = desk.ask(&["bass"], Some("20-24")).unwrap();
    assert!(
        !part.contains("Answer") && part.contains("Bass/Filter"),
        "{part}"
    );
}

#[test]
fn automation_in_the_arrangement_and_in_a_clip() {
    let mut desk = desk();
    let (filter, answer) = (desk.song.filter, desk.song.answer);
    let made = &mut desk.song.made;
    let mut curve = |clip: Option<Id>, points: &[(f64, f64)]| {
        let id = made.stage.make_steps(|song| song.new_id(Kind::Curve));
        let mut fields: Vec<(&str, Value)> =
            vec![("node", filter.into()), ("setting", "cutoff".into())];
        fields.extend(clip.map(|clip| ("in", clip.into())));
        let mut steps = vec![Step::make(id, fields)];
        for (at, value) in points {
            let point = made.stage.make_steps(|song| song.new_id(Kind::Point));
            let fields = [
                ("in", id.into()),
                ("at", quarters(*at)),
                ("value", (*value).into()),
                ("then", "line".into()),
            ];
            steps.push(Step::make(point, fields));
        }
        made.edit(steps, "Robin");
        id
    };
    curve(None, &[(0.0, 400.0), (64.0, 2000.0)]);
    let in_clip = curve(Some(answer), &[(2.0, 90.0)]);
    let setting = desk.look(&["bass/filter.cutoff"]);
    let says = "Energy moves it, +12 st at full. It goes from 20 Hz to 20000 Hz. It's automated in Bass/Answer. \
                It's automated in the song, and these points are heard instead of the value above:\n";
    assert!(setting.contains(says), "{setting}");
    let node = desk.look(&["bass/filter"]);
    let says = "[Energy moves it, +12 st at full; automated in the song and Bass/Answer]";
    assert!(node.contains(says), "{node}");
    assert!(
        setting.ends_with("\n1|1 400 Hz line\n17|1 2000 Hz line"),
        "{setting}"
    );
    let clip = desk.look(&["bass/answer"]);
    let says = format!("is automated in Bass/Answer ({in_clip}):\n1|3 90 Hz line");
    assert!(clip.ends_with(&says), "{clip}");
    assert!(
        desk.look(&[])
            .contains("Automated: Bass/Filter.cutoff in the song and Bass/Answer")
    );
}

#[test]
fn what_others_changed_is_told_once() {
    let mut desk = desk();
    let filter = desk.song.filter;
    let none = desk.look(&[]);
    let nobody = "\nNobody else has changed anything since you last looked.\n";
    assert!(none.contains(nobody), "{none}");
    let mut titled = by("Robin");
    titled.title = Some("a darker bass".into());
    let step = Step::set(filter, "set.cutoff", 400.0);
    let made = &mut desk.song.made;
    let first = made
        .stage
        .edit(vec![step], Ask::agent(titled))
        .unwrap()
        .unwrap()
        .number;
    let second = made.set(desk.song.answer, "name", "Hook", "Kim");
    made.set(filter, "set.kind", "High", "me");
    let outline = desk.look(&[]);
    let says = format!(
        "Changed by others since you last looked:\n\
         #{first} Robin: a darker bass. Bass/Filter.cutoff: 1000 Hz → 400 Hz\n\
         #{second} Kim: renamed \"Answer\" on Bass to \"Hook\"\n\n"
    );
    assert!(outline.contains(&says), "{outline}");
    assert!(!desk.look(&[]).contains("Changed by others"));
}

/// Or an agent that waits while it reads one thing would hear that something changed, and not what.
#[test]
fn what_others_changed_comes_before_a_thing_too_after_a_wait() {
    let mut desk = desk();
    let (filter, made) = (desk.song.filter, &mut desk.song.made);
    made.set(filter, "set.cutoff", 400.0, "Robin");
    let after_a_wait = |desk: &mut Desk| {
        let room = Room {
            cant_save: None,
            busy: None,
            tries: None,
            versions: None,
            stage: &desk.song.made.stage,
            is_playing: false,
            volume: None,
            while_playing: true,
            failed: &[],
            not_loaded: &[],
            chosen: None,
            at: desk.song.made.stage.now().song,
            heard_up_to: desk.song.made.stage.now().running,
            unheard: &[],
            here: &[],
            name_of: &name_of,
        };
        let asked = Asked {
            at: vec!["samples".into()],
            with_news: true,
            ..Asked::default()
        };
        read(&room, &who("me"), &mut desk.seen, &asked).unwrap()
    };
    let text = after_a_wait(&mut desk);
    let begins = "Changed by others since you last looked:\n#";
    let ends = " Robin: Bass/Filter.cutoff: 1000 Hz → 400 Hz\n\nThe song has no samples.";
    assert!(text.starts_with(begins) && text.ends_with(ends), "{text}");
    assert_eq!(after_a_wait(&mut desk), "The song has no samples.");
    assert!(!desk.look(&[]).contains("Changed by others"));
}

/// However much both are, it's one reply, and what didn't fit is still to be told.
#[test]
fn many_changes_and_a_long_thing_fit_in_one_reply() {
    let mut desk = desk();
    let (filter, made) = (desk.song.filter, &mut desk.song.made);
    for n in 0..500 {
        made.set(filter, "set.cutoff", 100.0 + f64::from(n), "Robin");
    }
    for n in 0..40 {
        made.track(&format!("{n} {}", "long ".repeat(38)), 10.0 + f64::from(n));
    }
    let at: Vec<String> = made
        .song()
        .records()
        .of(Kind::Track)
        .map(|(id, _)| id.to_string())
        .collect();
    let room = Room {
        cant_save: None,
        busy: None,
        tries: None,
        versions: None,
        stage: &made.stage,
        is_playing: false,
        volume: None,
        while_playing: true,
        failed: &[],
        not_loaded: &[],
        chosen: None,
        at: made.stage.now().song,
        heard_up_to: made.stage.now().running,
        unheard: &[],
        here: &[],
        name_of: &name_of,
    };
    let asked = Asked {
        at,
        with_news: true,
        ..Asked::default()
    };
    let text = read(&room, &who("me"), &mut desk.seen, &asked).unwrap();
    assert!(text.chars().count() <= LONGEST, "{}", text.chars().count());
    assert!(text.contains("which your next look goes on with"), "{text}");
    assert!(text.contains("Cut here"), "{text}");
    assert!(desk.look(&[]).contains("Changed by others"));
}

#[test]
fn five_hundred_changes_are_all_told_in_the_end() {
    let mut desk = desk();
    let filter = desk.song.filter;
    let made = &mut desk.song.made;
    let all: BTreeSet<u64> = (0..500)
        .map(|n| made.set(filter, "set.cutoff", 100.0 + f64::from(n), "Robin"))
        .collect();
    let mut told = BTreeSet::new();
    for _ in 0..100 {
        let outline = desk.look(&[]);
        // The song itself is always there too.
        assert!(outline.contains("\nMaster (main): "), "{outline}");
        let lines = outline.lines().filter_map(|line| line.strip_prefix('#'));
        let numbers = lines.filter_map(|line| line.split_once(' ')?.0.parse::<u64>().ok());
        for number in numbers {
            assert!(told.insert(number), "#{number} was told twice");
        }
        if !outline.contains("which your next look goes on with") {
            break;
        }
    }
    assert_eq!(told, all);
}

/// Where Play begins is said once the song stands somewhere else, and whose marker that is.
#[test]
fn where_play_would_start_is_the_persons_play_marker() {
    let mut desk = desk();
    let line = |desk: &mut Desk| {
        let outline = desk.look(&[]);
        let line = outline.lines().nth(1).unwrap();
        line.split(" Its last clip").next().unwrap().to_string()
    };
    assert_eq!(line(&mut desk), "Not playing. It would start at 1|1.");
    let bar = |bar: i64| Ticks((bar - 1) * 3_840);
    desk.song.made.stage.moves_the_play_marker(bar(5));
    let says = "Not playing. It stands at 1|1, and would start at 5|1, the person's play marker.";
    assert_eq!(line(&mut desk), says);
    desk.song.made.stage.jump(bar(5));
    assert_eq!(line(&mut desk), "Not playing. It would start at 5|1.");
    // After the end it's the song's start, and that isn't where the marker is.
    desk.song.made.stage.moves_the_play_marker(bar(30));
    let says = "Not playing. It stands at 5|1, and would start at 1|1.";
    assert_eq!(line(&mut desk), says);
}

#[test]
fn what_is_waiting_to_land() {
    let mut desk = desk();
    let filter = desk.song.filter;
    let stage = &mut desk.song.made.stage;
    stage.play();
    stage.play_to(48_000);
    desk.playing = true;
    let step = Step::set(filter, "set.cutoff", 400.0);
    let ask = Ask::agent(by("me")).at(When::AtBar(3));
    let number = stage.edit(vec![step], ask).unwrap().unwrap().number;
    let outline = desk.look(&[]);
    assert!(outline.contains("\nPlaying, at 1|3. "), "{outline}");
    let says = format!(
        "Waiting to land:\n#{number} me (you): changed Bass Cutoff from 1000 Hz to 400 Hz, at 3|1, in 3 s"
    );
    assert!(outline.contains(&says), "{outline}");
    assert!(desk.look(&["waiting"]).contains(&says));
    desk.song.made.stage.play_to(4 * 48_000 + 32);
    assert_eq!(desk.look(&["waiting"]), "Nothing is waiting to land.");
}

#[test]
fn what_waits_for_a_bar_after_the_end_says_so() {
    let mut desk = desk();
    let filter = desk.song.filter;
    let stage = &mut desk.song.made.stage;
    stage.play();
    stage.play_to(48_000);
    desk.playing = true;
    let step = Step::set(filter, "set.cutoff", 400.0);
    let ask = Ask::agent(by("me")).at(When::AtBar(12));
    let number = stage.edit(vec![step], ask).unwrap().unwrap().number;
    let says = format!(
        "#{number} me (you): changed Bass Cutoff from 1000 Hz to 400 Hz, bar 12, after the song's end"
    );
    let said = desk.look(&["waiting"]);
    assert!(said.contains(&says), "{said}");
}

/// Changes a setting that nothing moves, to land at bar 3.
fn waits_for_bar_3(desk: &mut Desk) -> u64 {
    let level = desk.song.made.own(desk.song.bass, song::Part::Level);
    let stage = &mut desk.song.made.stage;
    stage.play();
    stage.play_to(48_000);
    desk.playing = true;
    let step = Step::set(level, "set.level", -9.0);
    let ask = Ask::agent(by("me")).at(When::AtBar(3));
    stage.edit(vec![step], ask).unwrap().unwrap().number
}

/// Without the words, an agent would think it's still coming, and undo it again.
#[test]
fn what_is_undone_and_still_waits_says_so_and_comes_last() {
    let mut desk = desk();
    let number = waits_for_bar_3(&mut desk);
    let undo = |desk: &mut Desk, number, bar| {
        let ask = Ask::agent(by("me")).at(When::AtBar(bar));
        let undone = desk.song.made.stage.undo(number, ask);
        undone.unwrap().number
    };
    let waiting = |desk: &mut Desk| {
        let text = desk.look(&["waiting"]);
        let lines = text.lines().skip(1).map(str::to_string);
        lines.collect::<Vec<_>>()
    };
    let undone = undo(&mut desk, number, 5);
    let lines = waiting(&mut desk);
    // It lands first, and comes last all the same.
    let [first, last] = &lines[..] else {
        panic!("{lines:?}");
    };
    assert!(
        first.starts_with(&format!("#{undone} me (you): ")),
        "{first}"
    );
    assert!(first.ends_with(", at 5|1, in 7 s"), "{first}");
    let ends = format!(" from 0 dB to -9 dB, at 3|1, in 3 s, undone by #{undone}");
    assert!(
        last.starts_with(&format!("#{number} ")) && last.ends_with(&ends),
        "{last}"
    );
    // Brought back, it's a line like any other.
    let back = undo(&mut desk, undone, 2);
    let lines = waiting(&mut desk);
    let is = |line: &String, number, ends: &str| {
        line.starts_with(&format!("#{number} ")) && line.ends_with(ends)
    };
    assert!(
        is(&lines[0], back, "in 1 s") && is(&lines[1], number, "in 3 s"),
        "{lines:?}"
    );
    assert!(
        is(&lines[2], undone, &format!("undone by #{back}")),
        "{lines:?}"
    );
}

/// Its recording can be there long before the undo lands, and then it's heard until that.
#[test]
fn what_waits_for_a_recording_is_listed_though_it_is_undone_for_later() {
    let mut desk = desk();
    let made = &mut desk.song.made;
    let hit = made.node(desk.song.bass, "sampler", "Hit");
    made.stage.play();
    made.stage.play_to(100);
    desk.playing = true;
    let sample = made.stage.make_steps(|song| song.new_id(Kind::Sample));
    let fields = [
        ("name", "break".into()),
        ("file", "b.wav".into()),
        ("rate", 44_100i64.into()),
        ("frames", 66_150i64.into()),
        ("channels", 2i64.into()),
    ];
    let steps = vec![
        Step::make(sample, fields),
        Step::set(hit, "set.recording", sample),
    ];
    let edit = made
        .stage
        .edit(steps, Ask::agent(by("me")).at(When::AtBar(2)));
    let edit = edit.unwrap().unwrap().number;
    made.stage.play_to(2 * 48_000 + 100);
    let undo = Ask::agent(by("me")).at(When::AtBar(33));
    made.stage.undo(edit, undo).unwrap();
    // As the program does when it has nothing else to do.
    while made.stage.work_on_the_list() {}
    let text = desk.look(&["waiting"]);
    let is_held = |line: &str| {
        line.starts_with(&format!("#{edit} "))
            && line.contains(", waiting for a sample to load, undone by #")
    };
    assert!(text.lines().any(is_held), "{text}");
}

/// One for each reason, each at the top and in full.
#[test]
fn samples_that_cant_be_heard_say_why() {
    use crate::NotHere::*;
    let mut desk = desk();
    let made = &mut desk.song.made;
    let names = ["break", "pad", "vocal", "long"];
    let ids = names.map(|name| {
        let fields = [
            ("name", name.into()),
            ("file", format!("{name}.wav").as_str().into()),
            ("rate", 48_000i64.into()),
            ("frames", 96_000i64.into()),
            ("channels", 2i64.into()),
        ];
        made.make(Kind::Sample, fields)
    });
    let full = DoesntFit {
        needs: 90_000_000,
        used: 3_949_999_999,
        limit: 4_000_000_000,
    };
    let all = [
        (ids[0], Missing),
        (ids[1], CantBeRead("This file is damaged.".into())),
        (ids[2], Loading),
        (ids[3], full),
    ];
    let mut look = |not_loaded: &[(Id, crate::NotHere)], at: &[&str]| {
        let stage = &desk.song.made.stage;
        let room = Room {
            cant_save: None,
            busy: None,
            tries: None,
            versions: None,
            stage,
            is_playing: false,
            volume: None,
            while_playing: true,
            failed: &[],
            not_loaded,
            chosen: None,
            at: stage.now().song,
            heard_up_to: stage.now().running,
            unheard: &[],
            here: &[],
            name_of: &name_of,
        };
        let asked = Asked {
            at: at.iter().map(|name| name.to_string()).collect(),
            ..Asked::default()
        };
        read(&room, &who("me"), &mut desk.seen, &asked).unwrap()
    };
    let ask =
        " Ask the person where the file is, and bring it in again: see \"sound file\" in find.\n";
    let some = "\nThese samples can't be heard: break (missing), pad (can't be read) and long (doesn't fit in memory).";
    let text = look(&all, &[]);
    assert!(
        text.contains(&format!("{some}{ask}Still loading: vocal.\n")),
        "{text}"
    );
    let text = look(&all[..1], &[]);
    let one = "\nThe sample break can't be heard: it's missing.";
    assert!(text.contains(&format!("{one}{ask}")), "{text}");
    let text = look(&all[1..2], &[]);
    let one = "\nThe sample pad can't be heard: it can't be read.\n";
    assert!(text.contains(one), "{text}");
    let text = look(&[], &[]);
    assert!(!text.contains("can't be heard") && !text.contains("loading"));

    for (name, ends) in names.into_iter().zip([
        "2 channels. It's missing, so what plays it is silent",
        "2 channels. It can't be read: this file is damaged. What plays it is silent",
        "2 channels. It's still loading, so what plays it is silent until then",
        "2 channels. It doesn't fit in memory: it needs 90 MB, and the other samples use 3950 of 4000 MB. What plays it is silent",
    ]) {
        let text = look(&all, &[name]);
        assert!(text.ends_with(ends), "{text}");
        assert!(look(&[], &[name]).ends_with("2 channels"));
    }
}

#[test]
fn what_has_nothing_left_to_do_is_not_waiting() {
    let mut desk = desk();
    let number = waits_for_bar_3(&mut desk);
    let stage = &mut desk.song.made.stage;
    let mut facts = stage.song().change(number).unwrap().facts.iter();
    let level = facts.next().unwrap().id();
    // A person turns the same knob, and hears that at once.
    let louder = vec![Step::set(level, "set.level", -3.0)];
    stage.edit(louder, Ask::person(by("person"))).unwrap();
    assert_eq!(stage.waiting().len(), 1);
    assert_eq!(desk.look(&["waiting"]), "Nothing is waiting to land.");
}

#[test]
fn a_setting_says_what_it_is_now_and_what_it_will_be() {
    let mut desk = desk();
    let number = waits_for_bar_3(&mut desk);
    let level = desk.look(&["bass.level"]);
    let says = format!("Bass.level is 0 dB now, -9 dB from 3|1 (#{number}). ");
    assert!(level.starts_with(&says), "{level}");
    desk.song.made.stage.play_to(4 * 48_000 + 32);
    let level = desk.look(&["bass.level"]);
    assert!(level.starts_with("Bass.level is -9 dB. "), "{level}");
}

#[test]
fn until_a_change_is_heard_while_it_plays_nothing_is_said_of_landing() {
    let mut desk = desk();
    desk.while_playing = false;
    waits_for_bar_3(&mut desk);
    let level = desk.look(&["bass.level"]);
    assert!(level.starts_with("Bass.level is -9 dB. "), "{level}");
    let outline = desk.look(&[]);
    assert!(!outline.contains("land"), "{outline}");
    let no = desk.ask(&["waiting"], None).unwrap_err();
    assert_eq!(no.wrong, "look can't show \"waiting\" yet");
    assert!(!no.fix.contains("waiting"), "{}", no.fix);
}

#[test]
fn showing_a_thing_counts_as_seeing_it() {
    let mut desk = desk();
    let (filter, answer) = (desk.song.filter, desk.song.answer);
    let me = who("me");
    desk.song.made.set(filter, "set.cutoff", 400.0, "Robin");
    desk.song.made.note(answer, 6.0, 48);
    let unseen = |desk: &Desk| {
        let song = desk.song.made.song();
        let cutoff = desk.seen.unseen(song, &me, filter, "set.cutoff");
        (
            cutoff.is_some(),
            desk.seen.unseen_in(song, &me, answer).is_some(),
        )
    };
    desk.look(&["bass/saw"]);
    assert_eq!(unseen(&desk), (true, true));
    desk.look(&["bass/filter.cutoff"]);
    assert_eq!(unseen(&desk), (false, true));
    // Only some of its notes.
    desk.ask(&["bass/answer"], Some("1")).unwrap();
    assert_eq!(unseen(&desk), (false, true));
    desk.look(&["bass/answer"]);
    assert_eq!(unseen(&desk), (false, false));
}

/// A node's own text doesn't say where its sound comes from or goes to. Its track's does.
#[test]
fn a_new_sound_cable_is_seen_with_its_track() {
    let mut desk = desk();
    let me = who("me");
    let filter = desk.song.filter;
    let made = &mut desk.song.made;
    let saw = made.node(desk.song.voice, "saw", "Second");
    desk.seen = Seen::from_now(made.song());
    let sound = made.joined(saw, filter, "sound");
    let unseen = |desk: &Desk, id| {
        let song = desk.song.made.song();
        desk.seen.unseen_in(song, &me, id).is_some()
    };
    desk.look(&["bass/filter", "bass/second"]);
    assert!(unseen(&desk, filter) && unseen(&desk, sound));
    desk.look(&["bass"]);
    assert!(!unseen(&desk, filter) && !unseen(&desk, sound));
    // What moves a setting is in the node's own text.
    let made = &mut desk.song.made;
    let air = made.node(Id::SONG, "macro", "Air");
    let moves = made.moved(air, filter, "cutoff", -5.0);
    assert!(unseen(&desk, moves));
    desk.look(&["bass/filter"]);
    assert!(!unseen(&desk, filter) && !unseen(&desk, moves));
}

#[test]
fn a_track_called_like_a_word_of_look_goes_by_its_id() {
    let mut desk = desk();
    for name in ["Samples", "macros", "Log", "Players", "Waiting"] {
        let track = desk.song.made.track(name, 9.0);
        let clip = desk.song.made.clip(track, "Part", 0.0, 4.0, 4.0);
        let full = desk.look(&[&track.to_string()]);
        let said = format!("{track}/Part ({clip})");
        assert!(full.contains(&said), "{full}");
        assert!(desk.look(&[&format!("{track}/Part")]).contains(&said));
    }
}

/// A song with this many tracks, clips on each, and notes in each.
fn large(tracks: usize, clips: usize, notes: usize) -> Made {
    let mut made = Made::new();
    for track in 0..tracks {
        let id = made.track(&format!("Track {track}"), track as f64);
        made.bass(id);
        let mut steps = vec![];
        for nth in 0..clips {
            let long = 32.0;
            let clip = made.clip(id, &format!("Part {nth}"), nth as f64 * long, long, long);
            for note in 0..notes {
                let id = made.stage.make_steps(|song| song.new_id(Kind::Note));
                let at = note as f64 * long / notes as f64;
                let fields = [
                    ("in", clip.into()),
                    ("at", quarters(at)),
                    // Each clip has notes of its own: the same ones would stand in a reply once.
                    ("pitch", (36 + (note + nth) as i64 % 24).into()),
                    ("len", quarters(0.25)),
                    ("vel", 96i64.into()),
                ];
                steps.push(Step::make(id, fields));
            }
        }
        if !steps.is_empty() {
            made.edit(steps, "Robin");
        }
    }
    made
}

#[test]
fn a_long_outline_leaves_out_clips_first() {
    let made = large(24, 7, 1);
    let mut seen = Seen::from_now(made.song());
    let outline = read_song(&made, &mut seen, false, &[], None).unwrap();
    for track in 0..24 {
        assert!(
            outline.contains(&format!("\nTrack {track} (")),
            "{track}: {outline}"
        );
    }
    assert_eq!(outline.matches("\n  7 clips").count(), 24);
    assert!(outline.contains("The clips are left out"), "{outline}");
}

#[test]
fn an_outline_that_is_still_too_long_names_the_rest() {
    let made = large(200, 0, 0);
    let mut seen = Seen::from_now(made.song());
    let outline = read_song(&made, &mut seen, false, &[], None).unwrap();
    let shown = outline.matches(": level 0 dB").count();
    let left = made.song().records().of(Kind::Track).count() - shown;
    let says = format!("{left} tracks left out: Track {shown}, ");
    assert!(shown > 10 && outline.contains(&says), "{outline}");
}

#[test]
fn what_look_cannot_do_yet_is_said_plainly() {
    let mut desk = desk();
    let no = desk.ask(&["log"], None).unwrap_err();
    assert_eq!(no.wrong, "look can't show \"log\" yet");
    assert_eq!(desk.look(&["players"]), "The song has no players.");
    assert_eq!(desk.look(&["samples"]), "The song has no samples.");
    assert!(desk.ask(&["bass"], Some("9-2")).is_err());
    assert!(desk.ask(&vec!["bass"; 51], None).is_err());
    // One wrong name refuses the whole call.
    assert!(desk.ask(&["bass", "drums"], None).is_err());
}

/// Everything there is can be looked at, whatever a song has in it, and the notes of each clip read back the same.
#[test]
fn anything_in_a_random_song_can_be_read() {
    random_songs_are_read(2);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn anything_in_random_songs_can_be_read_in_full() {
    random_songs_are_read(6);
}

/// checks/deep/look-random-songs asks for more. Each song has dice of its own, so one that fails can be read again alone.
fn random_songs_are_read(usual: u64) {
    let first = from_outside("LOOK_SEED", 11);
    for seed in first..first + from_outside("LOOK_SONGS", usual) {
        println!("this song: LOOK_SEED={seed} LOOK_SONGS=1");
        let mut dice = song::random::Dice::new(seed);
        let mut made = Made::new();
        for _ in 0..60 {
            let steps = made
                .stage
                .make_steps(|song| song::random::allowed(song, &mut dice));
            // Some are refused, and that's fine here.
            let _ = made.stage.edit(steps, Ask::person(by("Robin")));
        }
        let mut seen = Seen::kept(0, 0);
        read_song(&made, &mut seen, false, &[], None).unwrap();
        let records = made.song().records();
        for (id, _) in records.iter() {
            read_song(&made, &mut seen, false, &[&id.to_string()], None).unwrap();
        }
        for (track, _) in records.of(Kind::Track) {
            let rows = Rows::of_track(records, track);
            for clip in timeline(records, track) {
                let bars = Bars::of_clip(records, clip);
                for note in records.naming_of(clip, Kind::Note) {
                    let note = records.get(note).and_then(|note: &Record| Note::from(note));
                    let note = note.unwrap();
                    let line = note.written(&bars, &rows);
                    assert_eq!(Note::read(&line, &bars, &rows), Ok(note), "{line}");
                }
            }
        }
    }
}

/// Whoever turns on hearing changes while the song plays also has to tell agents what they can then read.
#[test]
fn the_words_say_what_can_be_asked_about_when_a_change_lands() {
    let tools = include_str!("../tools.json");
    let tools: serde_json::Value = serde_json::from_str(tools).unwrap();
    let tools = tools["tools"].as_array().unwrap();
    let look = tools.iter().find(|tool| tool["name"] == "look").unwrap();
    let at = &look["inputSchema"]["properties"]["at"]["description"];
    let has = |words: &serde_json::Value, word| words.as_str().unwrap().contains(word);
    assert_eq!(has(at, "\"waiting\""), WHILE_PLAYING);
    assert_eq!(has(&look["description"], "waiting to land"), WHILE_PLAYING);
    for tool in tools {
        if tool["name"] == "edit" || tool["name"] == "undo" {
            let when = tool["inputSchema"]["properties"].get("when");
            assert_eq!(when.is_some(), WHILE_PLAYING, "{}", tool["name"]);
        }
    }
}

#[test]
fn a_trigger_reads_as_one_and_not_as_a_setting() {
    let mut desk = desk();
    let (bass, voice) = (desk.song.bass, desk.song.voice);
    let made = &mut desk.song.made;
    let kick = made.node(bass, "notes", "Kick");
    let compressor = made.node(bass, "compressor", "Compressor");
    made.joined(voice, compressor, "sound");
    made.joined(kick, compressor, "trigger");
    let outline = no_ids(&desk.look(&[]));
    assert!(
        outline.contains("\n  Kick triggers Bass/Compressor\n"),
        "{outline}"
    );
    assert!(!outline.contains("Compressor.trigger"), "{outline}");
    let kick = desk.look(&["bass/kick"]);
    assert!(kick.contains(". It triggers Bass/Compressor"), "{kick}");
    let compressor = desk.look(&["bass/compressor"]);
    assert!(
        compressor.contains("It's triggered by Bass/Kick"),
        "{compressor}"
    );
}

/// Each source has a line, and every line says where its sound goes on.
#[test]
fn sources_side_by_side_all_go_on_to_the_level() {
    let mut desk = desk();
    let (bass, pads) = (desk.song.bass, desk.song.made.track("Keys", 9.0));
    let made = &mut desk.song.made;
    made.bass(pads);
    let low = made.node(pads, "notes", "Low");
    let mute = made.own(pads, song::Part::Mute);
    made.joined(low, mute, "sound");
    // And another track's sound comes in there too.
    let ends = [
        ("from", Value::Id(bass)),
        ("tap", "after".into()),
        ("to", pads.into()),
    ];
    made.make(Kind::Cable, ends);
    let keys = no_ids(&desk.look(&["keys"]));
    for line in ["Voice → level", "Low → level", "in → level"] {
        let line = format!("\n  Sound: {line}\n");
        assert_eq!(keys.matches(&line).count(), 1, "{line} in {keys}");
    }
}

#[test]
fn what_is_asked_for_twice_is_shown_once() {
    let mut desk = desk();
    let track = desk.look(&["bass"]);
    let again = desk.look(&["bass", "Bass", "bass/filter", "bass/answer", "bass"]);
    assert_eq!(again, track);
    // The other way round it's only the order that differs.
    let first = desk.look(&["bass/answer", "bass"]);
    assert_eq!(first.matches("Bass/Answer (").count(), 1, "{first}");
    assert!(first.starts_with("Bass/Answer ("), "{first}");
}

/// People don't read numbers, so the song's own words for an undo have none. An agent needs them to bring something back.
#[test]
fn an_undo_has_the_numbers_of_what_it_undid() {
    let mut desk = desk();
    let bass = desk.song.bass;
    let level = desk.song.made.own(bass, song::Part::Level);
    let mut drag = |to: f64| {
        let ask = Ask::person(by("Robin")).in_group("drag");
        let steps = vec![Step::set(level, "set.level", to)];
        let asked = desk.song.made.stage.edit(steps, ask).unwrap();
        asked.unwrap().number
    };
    let [first, _, last] = [-3.0, -9.0, -6.0].map(&mut drag);
    let stage = &mut desk.song.made.stage;
    let robin = || Ask::person(by("Robin"));
    let undo = stage.undo(last, robin()).unwrap().number;
    let back = stage.undo(undo, robin()).unwrap().number;
    let one = stage.edit(vec![Step::set(level, "set.level", 0.0)], robin());
    let one = one.unwrap().unwrap().number;
    let gone = stage.undo(one, robin()).unwrap().number;
    let said = desk.look(&[]);
    let all = format!("3 changes, the first #{first} and the last #{last}: ");
    let words = "changed Bass's level from 0 dB to -6 dB";
    for line in [
        format!("\n#{undo} Robin: undid {all}{words}"),
        format!("\n#{back} Robin: brought back {all}{words}"),
        format!(
            "\n#{gone} Robin: undid #{one}: changed Bass's level from -6 dB to 0 dB. Bass.level: 0 dB → -6 dB"
        ),
    ] {
        assert!(said.contains(&line), "{line}\n\n{said}");
    }
}

#[test]
fn a_track_says_what_it_plays_instead_of_the_timeline() {
    let mut song = small();
    let (bass, idea, stage) = (song.bass, song.idea, &mut song.made.stage);
    stage.play();
    let by = who("Marlow");
    let since = stage.now().running;
    stage.plays_on(
        bass,
        stage::OnTrack::Clip {
            clip: idea,
            since,
            by: by.clone(),
        },
    );
    stage.play_to(2 * 96_000 + 1);
    let looks = |song: &Small, at: &[&str]| {
        read_song(&song.made, &mut Seen::default(), true, at, None).unwrap()
    };
    let says = "): plays Idea from the grid since bar 1, by Marlow. ";
    let outline = looks(&song, &[]);
    assert!(
        outline.contains(says) && !outline.contains("Nothing in the grid"),
        "{outline}"
    );
    assert!(
        outline.contains("Bass doesn't play the timeline now."),
        "{outline}"
    );
    assert!(looks(&song, &["bass"]).contains(says));
    assert!(looks(&song, &["bass/idea"]).contains("in Row 1, playing since bar 1"));
    song.made
        .stage
        .plays_on(bass, stage::OnTrack::Nothing { by });
    assert!(looks(&song, &["bass"]).contains("stopped since bar 3, by Marlow"));
}

#[test]
fn a_setting_that_was_moved_says_where_it_is_and_who_moved_it() {
    let mut desk = desk();
    desk.playing = true;
    let filter = desk.song.filter;
    let value = 400.0.into();
    let left = stage::Taker::Left { value };
    let stage = &mut desk.song.made.stage;
    assert!(stage.takes(filter, "cutoff", left, &who("Marlow")));
    let said = desk.look(&["bass/filter"]);
    let says = "400 Hz now [a player of Marlow left it there at bar 1; the song has 1000 Hz";
    assert!(said.contains(says), "{said}");
    let said = desk.look(&[]);
    let says = "Moved live, so not as the song has it now: Bass/Filter.cutoff.";
    assert!(said.contains(says), "{said}");
    // In a try it's the song by itself.
    desk.while_playing = false;
    let said = desk.look(&["bass/filter"]);
    assert!(!said.contains("Marlow"), "{said}");
}

/// Those that failed while they played, as the outline and each thing itself say it. One that's gone from the song isn't said.
#[test]
fn it_says_which_nodes_failed_and_why() {
    let mut desk = desk();
    let made = &mut desk.song.made;
    let more: Vec<Id> = (1..=6)
        .map(|n| made.node(desk.song.bass, "filter", &format!("F{n}")))
        .collect();
    let mut look = |nodes: &[(Id, WhyFailed)], at: &[&str]| {
        let failed = nodes.iter().map(|&(node, why)| Failed { node, why });
        let failed: Vec<Failed> = failed.collect();
        let room = Room {
            cant_save: None,
            busy: None,
            tries: None,
            versions: None,
            stage: &desk.song.made.stage,
            is_playing: true,
            volume: None,
            while_playing: true,
            failed: &failed,
            not_loaded: &[],
            chosen: None,
            at: desk.song.made.stage.now().song,
            heard_up_to: desk.song.made.stage.now().running,
            unheard: &[],
            here: &[],
            name_of: &name_of,
        };
        let asked = Asked {
            at: at.iter().map(|name| name.to_string()).collect(),
            ..Asked::default()
        };
        read(&room, &who("me"), &mut desk.seen, &asked).unwrap()
    };
    use WhyFailed::{NotSound, Stopped};
    let (voice, filter, bass) = (desk.song.voice, desk.song.filter, desk.song.bass);
    let gone = Id::new(Kind::Node, 9_999);

    assert!(!look(&[], &[]).contains("ailed"));
    assert!(!look(&[(gone, Stopped)], &[]).contains("ailed"));
    let says = look(&[(filter, Stopped), (bass, NotSound)], &[]);
    let line = "\nFailed while it played, and switched off: Bass/Filter and Bass. To try one again: {\"restart\": \"bass/filter\"} in cue.\n";
    assert!(says.contains(line), "{says}");
    let many: Vec<_> = more.iter().map(|id| (*id, Stopped)).collect();
    let says = look(&many, &[]);
    let line = "switched off: Bass/F1, Bass/F2, Bass/F3, Bass/F4, Bass/F5 and 1 more.";
    assert!(says.contains(line), "{says}");

    let stopped = "It failed while it played, and is switched off: its code stopped with a mistake";
    let says = look(&[(filter, Stopped)], &["bass/filter"]);
    assert!(says.ends_with(stopped), "{says}");
    assert!(look(&[(filter, Stopped)], &["bass"]).contains(stopped));
    assert!(!look(&[(voice, Stopped)], &["bass/filter"]).contains("failed"));
    let says = look(&[(bass, NotSound)], &["bass"]);
    let part = "Part of it failed while it played, and is switched off: what came out of it wasn't sound, or was far too loud";
    assert_eq!(says.matches(part).count(), 1, "{says}");
}

/// Whether anyone can have heard its last change: only whole bars that were played count.
#[test]
fn it_says_which_bars_were_played_since_the_agents_last_change() {
    let mut desk = desk();
    let line = |desk: &mut Desk| {
        let text = desk.look(&[]);
        let third = text.lines().nth(2).unwrap().to_string();
        third.starts_with("Since your last change").then_some(third)
    };
    assert_eq!(line(&mut desk), None, "it has changed nothing");
    let (filter, made) = (desk.song.filter, &mut desk.song.made);
    let number = made.set(filter, "set.cutoff", 400.0, "me");
    let says = format!("Since your last change, #{number}, ");
    let none = says.clone() + "no whole bar has been played.";
    assert_eq!(line(&mut desk), Some(none.clone()));

    let stage = &mut desk.song.made.stage;
    stage.play();
    stage.play_to(48_000);
    assert_eq!(line(&mut desk), Some(none), "half a bar");
    let stage = &mut desk.song.made.stage;
    stage.play_to(3 * 96_000);
    let bars = says + "these bars were played: 1-3.";
    assert_eq!(line(&mut desk), Some(bars));
    assert!(!desk.look(&["bass"]).contains("Since your last change"));

    // It's told first that the player couldn't take it, and what played was without it.
    let stage = &desk.song.made.stage;
    let room = Room {
        cant_save: None,
        busy: None,
        tries: None,
        versions: None,
        stage,
        is_playing: true,
        volume: None,
        while_playing: true,
        failed: &[],
        not_loaded: &[],
        chosen: None,
        at: stage.now().song,
        heard_up_to: stage.now().running,
        unheard: &[number],
        here: &[],
        name_of: &name_of,
    };
    assert_eq!(played::since_your_last(&room, &who("me")), None);

    let undo = Ask::person(by("Robin"));
    desk.song.made.stage.undo(number, undo).unwrap();
    assert_eq!(line(&mut desk), None, "all it has changed is undone");
}

/// It stands apart from every level in the song, and only in the outline.
#[test]
fn volume_has_a_line_of_its_own_at_the_top() {
    let desk = desk();
    let made = &desk.song.made;
    let look = |volume: Option<Volume>, at: &[&str]| {
        let room = Room {
            cant_save: None,
            busy: None,
            tries: None,
            versions: None,
            stage: &made.stage,
            is_playing: false,
            volume,
            while_playing: true,
            failed: &[],
            not_loaded: &[],
            chosen: None,
            at: made.stage.now().song,
            heard_up_to: made.stage.now().running,
            unheard: &[],
            here: &[],
            name_of: &name_of,
        };
        let asked = Asked {
            at: at.iter().map(|name| name.to_string()).collect(),
            ..Asked::default()
        };
        let mut seen = Seen::from_now(made.song());
        read(&room, &who("me"), &mut seen, &asked).unwrap()
    };
    let now = Volume {
        db: Some(-24.0),
        is_muted: false,
        has_no_sound: false,
    };
    let (with, without) = (look(Some(now), &[]), look(None, &[]));
    let line =
        "Volume on this Mac: -24 dB. It's only what the person hears here. You can't change it.";
    let lines: Vec<&str> = with.lines().collect();
    assert!(lines[1].starts_with("Not playing"), "{with}");
    assert_eq!(lines[2], line);
    assert_eq!(with.replace(&format!("{line}\n"), ""), without);
    assert_eq!(look(Some(now), &["bass"]), look(None, &["bass"]));
}

/// A clip at bar 17 with two C4s and a G4, which the agent has been told of.
fn with_a_tune(desk: &mut Desk) -> (Id, [Id; 3]) {
    let bass = desk.song.bass;
    let made = &mut desk.song.made;
    let tune = made.clip(bass, "Tune", 64.0, 16.0, 16.0);
    let notes = [(0.0, 60), (2.0, 60), (4.0, 67)].map(|(at, pitch)| made.note(tune, at, pitch));
    for (field, to) in [("len", quarters(1.0)), ("vel", Value::from(90i64))] {
        made.set(notes[2], field, to, "me");
    }
    desk.look(&[]);
    (tune, notes)
}

/// Or a person who changes a few notes and says "make the rest fit" has to say which.
#[test]
fn what_others_did_to_notes_says_which_and_what_they_were() {
    let mut desk = desk();
    let (tune, [first, second, third]) = with_a_tune(&mut desk);
    let new = desk
        .song
        .made
        .stage
        .make_steps(|song| song.new_id(Kind::Note));
    let steps = vec![
        Step::set(first, "pitch", 64i64),
        Step::set(second, "vel", 110i64),
        Step::Remove(third),
        Step::make(
            new,
            [
                ("in", tune.into()),
                ("at", quarters(5.0)),
                ("pitch", 69i64.into()),
                ("len", quarters(1.0)),
                ("vel", 90i64.into()),
            ],
        ),
    ];
    let number = desk.song.made.edit(steps, "Robin").number;
    // Changed again since, which the first line says nothing of.
    desk.song.made.set(first, "pitch", 72i64, "Kim");
    let outline = desk.look(&[]);
    let says = "\n  Notes in Bass/Tune, by its own bars: 1|1 C4 .5 v96 → 1|1 E4 .5 v96; 1|3 C4 .5 v96 → 1|3 C4 .5 v110; \
                gone 2|1 G4 1 v90; new 2|2 A4 1 v90\n";
    assert!(outline.contains(says), "{outline}");
    assert!(
        outline
            .contains("\n  Notes in Bass/Tune, by its own bars: 1|1 E4 .5 v96 → 1|1 C5 .5 v96\n"),
        "{outline}"
    );
    assert!(outline.contains(&format!("#{number} Robin: ")), "{outline}");
}

#[test]
fn an_undo_says_which_notes_came_back() {
    let mut desk = desk();
    let (_, [first, ..]) = with_a_tune(&mut desk);
    let number = desk
        .song
        .made
        .edit(vec![Step::Remove(first)], "Robin")
        .number;
    desk.look(&[]);
    let ask = stage::Ask::person(by("Robin"));
    desk.song.made.stage.undo(number, ask).unwrap();
    let outline = desk.look(&[]);
    let says = "\n  Notes in Bass/Tune, by its own bars: new 1|1 C4 .5 v96\n";
    assert!(outline.contains(says), "{outline}");
}

#[test]
fn a_note_written_anew_in_its_place_is_one_that_changed() {
    let mut desk = desk();
    let (tune, [first, second, _]) = with_a_tune(&mut desk);
    let made = &mut desk.song.made;
    let new: [Id; 2] =
        std::array::from_fn(|_| made.stage.make_steps(|song| song.new_id(Kind::Note)));
    let anew = |id, at, vel: i64| {
        Step::make(
            id,
            [
                ("in", tune.into()),
                ("at", quarters(at)),
                ("pitch", 60i64.into()),
                ("len", quarters(0.5)),
                ("vel", vel.into()),
            ],
        )
    };
    // The first one comes out as it was.
    let steps = vec![
        Step::Remove(first),
        Step::Remove(second),
        anew(new[0], 0.0, 96),
        anew(new[1], 2.0, 70),
    ];
    made.edit(steps, "Robin");
    let outline = desk.look(&[]);
    let says = "\n  Notes in Bass/Tune, by its own bars: 1|3 C4 .5 v96 → 1|3 C4 .5 v70\n";
    assert!(outline.contains(says), "{outline}");
}

#[test]
fn more_than_twelve_notes_are_only_counted() {
    let mut desk = desk();
    let (tune, _) = with_a_tune(&mut desk);
    let made = &mut desk.song.made;
    let notes: Vec<Id> = (0..13).map(|n| made.note(tune, f64::from(n), 48)).collect();
    desk.look(&[]);
    let softer = |desk: &mut Desk, notes: &[Id]| {
        let steps = notes.iter().map(|id| Step::set(*id, "vel", 50i64));
        desk.song.made.edit(steps.collect(), "Robin");
        desk.look(&[])
    };
    let twelve = softer(&mut desk, &notes[..12]);
    let line = twelve.lines().find(|line| line.starts_with("  Notes in"));
    let line = line.unwrap_or_default();
    assert_eq!(line.matches(" → ").count(), 12, "{twelve}");
    let steps = notes.iter().map(|id| Step::set(*id, "vel", 60i64));
    desk.song.made.edit(steps.collect(), "Robin");
    let thirteen = desk.look(&[]);
    assert!(thirteen.contains("Changed by others"), "{thirteen}");
    assert!(!thirteen.contains("Notes in"), "{thirteen}");
}

#[test]
fn a_note_of_a_row_goes_by_the_rows_name() {
    let mut desk = desk();
    let (_, [first, ..]) = with_a_tune(&mut desk);
    let voice = desk.song.voice;
    desk.song.made.make(
        Kind::Entry,
        [
            ("in", voice.into()),
            ("list", "rows".into()),
            ("order", 1.0.into()),
            ("set.name", "Hat".into()),
            ("set.note", 42i64.into()),
        ],
    );
    desk.look(&[]);
    desk.song.made.set(first, "pitch", 42i64, "Robin");
    let outline = desk.look(&[]);
    let says = "1|1 C4 .5 v96 → 1|1 Hat .5 v96";
    assert!(outline.contains(says), "{outline}");
}
