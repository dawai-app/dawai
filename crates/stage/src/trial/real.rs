//! The real engine and translator beside the stand-in judge. Since #393 the engine takes edits, launches and stops while
//! it plays, so live jams are played by it too. Not yet: a launched clip while the song jumps or goes round (#346, #370),
//! players' notes (#140), and a tempo that changes while it plays.
use super::heard::{Heard, part};
use super::jam::*;
use super::keep::*;
use super::tests::{SETTLED, random_song};
use crate::*;
use ::nodes as _; // so that there are some
use engine::{Player, Ready, Start, TrialSound, trial_heard, trial_listen, trial_notes};
use song::random::Dice;
use song::{Id, Kind, Part, Records, Song, Step, Value};
use std::collections::BTreeMap;
use time::Ticks;
use translator::{Playing, Plays, Recordings, Translator};

#[path = "../../../translator/tests/common/mod.rs"]
mod desk;

/// Every note the engine plays on each track in so many ticks, by the running clock, and the sample each begins on.
pub fn notes(
    records: &Records,
    playing: &Playing,
    (at, round): (i64, Option<(i64, i64)>),
    ticks: i64,
) -> BTreeMap<Id, (Vec<Heard>, Vec<(i64, i64)>)> {
    let plan = Translator::default().plan(records, playing, &Recordings::default());
    let plan = plan.expect("any valid song can be translated");
    let start = Start {
        at: Ticks(at),
        round: round.map(|(from, to)| (Ticks(from), Ticks(to))),
    };
    // What's in the song itself comes first, and then its tracks in this order.
    let tracks = records.of(Kind::Track).map(|(id, _)| id);
    let each = tracks.zip(plan.tracks.into_iter().skip(1));
    let of_one = |(id, track): (Id, engine::Track)| {
        let notes = trial_notes(track.plays, &plan.time, start, RATE, ticks).unwrap();
        let heard = notes.iter().map(|n| Heard {
            start: n.from,
            end: n.ends,
            pitch: i64::from(n.key),
            vel: i64::from(n.velocity),
            since: n.from - n.written,
        });
        let samples = notes.iter().filter(|n| n.from < ticks);
        let samples = samples.map(|n| (n.from, n.sample)).collect();
        let heard: Vec<Heard> = heard.collect();
        (id, (part(&heard, 0, ticks), samples))
    };
    each.map(of_one).collect()
}

#[test]
fn the_judge_hears_what_the_engine_plays() {
    let (mut all, mut held, mut rounds, mut launched) = (0, 0, 0, 0);
    for seed in 1..=60 {
        let mut dice = Dice::new(seed * 7_919);
        let song = random_song(&mut dice);
        let records = song.records().clone();
        let at = 120 * dice.whole(0, 300) + dice.whole(0, 1) * 13;
        let round = dice.one_in(2).then(|| {
            let from = 120 * dice.whole(0, 200);
            (from, from.max(at) + dice.whole(200, 9_000))
        });
        let ticks = 25_000;
        let mut jam = Jam::new(song, SETTLED);
        jam.jump(Ticks(at));
        jam.go_round(round.map(|(from, to)| (Ticks(from), Ticks(to))));
        // The translator says where in the song a launched clip began, so that's only the same if the song goes
        // straight on. The rest waits for #129.
        let mut playing = Playing::new();
        if round.is_none() {
            for (track, _) in records.of(Kind::Track) {
                let clips = records.naming_of(track, Kind::Clip);
                let grid = clips.filter(|c| records.get(*c).unwrap().get("row").is_some());
                let now = Ask::person(by("anna")).at(When::Now);
                match dice.whole(1, 4) {
                    1 | 2 => {
                        if let Some(clip) = dice.pick(grid.collect::<Vec<_>>()) {
                            let began = Ticks(at);
                            playing.insert(track, Plays::Clip { clip, began });
                            jam.cue(vec![(track, Cue::Launch(clip))], now);
                            launched += 1;
                        }
                    }
                    3 => {
                        playing.insert(track, Plays::Nothing);
                        jam.cue(vec![(track, Cue::Stop)], now);
                    }
                    _ => {}
                }
            }
        }
        rounds += u32::from(round.is_some());
        jam.play();
        jam.go(ticks);
        for (track, (engine, samples)) in notes(&records, &playing, (at, round), ticks) {
            let judge = jam.judge.part(track, 0, ticks);
            assert_eq!(judge, engine, "{seed}: {track} from {at}, round {round:?}");
            all += engine.len();
            held += engine.iter().filter(|h| h.since > 0).count();
            for (from, sample) in samples {
                let stage = jam.stage.clock.place(Ticks(from)).sample;
                assert_eq!(stage, sample, "{seed}: {track} at {from}, round {round:?}");
            }
        }
    }
    println!(
        "{all} notes, {held} of them from partway, {rounds} songs going round, {launched} clips launched"
    );
    assert!(all > 1_000 && held > 20 && rounds > 10 && launched > 10);
}

