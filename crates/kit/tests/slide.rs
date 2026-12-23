//! How a number gets from one value to another when what sets it steps.
use kit::describe::find;
use kit::engine::Slide;
use kit::*;

mod slides {
    use kit::*;
    node! {
        id: "slides", name: "Slides", about: "Has numbers that slide.", takes: [], gives: Sound,
        settings: { x: Semitones(-48.0..48.0) = 0.0, "A number."; many: Count(1.0..16.0) = 1.0, "How many."; loud: Level(-60.0..0.0) = 0.0, "How loud."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
    }
}

fn slide(id: &str, rate: f32) -> Slide<1> {
    let setting = find("slides").unwrap().setting(id).unwrap();
    let mut slide = Slide::new(setting, SampleRate(rate));
    slide.begin(Which::ALL, Wide([1.0]));
    slide
}

/// Where it is at the end of each block, once it steps to somewhere.
fn after(slide: &mut Slide<1>, from: f32, to: f32, blocks: usize) -> Vec<f32> {
    slide.step(0, Wide([from]), Wide([to]));
    let mut next = || {
        slide.next(Wide([to]), Wide::ZERO);
        slide.to().0[0]
    };
    (0..blocks).map(|_| next()).collect()
}

#[track_caller]
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-3, "{a} isn't {b}");
}

#[test]
fn a_step_nobody_saw_coming_begins_when_it_comes_and_takes_5_ms() {
    for (rate, long) in [(48_000.0, 240.0), (96_000.0, 480.0)] {
        for (i, x) in after(&mut slide("x", rate), 1.0, 41.0, 20)
            .iter()
            .enumerate()
        {
            near(*x, 1.0 + 40.0 * ((i + 1) as f32 * 32.0 / long).min(1.0));
        }
    }
}

#[test]
fn a_level_slides_evenly_in_what_it_multiplies_by() {
    let mut slide = slide("loud", 48_000.0);
    slide.begin(Which::ALL, Wide([0.0]));
    for (i, x) in after(&mut slide, 0.0, -60.0, 10).iter().enumerate() {
        near(*x, 1.0 - ((i + 1) as f32 * 32.0 / 240.0).min(1.0));
    }
}

#[test]
fn a_second_step_goes_on_from_where_the_first_had_got_to() {
    let mut slide = slide("x", 48_000.0);
    let up = after(&mut slide, 1.0, 41.0, 3);
    near(up[2], 17.0);
    let down = after(&mut slide, 41.0, 1.0, 8);
    near(down[0], 17.0 - 16.0 * 32.0 / 240.0);
    assert_eq!(down[7], 1.0);
}

#[test]
fn a_new_note_begins_at_its_value_even_during_a_slide() {
    let mut slide = slide("x", 48_000.0);
    after(&mut slide, 1.0, 41.0, 2);
    slide.begin(Which::ALL, Wide([5.0]));
    slide.next(Wide([5.0]), Wide::ZERO);
    assert_eq!((slide.from().0, slide.to().0), ([5.0], [5.0]));
}

#[test]
fn it_stays_in_range_while_what_moves_it_changes() {
    let mut slide = slide("x", 48_000.0);
    // Down from the top, and then a cable brings it up again at once.
    after(&mut slide, 48.0, 0.0, 1);
    slide.next(Wide([40.0]), Wide::ZERO);
    assert_eq!(slide.to().0, [48.0]);
}

#[test]
fn what_is_only_ever_whole_does_not_slide() {
    assert_eq!(after(&mut slide("many", 48_000.0), 1.0, 9.0, 1), [9.0]);
}

mod follows {
    use kit::*;
    node! {
        id: "follows", name: "Follows", about: "Gives its setting as sound.", takes: [], gives: Sound,
        settings: { hz: Hz(20.0..20000.0) fast = 200.0, "What it gives."; }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            io.sound = std::array::from_fn(|i| Stereo::both(set.hz.at(i)));
        }
    }
}

/// In `Try`, as in the engine: what moves a setting also changes how far a step in it is.
#[test]
fn a_step_while_a_sound_moves_the_setting_is_as_smooth_as_the_sound_and_the_slide() {
    let sway = |t: f64| (t * 300.0 * std::f64::consts::TAU).sin() as f32;
    let moved = |hz: f32| Try::node("follows").set("hz", hz).moves("hz", 24.0, sway);
    for (from, to) in [(200.0, 3000.0), (3000.0, 200.0)] {
        let [before, after] = [from, to].map(|hz| moved(hz).play(1.0).sound);
        let fastest = |x: &[f32]| {
            x.windows(2)
                .fold(0f32, |most, w| most.max((w[1] - w[0]).abs()))
        };
        let slide = before
            .iter()
            .zip(&after)
            .fold(0f32, |most, (a, b)| most.max((a - b).abs()))
            / 240.0;
        let most = fastest(&before).max(fastest(&after)) + slide;
        // One that starts right on the step has the new value from its first sample.
        let on = moved(from).then(0.0, "hz", to).play(1.0).sound;
        assert!(
            on == after,
            "it slides from {from} to {to}, though it starts there"
        );
        // Every place in a block, and in the sound that moves it.
        for sample in 12_000..12_160 {
            let heard = moved(from)
                .then(sample as f64 / 24_000.0, "hz", to)
                .play(1.0)
                .sound;
            assert!(
                heard[..sample] == before[..sample],
                "it changes before the step, at sample {sample}"
            );
            assert!(
                heard[sample + 240..] == after[sample + 240..],
                "it isn't there 5 ms after sample {sample}"
            );
            let jumps = fastest(&heard);
            assert!(
                jumps <= most * 1.01,
                "from {from} to {to} at sample {sample} it jumps by {jumps} Hz, and {most} is the most it should"
            );
        }
    }
}
