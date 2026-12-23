//! Sound cables between tracks are shut and opened while it plays.
mod common;
use common::*;
use engine::*;
use time::*;

const MS: usize = 48;

/// Plays, and shuts or opens a cable once this many samples have been played.
fn play(plan: Plan, asks: &[(usize, CableId, bool)], samples: usize) -> Vec<[f32; 2]> {
    let ready = Ready::new(plan, RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
    let mut sound = vec![[0.0; 2]; samples];
    let mut played = 0;
    for &(at, cable, shut) in asks {
        player.fill(&mut sound[played..at]);
        remote.shut(cable, shut).unwrap();
        played = at;
    }
    player.fill(&mut sound[played..]);
    sound
}

/// A loud low tone on one track, going to the mix on another. The cable between them comes with it.
fn tone_to_mix(late: bool) -> (Plan, CableId) {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[("pitch", Set::Still(50.0))]);
    let out = w.node(if late { "test_later" } else { "out" }, &[]);
    w.chain(&[tone, out]);
    w.track();
    let mix = w.node("in", &[]);
    let cable = w.chain(&[out, mix]);
    (w.plan(tempo(120.0), mix), cable)
}

#[test]
fn a_shut_cable_is_silent_within_5_ms_and_opens_again_without_a_click() {
    for late in [false, true] {
        let hear = |asks: &[(usize, bool)]| {
            let (plan, cable) = tone_to_mix(late);
            let asks: Vec<_> = asks.iter().map(|&(at, shut)| (at, cable, shut)).collect();
            play(plan, &asks, 48_000)
        };
        let whole = hear(&[]);
        let (shut, open) = (10_016, 30_016); // the start of a block
        let heard = hear(&[(shut, true), (open, false)]);
        assert!(heard[..shut] == whole[..shut]);
        assert!(heard[shut + 3 * MS][0] != 0.0); // it fades
        assert!(heard[shut + 5 * MS..open].iter().all(|x| *x == [0.0; 2]));
        assert!(heard[open + 5 * MS..] == whole[open + 5 * MS..]);
        // The tone alone never goes further than 0.0066 in a sample. The fade adds 1/224.
        let jumps = heard.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
        let most = jumps.fold(0.0, f32::max);
        assert!(most < 0.0115, "it jumped by {most}");
    }
}

#[test]
fn shutting_a_loud_low_tone_leaves_no_tick() {
    let mut worst = f64::MIN;
    // At its top, where it crosses 0, and between.
    for at in (24_000..24_960).step_by(96) {
        let (plan, cable) = tone_to_mix(false);
        let heard = play(
            plan,
            &[(at, cable, true), (at + 9_696, cable, false)],
            48_000,
        );
        worst = worst.max(loudest_above_2_khz(RATE, heard.iter().map(|x| x[0])));
    }
    println!("shutting: {worst:.1} dB");
    assert!(worst < -45.0, "it left {worst:.1} dB");
}

#[test]
fn a_fade_goes_on_in_sound_that_waits() {
    // The tone goes straight to the mix, where something else is late. So it waits there, and fades as it's heard.
    let hear = |shut: bool| {
        let mut w = Write::default();
        let tone = w.node("test_tone", &[]);
        w.track();
        let slow = w.node("test_later", &[]);
        w.track();
        let mix = w.node("in", &[]);
        let cable = w.cable(tone, mix, Goes::Sound);
        w.cable(slow, mix, Goes::Sound);
        play(w.plan(tempo(120.0), mix), &[(9_600, cable, shut)], 12_000)
    };
    let (whole, heard) = (hear(false), hear(true));
    for i in 9_600..9_600 + 224 {
        let open = 1.0 - (i - 9_600 + 1) as f32 / 224.0;
        near(heard[i][0], whole[i][0] * open, 1e-5);
    }
}

#[test]
fn a_cable_shut_before_it_plays_is_silent_from_the_first_sample() {
    let (plan, cable) = tone_to_mix(false);
    let heard = play(plan, &[(0, cable, true), (9_600, cable, false)], 20_000);
    assert!(heard[..9_600].iter().all(|x| *x == [0.0; 2]));
    let (plan, _) = tone_to_mix(false);
    assert!(heard[9_600 + 5 * MS..] == play(plan, &[], 20_000)[9_600 + 5 * MS..]);
}

