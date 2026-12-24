//! Another stretch to go round while the song plays, or none any more. The song stays where it is, and nothing is let go.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

type Round = Option<(Ticks, Ticks)>;

fn round(from: i64, to: i64) -> Round {
    Some((Ticks(from), Ticks(to)))
}

/// Each voice counts up for as long as it rings, and says on the right whether it's held.
fn plan(notes: &[Note], release: f32, late: bool) -> Plan {
    let mut w = Write::default();
    let holds = w.notes_box(&[("release", Set::Still(release))]);
    let count = w.inside(holds, "test_count_up", &[("on", Set::Still(1.0))]);
    let out = w.node(if late { "test_late" } else { "in" }, &[]);
    w.chain(&[count, holds, out]);
    w.plays(once(notes.iter().copied()));
    w.plan(tempo(120.0), out)
}

fn course(round: Round) -> Course {
    Course::begin(Ticks(0), round, (0, Ticks(0)), &tempo(120.0), RATE.into())
}

/// So many samples after the start it goes round this.
fn goes(plan: Plan, course: &mut Course, at: i64, round: Round) -> Ask<'static> {
    *course = course.go_round(round, at, &plan.time);
    let (course, from) = (*course, course.running_tick(at, &plan.time));
    let ask = move |remote: &mut Remote| {
        let asked = remote.change_course(plan.clone(), from, &[], course);
        asked.unwrap();
    };
    (at as usize - 500, Box::new(ask))
}

#[test]
fn however_often_it_changes_the_player_and_the_clock_are_on_the_same_tick() {
    let time = tempo(120.0);
    let mut luck = Luck::of(1);
    for late in [false, true] {
        let plan = || plan(&[note(0, 50, 50, 100), note(960, 300, 60, 100)], 1.0, late);
        let (mut player, mut remote) =
            Player::new(Ready::new(plan(), RATE).unwrap(), START).unwrap();
        let (mut clock, mut played) = (course(None), 0);
        let mut far = 0;
        for i in 0..400 {
            // Around where the song is, so that it does go round. Every third time it's off.
            let at = played + 500;
            let here = clock.next(at, &time).tick.0;
            let from = (here - luck.below(400)).max(0);
            let round = round(from, here + 1 + luck.below(300)).filter(|_| i % 3 > 0);
            clock = clock.go_round(round, at, &time);
            let from = clock.running_tick(at, &time);
            remote.change_course(plan(), from, &[], clock).unwrap();
            let long = 1_500 + luck.below(12_000);
            player.fill(&mut vec![[0.0; 2]; long as usize]);
            played += long;
            let heard = played - player.late() as i64;
            let next = remote.next();
            // Right where it goes back, both say where it goes to.
            let running = clock.running_tick(heard, &time);
            let should = (clock.place_of(running, &time).1, running);
            assert_eq!(
                (next.tick, next.running),
                should,
                "change {i}, late: {late}"
            );
            far = far.max(next.running.0 - next.tick.0);
            while remote.landed().is_some() {}
        }
        assert!(far > 5_000, "it hardly ever went round");
        assert_eq!(remote.failed(), None);
        // At 25 samples a tick nothing was left out or played twice.
        let running = remote.next().running.0;
        let whole = (played - player.late() as i64 + 24) / 25;
        assert!((running - whole).abs() <= 1, "{running} {whole}");
    }
}

#[test]
fn a_note_ends_where_the_stretch_ends_only_while_the_song_goes_round_it() {
    // 100 ticks before the end it begins, and it's written to go on for 300 after it.
    let notes = [note(300, 400, 50, 100)];
    let is_held = |first: Round, then: Round, ticks: &[i64]| -> Vec<bool> {
        let mut clock = course(first);
        let start = Start {
            at: Ticks(0),
            round: first,
        };
        // It's held already.
        let asks = [goes(plan(&notes, 1.0, false), &mut clock, 8_750, then)];
        let heard = play_on(plan(&notes, 1.0, false), start, &asks, 24_000);
        let at = |tick: &i64| heard[*tick as usize * 25 + 40][1] == 1.0;
        ticks.iter().map(at).collect()
    };
    let stretch = round(0, 400);
    let ticks = [340, 360, 410, 690, 720];
    // It was to be let go at 400, and isn't.
    assert_eq!(
        is_held(stretch, None, &ticks),
        [true, true, true, true, false]
    );
    // The other way round it is.
    assert_eq!(
        is_held(None, stretch, &ticks),
        [true, true, false, false, true]
    );
    // The end moves, and then it's there that it's let go.
    let later = is_held(stretch, round(0, 500), &[390, 410, 490, 510]);
    assert_eq!(later, [true, true, true, false]);
}

/// Its note was let go as the song went back, and rings on. By then nothing goes round any more, and an edit comes.
#[test]
fn what_rings_from_before_the_song_went_back_is_not_cut_when_the_loop_is_turned_off() {
    let notes = [note(300, 100, 50, 100)];
    let stretch = round(0, 400);
    let start = Start {
        at: Ticks(0),
        round: stretch,
    };
    let play = |off: Option<Round>, edit: bool| {
        let mut clock = course(stretch);
        let mut asks = vec![];
        if let Some(round) = off {
            asks.push(goes(
                plan(&notes, 2_000.0, false),
                &mut clock,
                12_000,
                round,
            ));
        }
        if edit {
            // Something that nobody hears by the end.
            let more = [&notes[..], &[note(3_000, 10, 90, 100)]].concat();
            asks.push(change(14_000, plan(&more, 2_000.0, false), When::Now));
        }
        play_on(plan(&notes, 2_000.0, false), start, &asks, 30_000)
    };
    let left = play(None, false);
    assert!(left[19_000][0] > 0.0, "it rings");
    // Until it would have gone back again, turning it off is nothing that anybody hears.
    for round in [None, round(200, 700)] {
        let off = play(Some(round), false);
        assert!(off[..17_000] == left[..17_000], "{round:?}");
        assert!(off[26_000][0] > 0.0);
        assert!(play(Some(round), true) == off, "the edit cut it, {round:?}");
    }
}

/// By then only the way back is left to play, and that's still the same time round.
#[test]
fn a_new_tempo_in_the_last_tick_before_the_song_goes_back_lets_nothing_go() {
    // It's held right up to the end, which is on sample 10,000.
    let first = || plan(&[note(300, 400, 50, 100)], 1.0, false);
    let start = Start {
        at: Ticks(0),
        round: round(0, 400),
    };
    // Six tenths of a tick are left, and they last 13 samples now.
    let mut next = first();
    next.time = tempo(3_000.0 / 21.0);
    let heard = play_on(
        first(),
        start,
        &[change(9_000, next, When::At(9_985))],
        12_000,
    );
    // The note began on 7,500, and every 32 samples it's asked whether it's held.
    let held = |sample: usize| heard[sample][1] == 1.0;
    assert!(held(9_964) && held(9_996));
    assert!(!held(9_996 + 32));
}
