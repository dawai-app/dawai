//! Random jams, judged by a second way to work out what sounded. The judge goes tick by tick. It looks only at the copy
//! that's sounding and at what each track plays right then, never at the log.
use super::heard::{Heard, part, ticks, timeline};
use super::jam::*;
use super::keep::*;
use super::log::*;
use super::steps::*;
use crate::*;
use song::random::Dice;
use song::*;
use std::collections::BTreeMap;
use time::{BarBeat, Line, Ticks};

/// As the chief architect settled it, and a note that's cut ahead of the playhead goes on.
pub const SETTLED: Odd = Odd {
    partway: false,
    carry: true,
    clip_as_it_is_now: false,
    forget_where_in_the_loop: false,
    song_for_running: false,
};

/// A random edit to notes, clips, tempo or signature.
pub fn edit(song: &mut Song, dice: &mut Dice, bar: i64) -> Vec<Step> {
    let records = song.records().clone();
    let grid = |step: i64, dice: &mut Dice, most: i64| time(step * dice.whole(0, most / step));
    let clips: Vec<Id> = records.of(Kind::Clip).map(|(id, _)| id).collect();
    let Some(clip) = dice.pick(clips) else {
        return vec![];
    };
    let long = ticks(records.get(clip).unwrap(), "loop").unwrap();
    let note = dice.pick(records.naming_of(clip, Kind::Note).collect::<Vec<_>>());
    match (dice.whole(1, 20), note) {
        (1..=4, _) => vec![note_in(song, clip, dice, long)],
        (5 | 6, Some(note)) => vec![Step::Remove(note)],
        (7 | 8, Some(note)) => vec![Step::set(note, "at", grid(120, dice, long))],
        (9, Some(note)) => vec![Step::set(note, "pitch", dice.whole(50, 60))],
        (10, Some(note)) => vec![Step::set(note, "len", time(dice.whole(1, long * 2)))],
        (11, Some(note)) => vec![Step::set(note, "vel", dice.whole(1, 127))],
        (12, _) => vec![Step::set(clip, "loop", time(480 * dice.whole(1, 16)))],
        (13, _) => vec![Step::set(clip, "from", grid(240, dice, long))],
        (14, _) => vec![Step::Remove(clip)],
        (15 | 16, _) if records.get(clip).unwrap().get("at").is_some() => match dice.whole(1, 2) {
            1 => vec![Step::set(clip, "at", grid(480, dice, bar * 12))],
            _ => vec![Step::set(clip, "for", time(480 * dice.whole(1, 40)))],
        },
        (17, _) => {
            let tempo = Id::new(Kind::Tempo, 1);
            vec![Step::set(tempo, "bpm", dice.whole(60, 200) as f64)]
        }
        (18, _) => {
            let signature = Id::new(Kind::Signature, 2);
            vec![Step::set(signature, "top", dice.whole(3, 7))]
        }
        (19, _) => {
            let track = records.get(clip).unwrap().owner().unwrap();
            let id = song.new_id(Kind::Clip);
            let mut steps = vec![placed(id, track, 960 * dice.whole(0, 40), dice)];
            for _ in 0..4 {
                steps.push(note_in(song, id, dice, 1920));
            }
            steps
        }
        _ => song::random::allowed(song, dice),
    }
}

fn placed(id: Id, track: Id, at: i64, dice: &mut Dice) -> Step {
    let fields = [
        ("in", track.into()),
        ("name", "Placed".into()),
        ("loop", time(480 * dice.whole(1, 12))),
        ("from", time(240 * dice.whole(0, 3))),
        ("at", time(at)),
        ("for", time(480 * dice.whole(1, 24))),
    ];
    Step::make(id, fields)
}

fn note_in(song: &mut Song, clip: Id, dice: &mut Dice, long: i64) -> Step {
    let len = match dice.one_in(4) {
        true => dice.whole(1, long),
        false => 120 * dice.whole(1, 6),
    };
    let fields = [
        ("in", clip.into()),
        ("at", time(120 * dice.whole(0, long / 120))),
        ("pitch", dice.whole(50, 60).into()),
        ("len", time(len)),
        ("vel", dice.whole(1, 127).into()),
    ];
    Step::make(song.new_id(Kind::Note), fields)
}

