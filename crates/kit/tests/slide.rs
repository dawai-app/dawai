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