/// A saw that begins where its note's luck says, in a box, and a clip of the grid that's launched on bar 3. It's kept
/// for four bars where it was heard. Then the song by itself has to give the same sound, sample for sample.
#[test]
fn what_is_kept_sounds_the_same_in_the_real_engine() {
    let mut d = desk::Desk::default();
    let track = d.track("Bass");
    let kit = d.node(track, "notes", &[]);
    let saw = d.node(kit, "saw", &[]);
    d.cable(saw, kit);
    let mute = d.own(track, Part::Mute);
    d.cable(kit, mute);
    let line = d.clip(track, 0.0, 64.0, 8.0, 0.0);
    d.notes(line, &[(0.0, 7.5, 60, 100), (3.0, 2.0, 67, 80)]);
    let row = d.make(Kind::Row, &[("name", "Row".into()), ("order", 1.0.into())]);
    let ticks = |beats: f64| Value::Time(Ticks::from_quarters(beats));
    let fields = [
        ("in", track.into()),
        ("name", "Loop".into()),
        ("row", row.into()),
        ("loop", ticks(5.0)),
        ("from", ticks(1.0)),
    ];
    let grid = d.make(Kind::Clip, &fields);
    d.notes(
        grid,
        &[
            (0.0, 0.5, 40, 100),
            (0.5, 3.0, 43, 90),
            (2.25, 2.75, 48, 70),
        ],
    );

    // On the stage: the song from the start, the launch on bar 3, and Keep after bar 6.
    let mut jam = Jam::new(d.song.clone(), SETTLED);
    jam.play();
    jam.go(3840 * 2);
    let now = Ask::person(by("anna")).at(When::Now);
    jam.cue(vec![(track, Cue::Launch(grid))], now);
    jam.go(3840 * 4);
    let wish = Wish {
        moment: 3840 * 6,
        bars: 4,
        place: Where::Heard,
    };
    let answer = jam.work_out(&wish, SETTLED).unwrap();
    assert_eq!((answer.at, answer.until), (3840 * 2, 3840 * 6));
    jam.press(&answer);

    let much = 4 * 4 * desk::BEAT;
    let began = Ticks(3840 * 2);
    d.playing.insert(track, Plays::Clip { clip: grid, began });
    let launched = d.hear(8.0, much);
    let kept = jam.stage.song().records();
    let plan = Translator::default().plan(kept, &Playing::new(), &d.recordings);
    let kept = desk::hear(plan.unwrap(), Start::at(began), much);
    let loud = launched.iter().map(|x| x[0].abs()).fold(0.0, f32::max);
    assert!(loud > 0.05, "there's something to hear: {loud}");
    let first = launched.iter().zip(&kept).position(|(a, b)| a != b);
    assert_eq!(first, None, "of {much} samples");
}

// ---- Songs that change while they play ----

/// The first track's box is set to this many voices, the next to one more. So it's known which box played a note.
const VOICES: i64 = 40;

/// Gives every track a box with a saw in it. Where the saw begins is up to the note's luck.
fn with_boxes(song: &mut Song) {
    let tracks: Vec<Id> = song.records().of(Kind::Track).map(|(id, _)| id).collect();
    let mut steps = vec![];
    for (n, track) in tracks.into_iter().enumerate() {
        let (kit, saw) = (song.new_id(Kind::Node), song.new_id(Kind::Node));
        let node = |id: Id, holder: Id, is: &str| {
            let own: [(&str, Value); 4] = [
                ("in", holder.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            Step::make(id, own)
        };
        steps.push(node(kit, track, "notes"));
        steps.push(Step::set(kit, "set.voices", (VOICES + n as i64) as f64));
        steps.push(node(saw, kit, "saw"));
        let mute = song.records().own_node(track, Part::Mute).unwrap();
        for (from, to, into) in [(saw, kit, "out"), (kit, mute, "sound")] {
            let fields: [(&str, Value); 3] = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Cable), fields));
        }
    }
    song.edit(steps, by("anna")).unwrap();
}

/// What each track plays, as the translator is told. The song's place and the running clock are this far apart.
fn as_told(moment: &Moment) -> Playing {
    let apart = moment.at.song.0 - moment.at.running.0;
    let plays = moment.plays.iter().map(|(track, plays)| {
        let plays = match *plays {
            super::log::Plays::Song => Plays::Timeline,
            super::log::Plays::Nothing => Plays::Nothing,
            super::log::Plays::Clip(clip, began) => Plays::Clip {
                clip,
                began: Ticks(began + apart),
            },
        };
        (*track, plays)
    });
    plays.collect()
}