pub fn random_song(dice: &mut Dice) -> Song {
    let mut song = Song::new(translator::nodes());
    let rows: Vec<Id> = (0..3).map(|_| song.new_id(Kind::Row)).collect();
    let row = |(n, id): (usize, &Id)| {
        Step::make(*id, [("name", "Row".into()), ("order", (n as f64).into())])
    };
    let mut steps: Vec<Step> = rows.iter().enumerate().map(row).collect();
    let signature = Id::new(Kind::Signature, 2);
    match dice.whole(1, 3) {
        1 => {}
        2 => steps.push(Step::set(signature, "top", 3i64)),
        _ => {
            steps.push(Step::set(signature, "top", 7i64));
            steps.push(Step::set(signature, "bottom", 8i64));
        }
    }
    if dice.one_in(3) {
        // Another signature, that can cut a bar short.
        let fields = [
            ("at", time(480 * dice.whole(8, 60))),
            ("top", dice.whole(2, 5).into()),
            ("bottom", 4i64.into()),
        ];
        steps.push(Step::make(song.new_id(Kind::Signature), fields));
        let fields = [
            ("at", time(480 * dice.whole(8, 60))),
            ("bpm", 170.0.into()),
            ("then", "line".into()),
        ];
        steps.push(Step::make(song.new_id(Kind::Tempo), fields));
    }
    for t in 0..3 {
        let (track, new) = song.new_track("Track", 1, f64::from(t));
        steps.extend(new);
        let mut at = 0;
        while at < 40_000 {
            let id = song.new_id(Kind::Clip);
            let much = 480 * dice.whole(4, 30);
            let long = 480 * dice.whole(1, 12);
            let fields = [
                ("in", track.into()),
                ("name", "Placed".into()),
                ("loop", time(long)),
                ("from", time(240 * dice.whole(0, 3))),
                ("at", time(at)),
                ("for", time(much)),
            ];
            steps.push(Step::make(id, fields));
            for _ in 0..dice.whole(0, 5) {
                steps.push(note_in(&mut song, id, dice, long));
            }
            at += much + 480 * dice.whole(0, 5);
        }
        for row in &rows {
            let id = song.new_id(Kind::Clip);
            let long = 480 * dice.whole(1, 12);
            let fields = [
                ("in", track.into()),
                ("name", "Loop".into()),
                ("loop", time(long)),
                ("from", time(240 * dice.whole(0, 3))),
                ("row", (*row).into()),
            ];
            steps.push(Step::make(id, fields));
            for _ in 0..dice.whole(0, 6) {
                steps.push(note_in(&mut song, id, dice, long));
            }
        }
    }
    // Two notes can fall on one place. Leave out the later.
    let mut seen = std::collections::BTreeSet::new();
    steps.retain(|step| match step {
        Step::Make { id, fields } if id.kind() == Kind::Note => {
            let of = |name| {
                fields
                    .iter()
                    .find(|f| f.0 == name)
                    .map(|f| format!("{}", f.1))
            };
            seen.insert((of("in"), of("at"), of("pitch")))
        }
        _ => true,
    });
    song.edit(steps, by("anna")).unwrap();
    song
}

type Counts = BTreeMap<String, u64>;

fn count(counts: &mut Counts, what: &str) {
    *counts.entry(what.into()).or_default() += 1;
}

fn ask(dice: &mut Dice) -> Ask {
    let ask = match dice.whole(1, 3) {
        1 => Ask::person(by("anna")),
        2 => Ask::agent(by("moss")),
        _ => Ask::agent(by("reed")),
    };
    match dice.whole(1, 6) {
        1 => ask.at(When::Now),
        2 => ask.at(When::Beat),
        3 => ask.at(When::Loop),
        _ => ask,
    }
}

fn jam(seed: u64, odd: Odd, counts: &mut Counts) -> Result<(), String> {
    let mut dice = Dice::new(seed.wrapping_mul(0xd1342543de82ef95));
    let dice = &mut dice;
    let mut jam = Jam::new(random_song(dice), odd);
    jam.play();
    let bar = 3840;
    for turn in 0..90 {
        let tracks: Vec<Id> = jam
            .stage
            .song()
            .records()
            .of(Kind::Track)
            .map(|t| t.0)
            .collect();
        let Some(track) = dice.pick(tracks) else {
            continue;
        };
        match dice.whole(1, 24) {
            1..=4 => {
                let clips = jam.stage.song().records().naming_of(track, Kind::Clip);
                let clips = clips.filter(|c| {
                    jam.stage
                        .song()
                        .records()
                        .get(*c)
                        .unwrap()
                        .get("row")
                        .is_some()
                });
                if let Some(clip) = dice.pick(clips.collect::<Vec<_>>()) {
                    jam.cue(vec![(track, Cue::Launch(clip))], ask(dice));
                }
            }
            5 => jam.cue(vec![(track, Cue::Stop)], ask(dice)),
            6 => jam.cue(vec![(track, Cue::Back)], ask(dice)),
            7 => {
                // To a bar line most of the time, as `play: "17|1"` does.
                let to = Ticks(480 * dice.whole(0, 90));
                let to = match dice.one_in(3) {
                    true => to,
                    false => jam.stage.time_map().next(Line::Bar, to),
                };
                jam.jump(to);
            }
            8 => {
                let map = jam.stage.time_map().clone();
                let from = map.next(Line::Bar, Ticks(480 * dice.whole(0, 40)));
                let to = map.next(Line::Bar, Ticks(from.0 + dice.whole(1, bar * 3)));
                jam.go_round(dice.one_in(2).then_some((from, to)));
            }
            9 => jam.pause(),
            10 | 11 => jam.play(),
            12 => drop(jam.players.insert(track)),
            13 => drop(jam.players.remove(&track)),
            14 | 15 => {
                let last = jam
                    .stage
                    .song()
                    .since(0)
                    .map(|c| c.number)
                    .collect::<Vec<_>>();
                let from = last.len().saturating_sub(6).max(1);
                if let Some(number) = dice.pick(last[from.min(last.len())..].to_vec()) {
                    jam.undo(number, ask(dice));
                }
            }
            16 => {
                let waiting: Vec<u64> = jam.stage.waiting().iter().map(|w| w.number).collect();
                if let Some(number) = dice.pick(waiting) {
                    jam.cancel(number, by("anna"));
                }
            }
            17..=20 => {
                let steps = jam.stage.make_steps(|song| edit(song, dice, bar));
                jam.edit(steps, ask(dice));
            }
            _ => {}
        }
        let much = dice.whole(1, 1500);
        jam.go(much);
        if turn % 6 == 5 {
            for _ in 0..3 {
                keep_once(&mut jam, dice, odd, counts)?;
            }
        }
        if dice.one_in(20) {
            // Someone really presses it, and the jam goes on.
            let wish = wish(&jam, dice);
            if let Ok(answer) = jam.work_out(&wish, odd) {
                jam.press(&answer);
            }
        }
    }
    Ok(())
}