#[test]
fn a_cable_shuts_over_5_ms_at_any_rate() {
    for rate in [44_100, 96_000] {
        let (plan, cable) = tone_to_mix(false);
        let ready = Ready::new(plan, rate).unwrap();
        let (mut player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
        player.fill(&mut [[0.0; 2]; 3_200]);
        remote.shut(cable, true).unwrap();
        let mut sound = [[0.0; 2]; 3_200];
        player.fill(&mut sound);
        // The fade is in whole blocks, and never over 5 ms.
        let ms = clicks(&sound).last().copied().unwrap() as f64 / rate as f64 * 1_000.0;
        assert!((4.2..5.0).contains(&ms), "{rate}: {ms} ms");
    }
}

#[test]
fn each_cable_is_shut_by_its_own_id_whatever_order_they_are_in() {
    let ids = [7, 2, 9, 4].map(CableId);
    for shut in 0..4 {
        let mut w = Write::default();
        let from: Vec<_> = (0..4)
            .map(|i| {
                w.track();
                // 1, 2, 4 and 8, so that every sum of them is different.
                w.node("test_percent", &[("x", Set::Still((1 << i) as f32))])
            })
            .collect();
        w.track();
        let mix = w.node("in", &[]);
        for from in from {
            w.cable(from, mix, Goes::Sound);
        }
        let mut plan = w.plan(tempo(120.0), mix);
        for (cable, id) in plan.cables.iter_mut().zip(ids) {
            cable.id = id;
        }
        let heard = play(plan, &[(960, ids[shut], true)], 2_000);
        assert_eq!(
            (heard[959][0], heard[1_999][0]),
            (15.0, 15.0 - (1 << shut) as f32)
        );
    }
}

#[test]
fn turning_back_halfway_through_a_fade_does_not_click() {
    let (plan, cable) = tone_to_mix(false);
    let asks = [(9_600, cable, true), (9_600 + 128, cable, false)];
    let heard = play(plan, &asks, 20_000);
    let jumps = heard.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
    assert!(jumps.fold(0.0, f32::max) < 0.0115);
}

#[test]
fn shutting_a_kick_leaves_everything_it_does_not_reach_just_as_it_was() {
    let hear = |shut_it: bool| {
        let mut w = Write::default();
        let kick = w.node("test_click", &[("hit", changes((1..20).map(|i| i * 480)))]);
        w.track();
        let bass = w.node("test_tone", &[("pitch", Set::Still(110.0))]);
        let set = [("threshold", -40.0), ("ratio", 20.0), ("attack", 0.1)];
        let duck = w.node("compressor", &set.map(|(id, x)| (id, Set::Still(x))));
        w.chain(&[bass, duck]);
        w.cable(kick, duck, Goes::Trigger);
        w.track();
        let mix = w.node("in", &[]);
        let cable = w.chain(&[kick, mix]);
        let asks = [(1_000, cable, true)];
        // Heard at the bass, then at the mix, where the kick was all there was.
        let heard = if shut_it { &asks[..] } else { &[] };
        let bass_end = w.cable(duck, mix, Goes::Sound);
        let mut all = heard.to_vec();
        all.push((1_001, bass_end, false)); // already open
        play(w.plan(tempo(120.0), mix), &all, 120_000)
    };
    let (both, bass) = (hear(false), hear(true));
    // The kick is a click of 1 on one sample. Take it away, and the ducked bass is what's left, to the sample.
    let mut kicks = 0;
    for (both, bass) in both.iter().zip(&bass) {
        if both != bass {
            near(both[0] - bass[0], 1.0, 1e-6);
            kicks += 1;
        }
    }
    assert_eq!(kicks, 9); // one every quarter of a second in 2.5 s
}

#[test]
fn only_sound_from_one_track_to_another_can_be_shut() {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[]);
    let level = w.node("level", &[]);
    let inside = w.chain(&[tone, level]);
    w.track();
    let duck = w.node("compressor", &[]);
    let across = w.chain(&[level, duck]);
    let trigger = w.cable(tone, duck, Goes::Trigger);
    let ready = Ready::new(w.plan(tempo(120.0), duck), RATE).unwrap();
    let (_player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
    assert!(remote.shut(across, true).is_ok());
    for cable in [inside, trigger, CableId(99)] {
        let said = remote.shut(cable, true).unwrap_err();
        assert!(said.contains("can't be shut"), "{said}");
    }
}

#[test]
fn asking_too_much_is_refused_and_never_waits() {
    let (plan, cable) = tone_to_mix(false);
    let ready = Ready::new(plan, RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
    let asked = (0..5_000).take_while(|i| remote.shut(cable, i % 2 == 0).is_ok());
    assert_eq!(asked.count(), 1_024);
    player.fill(&mut [[0.0; 2]; 32]);
    assert!(remote.shut(cable, true).is_ok());
}
