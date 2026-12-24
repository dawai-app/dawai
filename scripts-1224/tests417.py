def sub(p,*ab):
    s=open(p).read()
    for a,b in ab:
        assert s.count(a)==1,(p,a,s.count(a)); s=s.replace(a,b)
    open(p,'w').write(s)
C='crates/mac/src/callback.rs'
sub(C,("""        match self.eases {
            Duration::ZERO => 1.0,
            eases => 1.0 / (eases.as_secs_f64() * rate as f64),
        }""","""        if self.eases.is_zero() {
            return 1.0;
        }
        1.0 / (self.eases.as_secs_f64() * rate as f64)"""),
("    use super::held;\n","    use super::{Ease, held};\n"))
s=open(C).read().rstrip()
assert s.endswith("}")
s=s[:-1]+'''
    const HALF: f64 = 0.5;
    const QUIET: [f32; 2] = [0.0, 0.000_005];
    const SOUND: [f32; 2] = [0.0, -0.1];

    #[track_caller]
    fn near(x: f32, wanted: f32) {
        assert!((x - wanted).abs() < 0.000_1, "{x}, not {wanted}");
    }

    #[test]
    fn it_rises_evenly_from_20_db_below_once_somebody_hears_something() {
        let mut ease = Ease::default();
        for _ in 0..10 {
            ease.next(1, HALF, QUIET);
        }
        near(ease.next(1, HALF, SOUND), 0.1);
        for _ in 0..10 {
            ease.next(1, HALF, QUIET);
        }
        near(ease.next(1, HALF, SOUND), 0.316_23);
        for _ in 0..3 {
            assert_eq!(ease.next(1, HALF, SOUND), 1.0);
        }
    }

    #[test]
    fn only_a_device_that_was_heard_last_is_known() {
        let mut ease = Ease::default();
        (0..3).for_each(|_| drop(ease.next(1, HALF, SOUND)));
        // Nothing was heard on the second one, so the first is still known.
        ease.next(2, HALF, QUIET);
        assert_eq!(ease.next(1, HALF, SOUND), 1.0);
        near(ease.next(2, HALF, SOUND), 0.1);
        near(ease.next(1, HALF, SOUND), 0.1);
    }

    #[test]
    fn without_any_time_it_never_rises() {
        assert_eq!(Ease::default().next(1, 1.0, SOUND), 1.0);
    }
}
'''
open(C,'w').write(s)
open('crates/mac/tests/instant.rs','a').write('''
/// As dawai starts, but at the song's own level.
const EASES: Out = Out {
    eases: std::time::Duration::from_secs(1),
    ..LOUD
};

/// The right side of the song is steady, so it shows the level alone.
#[track_caller]
fn level_is(sound: [f32; 2], part: f64) {
    let (level, wanted) = (sound[1] / RIGHT, 10_f64.powf(part - 1.0) as f32);
    assert!((level - wanted).abs() < 0.001, "{level}, not {wanted}");
}

#[test]
fn the_first_play_begins_20_db_lower_and_is_at_its_level_after_a_second() {
    let mut it = open(EASES);
    it.play(3, true);
    let heard = it.ask(60_000);
    for i in [0, 12_000, 24_000, 36_000, 47_000] {
        level_is(heard[i], i as f64 / 48_000.0);
    }
    let steps = heard[..48_000].windows(2).map(|x| x[1][1] / x[0][1]);
    assert!(steps.fold(0.0, f32::max) < 1.000_1, "it's even");
    let song = rendered(3, 60_000);
    assert!(heard[48_002..] == song[48_002..]);
    // The next one is whole.
    it.play(5, true);
    it.ask(300);
    let song = rendered(5, 3_000);
    assert!(it.ask(1_000) == song[300..1_300]);
    // And the first on the same device once that was closed.
    it.hands_rest();
    it.play(6, true);
    it.ask(12_000);
    let song = rendered(6, 1_000);
    assert!(it.ask(1_000) == song[..]);
}

#[test]
fn a_jump_in_the_middle_of_that_second_goes_on_from_there() {
    let mut it = open(EASES);
    it.play(0, true);
    it.ask(24_000);
    it.play(3, true);
    level_is(it.ask(300)[299], 24_299.0 / 48_000.0);
    it.ask(23_800);
    assert!(it.ask(100).iter().all(|x| x[1] == RIGHT));
}

#[test]
fn what_nobody_hears_uses_nothing_of_that_second_up() {
    let mut it = open(EASES);
    it.play(0, false);
    assert!(it.ask(96_000).iter().all(|x| *x == [0.0; 2]));
    it.song.now.as_ref().unwrap().heard.let_it_be_heard();
    let heard = it.ask(48_500);
    level_is(heard[300], 300.0 / 48_000.0);
    assert!(heard[48_300..].iter().all(|x| x[1] == RIGHT));
}

#[test]
fn another_device_rises_again_and_another_rate_doesnt() {
    let mut it = open(EASES);
    it.play(0, true);
    it.ask(50_000);
    for (id, rate, part) in [(1, 44_100, 1.0), (2, 44_100, 0.0), (2, 48_000, 1.0)] {
        it.device.switch(id, rate);
        it.song.look();
        assert!(it.ask(rate as usize / 4).iter().all(|x| *x == [0.0; 2]));
        let heard = it.ask(300);
        // It fades in for 5 ms if it goes on.
        level_is(heard[299], if part == 1.0 { 1.0 } else { 299.0 / 44_100.0 });
        it.ask(50_000);
    }
}

#[test]
fn muted_is_the_very_last_step_so_what_would_be_heard_is_measured() {
    let level = 0.063_096 * 0.25;
    for aloud in [true, false] {
        let mut it = open(Out {
            db: -24.0,
            muted: true,
            ..EASES
        });
        for first in [true, false] {
            it.play(0, aloud);
            assert!(it.ask(100_000).iter().all(|x| *x == [0.0; 2]));
            let n = it.counts.numbers();
            assert_eq!(n.out, 0.0);
            for (i, tenth) in n.after_play.into_iter().enumerate() {
                let part = if first { (i as f32 + 1.0) / 10.0 } else { 1.0 };
                let wanted = 10_f32.powf(part.min(1.0) - 1.0) * level;
                let wanted = if aloud { wanted } else { 0.0 };
                assert!((tenth - wanted).abs() < 0.02 * level, "{tenth} in {i}");
            }
            assert!((n.would - if aloud { level } else { 0.0 }).abs() < 0.000_1);
        }
    }
}
''')
s=open('crates/mac/tests/instant.rs').read()
import re
i=s.index("fn the_device_is_closed_a_minute_after"); print(s[i:i+1500])
p='crates/dawai/tests/speakers.rs'
sub(p,("""    assert_eq!(health.level, Some(Some(0.0)));
    let loudest = health.loudest.unwrap();
    assert!(loudest.is_finite() && loudest < 0.0, "{loudest} dB");""","""    let sound = health.sound.unwrap();
    assert_eq!((sound.level, sound.is_muted), (0.0, false));
    assert!(sound.song.is_some_and(|db| db < 0.0));
    // An agent played it.
    assert_eq!((sound.would_be, sound.given), (None, None));
    assert_eq!(sound.after_play, [None; 20]);"""),
("    assert_eq!(open.how_are_you().level, Some(Some(-24.0)));\n","    assert_eq!(open.how_are_you().sound.unwrap().level, -24.0);\n"),
("""    let heard = ask(&device, 60_000);
    assert!(!silent(&heard));
    for (i, (heard, song)) in heard.iter().zip(&song).enumerate() {
        for (heard, song) in heard.iter().zip(song) {
            let off = heard - song * 0.063_096;
            assert!(off.abs() < 0.000_01, "{heard} for {song} at {i}");
        }
    }
""","""    // The first second is quieter still, and a silent moment in it doesn't count.
    let heard = ask(&device, 150_000);
    assert!(!silent(&heard[..5_000]) && !silent(&heard[100_000..]));
    for (i, (heard, song)) in heard.iter().zip(&song).enumerate() {
        for (heard, song) in heard.iter().zip(song) {
            let whole = song * 0.063_096;
            assert!(heard.abs() <= whole.abs() + 0.000_01, "{heard} at {i}");
            assert!(i < 100_000 || (heard - whole).abs() < 0.000_01, "{heard} at {i}");
        }
    }
"""),
("""        let heard = ask(&device, 2_000);
        let loudest = heard""","""        let heard = ask(&device, 50_000);
        let loudest = heard"""))