fn wish(jam: &Jam, dice: &mut Dice) -> Wish {
    let place = match dice.one_in(3) {
        true => Where::Heard,
        false => {
            let map = super::super::clock::time_map(jam.stage.song().records());
            let start = BarBeat {
                bar: dice.whole(1, 14),
                beat: 1.0,
            };
            Where::At(map.ticks_at_bar_beat(start).unwrap().0)
        }
    };
    let now = jam.stage.now().running.0;
    Wish {
        moment: match dice.one_in(3) {
            true => (now - dice.whole(0, 9_000)).max(0),
            false => now,
        },
        bars: dice.whole(1, 9) as usize,
        place,
    }
}

/// Asks, keeps in a copy of the song, plays that, and compares it with what the judge heard in the jam.
fn keep_once(jam: &mut Jam, dice: &mut Dice, odd: Odd, counts: &mut Counts) -> Result<(), String> {
    let wish = wish(jam, dice);
    let answer = match jam.work_out(&wish, odd) {
        Ok(answer) => answer,
        Err(no) => {
            count(counts, &format!("no: {no:?}"));
            return Ok(());
        }
    };
    let before = jam.stage.song().records().clone();
    let mut song = jam.stage.song().clone();
    let steps = steps(&mut song, &before, &answer, Keeps::First);
    let made = song.edit(steps, by("anna"));
    let made = made.map_err(|r| format!("refused: {r}: {answer:?}"))?;
    let made = made.ok_or("nothing changed")?;
    let after = song.records().clone();
    after.check().map_err(|r| r.to_string())?;
    count(counts, "kept");
    let how = match wish.place {
        Where::Heard => "kept where it was heard",
        Where::At(_) => "kept elsewhere",
    };
    count(counts, how);
    if answer.ends_mid_bar {
        count(counts, "ends partway through a bar there");
    }
    if answer.bars < wish.bars {
        count(counts, "fewer bars than asked for");
    }
    for put in &answer.puts {
        let kind = match (put.goes_round, put.into > 0) {
            (true, false) => "clip that goes round",
            (true, true) => "clip that goes round, from partway",
            (false, false) => "written out",
            (false, true) => "written out, from partway through a note",
        };
        count(counts, kind);
    }

    let (a, b) = answer.heard;
    let add = answer.at - a;
    // The real engine plays the song that was kept. That has to be what the judge says of it.
    let real = super::real::notes(
        &after,
        &Default::default(),
        (answer.at, None),
        answer.until - answer.at,
    );
    for (track, _) in before.of(Kind::Track) {
        let plays = play_back(&after, track, (answer.at, answer.until), odd.carry);
        if moved(&real[&track].0, answer.at) != plays {
            return Err(format!(
                "{track}: the engine plays {:?}, and the judge {plays:?}",
                real[&track].0
            ));
        }
        let sounded = jam.judge.part(track, a, b);
        let over = answer.over.get(&track).cloned().unwrap_or_default();
        for (x, y) in &over {
            let (kept, heard) = (part(&plays, *x, *y), part(&sounded, x - add, y - add));
            let heard = moved(&heard, add);
            if kept != heard {
                let other = |h: &&Heard| !kept.contains(h);
                let more = |h: &&Heard| !heard.contains(h);
                return Err(format!(
                    "{track} {x}..{y} (heard {a}..{b}): heard and not kept {:?}, kept and not heard {:?}, puts {:?}",
                    heard.iter().filter(other).collect::<Vec<_>>(),
                    kept.iter().filter(more).collect::<Vec<_>>(),
                    answer
                        .puts
                        .iter()
                        .filter(|p| p.track == track)
                        .collect::<Vec<_>>(),
                ));
            }
        }
        // What was left alone followed the timeline, or the song plays the same there anyway.
        let mut at = answer.at;
        let ends = [(answer.until, answer.until)];
        for (x, y) in over.iter().chain(&ends) {
            if at < *x {
                let followed = jam.judge.followed(track, at - add, x - add);
                let heard = moved(&part(&sounded, at - add, x - add), add);
                let same = part(&plays, at, *x) == heard;
                let elsewhere = wish.place != Where::Heard;
                if !same && (!followed || elsewhere) {
                    return Err(format!("{track} {at}..{x} was left alone, and differs"));
                }
            }
            at = *y;
        }
        // Outside those bars the song is as it was.
        let around = [
            (answer.at - 9_000, answer.at),
            (answer.until, answer.until + 9_000),
        ];
        for (from, to) in around.map(|(from, to)| (from.max(0), to)) {
            if !over.is_empty()
                && from < to
                && play_back(&before, track, (from, to), odd.carry)
                    != play_back(&after, track, (from, to), odd.carry)
            {
                return Err(format!("{track} is different in {from}..{to}"));
            }
        }
    }
    for (id, clip) in before
        .of(Kind::Clip)
        .filter(|(_, r)| r.get("row").is_some())
    {
        assert_eq!(after.get(id), Some(clip), "a grid clip changed");
    }
    // One undo, and it's as it was. The song with it taken back is the same thing, without doing it.
    assert!(song.taken_back(made).unwrap() == before);
    song.undo(made, by("anna")).unwrap();
    assert!(*song.records() == before);
    // Asking again gives the same answer.
    assert_eq!(jam.work_out(&wish, odd).as_ref(), Ok(&answer));
    Ok(())
}

