//! What sounds after a start partway, a jump and a loop's return is what would sound had the song played up to there. So a note
//! that another had cut off by then stays silent. At 120 beats a minute a tick is 25 samples.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const POLY: f32 = 0.0;
const MONO: f32 = 1.0;
const LEGATO: f32 = 2.0;

/// The lowest and highest key of a box, how it plays, and the choke group of each key that has one.
type Holds<'a> = (f32, f32, f32, &'a [(f32, f32)]);

/// These boxes on one track. What's heard is the pitch of all that sounds, added up.
fn plan(boxes: &[Holds], patterns: &[Pattern]) -> Plan {
    let mut w = Write::default();
    let mix = w.node("in", &[]);
    for (lowest, highest, play, rows) in boxes {
        let set = [
            ("lowest", *lowest),
            ("highest", *highest),
            ("play", *play),
            ("release", 1.0),
            ("voices", 56.0),
        ];
        let holds = w.notes_box(&set.map(|(id, x)| (id, Set::Still(x))));
        let key = w.inside(holds, "test_key", &[]);
        w.chain(&[key, holds, mix]);
        for (id, (key, group)) in (1..).zip(*rows) {
            let values = vec![
                EntryValue::Text("A drum".into()),
                EntryValue::Number(*key),
                EntryValue::Number(*group),
            ];
            w.find(holds).list.push(Entry { id, values });
        }
    }
    w.plays(patterns.to_vec());
    w.plan(tempo(120.0), mix)
}

fn clip(from: i64, to: i64, into: i64, notes: &[Note]) -> Pattern {
    Pattern {
        counts: Clock::Song,
        from: Ticks(from),
        to: Some(Ticks(to)),
        round: Ticks(1 << 40),
        into: Ticks(into),
        notes: notes.to_vec().into(),
    }
}

/// `heard` begins on this tick, and from just after 1,000 to 1,600 only this pitch sounds.
fn sounds(heard: &[[f32; 2]], begins: i64, pitch: f32, what: &str) {
    for tick in [1_015, 1_200, 1_580] {
        let x = heard[(tick - begins) as usize * 25][0];
        assert!((x - pitch).abs() < 1e-3, "{what}: {x} at {tick}");
    }
}

/// Played from its beginning, started at 1,000, jumped to there, and going round from there to 2,000.
fn compares(what: &str, boxes: &[Holds], patterns: &[Pattern], pitch: f32) {
    let plan = || plan(boxes, patterns);
    let whole = hear(plan(), Start::at(Ticks(0)), 40_000);
    sounds(&whole, 0, pitch, &format!("{what}, played"));
    let partway = hear(plan(), Start::at(Ticks(1_000)), 15_000);
    sounds(&partway, 1_000, pitch, &format!("{what}, started"));

    let map = tempo(120.0);
    let start = Course::begin(Ticks(0), None, (0, Ticks(0)), &map, RATE as f64);
    let running = start.running_tick(5_000, &map);
    let course = Course::begin(Ticks(1_000), None, (5_000, running), &map, RATE as f64);
    let jump: Ask = (
        3_500,
        Box::new(|remote: &mut Remote| {
            let asked = remote.change_course(plan(), running, &[], course);
            asked.unwrap();
        }),
    );
    let jumped = play_on(plan(), Start::at(Ticks(0)), &[jump], 20_000);
    sounds(
        &jumped[5_000..],
        1_000,
        pitch,
        &format!("{what}, jumped to"),
    );

    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(1_000), Ticks(2_000))),
    };
    let heard = hear(plan(), round, 90_000);
    for back in [2_000, 3_000] {
        let heard = &heard[back * 25..];
        sounds(heard, 1_000, pitch, &format!("{what}, going round"));
    }
}

const HATS: &[(f32, f32)] = &[(42.0, 1.0), (46.0, 1.0)];

#[test]
fn a_note_that_was_cut_off_stays_silent() {
    // The second is long over by 1,000, and the first was written to go on.
    let two = |a: u8, b: u8| [note(700, 1_000, a, 127), note(800, 50, b, 127)];
    let hats = two(46, 42);
    let one_box = |play| [(0.0, 127.0, play, HATS)];
    let two_boxes = |lowest| [(lowest, 42.0, POLY, HATS), (43.0, 127.0, POLY, HATS)];
    let once = |notes: &[Note]| once(notes.iter().copied());
    compares("in one box", &one_box(POLY), &once(&hats), 0.0);
    compares("in two boxes", &two_boxes(0.0), &once(&hats), 0.0);
    compares("Legato, choked", &one_box(LEGATO), &once(&hats), 0.0);
    let cut_at = |at| [clip(0, at, 0, &hats), clip(at, 9_000, at, &hats)];
    for at in [750, 900, 1_000] {
        let what = format!("a clip cut at {at}");
        compares(&what, &two_boxes(0.0), &cut_at(at), 0.0);
    }

    let keys = |play| [(0.0, 127.0, play, &[][..])];
    compares("Mono", &keys(MONO), &once(&two(60, 67)), 0.0);
    // Of two on one tick, the last one plays.
    let chord = [note(700, 1_000, 60, 127), note(700, 50, 67, 127)];
    compares("a chord in Mono", &keys(MONO), &once(&chord), 0.0);

    // And these were never cut off.
    let legato = once(&two(60, 67));
    compares("Legato goes back", &keys(LEGATO), &legato, 60.0);
    compares("Poly", &keys(POLY), &once(&two(60, 67)), 60.0);
    let chord = [note(700, 1_000, 46, 127), note(700, 50, 42, 127)];
    compares("on one tick", &two_boxes(0.0), &once(&chord), 46.0);
    // No box plays 42.
    let nobody = [(43.0, 127.0, POLY, HATS)];
    compares("not played", &nobody, &once(&hats), 46.0);
    // The clip begins after the closed one, so it was never heard.
    let trimmed = [clip(900, 9_000, 900, &hats)];
    compares("trimmed", &two_boxes(0.0), &trimmed, 46.0);
    // The same after a clip that did play the closed one. A note in another group goes on from there, so that clip is looked at too.
    let low = note(600, 1_100, 45, 127);
    let trimmed = [
        clip(0, 900, 0, &[low, hats[1]]),
        clip(900, 9_000, 900, &[low, hats[0]]),
    ];
    let rows = &[(42.0, 1.0), (45.0, 2.0), (46.0, 1.0)];
    let one = [(0.0, 127.0, POLY, &rows[..])];
    compares("trimmed after another", &one, &trimmed, 91.0);
}