/// Two moments so close together that they fall in one block. dawai would have to hand those over together.
fn too_close(tape: &[Moment]) -> bool {
    let gaps = tape.windows(2).map(|m| m[1].at.sample - m[0].at.sample);
    gaps.into_iter().any(|gap| gap < 2 * kit::BLOCK as i64)
}

/// The real engine plays the first song from the start, and takes each moment on its exact sample while it plays.
fn play_live(first: &Records, tape: &[Moment], samples: usize) -> (Vec<TrialSound>, Vec<[f32; 2]>) {
    let translate = |records: &Records, playing: &Playing| {
        let plan = Translator::default().plan(records, playing, &Recordings::default());
        plan.expect("any valid song can be translated")
    };
    let ready = Ready::new(translate(first, &Playing::new()), RATE as u32).unwrap();
    let (mut player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
    assert_eq!(player.late(), 0, "nothing here delays the sound");
    trial_listen();
    let mut sound = vec![[0.0; 2]; samples];
    let (mut sent, mut taken) = (0, 0);
    for (n, piece) in sound.chunks_mut(512).enumerate() {
        let played = (n * 512) as i64;
        // Well ahead, and never more at once than there's room for.
        while sent - taken < 6
            && let Some(moment) = tape.get(sent)
            && moment.at.sample < played + 9_600
        {
            let plan = translate(&moment.sound, &as_told(moment));
            // What's in the song itself comes first, and then its tracks in this order.
            let place = |id: &Id| {
                moment
                    .sound
                    .of(Kind::Track)
                    .position(|(track, _)| track == *id)
            };
            let afresh: Vec<usize> = moment
                .afresh
                .iter()
                .filter_map(place)
                .map(|n| n + 1)
                .collect();
            remote
                .change(plan, engine::When::At(moment.at.sample), &afresh)
                .unwrap();
            sent += 1;
        }
        player.fill(piece);
        remote.tidy();
        while let Some((_, at)) = remote.landed() {
            assert_eq!(at, tape[taken].at.sample, "it's taken on its sample");
            taken += 1;
        }
    }
    assert_eq!(remote.failed(), None);
    (trial_heard(), sound)
}

/// Someone performs and edits at random for so many turns: no jumps, no going round, no new tempo and no players.
fn perform(jam: &mut Jam, dice: &mut Dice, turns: usize, presses: &mut u32) {
    jam.go(200); // the first moment comes after the start
    for _ in 0..turns {
        let records = jam.stage.song().records().clone();
        let Some(track) = dice.pick(records.of(Kind::Track).map(|t| t.0).collect::<Vec<_>>())
        else {
            return;
        };
        let ask = |dice: &mut Dice| {
            let who = if dice.one_in(2) {
                Ask::person(by("anna"))
            } else {
                Ask::agent(by("moss"))
            };
            match dice.whole(1, 4) {
                1 => who.at(When::Now),
                2 => who.at(When::Beat),
                _ => who,
            }
        };
        match dice.whole(1, 10) {
            1..=3 => {
                let grid = |c: &Id| records.get(*c).unwrap().get("row").is_some();
                let clips = records.naming_of(track, Kind::Clip).filter(grid);
                if let Some(clip) = dice.pick(clips.collect::<Vec<_>>()) {
                    jam.cue(vec![(track, Cue::Launch(clip))], ask(dice));
                }
            }
            4 => jam.cue(vec![(track, Cue::Stop)], ask(dice)),
            5 => jam.cue(vec![(track, Cue::Back)], ask(dice)),
            6..=8 => {
                let steps = jam
                    .stage
                    .make_steps(|song| super::tests::edit(song, dice, 3840));
                // Only what's in clips. A new tempo waits for the end of #97, and other nodes would make other boxes.
                let only_clips = steps.iter().all(|step| match step {
                    Step::Make { id, .. } | Step::Remove(id) => {
                        matches!(id.kind(), Kind::Clip | Kind::Note)
                    }
                    Step::Set { id, .. } => {
                        matches!(id.kind(), Kind::Clip | Kind::Note | Kind::Signature)
                    }
                });
                if only_clips {
                    jam.edit(steps, ask(dice));
                }
            }
            9 => {
                let last: Vec<u64> = jam.stage.song().since(2).map(|c| c.number).collect();
                if let Some(number) = dice.pick(last.into_iter().rev().take(4).collect::<Vec<_>>())
                {
                    jam.undo(number, ask(dice));
                }
            }
            _ => {
                let wish = Wish {
                    moment: jam.stage.now().running.0,
                    bars: dice.whole(1, 6) as usize,
                    place: Where::Heard,
                };
                if let Ok(answer) = jam.work_out(&wish, SETTLED) {
                    jam.press(&answer);
                    *presses += 1;
                }
            }
        }
        jam.go(dice.whole(40, 1_800));
    }
}

/// Everything the judge says was heard, on the samples the stage gives for it.
fn judged(jam: &Jam, records: &Records, end: i64) -> Vec<TrialSound> {
    let mut all = vec![];
    let sample = |tick: i64| jam.stage.clock.place(Ticks(tick)).sample;
    for (n, (track, _)) in records.of(Kind::Track).enumerate() {
        for heard in jam.judge.part(track, 0, end) {
            all.push(TrialSound {
                voices: VOICES as usize + n,
                key: heard.pitch as u8,
                velocity: heard.vel as u8,
                starts: sample(heard.start),
                ends: sample(heard.end),
            });
        }
    }
    all
}

fn in_order(mut all: Vec<TrialSound>, end: i64) -> Vec<TrialSound> {
    all.retain(|s| s.starts < end && s.ends > s.starts);
    all.iter_mut().for_each(|s| s.ends = s.ends.min(end));
    all.sort_by_key(|s| (s.voices, s.starts, s.key, s.ends));
    all
}

/// Every note of a live jam, with launches, stops, edits, undos and keeps in it: when it begins and when it ends, to the
/// sample.
#[test]
fn the_judge_hears_what_the_engine_plays_live() {
    let (mut all, mut moments, mut presses, mut left_out) = (0, 0, 0, 0);
    for seed in 1..=40 {
        let mut dice = Dice::new(seed * 104_729);
        let mut song = random_song(&mut dice);
        with_boxes(&mut song);
        let first = song.records().clone();
        let mut jam = Jam::new(song, SETTLED);
        jam.play();
        perform(&mut jam, &mut dice, 40, &mut presses);
        if too_close(&jam.tape) {
            left_out += 1;
            continue;
        }
        let now = jam.stage.now();
        let (engine, _) = play_live(&first, &jam.tape, now.sample as usize);
        let engine = in_order(engine, now.sample);
        let judge = in_order(judged(&jam, &first, now.running.0), now.sample);
        let apart = engine.iter().zip(&judge).position(|(a, b)| a != b);
        let apart = apart.or((engine.len() != judge.len()).then(|| engine.len().min(judge.len())));
        if let Some(n) = apart {
            panic!(
                "{seed}: note {n} of {}. The engine plays {:?}, and the judge {:?}",
                engine.len(),
                engine.get(n),
                judge.get(n)
            );
        }
        all += engine.len();
        moments += jam.tape.len();
    }
    println!("{all} notes, {moments} moments, {presses} keeps pressed, {left_out} jams left out");
    assert!(all > 1_000 && moments > 400 && presses > 20 && left_out < 20);
}

/// The same jam with and without someone pressing Keep in it. Not one sample may differ, before the press or after it.
#[test]
fn nobody_hears_a_press() {
    let (mut pressed, mut left_out) = (0, 0);
    for seed in 1..=40 {
        let play = |press: bool| {
            let mut dice = Dice::new(seed * 15_485_863);
            let mut song = random_song(&mut dice);
            with_boxes(&mut song);
            let first = song.records().clone();
            let mut jam = Jam::new(song, SETTLED);
            jam.play();
            perform(&mut jam, &mut dice, 25, &mut 0);
            // What still waits could be about a clip that's replaced, and then it's no longer the same jam.
            let mut waiting: Vec<u64> = jam.stage.waiting().iter().map(|w| w.number).collect();
            waiting.sort();
            for number in waiting.into_iter().rev() {
                jam.cancel(number, by("anna"));
            }
            jam.go(100);
            let wish = Wish {
                moment: jam.stage.now().running.0,
                bars: dice.whole(1, 6) as usize,
                place: Where::Heard,
            };
            let answer = jam.work_out(&wish, SETTLED);
            let kept = answer.is_ok();
            if let Some(answer) = answer.ok().filter(|_| press) {
                jam.press(&answer);
            }
            jam.go(3840 * 3);
            let samples = jam.stage.now().sample as usize;
            let close = too_close(&jam.tape);
            let sound = (!close && kept).then(|| play_live(&first, &jam.tape, samples).1);
            (sound, samples)
        };
        let ((without, a), (with, b)) = (play(false), play(true));
        assert_eq!(a, b);
        let (Some(without), Some(with)) = (without, with) else {
            left_out += 1;
            continue;
        };
        let loud = without.iter().map(|x| x[0].abs()).fold(0.0, f32::max);
        let first = without.iter().zip(&with).position(|(a, b)| a != b);
        assert_eq!(first, None, "{seed}: of {a} samples, the loudest {loud}");
        pressed += u32::from(loud > 0.01);
    }
    println!("{pressed} presses that nobody heard, {left_out} jams left out");
    assert!(pressed > 10);
}