fn from_outside(name: &str, usual: u64) -> u64 {
    std::env::var(name).map_or(usual, |n| n.parse().unwrap())
}

fn jams(odd: Odd) -> (Counts, Vec<(u64, String)>) {
    let first = from_outside("KEEP_SEED", 1);
    let many = from_outside("KEEP_JAMS", 40);
    let next = std::sync::atomic::AtomicU64::new(first);
    let total = std::sync::Mutex::new((Counts::new(), vec![]));
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= first + many {
                        return;
                    }
                    let mut counts = Counts::new();
                    let run = std::panic::AssertUnwindSafe(|| jam(seed, odd, &mut counts));
                    let done = std::panic::catch_unwind(run).unwrap_or(Err("panicked".into()));
                    let mut total = total.lock().unwrap();
                    for (what, n) in counts {
                        *total.0.entry(what).or_default() += n;
                    }
                    if let Err(wrong) = done {
                        total.1.push((seed, wrong));
                    }
                }
            });
        }
    });
    let (counts, mut wrong) = total.into_inner().unwrap();
    wrong.sort();
    for (what, n) in &counts {
        println!("{n:8}  {what}");
    }
    println!("{} of {many} jams went wrong", wrong.len());
    for (seed, wrong) in wrong.iter().take(4) {
        println!("{seed}: {}", wrong.chars().take(1500).collect::<String>());
    }
    (counts, wrong)
}

#[test]
fn a_keep_plays_what_was_heard() {
    assert!(jams(SETTLED).1.is_empty());
}

#[test]
fn faults_put_in_are_noticed() {
    let faults = [
        Odd {
            clip_as_it_is_now: true,
            ..SETTLED
        },
        Odd {
            forget_where_in_the_loop: true,
            ..SETTLED
        },
        Odd {
            song_for_running: true,
            ..SETTLED
        },
    ];
    for fault in faults {
        println!("{fault:?}");
        assert!(!jams(fault).1.is_empty());
    }
}

/// If the engine began a note partway when an edit puts it under the playhead.
#[test]
#[ignore = "it shows a question for the core"]
fn if_edits_begin_notes_partway() {
    let odd = Odd {
        partway: true,
        ..SETTLED
    };
    jams(odd);
}

// ---- One small test each ----

struct Small {
    jam: Jam,
    track: Id,
    clip: Id,
    placed: Id,
}

