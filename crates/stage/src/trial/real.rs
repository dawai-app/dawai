//! The real engine and translator beside the stand-in judge. The engine can't take an edit or a launch while it plays
//! yet (#97, #129), so this is only for songs that stay as they are, with what each track plays fixed from the start.
use super::heard::{Heard, part};
use super::jam::*;
use super::keep::*;
use super::tests::{SETTLED, random_song};
use crate::*;
use ::nodes as _; // so that there are some
use engine::{Start, trial_notes};
use song::random::Dice;
use song::{Id, Kind, Part, Records, Value};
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
