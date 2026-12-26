use kit::*;

choices!(Looping: AsRecorded = "As recorded", Off, On);

node! {
    id: "sampler_mid", name: "Sampler",
    about: "Plays recordings, whole or chopped into slices, at the pitch of the note.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note. Parts of a semitone work too, for a fine detune: 0.1 st is 10 cents.";
        start: Percent(0.0..100.0) = 0.0, "How far into the recording each note begins. If the recording has a start or an end of its own in the list, it's how far from the one to the other.";
        level: Level(-60.0..12.0) fast = 0.0, "How loud it is.";
    }
    list samples: "Which recording plays for which notes. The first that fits a note plays it. For two at once, use two samplers side by side." {
        sample:  Sample = (), "The recording. If it begins right on its hit, set the Notes box's attack to 0.1 ms, or the hit loses its edge. Keep it at 1 ms for slices played one after another, so that they join without a bump.";
        lowest:  Pitch(0.0..127.0) = 0.0, "The lowest note that plays it.";
        highest: Pitch(0.0..127.0) = 127.0, "The highest note that plays it.";
        follow:  Switch = true, "Whether the note changes its pitch.";
        trim:    Db(-24.0..24.0) = 0.0, "Turns this recording up or down.";
        tune:    Semitones(-48.0..48.0) = 0.0, "Moves this recording's pitch, and with it how fast it plays. Also with follow off.";
        start:   Percent(0.0..100.0) = 0.0, "Where in the recording it begins. Counts from the next note on.";
        end:     Percent(0.0..100.0) = 100.0, "Where in the recording it stops, with a short fade before it. At or before the start, nothing plays. Counts from the next note on.";
        looping: Choice(Looping) = Looping::AsRecorded, "Whether it goes round for as long as the note plays. As recorded: by the recording's own loop, if it has one that's over before the end. Off: never. On: from loop_from to the end, with a short fade over the join. Counts from the next note on.";
        loop_from: Percent(0.0..100.0) = 0.0, "With looping On: where in the recording it goes round from. Before the start, it's from the start. At the end or after it, there's no loop. Counts from the next note on.";
        backwards: Switch = false, "Plays it backwards, from its end to its start. Counts from the next note on.";
        pan:     Percent(-100.0..100.0) = 0.0, "Left or right. It only turns the other side down.";
    }
    shows: {
        playing: Percent(0.0..100.0), "Where in the recording the newest note is playing.";
    }
}

/// How long a fade takes: over the join of a loop made here, before an `end`, and from one `trim` or `pan` to another.
/// Any quicker, and a loud low note clicks.
const FADE_MS: f32 = 5.0;

/// What one voice plays. Places are counted in the recording's own samples, in the order they're played: backwards, 0 is its
/// last sample.
#[derive(Clone, Copy)]
struct Playing {
    /// Which entry of the list.
    entry: u32,
    part: Part,
    /// Where it began, and where it is now. With a loop, it may be a little past the loop's end.
    began: f64,
    at: f64,
}

/// Which part of its recording a note plays, and how. It's what the entry said as the note began, because changing it during
/// one would jump to another place.
#[derive(Clone, Copy)]
struct Part {
    start: f32,
    end: f32,
    looping: Looping,
    loop_from: f32,
    backwards: bool,
}

/// The same for one recording, with places in the order they're played.
#[derive(Clone, Copy)]
struct Way {
    first: f64,
    /// Right after the last sample it plays.
    last: f64,
    /// Where nothing more is heard, and how long the fade before it is. Without one it plays right up to there.
    stop: f64,
    fade: Option<f64>,
    round: Round,
    /// The place of the recording's last sample, for one that plays backwards.
    back_from: Option<f64>,
}

#[derive(Clone, Copy)]
enum Round {
    No,
    /// The recording's own loop, which joins as it is. First as its places are played, and then as it's written.
    Own((usize, usize), (usize, usize)),
    /// A loop made here, from one place to before another, with a fade this long before it goes round.
    Made(f64, f64, f64),
}