/// One track: a long clip on the timeline with held notes, and a grid clip of two bars.
fn small() -> Small {
    let mut song = Song::new(translator::nodes());
    let (track, mut steps) = song.new_track("Bass", 1, 1.0);
    let [row, clip, placed] = [Kind::Row, Kind::Clip, Kind::Clip].map(|kind| song.new_id(kind));
    let named = [("name", "Row".into()), ("order", 1.0.into())];
    steps.push(Step::make(row, named));
    for (id, place) in [
        (clip, vec![("row", row.into())]),
        (placed, vec![("at", time(0)), ("for", time(3840 * 32))]),
    ] {
        let fields = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("loop", time(7680)),
            ("from", time(0)),
        ];
        steps.push(Step::make(id, fields.into_iter().chain(place)));
        for (at, pitch, len) in [(0, 40, 480), (1920, 43, 3840), (6000, 45, 1680)] {
            let pitch = pitch + if id == placed { 20 } else { 0 };
            steps.push(note(&mut song, id, at, pitch, len));
        }
    }
    song.edit(steps, by("anna")).unwrap();
    let mut jam = Jam::new(song, SETTLED);
    jam.play();
    Small {
        jam,
        track,
        clip,
        placed,
    }
}

fn note(song: &mut Song, clip: Id, at: i64, pitch: i64, len: i64) -> Step {
    let fields = [
        ("in", clip.into()),
        ("at", time(at)),
        ("pitch", pitch.into()),
        ("len", time(len)),
        ("vel", 100i64.into()),
    ];
    Step::make(song.new_id(Kind::Note), fields)
}

impl Small {
    fn launch(&mut self, when: When) {
        let ask = Ask::person(by("anna")).at(when);
        self.jam
            .cue(vec![(self.track, Cue::Launch(self.clip))], ask);
    }

    fn ask(&self, bars: usize, place: Where) -> Result<Answer, No> {
        let moment = self.jam.stage.now().running.0;
        let wish = Wish {
            moment,
            bars,
            place,
        };
        self.jam.work_out(&wish, SETTLED)
    }

    /// Keeps it, and gives what the track then plays there. It has to be what was heard.
    fn keep(&mut self, answer: &Answer) -> Vec<Heard> {
        self.jam.press(answer);
        let song = self.jam.stage.song().records();
        let plays = play_back(song, self.track, (answer.at, answer.until), true);
        let (a, b) = answer.heard;
        let heard = moved(&self.jam.judge.part(self.track, a, b), answer.at - a);
        assert_eq!(plays, heard);
        plays
    }
}

#[test]
fn halfway_through_a_loop() {
    let mut s = small();
    s.launch(When::Now);
    s.jam.go(3840 * 4);
    // The clip is two bars, and this begins on its second, inside a held note.
    let answer = s.ask(3, Where::Heard).unwrap();
    let put = &answer.puts[0];
    assert!(put.goes_round && put.into == 3840 && put.long == 7680 && answer.puts.len() == 1);
    let plays = s.keep(&answer);
    assert_eq!(
        (plays[0].pitch, plays[0].since, plays[0].end),
        (43, 1920, 3840 + 1920)
    );
}

#[test]
fn a_launch_in_the_middle_of_a_bar() {
    let mut s = small();
    s.jam.go(3840 * 2 + 1000);
    s.launch(When::Now);
    s.jam.go(3840 * 2);
    let answer = s.ask(2, Where::Heard).unwrap();
    // Up to there it followed the timeline, which stays.
    assert_eq!(answer.over[&s.track], [(8680, 15360)]);
    assert_eq!(answer.replaces, [s.placed]);
    s.keep(&answer);
    let whole = s.ask(2, Where::At(3840 * 40)).unwrap();
    assert_eq!(whole.puts.len(), 2);
    s.keep(&whole);
}

#[test]
fn a_clip_edited_halfway_and_one_deleted_since() {
    let mut s = small();
    s.launch(When::Now);
    s.jam.go(3840 * 2 + 2400);
    let high = s
        .jam
        .stage
        .make_steps(|song| note(song, s.clip, 4800, 50, 960));
    s.jam.edit(vec![high], Ask::person(by("anna")));
    s.jam.go(3840 * 2);
    s.jam
        .edit(vec![Step::Remove(s.clip)], Ask::person(by("anna")));
    s.jam.go(3840);
    let answer = s.ask(5, Where::Heard).unwrap();
    assert!(answer.puts.iter().all(|p| !p.goes_round));
    s.keep(&answer);
}

#[test]
fn a_jump_needs_a_place() {
    let mut s = small();
    s.launch(When::Now);
    s.jam.go(3840 * 3);
    s.jam.jump(Ticks(3840 * 10));
    s.jam.go(3840 * 2);
    assert_eq!(s.ask(4, Where::Heard), Err(No::NeedsAPlace));
    assert!(s.ask(2, Where::Heard).is_ok());
    // The grid clip never noticed the jump, so it's still one clip that goes round.
    let answer = s.ask(4, Where::At(3840 * 40)).unwrap();
    assert!(answer.puts.len() == 1 && answer.puts[0].goes_round);
    s.keep(&answer);
}

