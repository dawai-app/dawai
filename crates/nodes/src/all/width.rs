use kit::*;

node! {
    id: "width", name: "Width",
    about: "Makes a stereo sound wider or narrower, down to mono. A sound that's the same on both sides stays in the middle. To make that wide, take two sources and send one left and the other right, each through a Level of its own. The further apart, the less the two wobble against each other.",
    takes: [sound],
    gives: Sound,
    settings: {
        width: Percent(0.0..200.0) fast = 100.0, "0 % is mono, 100 % is as it came, and 200 % is twice as wide. Wider is also louder: at 200 % by 1 to 4 dB for most sounds.";
    }
}

pub struct State<const V: usize>;

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    /// What one side gains the other loses, so the two added together never change. Nothing is added at 100 %, or to a sound
    /// that's the same on both sides, so those come out exactly as they went in.
    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            let sound = &mut io.sound[i];
            let more = (sound.left - sound.right) * (set.width.at(i) / 100.0 - 1.0) / 2.0;
            sound.left += more;
            sound.right -= more;
        }
    }
}

#[cfg(test)]
fn turn(t: f64, hz: f64) -> f32 {
    (t * hz * f64::from(TAU)).sin() as f32
}

/// A different tone on each side, equally loud.
#[cfg(test)]
fn two_tones(t: f64) -> [f32; 2] {
    [turn(t, 300.0), turn(t, 470.0)]
}

#[test]
fn it_leaves_alone_what_it_should() {
    let as_it_came = Try::node("width").stereo(two_tones).set("width", 100.0);
    let heard = as_it_came.play(1.0);
    for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
        assert_eq!([*left, *right], two_tones(i as f64 / 48_000.0), "{i}");
    }
    for width in [0.0, 200.0] {
        let middle = Try::node("width").stereo(|t| [turn(t, 300.0); 2]);
        let heard = middle.set("width", width).play(1.0);
        for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
            let came = turn(i as f64 / 48_000.0, 300.0);
            assert_eq!((*left, *right), (came, came), "{width} %, sample {i}");
        }
    }
}

#[test]
fn the_sides_move_apart_and_their_sum_stays() {
    for width in [0.0, 50.0, 200.0] {
        let track = Try::node("width").stereo(two_tones);
        let heard = track.set("width", width).play(1.0);
        for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
            let [was_left, was_right] = two_tones(i as f64 / 48_000.0);
            let sum = (left + right) - (was_left + was_right);
            let apart = (left - right) - (was_left - was_right) * width / 100.0;
            assert!(sum.abs() < 1e-5, "{width} %, sample {i}: sum off by {sum}");
            assert!(apart.abs() < 1e-5, "{width} %, sample {i}: off by {apart}");
        }
    }
}

/// Four beats are two seconds, so both tones end where they began.
#[test]
fn as_loud_as_worked_out() {
    let loud = |sound: &[f32]| sound.iter().map(|x| f64::from(x * x)).sum::<f64>().sqrt();
    let track = Try::node("width").stereo(two_tones);
    let came = loud(&track.set("width", 100.0).play(4.0).sound);
    for (width, times) in [(0.0, 0.707), (200.0, 1.58)] {
        let is = loud(&track.set("width", width).play(4.0).sound) / came;
        assert!((is / times - 1.0).abs() < 0.01, "{width} %: {is} times");
    }
}