impl Part {
    fn way(self, audio: &Audio) -> Way {
        let samples = audio.sound.len();
        let long = samples as f64;
        // On a whole sample, so that at its own speed it comes out just as it is.
        let place = |percent: f32| (long * percent as f64 / 100.0).floor();
        let (start, end) = (place(self.start), place(self.end));
        let from = place(self.loop_from).max(start);
        // Backwards, whatever was from one place to before another is so again, counted from the end.
        let turned = |(from, to): (f64, f64)| {
            if self.backwards {
                (long - to, long - from)
            } else {
                (from, to)
            }
        };
        let (first, last) = turned((start, end));
        let fade = (FADE_MS * audio.rate / 1000.0).max(1.0) as f64;
        let round = match self.looping {
            Looping::AsRecorded => {
                // Many recordings loop right up to their end, and would stop at once otherwise.
                let own = audio.loops.filter(|(from, to)| from < to && *to <= samples);
                let played = own.map(|(from, to)| {
                    if self.backwards {
                        (samples - to, samples - from)
                    } else {
                        (from, to)
                    }
                });
                match (own, played) {
                    (Some(own), Some(played)) if played.1 as f64 <= last => Round::Own(played, own),
                    _ => Round::No,
                }
            }
            Looping::On if from < end => {
                let (from, to) = turned((from, end));
                Round::Made(from, to, fade.min(to - from))
            }
            Looping::Off | Looping::On => Round::No,
        };
        let (stop, fade) = if last <= first {
            (first, Some(1.0)) // nothing of it is heard
        } else if last < long {
            (last, Some(fade.min(last - first)))
        } else if self.backwards {
            // Most recordings begin on their hit, which would click here. All of it is heard, and then it fades from there.
            (last + fade, Some(fade))
        } else {
            (last, None)
        };
        Way {
            first,
            last,
            stop,
            fade,
            round,
            back_from: self.backwards.then_some(long - 1.0),
        }
    }
}

impl Way {
    /// Which loop it goes round, for a note that began here. One that begins after the loop never gets to it.
    fn round(&self, began: f64) -> Round {
        match self.round {
            Round::Own((_, to), _) if began >= to as f64 => Round::No,
            Round::Made(_, to, _) if began >= to => Round::No,
            round => round,
        }
    }

    /// The place in the recording, and the speed there.
    fn there(&self, at: f64, speed: f32) -> (f64, f32) {
        match self.back_from {
            Some(last) => (last - at, -speed),
            None => (at, speed),
        }
    }

    /// Where in the recording that is, in percent.
    fn shown(&self, round: Round, at: f64, audio: &Audio) -> f32 {
        let (from, to) = match round {
            Round::No => (self.first, self.last),
            Round::Own((from, to), _) => (from as f64, to as f64),
            Round::Made(from, to, _) => (from, to),
        };
        let at = match round {
            Round::No => at.min(to),
            _ if at < to => at,
            _ => from + (at - from) % (to - from),
        };
        let (place, _) = self.there(at, 1.0);
        (place / audio.sound.len().max(1) as f64 * 100.0).clamp(0.0, 100.0) as f32
    }

    /// Left and right for a block, from a place that moves on, and back once it has gone round. Which kind of round it is
    /// gets asked once, and not at every sample, because that's quicker.
    fn play(
        &self,
        reader: &Reader,
        audio: &Audio,
        round: Round,
        at: &mut f64,
        speeds: [f32; BLOCK],
    ) -> [[f32; 2]; BLOCK] {
        let held = |at, speed| {
            let (place, speed) = self.there(at, speed);
            reader.read_held(audio, place, speed)
        };
        match (round, self.fade) {
            (Round::Own(played, own), _) => speeds.map(|speed| {
                let (place, its_speed) = self.there(*at, speed);
                let sound = reader.read_round(audio, place, its_speed, own);
                *at = Reader::back_round(*at + speed as f64, played);
                sound
            }),
            (Round::Made(from, to, fade), _) => speeds.map(|speed| {
                let long = to - from;
                if *at >= to {
                    *at = from + (*at - from) % long;
                }
                let mut sound = held(*at, speed);
                let gone = (*at - (to - fade)) / fade;
                if gone > 0.0 {
                    // What comes before the loop's start fades in, so that it goes on from there as if it had been there all
                    // along. The two together are never louder than the louder one.
                    let gone = (gone * gone * (3.0 - 2.0 * gone)) as f32;
                    let next = held(*at - long, speed);
                    sound = [0, 1].map(|side| sound[side] + (next[side] - sound[side]) * gone);
                }
                *at += speed as f64;
                sound
            }),
            (Round::No, Some(fade)) => speeds.map(|speed| {
                let left = ((self.stop - *at) / fade).clamp(0.0, 1.0) as f32;
                let sound = held(*at, speed).map(|x| x * left);
                *at += speed as f64;
                sound
            }),
            // Only forwards: backwards it always fades.
            (Round::No, None) => speeds.map(|speed| {
                let sound = reader.read(audio, *at, speed);
                *at += speed as f64;
                sound
            }),
        }
    }
}