#[test]
fn a_jump_into_a_held_note_cuts_the_kept_clip_in_two() {
    let mut s = small();
    s.jam.go(3840 * 3);
    s.jam.jump(Ticks(3840 * 11)); // the held note began half a bar earlier
    s.jam.go(3840 * 2);
    let answer = s.ask(4, Where::At(3840 * 40)).unwrap();
    assert_eq!(answer.puts.len(), 2);
    s.keep(&answer);
}

#[test]
fn a_jump_in_the_middle_of_a_bar_leaves_only_whole_bars() {
    let mut s = small();
    s.launch(When::Now);
    s.jam.go(3840 * 5 + 1700);
    s.jam.jump(Ticks(3840 * 10 + 960));
    s.jam.go(3840 * 3);
    let answer = s.ask(8, Where::Heard).unwrap();
    assert_eq!((answer.bars, answer.at), (2, 3840 * 11));
    s.keep(&answer);
}

#[test]
fn going_round_half_a_bar_never_plays_a_whole_one() {
    let mut s = small();
    s.launch(When::Now);
    s.jam.go_round(Some((Ticks(0), Ticks(1920))));
    s.jam.go(3840 * 6);
    assert_eq!(s.ask(4, Where::At(0)), Err(No::NothingYet));
}

#[test]
fn nothing_new_and_nothing_yet() {
    let mut s = small();
    s.jam.go(3000);
    assert_eq!(s.ask(8, Where::Heard), Err(No::NothingYet));
    s.jam.go(3840 * 2);
    assert_eq!(s.ask(8, Where::Heard), Err(No::NothingNew));
    // Someone edits the timeline while it plays. Keeping mustn't bring the old notes back.
    let high = s
        .jam
        .stage
        .make_steps(|song| note(song, s.placed, 4800, 70, 960));
    s.jam.edit(vec![high], Ask::person(by("anna")));
    s.jam.go(3840);
    assert_eq!(s.ask(8, Where::Heard), Err(No::NothingNew));
}

#[test]
fn a_pause_with_edits_in_it() {
    let mut s = small();
    s.launch(When::Now);
    s.jam.go(3000);
    s.jam.pause();
    let high = s
        .jam
        .stage
        .make_steps(|song| note(song, s.clip, 2400, 50, 2400));
    s.jam.edit(vec![high], Ask::agent(by("moss")));
    s.jam.play();
    s.jam.go(3840 * 3);
    let answer = s.ask(3, Where::Heard).unwrap();
    s.keep(&answer);
}

#[test]
fn at_a_place_with_another_signature() {
    let mut s = small();
    let g = s.jam.stage.make_steps(|song| song.new_id(Kind::Signature));
    let at = 3840 * 40;
    let fields = [
        ("at", time(at)),
        ("top", 3i64.into()),
        ("bottom", 4i64.into()),
    ];
    s.jam
        .edit(vec![Step::make(g, fields)], Ask::person(by("anna")));
    s.launch(When::Now);
    s.jam.go(3840 * 4 + 10);
    let answer = s.ask(4, Where::At(at)).unwrap();
    assert!(answer.ends_mid_bar);
    s.keep(&answer);
}

/// The clip under the playhead is cut behind it, while a held note of the timeline sounds. Whichever part keeps the id,
/// the note goes on.
#[test]
fn pressing_it_never_cuts_a_held_note() {
    let mut all = vec![];
    for keeps in [
        None,
        Some(Keeps::First),
        Some(Keeps::Playing(3840 * 3 + 1000)),
    ] {
        let mut s = small();
        s.jam.go(3840);
        s.launch(When::Now);
        s.jam.go(3840 * 2 - 100);
        let back = Ask::person(by("anna")).at(When::Now);
        s.jam.cue(vec![(s.track, Cue::Back)], back);
        s.jam.go(100 + 1000); // the timeline's note has been held since half a bar before the bar line
        let answer = s.ask(2, Where::Heard).unwrap();
        if let Some(keeps) = keeps {
            s.jam.press_so(&answer, keeps);
        }
        let pressed = s.jam.stage.now().running.0;
        s.jam.go(3840);
        let after = s.jam.judge.part(s.track, pressed - 10, pressed + 3840);
        assert!(after[0].start < pressed && after[0].end > pressed + 100);
        all.push(after);
    }
    assert_eq!(all[0], all[1]);
    assert_eq!(all[0], all[2]);
}

