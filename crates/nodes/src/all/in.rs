use kit::*;

node! {
    id: "in", name: "In",
    about: "Where sound from other tracks arrives.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    settings: {}
}

pub struct State<const V: usize>;

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    /// `io.sound` goes out as it came in.
    fn run(&mut self, _: &Settings<V>, _: &mut Io<V>) {}
}

#[test]
fn lets_everything_through_untouched() {
    let heard = Try::node("in")
        .stereo(|t| [(t * 700.0).sin() as f32, (t * 900.0).cos() as f32])
        .play(1.0);
    for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
        let t = i as f64 / 48_000.0;
        assert_eq!(*left, (t * 700.0).sin() as f32);
        assert_eq!(*right, (t * 900.0).cos() as f32);
    }
}
