use kit::*;

choices!(Follows: Velocity, Pitch);

node! {
    id: "touch", name: "Touch",
    about: "Moves something by how each note is played: how hard, or how high.",
    takes: [notes],
    gives: Control,
    settings: {
        follows: Choice(Follows) = Follows::Velocity, "What it follows. Velocity is how hard the note was played, from 0 to 1. Pitch is how high it is: 0 at C4 and 1 five octaves above, so an amount of +60 st follows the keys exactly.";
        depth: Percent(0.0..100.0) = 100.0, "How much of the movement comes through.";
    }
}

pub struct State<const V: usize>;

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let gives = match set.follows.end() {
            Follows::Velocity => io.note.velocity,
            Follows::Pitch => ((io.note.pitch.end() - 60.0) / 60.0).max(-1.0).min(1.0),
        };
        io.control = gives * set.depth.end() / 100.0;
    }
}

#[test]
fn it_gives_how_hard_or_how_high_the_note_is() {
    let touch = Try::node("touch");
    let pitch = touch.set("follows", 1.0);
    for (key, gives) in [(60.0, 0.0), (72.0, 0.2), (36.0, -0.4), (127.0, 1.0)] {
        assert_near(pitch.note(key, 1.0).control_at_beat(0.5), gives);
        assert_near(
            pitch.note(key, 1.0).set("depth", 50.0).control_at_beat(0.5),
            gives / 2.0,
        );
    }
    // 0.8 is how hard `Try` plays its note.
    assert_near(touch.note(60.0, 1.0).control_at_beat(0.5), 0.8);
    assert_near(
        touch
            .note(60.0, 1.0)
            .set("depth", 50.0)
            .control_at_beat(0.5),
        0.4,
    );
}