/// The clip under the playhead has a player and is cut behind it, in the middle of a loop and on a loop's edge. The
/// player goes on in the part that's playing, and after undo in the whole clip.
#[test]
fn pressing_it_never_stops_a_player() {
    #[derive(PartialEq)]
    enum Do {
        Nothing,
        /// The player stays with the first part.
        Press,
        PressAndGoAlong,
        AndUndo,
    }
    for bars in [3, 4] {
        let sounds = |what: Do| {
            let mut s = small();
            s.jam.players.insert(s.track);
            s.jam.go(3840 * bars + 1000);
            let pressed = s.jam.stage.now().running.0;
            if what != Do::Nothing {
                let answer = s.ask(2, Where::Heard).unwrap();
                assert_eq!(answer.until, 3840 * bars);
                let number = s.jam.press(&answer);
                if what != Do::Press {
                    s.jam.players_go_along();
                }
                if what == Do::AndUndo {
                    s.jam.go(700);
                    s.jam.undo(number, Ask::person(by("anna")));
                    assert!(s.jam.stage.sound().get(s.placed).is_some());
                    s.jam.players_go_along();
                }
            }
            s.jam.go(pressed + 3840 * 3 - s.jam.stage.now().running.0);
            s.jam.judge.part(s.track, pressed - 10, pressed + 3840 * 3)
        };
        let without = sounds(Do::Nothing);
        assert!(!without.is_empty());
        assert_eq!(without, sounds(Do::PressAndGoAlong));
        assert_eq!(without, sounds(Do::AndUndo));
        // If the player stays with the first part, the press is heard.
        assert_ne!(without, sounds(Do::Press));
    }
}

/// A clip is cut in two ahead of the playhead, in the middle of a note that's already sounding.
#[test]
fn a_cut_ahead_of_the_playhead() {
    let sounds = |cut: bool, carry: bool| {
        let mut s = small();
        s.jam.judge.carry = carry;
        s.jam.go(2400); // the note goes from 1920 to 5760, and the cut is at 3840
        if cut {
            let (track, placed) = (s.track, s.placed);
            let steps = s.jam.stage.make_steps(|song| {
                let id = song.new_id(Kind::Clip);
                let fields = [
                    ("in", track.into()),
                    ("name", "Second".into()),
                    ("loop", time(7680)),
                    ("from", time(3840)),
                    ("at", time(3840)),
                    ("for", time(3840 * 31)),
                ];
                let mut steps = vec![Step::set(placed, "for", time(3840)), Step::make(id, fields)];
                for (at, pitch, len) in [(0, 60, 480), (1920, 63, 3840), (6000, 65, 1680)] {
                    steps.push(note(song, id, at, pitch, len));
                }
                steps
            });
            s.jam.edit(steps, Ask::person(by("anna")));
        }
        s.jam.go(3840 * 3);
        s.jam.judge.part(s.track, 0, 3840 * 3)
    };
    assert_eq!(sounds(true, true), sounds(false, true));
    // If notes always end with their clip, the cut is heard.
    assert_ne!(sounds(true, false), sounds(false, false));
}

/// Where in the song a note began isn't enough for a clip of the grid, which goes on while the song jumps or goes round.
#[test]
fn a_launched_note_goes_by_the_running_clock() {
    let sounds = |by_song_place: bool, round: bool| {
        let mut s = small();
        s.jam.judge.by_song_place = by_song_place;
        // One note, as long as its loop of one bar.
        let notes: Vec<Id> = {
            let records = s.jam.stage.song().records();
            records.naming_of(s.clip, Kind::Note).collect()
        };
        let mut steps: Vec<Step> = notes.into_iter().map(Step::Remove).collect();
        steps.push(Step::set(s.clip, "loop", time(3840)));
        let clip = s.clip;
        steps.push(s.jam.stage.make_steps(|song| note(song, clip, 0, 50, 3840)));
        s.jam.edit(steps, Ask::person(by("anna")));
        if round {
            s.jam.go_round(Some((Ticks(0), Ticks(3840))));
        }
        s.launch(When::Now);
        s.jam.go(3840 * 2 + 1000);
        if !round {
            s.jam.jump(Ticks(3840 * 20 + 77));
        }
        s.jam.go(3840);
        s.jam.judge.part(s.track, 0, 3840 * 3 + 1000).len()
    };
    // Four notes, however the song goes.
    assert_eq!((sounds(false, true), sounds(false, false)), (4, 4));
    // The song goes round a bar: each new note counts as the last one, still held. And a jump cuts the held one.
    assert_eq!((sounds(true, true), sounds(true, false)), (1, 3));
}

#[test]
fn a_keep_can_be_changed_while_someone_else_works() {
    let mut s = small();
    s.launch(When::Now);
    s.jam.go(3840 * 4);
    let before = s.jam.stage.song().records().clone();
    let answer = s.ask(4, Where::Heard).unwrap();
    let first = s.jam.press(&answer);
    s.jam.go(3840 * 3);
    // Asked on the song with the first one taken back, for the bars before the first press.
    let without = s.jam.stage.song().taken_back(first).unwrap();
    assert!(without == before);
    let wish = Wish {
        moment: answer.heard.1,
        bars: 2,
        place: Where::Heard,
    };
    let second = s.jam.work_out_on(&without, &wish, SETTLED).unwrap();
    assert_eq!((second.heard, second.at), ((3840 * 2, 3840 * 4), 3840 * 2));
    s.jam.undo(first, Ask::person(by("anna")));
    let made = s.jam.press(&second);
    s.jam.undo(made, Ask::person(by("anna")));
    assert!(*s.jam.stage.song().records() == before);
}

