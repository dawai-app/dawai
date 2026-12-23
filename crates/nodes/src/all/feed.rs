use kit::*;

node! {
    id: "feed", name: "Feed",
    about: "Sends the sound on to another track.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    only_sends: true,
    settings: {
        level: Level(-60.0..6.0) = 0.0, "How much is sent.";
    }
}

pub struct State<const V: usize>;

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            io.sound[i] = io.sound[i] * set.level.at(i);
        }
    }
}

#[test]
fn sends_as_much_as_its_level_says() {
    let feed = Try::node("feed").stereo(|_| [0.5, -0.25]);
    let [all, half, off] = [0.0, -6.0206, -60.0].map(|level| feed.set("level", level).play(1.0));
    assert!(all.sound.iter().all(|x| *x == 0.5) && all.right.iter().all(|x| *x == -0.25));
    assert_near(half.sound[100], 0.25);
    assert_near(half.right[100], -0.125);
    assert!(off.sound.iter().chain(&off.right).all(|x| *x == 0.0));
}

#[test]
fn turning_it_off_does_not_click() {
    let heard = Try::node("feed").sound(1.0).then(1.01, "level", -60.0);
    let heard = heard.play(2.0).sound;
    assert!(heard.windows(2).all(|w| (w[1] - w[0]).abs() < 0.04)); // over one block. A cut would be 1
    assert_eq!(heard.last(), Some(&0.0));
}

#[test]
fn says_it_only_sends_sound_on() {
    assert!(describe::find("feed").is_some_and(|def| def.only_sends));
}
