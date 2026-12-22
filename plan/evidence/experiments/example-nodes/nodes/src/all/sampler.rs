use kit::*;

node! {
    id: "sampler", name: "Sampler",
    about: "Plays recordings at the pitch of the note.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note.";
        start: Percent(0.0..100.0) = 0.0, "How far into the recording it begins.";
        level: Level(-60.0..12.0) = 0.0, "How loud it is.";
    }
    list samples: "Which recording plays for which notes." {
        sample:  Sample = (), "The recording.";
        lowest:  Pitch(0.0..127.0) = 0.0, "The lowest note that plays it.";
        highest: Pitch(0.0..127.0) = 127.0, "The highest note that plays it.";
        follow:  Switch = true, "Whether the note changes its pitch.";
        trim:    Db(-24.0..24.0) = 0.0, "Turns this recording up or down.";
    }
}

pub struct State<const V: usize> {
    rate: f64,
    /// Which entry each voice plays, and how far in it is.
    playing: [Option<u32>; V],
    place: [f64; V],
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State { rate: rate.0 as f64, playing: [None; V], place: [0.0; V] }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        io.sound = [Stereo::SILENCE; BLOCK];
        for v in 0..V {
            if io.started.0[v] {
                let note = io.note.number.0[v]; // not `pitch`, which may still be gliding here
                let hit = set.samples.iter().find(|e| e.lowest <= note && note <= e.highest);
                let length = hit.and_then(|e| e.sample).map_or(0, |a| a.sound.len());
                self.playing[v] = hit.map(|e| e.id);
                self.place[v] = length as f64 * set.start.end().0[v] as f64 / 100.0;
            }
            let entry = set.samples.iter().find(|e| Some(e.id) == self.playing[v]);
            // A recording that's still loading is silent.
            let Some((entry, audio)) = entry.and_then(|e| Some((e, e.sample?))) else {
                io.finished.0[v] = true;
                continue;
            };
            let trim = 10f32.powf(entry.trim / 20.0);
            for i in 0..BLOCK {
                let from_root = if entry.follow { io.note.pitch.at(i).0[v] - audio.root } else { 0.0 };
                let up = (from_root + set.tune.at(i).0[v]) as f64;
                let [left, right] = audio.read(self.place[v]);
                let level = trim * set.level.at(i).0[v];
                io.sound[i].left.0[v] = left * level;
                io.sound[i].right.0[v] = right * level;
                self.place[v] += (up / 12.0).exp2() * audio.rate as f64 / self.rate;
            }
            io.finished.0[v] = self.place[v] >= audio.sound.len() as f64;
        }
    }
}

#[test]
fn plays_the_right_recording_at_the_right_pitch() {
    let s = Try::node("sampler"); // its test recording is an A3, 220 Hz, one second long
    assert_near(s.note(57.0, 4.0).play(1.0).hz(0.0, 1.0) / 220.0, 1.0);
    assert_near(s.note(69.0, 4.0).play(0.5).hz(0.0, 0.5) / 440.0, 1.0);
    let kit = s.no_entries().entry(&[("lowest", 36.0), ("highest", 36.0), ("follow", 0.0)]);
    assert_near(kit.note(36.0, 4.0).play(1.0).hz(0.0, 1.0) / 220.0, 1.0);
    assert_near(kit.note(38.0, 4.0).play(1.0).loud(0.0, 1.0), 0.0);
    assert_near(kit.note(36.0, 4.0).glide_from(50.0).play(1.0).hz(0.0, 1.0) / 220.0, 1.0); // a glide doesn't change which
    assert!(s.play(3.0).finished.is_some());
}