#[test]
fn ten_minutes_back_and_no_further() {
    let mut s = small();
    s.launch(When::Now);
    // 120 beats a minute, so a bar is two seconds, and ten minutes are 300 bars.
    s.jam.far(3840 * 305);
    assert!(s.ask(300, Where::At(0)).is_ok());
    assert_eq!(s.ask(301, Where::At(0)), Err(No::TooFarBack(300)));
    s.jam.far(1);
    assert_eq!(s.ask(300, Where::At(0)), Err(No::TooFarBack(299)));
}

// ---- How long the longest takes ----

/// 30 tracks for ten minutes. `busy`: a player gives new notes for every loop. Otherwise launched clips just go round.
#[test]
#[ignore = "it needs a calm Mac"]
fn how_long_the_longest_takes() {
    use std::time::Instant;
    for busy in [false, true] {
        for edits in [0, 2_000] {
            let mut song = Song::new(translator::nodes());
            let row = song.new_id(Kind::Row);
            let named = [("name", "Row".into()), ("order", 1.0.into())];
            let mut steps = vec![Step::make(row, named)];
            let mut clips = vec![];
            for t in 0..30 {
                let (track, new) = song.new_track("Track", 1, f64::from(t));
                steps.extend(new);
                for place in [
                    vec![("row", Value::Id(row))],
                    vec![("at", time(0)), ("for", time(3840 * 320))],
                ] {
                    let clip = song.new_id(Kind::Clip);
                    let fields = [
                        ("in", track.into()),
                        ("name", "Clip".into()),
                        ("loop", time(3840 * 4)),
                        ("from", time(0)),
                    ];
                    if place[0].0 == "row" {
                        clips.push((track, clip));
                    }
                    steps.push(Step::make(clip, fields.into_iter().chain(place)));
                    for n in 0..64 {
                        steps.push(note(&mut song, clip, n * 240, 40 + n % 20, 200));
                    }
                }
            }
            song.edit(steps, by("anna")).unwrap();
            let mut jam = Jam::new(song, SETTLED);
            jam.play();
            for (track, clip) in &clips {
                let now = Ask::person(by("anna")).at(When::Now);
                jam.cue(vec![(*track, Cue::Launch(*clip))], now);
                if busy {
                    jam.players.insert(*track);
                }
            }
            let bars = 299;
            for bar in 0..bars + 1 {
                for n in 0..edits / 300 {
                    let (_, clip) = clips[((bar * 7 + n) % 30) as usize];
                    let mut notes = jam.stage.song().records().naming_of(clip, Kind::Note);
                    let id = notes.nth((bar % 64) as usize).unwrap();
                    drop(notes);
                    let step = Step::set(id, "vel", 1 + (bar * 3 + n) % 127);
                    jam.edit(vec![step], Ask::person(by("anna")));
                }
                jam.far(3840);
            }
            let wish = Wish {
                moment: jam.stage.now().running.0,
                bars: bars as usize,
                place: Where::At(3840 * 400),
            };
            let mut times = vec![];
            for _ in 0..5 {
                let start = Instant::now();
                let state = jam.state();
                let copied = start.elapsed();
                drop(state);
                let start = Instant::now();
                let answer = jam.work_out(&wish, SETTLED).unwrap();
                times.push((start.elapsed(), copied, answer.puts.len()));
            }
            times.sort();
            let answer = jam.work_out(&wish, SETTLED).unwrap();
            let notes: usize = answer.puts.iter().map(|p| p.notes.len()).sum();
            let start = Instant::now();
            let number = jam.press(&answer);
            let pressed = start.elapsed();
            let start = Instant::now();
            jam.undo(number, Ask::person(by("anna")));
            println!(
                "players {busy}, {edits} edits, {} log entries: asking {:?} at best, {:?} at worst, of which copying the song {:?}. {} clips and {notes} notes. Pressing {pressed:?}, undo {:?}",
                jam.log.len(),
                times[0].0,
                times[4].0,
                times[0].1,
                times[0].2,
                start.elapsed(),
            );
        }
    }
}

#[test]
fn the_judge_agrees_with_itself_on_a_plain_song() {
    let mut dice = Dice::new(5);
    let song = random_song(&mut dice);
    let records = song.records().clone();
    let mut jam = Jam::new(song, SETTLED);
    jam.play();
    jam.go(30_000);
    for (track, _) in records.of(Kind::Track) {
        let plain = play_back(&records, track, (0, 30_000), true);
        assert_eq!(jam.judge.part(track, 0, 30_000), plain);
        assert_eq!(written(&records, track, (0, 30_000), true), plain);
        assert!(track == Id::MAIN || !timeline(&records, track).is_empty());
    }
}