open(p,'a').write('''
#[test]
fn a_pause_in_the_first_second_goes_on_from_there_and_later_plays_are_whole() {
    let (device, mut open) = open(Out {
        muted: true,
        ..usual()
    });
    // The loudest of the first tenth, which is always the same note.
    let mut plays = |open: &mut OpenSong, samples: usize| {
        open.jump(Ticks(0)).unwrap();
        open.play_aloud().unwrap();
        assert!(silent(&ask(&device, samples)));
        let loudest = open.how_are_you().sound.unwrap().after_play[0].unwrap();
        open.pause().unwrap();
        ask(&device, 10 * RATE as usize); // what still rings
        loudest
    };
    let first = plays(&mut open, 9_600);
    let second = plays(&mut open, 96_000);
    let third = plays(&mut open, 9_600);
    let fourth = plays(&mut open, 9_600);
    assert!(first + 3.0 < second && second < third + 0.01, "{first}, {second}, {third}");
    assert!((third - fourth).abs() < 0.01, "{third}, {fourth}");
}
''')
sub('crates/mac/examples/speakers.rs',("""    println!("speakers: {out:?} for {} s, on {DEVICE}", long.as_secs());""","""    let how = match out.muted {
        true => "Muted".into(),
        false => format!("Aloud at {} dB", out.db),
    };
    println!("speakers: {how} for {} s, on {DEVICE}", long.as_secs());"""))