pub struct State<const V: usize> {
    rate: SampleRate,
    reader: Reader,
    voices: [Option<Playing>; V],
    /// What `trim` and `pan` multiply the left and the right by, as the last block ended.
    sides: [Wide<V>; 2],
    /// Where in the recording it is, in percent.
    shown: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            reader: Reader::new(),
            voices: [None; V],
            sides: [Wide::ZERO; 2],
            shown: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let mut found = [None; V];
        let (mut root, mut follow, mut tune) = (Wide::ZERO, Wide::ZERO, Wide::ZERO);
        let (mut trim, mut pan) = (Wide::ZERO, Wide::ZERO);
        let mut rate = Wide::ONE;
        for v in 0..V {
            if io.started.0[v] {
                // By the key that was played, because `pitch` may still be gliding there. One that isn't loaded by now
                // stays silent for this note: coming in late would be worse.
                let key = io.note.number.0[v];
                let entry = (set.samples.iter()).find(|e| e.lowest <= key && key <= e.highest);
                self.voices[v] = entry.and_then(|entry| {
                    let part = Part {
                        start: entry.start,
                        end: entry.end,
                        looping: entry.looping,
                        loop_from: entry.loop_from,
                        backwards: entry.backwards,
                    };
                    let way = part.way(entry.sample?);
                    let long = (way.last - way.first).max(0.0);
                    let began = way.first + (long * set.start.at(0).0[v] as f64 / 100.0).floor();
                    // One that begins where its part ends is over, also when a fade would come after that.
                    let began = if began < way.last { began } else { way.stop };
                    Some(Playing {
                        entry: entry.id,
                        part,
                        began,
                        at: began,
                    })
                });
            }
            found[v] = self.voices[v].and_then(|playing| {
                let entry = set.samples.iter().find(|e| e.id == playing.entry)?;
                let audio = entry.sample?;
                (root.0[v], tune.0[v]) = (audio.root, entry.tune);
                (trim.0[v], pan.0[v]) = (entry.trim, entry.pan);
                rate.0[v] = audio.rate / self.rate.0;
                follow.0[v] = entry.follow as u8 as f32;
                Some((audio, playing.part.way(audio)))
            });
        }
        // For all the voices at once, because that's far quicker than one by one.
        let trim = trim.from_db();
        let to = if pan == Wide::ZERO {
            [trim; 2] // the same, without the sines
        } else {
            [pan, -pan].map(|pan| trim * pan.far_side())
        };
        // A note begins with them where they are, and one that sounds goes most of the way there in each fade's time.
        let share = (BLOCK as f32 / self.rate.samples(FADE_MS) as f32).min(1.0);
        let sides: [Value<V>; 2] = [0, 1].map(|side| {
            let from = io.started.pick(to[side], self.sides[side]);
            self.sides[side] = from + (to[side] - from) * share;
            Value::sliding(from, self.sides[side])
        });
        let mut levels = [Stereo::SILENCE; BLOCK];
        let mut speeds = [Wide::ZERO; BLOCK];
        for i in 0..BLOCK {
            let level = set.level.at(i);
            levels[i] = Stereo {
                left: level * sides[0].at(i),
                right: level * sides[1].at(i),
            };
            let up = (io.note.pitch.at(i) - root) * follow + set.tune.at(i) + tune;
            speeds[i] = (up / 12.0).pow2() * rate;
        }
        for v in 0..V {
            let (Some((audio, way)), Some(now)) = (&found[v], &mut self.voices[v]) else {
                self.voices[v] = None;
                io.finished.0[v] = true;
                continue;
            };
            // It keeps going round its loop, also once the note is let go, until the Notes box has faded it.
            let round = way.round(now.began);
            if io.started.0[v] && io.note.since[v] > 0.0 {
                // It begins partway through its note, so it's that far into the recording, at the speed it has now. A glide
                // before this can't be known.
                let gone = io.note.since[v] * self.rate.0 as f64 * speeds[0].0[v] as f64;
                now.at = (now.began + gone).round();
            }
            let speeds = speeds.map(|speed| speed.0[v]);
            let sound = way.play(&self.reader, audio, round, &mut now.at, speeds);
            for (i, [left, right]) in sound.into_iter().enumerate() {
                io.sound[i].left.0[v] = left * levels[i].left.0[v];
                io.sound[i].right.0[v] = right * levels[i].right.0[v];
            }
            let is_round = !matches!(round, Round::No);
            io.finished.0[v] = !is_round && now.at >= way.stop;
            io.will_finish.0[v] = !is_round;
            self.shown.0[v] = way.shown(round, now.at, audio);
        }
        io.show(Shows::playing, self.shown);
    }

    fn clear(&mut self, which: Which<V>) {
        for v in (0..V).filter(|v| which.0[*v]) {
            self.voices[v] = None;
        }
        self.shown.clear(which);
    }
}

/// A recording to try, called an A3. Each sample is what `f` gives for its place, and the opposite on the right.
