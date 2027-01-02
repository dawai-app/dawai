use kit::*;

node! {
    id: "compressor", name: "Compressor",
    about: "Squashes a sound: turns it down when it, or its trigger, gets loud. With another track as its trigger, that's pumping.",
    takes: [sound, trigger],
    gives: Sound,
    settings: {
        threshold: Db(-60.0..0.0)    = -18.0, "How loud before it acts.";
        ratio:     Ratio(1.0..20.0)  = 4.0,   "How hard it turns down.";
        attack:    Ms(0.1..200.0)    = 10.0,  "How quickly it turns down.";
        release:   Ms(5.0..2000.0)   = 120.0, "How quickly it lets go.";
        makeup:    Db(0.0..24.0)     = 0.0,   "Turns the result back up.";
    }
    shows: {
        turned_down: Db(0.0..24.0), "How far it's turning down now.";
    }
}

pub struct State<const V: usize> {
    rate: SampleRate,
    /// How far it's turned down now, in dB.
    cut: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            cut: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let down = self.rate.glide(set.attack.end());
        let up = self.rate.glide(set.release.end());
        // Once it's all but back it stays there. Ever smaller steps would be slow to work with.
        let back = self.cut.unless_tiny().above(0.0);
        let up = back.pick(up, 0.0);
        for i in 0..BLOCK {
            // With nothing connected to `trigger`, it listens to its own sound.
            let heard = io.trigger.map_or(io.sound[i], |t| t[i]).loudest();
            let over = (heard.to_db() - set.threshold.at(i)).max(0.0);
            let want = over - over / set.ratio.at(i);
            let speed = want.above(self.cut).pick(down, up);
            self.cut = self.cut + (want - self.cut) * speed;
            io.sound[i] = io.sound[i] * (set.makeup.at(i) - self.cut).from_db();
        }
        io.show(Shows::turned_down, self.cut);
    }

    fn clear(&mut self, which: Which<V>) {
        self.cut.clear(which);
    }
}

#[test]
fn the_trigger_turns_the_sound_down() {
    let quiet = Try::node("compressor").sound(0.05);
    assert_near(quiet.level(), 0.05); // below the threshold: untouched
    let pushed = quiet.trigger(1.0); // 18 dB over, at 4:1
    assert_near(pushed.level(), 0.05 * 10f32.powf(-13.5 / 20.0));
    assert_near(pushed.play(4.0).shown[0], 13.5);
}

#[test]
fn attack_is_how_quickly_it_turns_down() {
    let loud = Try::node("compressor").sound(1.0).set("release", 2000.0);
    assert_near(loud.set("attack", 1.0).play(0.5).shown[0], 13.5); // there within a quarter of a second
    assert!(loud.set("attack", 200.0).play(0.5).shown[0] < 10.0); // still on its way
}