#[test]
fn only_what_a_launched_clip_has_played_cuts_others_off() {
    let hats = [note(700, 1_000, 46, 127), note(800, 50, 42, 127)];
    let boxes = [(0.0, 127.0, POLY, HATS)];
    // Started partway through it, it has played the closed one.
    let clips = launched(vec![clip(0, 9_000, 0, &hats)]);
    let heard = hear(plan(&boxes, &clips), Start::at(Ticks(1_000)), 15_000);
    sounds(&heard, 1_000, 0.0, "started");
    // Launched at tick 400 from its middle on, it hasn't. Nor does it matter what the track played before.
    let clips = launched(vec![clip(400, 9_000, 1_000, &hats)]);
    let before = plan(&boxes, &once([note(100, 9_000, 42, 127)]));
    let launch: Ask = (
        8_000,
        Box::new(|remote: &mut Remote| {
            let asked = remote.change(plan(&boxes, &clips), When::At(10_000), &[0]);
            asked.unwrap();
        }),
    );
    let heard = play_on(before, Start::at(Ticks(0)), &[launch], 25_000);
    sounds(&heard[10_000..], 1_000, 46.0, "launched");
}

#[test]
fn past_the_most_that_is_looked_at_a_held_note_sounds() {
    // After the closed one come many that choke nothing.
    for (many, pitch) in [(511, 0.0), (512, 46.0)] {
        let hats = [note(0, 9_000, 46, 127), note(1, 1, 42, 127)];
        let more = (0..many).map(|i| note(2 + i, 1, 90, 127));
        let notes = once(hats.into_iter().chain(more));
        let boxes = [(0.0, 50.0, POLY, HATS)];
        let heard = hear(plan(&boxes, &notes), Start::at(Ticks(600)), 5_000);
        assert!((heard[4_000][0] - pitch).abs() < 1e-3, "{many} more");
    }
}

#[test]
fn a_random_song_from_partway_sounds_as_it_does_from_its_beginning() {
    let across: &[(f32, f32)] = &[(40.0, 1.0), (43.0, 1.0), (41.0, 2.0), (42.0, 2.0)];
    let mut silent = 0;
    for seed in 0..36 {
        let mut luck = Luck::of(seed + 1);
        let play = [POLY, MONO, LEGATO][seed as usize % 3];
        // What's in two groups at once in Legato isn't told apart.
        let rows = if play == LEGATO { &[][..] } else { across };
        let mut some = || {
            let mut notes: Vec<_> = (0..14)
                .map(|_| {
                    let long = [40, 600][luck.below(2) as usize];
                    let key = 40 + luck.below(6) as u8;
                    note(luck.below(1_000), 1 + luck.below(long), key, 127)
                })
                .collect();
            notes.sort_by_key(|n| (n.at, n.key));
            notes.dedup_by_key(|n| (n.at, n.key));
            notes
        };
        let kinds = [some(), some()];
        // Clips that go round every 1,000 ticks, cut in pieces. Now and then one has other notes.
        let (mut patterns, mut from) = (vec![], 0);
        while from < 2_000 {
            let to = (from + 1 + luck.below(700)).min(2_000);
            let notes = &kinds[usize::from(luck.below(4) == 0)];
            let round = Ticks(1_000);
            patterns.push(Pattern {
                round,
                ..clip(from, to, from % 1_000, notes)
            });
            from = to;
        }
        let boxes = [(40.0, 42.0, play, rows), (43.0, 45.0, play, rows)];
        let whole = hear(plan(&boxes, &patterns), Start::at(Ticks(0)), 50_000);
        for _ in 0..4 {
            let at = 1 + luck.below(1_900);
            if patterns.iter().any(|p| p.from == Ticks(at)) {
                continue;
            }
            let first = at as usize * 25;
            let heard = hear(
                plan(&boxes, &patterns),
                Start::at(Ticks(at)),
                50_000 - first,
            );
            // Once it has come in, and what was cut off just before has faded. A voice lets go, slides and fades from its
            // own block's edge, up to 31 samples late, so only where nothing begins, ends or fades.
            let calm = |i: &usize| {
                let mut near = whole[first + i - 300..].iter().take(361).step_by(20);
                near.all(|x| x[0] == whole[first + i][0])
            };
            for i in (300..heard.len()).step_by(25).filter(calm) {
                let (x, wants) = (heard[i][0], whole[first + i][0]);
                assert!(
                    (x - wants).abs() < 0.01,
                    "seed {seed} from {at}: {x} for {wants}, {i} samples in; {patterns:?}"
                );
            }
            silent += usize::from(heard[300][0] == 0.0);
        }
    }
    assert!(silent > 0, "nothing was cut off");
}
