use kit::*;

choices!(Looping: AsRecorded = "As recorded", Off, On);

node! {
    id: "sampler", name: "Sampler",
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

/// How long a fade takes: over the join of a loop made here, before an `end`, from one `trim` or `pan` to another, and outside a
/// Notes box also when a note is cut off or comes in partway.
/// Any quicker, and a loud low note clicks.
const FADE_MS: f32 = 5.0;

/// How long a recording takes to go out from its last sample, if that isn't silent. It's this quick so that the next note, which
/// often begins right there, isn't heard twice.
const OUT_MS: f32 = 1.0;

/// A note is let go a little late: by rounding, and at the next block. So for this long after it first went round, it still counts
/// as let go in its first round.
const LATE_MS: f32 = 5.0;

/// From this many samples before a recording's end, what comes after the end can be within the reader's reach.
const NEAR: f64 = 24.0;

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
    /// How many of the recording's samples it goes on by, as the last block ended.
    speed: f32,
    /// How loud it was on each side as the last block ended.
    loud: [f32; 2],
    /// How many samples it still takes to come in.
    coming: usize,
    /// How many samples ago it first went round its loop, to within a block. Only for a `full` one.
    joined: Option<usize>,
    /// It was let go in its first round, so it plays to the recording's end and doesn't go round.
    once: bool,
    /// How many samples are left of its way out, if it was let go just after it first went round.
    out: Option<usize>,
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
    /// How many samples it takes to go out, as they're heard and not as they were recorded.
    out: usize,
    round: Round,
    /// Whether that's all of a recording that's so many beats long. A note no longer than that plays it once.
    full: bool,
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
    fn way(self, audio: &Audio, rate: SampleRate) -> Way {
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
        let full =
            audio.beats.is_some() && matches!(round, Round::Own(_, (0, to)) if to == samples);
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
            out: rate.samples(OUT_MS).max(1),
            round,
            full,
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
            (Round::No, None) => {
                let near = self.last - NEAR;
                speeds.map(|speed| {
                    let sound = if *at < near {
                        reader.read(audio, *at, speed)
                    } else {
                        self.end(reader, audio, *at, speed)
                    };
                    *at += speed as f64;
                    sound
                })
            }
        }
    }

    /// Left and right near the recording's end and after it. One that ends in silence is just as it is. Any other stays at its
    /// last sample and goes out from there.
    #[inline(never)] // it's seldom needed, and the rest is quicker without it
    fn end(&self, reader: &Reader, audio: &Audio, at: f64, speed: f32) -> [f32; 2] {
        if self.ends_silent(audio) {
            return reader.read(audio, at, speed);
        }
        let gone = (at - (self.last - 1.0)) / (self.out as f64 * speed as f64);
        let left = (1.0 - gone).clamp(0.0, 1.0) as f32;
        reader.read_held(audio, at, speed).map(|x| x * left)
    }

    /// Only for one that plays right up to the recording's end.
    fn ends_silent(&self, audio: &Audio) -> bool {
        audio.sound.get(self.last as usize - 1) == Some([0.0; 2])
    }

    /// Whether nothing more is heard from here on, for one that doesn't go round.
    fn is_over(&self, audio: &Audio, at: f64, speed: f32) -> bool {
        at >= self.stop
            && (self.fade.is_some()
                || at >= self.last - 1.0 + self.out as f64 * speed as f64
                || self.ends_silent(audio))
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
    /// Voices that haven't run since they were made or cleared. In a Notes box every note finds its voice so, and the box does
    /// all its fades. That needs a note to begin in the block its voice was cleared in, as it does while nothing that can go in
    /// a box makes sound late.
    new: Which<V>,
    /// What's left of notes that were cut off, for each voice: the samples that come next, from `place` on and round again.
    left: Box<[[[f32; 2]; V]]>,
    place: usize,
    /// How many of them there still are.
    many: usize,
}

impl<const V: usize> State<V> {
    /// What this voice plays goes on under whatever comes next, and fades. All of it is worked out here, so it doesn't matter
    /// how soon the next one is cut off too.
    fn cut(&mut self, v: usize, set: &Settings<V>) {
        let Some(mut old) = self.voices[v].take() else {
            return;
        };
        let entry = set.samples.iter().find(|e| e.id == old.entry);
        let Some(audio) = entry.and_then(|entry| entry.sample) else {
            return;
        };
        let way = old.part.way(audio, self.rate);
        // What's cut off is let go too.
        let round = old.goes_round(&way, false, self.rate);
        let long = self.left.len();
        for start in (0..long).step_by(BLOCK) {
            let speeds = [old.speed; BLOCK];
            let mut sound = way.play(&self.reader, audio, round, &mut old.at, speeds);
            old.goes_out(&mut sound, way.out);
            for (i, sound) in (start..long).zip(sound) {
                let by = old.whole(i, long) * (1.0 - (i + 1) as f32 / long as f32);
                let to = &mut self.left[(self.place + i) % long][v];
                *to = [0, 1].map(|side| to[side] + sound[side] * old.loud[side] * by);
            }
        }
        self.many = long;
    }
}

impl Playing {
    /// How much of it is heard, this many samples from now, while it comes in over `long` of them.
    fn whole(&self, later: usize, long: usize) -> f32 {
        1.0 - self.coming.saturating_sub(later + 1) as f32 / long as f32
    }

    /// Which loop it goes round from here on, by whether the note is still held. It goes on round once it's let go, until the
    /// Notes box has faded it. But a `full` one that's let go in its first round doesn't begin a second one, and goes out if
    /// it only just has.
    fn goes_round(&mut self, way: &Way, held: bool, rate: SampleRate) -> Round {
        let round = if self.once {
            Round::No
        } else {
            way.round(self.began)
        };
        if held || !way.full || matches!(round, Round::No) {
            return round;
        }
        match self.joined {
            None => {
                self.once = true;
                return Round::No;
            }
            Some(ago) if ago < rate.samples(LATE_MS) => {
                self.out.get_or_insert(way.out);
            }
            Some(_) => {}
        }
        round
    }

    /// Fades a block of it if it's on its way out, which takes `long` samples in all.
    fn goes_out(&mut self, sound: &mut [[f32; 2]; BLOCK], long: usize) {
        let Some(left) = self.out else {
            return;
        };
        for (i, sound) in sound.iter_mut().enumerate() {
            let by = left.saturating_sub(i + 1) as f32 / long as f32;
            *sound = sound.map(|x| x * by);
        }
        self.out = Some(left.saturating_sub(BLOCK));
    }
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
            new: Which::ALL,
            left: vec![[[0.0; 2]; V]; rate.samples(FADE_MS).max(1)].into(),
            place: 0,
            many: 0,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let mut found = [None; V];
        let (mut root, mut follow, mut tune) = (Wide::ZERO, Wide::ZERO, Wide::ZERO);
        let (mut trim, mut pan) = (Wide::ZERO, Wide::ZERO);
        let mut rate = Wide::ONE;
        for v in 0..V {
            if io.started.0[v] {
                // Outside a Notes box, nothing else fades what a new note cuts off, also where the song jumps into the middle
                // of one. In a box, this finds nothing. A jump by itself cuts nothing off: a launched clip plays on.
                self.cut(v, set);
                let in_box = self.new.0[v] && !io.jumped;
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
                    let way = part.way(entry.sample?, self.rate);
                    let long = (way.last - way.first).max(0.0);
                    let began = way.first + (long * set.start.at(0).0[v] as f64 / 100.0).floor();
                    // One that begins where its part ends is over, also when a fade would come after that.
                    let began = if began < way.last { began } else { way.stop };
                    Some(Playing {
                        entry: entry.id,
                        part,
                        began,
                        at: began,
                        speed: 0.0,
                        loud: [0.0; 2],
                        // A box fades in what begins partway, and here it has to be done.
                        coming: if in_box || io.note.since[v] == 0.0 {
                            0
                        } else {
                            self.left.len()
                        },
                        joined: None,
                        once: false,
                        out: None,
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
                Some((audio, playing.part.way(audio, self.rate)))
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
            if io.started.0[v] {
                let speed = speeds[0].0[v] as f64;
                if io.note.since[v] > 0.0 {
                    // It begins partway through its note, so it's that far into the recording, at the speed it has now. A
                    // glide before this can't be known.
                    let gone = io.note.since[v] * self.rate.0 as f64 * speed;
                    now.at = (now.began + gone).round();
                }
                let past = now.at - way.last;
                if past >= 0.0 {
                    now.joined = Some((past / speed) as usize);
                    if way.fade.is_none() && matches!(way.round(now.began), Round::No) {
                        now.at = f64::INFINITY; // it was never heard, so there's nothing to go out from
                    }
                }
            }
            let round = now.goes_round(way, io.note.held.0[v], self.rate);
            let is_round = !matches!(round, Round::No);
            let speeds = speeds.map(|speed| speed.0[v]);
            let before = now.at;
            let mut sound = way.play(&self.reader, audio, round, &mut now.at, speeds);
            if way.full && is_round {
                now.joined = match now.joined {
                    Some(ago) => Some(ago.saturating_add(BLOCK)),
                    // In its first round it only ever goes on, and `play` may have taken it back already.
                    None => (now.at >= way.last || now.at < before).then_some(0),
                };
            }
            now.goes_out(&mut sound, way.out);
            now.speed = speeds[BLOCK - 1];
            let last = levels[BLOCK - 1];
            now.loud = [last.left.0[v], last.right.0[v]];
            for (i, [left, right]) in sound.into_iter().enumerate() {
                io.sound[i].left.0[v] = left * levels[i].left.0[v];
                io.sound[i].right.0[v] = right * levels[i].right.0[v];
            }
            if now.coming > 0 {
                for (i, sound) in io.sound.iter_mut().enumerate() {
                    let by = now.whole(i, self.left.len());
                    sound.left.0[v] *= by;
                    sound.right.0[v] *= by;
                }
                now.coming = now.coming.saturating_sub(BLOCK);
            }
            let is_over = !is_round && way.is_over(audio, now.at, now.speed);
            io.finished.0[v] = is_over || now.out == Some(0);
            // A `full` one doesn't go round if it's let go in its first round. So a box that plays to the end lets go of it once
            // it has gone round, and it goes out there.
            let is_first = way.full && now.joined.is_none();
            io.will_finish.0[v] = !is_round || is_first || now.out.is_some();
            self.shown.0[v] = way.shown(round, now.at, audio);
        }
        for sound in io.sound.iter_mut().take(self.many) {
            for (v, left) in self.left[self.place].iter_mut().enumerate() {
                sound.left.0[v] += left[0];
                sound.right.0[v] += left[1];
                *left = [0.0; 2];
            }
            self.place = (self.place + 1) % self.left.len();
        }
        self.many = self.many.saturating_sub(BLOCK);
        self.new = Which::NONE;
        io.show(Shows::playing, self.shown);
    }

    fn clear(&mut self, which: Which<V>) {
        for v in (0..V).filter(|v| which.0[*v]) {
            self.voices[v] = None;
        }
        self.shown.clear(which);
        self.new = self.new.or(which);
    }
}

/// A recording to try, called an A3. Each sample is what `f` gives for its place, and the opposite on the right.
#[cfg(test)]
fn made(long: usize, loops: Option<(usize, usize)>, f: impl Fn(usize) -> f32) -> Audio {
    Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops,
        sound: (0..long).map(|i| [f(i), -f(i)]).collect(),
    }
}

#[test]
fn plays_the_right_recording_at_the_right_pitch() {
    let sampler = Try::node("sampler"); // its test recording is an A3, 220 Hz, one second long
    let hz = |sampler: Try, beats| sampler.play(beats).hz(0.0, beats);
    assert_near(hz(sampler.note(57.0, 4.0), 1.0) / 220.0, 1.0);
    assert_near(hz(sampler.note(69.0, 4.0), 0.5) / 440.0, 1.0);
    assert_near(hz(sampler.note(57.0, 4.0).rate(96_000.0), 1.0) / 220.0, 1.0);
    let kick = [("lowest", 36.0), ("highest", 36.0), ("follow", 0.0)];
    let kit = sampler.no_entries().entry(&kick);
    assert_near(hz(kit.note(36.0, 4.0), 1.0) / 220.0, 1.0);
    assert!(
        kit.note(38.0, 4.0)
            .play(1.0)
            .sound
            .iter()
            .all(|x| *x == 0.0)
    );
    // A glide changes the pitch, and never which recording it is.
    let two = kit.entry(&[("lowest", 45.0)]).note(36.0, 4.0);
    assert_near(hz(two.glides_from(50.0), 1.0) / 220.0, 1.0);
}

#[test]
fn the_first_that_fits_plays_and_trim_is_its_own() {
    let usual = Try::node("sampler");
    let two = usual
        .no_entries()
        .entry(&[("trim", -20.0)])
        .entry(&[("trim", 20.0)]);
    assert_near(
        two.play(1.0).loud(0.0, 1.0) / usual.play(1.0).loud(0.0, 1.0),
        0.1,
    );
}

#[test]
fn a_slice_plays_exactly_as_it_is_and_then_goes_out() {
    let part = |i: usize| 0.5 + i as f32 / 4000.0;
    let sampler = Try::node("sampler").recording(made(1000, None, part));
    let heard = sampler.note(57.0, 4.0).play(1.0);
    for i in 0..1000 {
        assert_eq!([heard.sound[i], heard.right[i]], [part(i), -part(i)]);
    }
    // Over 1 ms from its last sample, and nothing after that.
    for i in 0..47 {
        let wants = part(999) * (1.0 - (i + 1) as f32 / 48.0);
        assert!((heard.sound[1000 + i] - wants).abs() < 1e-6, "{i} after it");
        assert!((heard.right[1000 + i] + wants).abs() < 1e-6, "{i} after it");
    }
    let after = heard.sound[1047..].iter().chain(&heard.right[1047..]);
    assert!(after.copied().all(|x| x == 0.0));
    assert_eq!(heard.finished, Some(1024)); // the block that's over in
    assert!(heard.will_finish);
    // One that ends in silence has nothing to go out from.
    let part = |i: usize| if i < 999 { 0.5 } else { 0.0 };
    let sampler = Try::node("sampler").recording(made(1000, None, part));
    let heard = sampler.note(57.0, 4.0).play(1.0);
    assert!((0..1000).all(|i| heard.sound[i] == part(i)));
    assert!(heard.sound[1000..].iter().all(|x| *x == 0.0));
    assert_eq!(heard.finished, Some(992)); // the block its last sample is in
}

#[test]
fn a_recording_that_ends_loud_goes_out_in_1_ms_at_any_speed() {
    let audio = made(1000, None, low);
    for tune in [-7.3, 0.0, 12.0] {
        let heard = with(&audio, &[("tune", tune)]).play(0.5).sound;
        let speed = 2f64.powf(tune as f64 / 12.0);
        let ends = (999.0 / speed + 48.0) as usize;
        assert!(heard[ends - 1] != 0.0, "tuned by {tune}");
        assert!(
            heard[ends + 2..].iter().all(|x| *x == 0.0),
            "tuned by {tune}"
        );
        // It begins out of silence, which takes a few samples to settle.
        let bend = bend(&heard[50..]);
        assert!(bend < 0.03, "tuned by {tune}: a corner of {bend}");
    }
}

#[test]
fn a_loop_in_beats_plays_once_if_its_let_go_in_its_first_round() {
    // Ten whole cycles, at their loudest where they go round. A beat is 24,000 samples.
    let plain = made(4800, Some((0, 4800)), low);
    let in_beats = Audio {
        beats: Some(0.2),
        ..plain.clone()
    };
    let let_go = |audio: &Audio, samples: f64| {
        let sampler = Try::node("sampler").recording(audio.clone());
        sampler.note(57.0, samples / 24_000.0).play(1.0)
    };
    let is_as_recorded = |sound: &[f32]| (0usize..).zip(sound).all(|(i, x)| *x == low(i % 4800));
    // Halfway through it.
    let heard = let_go(&in_beats, 2_400.0);
    assert!(is_as_recorded(&heard.sound[..4800]) && bend(&heard.sound) < 0.03);
    assert!(heard.sound[4847..].iter().all(|x| *x == 0.0));
    assert!(heard.will_finish && heard.finished == Some(4832));
    // Just after it has gone round, which the node hears of at 4,896.
    let heard = let_go(&in_beats, 4_880.0);
    assert!(is_as_recorded(&heard.sound[..4896]) && bend(&heard.sound) < 0.03);
    assert!(heard.sound[4943..].iter().all(|x| *x == 0.0));
    assert!(!heard.will_finish && heard.finished == Some(4928));
    // Any later, it goes on round until the box has faded it. So does one that isn't in beats, whenever it's let go.
    for heard in [let_go(&in_beats, 6_000.0), let_go(&plain, 2_400.0)] {
        assert!(is_as_recorded(&heard.sound));
        assert!(!heard.will_finish && heard.finished.is_none());
    }
    // Backwards it ends as any other does.
    let back = with(&in_beats, &[BACKWARDS]);
    assert!(back.note(57.0, 0.1).play(1.0).finished.is_some());
    assert!(back.note(57.0, 0.3).play(1.0).finished.is_none());
}

#[test]
fn goes_round_its_loop_for_as_long_as_it_plays() {
    // Ten whole cycles, one more to go round, and a tail that's nothing but 0.25.
    let tone = |i: usize| (i as f32 / 100.0 * TAU).sin();
    let looped = made(1400, Some((1000, 1100)), move |i| {
        if i < 1100 { tone(i % 100) } else { 0.25 }
    });
    let sampler = Try::node("sampler").recording(looped);
    let heard = sampler.note(57.0, 1.0).play(2.0);
    assert!(!heard.will_finish);
    // Let go halfway: one tone all through, with nothing of the tail and no step where it goes round.
    assert!((0..48_000).all(|i| (heard.sound[i] - tone(i % 100)).abs() < 1e-4));
    assert_eq!(heard.finished, None);
    // At another pitch it's still one tone, in time after going round 250 times. This one is nothing but its loop, so there's
    // nothing before it to lean on.
    let all = Try::node("sampler").recording(made(100, Some((0, 100)), tone));
    let speed = 2f64.powf(1.3 / 12.0) / 100.0;
    for (which, higher) in [("only a loop", all), ("with a tail", sampler.clone())] {
        let heard = higher.note(58.3, 1.0).play(1.0);
        // Also when the recording ends where its loop does, it never stops by itself.
        assert_eq!(heard.finished, None, "{which}");
        let higher = heard.sound;
        // It begins out of silence, which takes 12 samples to settle.
        for (i, x) in higher.iter().enumerate().skip(12) {
            let wants = (i as f64 * speed * TAU as f64).sin() as f32;
            // A step where it goes round would show from the first time on. Later, a hair of pitch adds up.
            let near = if i < 1500 { 1e-3 } else { 0.02 };
            assert!(
                (x - wants).abs() < near,
                "{which}: at {i} it's {x}, not {wants}"
            );
        }
    }
    // A note that begins after the loop never goes back to it.
    let after = sampler.set("start", 90.0).play(1.0);
    // It ends after 140 samples, and then goes out.
    assert!(after.sound[..139].iter().all(|x| *x == 0.25) && after.finished == Some(160));
    assert!(after.will_finish);
    // Nor does one that begins just where the loop ends: here halfway through, at sample 50.
    let ends = made(100, Some((20, 50)), |i| if i < 50 { 0.9 } else { 0.25 });
    let after = Try::node("sampler").recording(ends).set("start", 50.0);
    assert!(after.play(1.0).finished.is_some());
}

#[test]
fn a_note_is_silent_when_its_recording_is_still_loading() {
    let heard = Try::node("sampler").no_sample("sample").play(1.0);
    assert!(heard.sound.iter().all(|x| *x == 0.0));
    assert_eq!(heard.finished, Some(0));
}

#[test]
fn start_is_how_far_in_a_note_begins() {
    // A quarter of 1,001 samples isn't a whole number. It begins on one all the same, so they come out just as they are.
    for long in [1000, 1001] {
        let sampler = Try::node("sampler").recording(made(long, None, |i| i as f32 / 1000.0));
        assert_eq!(
            sampler.set("start", 25.0).play(0.5).sound[..2],
            [0.25, 0.251]
        );
    }
}

#[test]
fn what_is_too_high_to_play_is_taken_out() {
    // An octave up, 15,000 Hz would be 30,000, and would come back as a wrong note as loud as itself.
    let tone = |i: usize| (i as f32 * 0.3125 * TAU).sin();
    // The short loop is always read as a loop, and holds five whole cycles.
    for loops in [None, Some((32, 48))] {
        let sampler = Try::node("sampler").recording(made(20_000, loops, tone));
        let heard = sampler.set("tune", 12.0).play(0.3);
        assert!(heard.loud(0.01, 0.3) < 0.05, "{loops:?}");
    }
}

#[test]
fn a_loop_of_any_length_is_the_same_as_having_it_written_out() {
    // Before the loop, in it and after it are all quite different, so anything read from the wrong side shows.
    let random = |i: usize| (i as f32 * 12.9898).sin() * 0.9;
    for long in [1, 2, 5, 11, 12, 13, 23, 24, 25, 60] {
        let (from, to) = (50, 50 + long);
        let looped = made(150, Some((from, to)), random);
        let written = made(9_000, None, move |i| {
            random(if i < to { i } else { from + (i - from) % long })
        });
        for tune in [0.0, -7.3, 4.1, 26.0] {
            let [looped, written] = [&looped, &written].map(|audio| {
                let sampler = Try::node("sampler").recording(audio.clone());
                sampler.set("tune", tune).play(0.07).sound
            });
            for (i, (x, wants)) in looped.iter().zip(&written).enumerate() {
                // At its own speed it's the same to the last digit.
                let near = if tune == 0.0 { 0.0 } else { 1e-3 };
                assert!(
                    (x - wants).abs() <= near,
                    "a loop of {long}, tuned by {tune}: at {i} it's {x}, not {wants}"
                );
            }
        }
    }
}

#[test]
fn a_loop_shorter_than_one_step_is_still_gone_round() {
    // Four octaves up, each step is 16 samples, and the loop is 10. What's around the loop is twice as loud.
    let part = |i: usize| if (40..50).contains(&i) { 0.5 } else { 1.0 };
    let sampler = Try::node("sampler").recording(made(100, Some((40, 50)), part));
    let heard = sampler.set("tune", 48.0).play(1.0);
    assert!(heard.sound[4..].iter().all(|x| *x == 0.5));
    assert_eq!(heard.finished, None);
}

#[test]
fn partway_through_a_note_it_is_that_far_into_the_recording() {
    // Slow enough that a sample too far or too few is hardly seen, and never the same twice.
    let part = |i: usize| (i as f32 * 0.001).sin() * 0.5 + i as f32 / 100_000.0;
    let sampler = Try::node("sampler").note(60.0, 50.0);
    for (loops, start) in [(None, 0.0), (None, 20.0), (Some((9_000, 21_000)), 0.0)] {
        // It ends in silence, so that it just stops. On the way out from a loud end, the half sample that a note picked up
        // partway may be off would be seen.
        let ends_silent = move |i| if i < 39_999 { part(i) } else { 0.0 };
        let sampler = sampler
            .recording(made(40_000, loops, ends_silent))
            .set("start", start);
        for tune in [-3.0, 0.0, 7.0] {
            let sampler = sampler.set("tune", tune);
            let whole = sampler.play(4.0);
            for beats in [0.013, 0.5, 1.9, 3.1] {
                let rest = sampler.partway(beats).play(0.5);
                let from = (beats * 24_000.0) as usize;
                // It comes in at once, which takes a few samples to settle at another speed. Where it goes round its loop
                // the two may do so a sample apart.
                let far =
                    (12..10_000).filter(|i| (rest.sound[*i] - whole.sound[from + i]).abs() > 3e-3);
                let far = far.count();
                assert!(
                    far < 40,
                    "{loops:?}, {start}, {tune}, {beats} beats in: {far} are wrong"
                );
            }
        }
    }
    // On a whole sample, so at its own speed it's still just as it is. The others in its eight begin at their start.
    let own = sampler.recording(made(40_000, None, part)).note(57.0, 50.0);
    for sampler in [own.clone(), own.others_start(0.0)] {
        let rest = sampler.partway(0.013_02).play(0.1).sound;
        assert!((0..2_000).all(|i| rest[i] == part(312 + i)));
    }
    // Past the end there's nothing left to play.
    let after = sampler
        .recording(made(1_000, None, part))
        .partway(1.0)
        .play(0.5);
    assert!(after.sound.iter().all(|x| *x == 0.0) && after.finished == Some(0));
}

/// One entry, with this recording.
#[cfg(test)]
fn with(audio: &Audio, entry: &[(&str, f32)]) -> Try {
    let sampler = Try::node("sampler").no_entries().entry(entry);
    sampler.recording(audio.clone())
}

#[cfg(test)]
const ON: (&str, f32) = ("looping", Looping::On as u8 as f32);
#[cfg(test)]
const OFF: (&str, f32) = ("looping", Looping::Off as u8 as f32);
#[cfg(test)]
const BACKWARDS: (&str, f32) = ("backwards", 1.0);

/// A low tone that's at its loudest right where the recording begins, so a click has nothing to hide behind.
#[cfg(test)]
fn low(i: usize) -> f32 {
    (i as f32 / 480.0 * TAU).cos()
}

/// The sharpest corner in a sound: 0.0002 in the low tone by itself, and as much as the step where it clicks.
#[cfg(test)]
fn bend(sound: &[f32]) -> f32 {
    let bends = sound.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs());
    bends.fold(0.0, f32::max)
}

#[test]
fn a_loop_made_at_any_place_goes_round_without_a_click() {
    let audio = made(10_007, None, low);
    for (from, end) in [
        (0.0, 100.0),
        (0.0, 61.3),
        (13.7, 100.0),
        (33.3, 71.9),
        (50.0, 51.0),
    ] {
        for tune in [-5.3, 0.0, 12.0] {
            for turned in [0.0, 1.0] {
                let entry = [
                    ON,
                    ("loop_from", from),
                    ("end", end),
                    ("tune", tune),
                    ("backwards", turned),
                ];
                let heard = with(&audio, &entry).play(1.0);
                let what = format!("{from} to {end}, tuned by {tune}, backwards {turned}");
                assert!(heard.finished.is_none() && !heard.will_finish, "{what}");
                // Without the note's own beginning, which the Notes box fades in.
                let bend = bend(&heard.sound[300..]);
                assert!(bend < 0.06, "{what}: a corner of {bend}");
                let loudest = heard.sound.iter().fold(0f32, |most, x| most.max(x.abs()));
                assert!(loudest < 1.15, "{what}: as loud as {loudest}");
                // It's still there at the end, and hasn't stuck at one place.
                assert!(heard.loud(0.8, 1.0) > 0.2, "{what}");
            }
        }
    }
}

#[test]
fn a_loop_made_here_lasts_exactly_from_its_start_to_the_end() {
    let part = |i: usize| (i as f32 * 12.9898).sin() * 0.9;
    let audio = made(10_000, None, part);
    let entry = [ON, ("start", 10.0), ("end", 80.0), ("loop_from", 40.0)];
    // From sample 1,000, and then 4,000 to 8,000 again and again, but for the 240 samples of the fade before each join.
    let heard = with(&audio, &entry).play(0.8).sound;
    for (i, x) in heard.iter().enumerate() {
        let at = 1000 + i;
        let at = if at < 8000 {
            at
        } else {
            4000 + (at - 4000) % 4000
        };
        assert!(at >= 7760 || *x == part(at), "at {i}, place {at}");
    }
    // Backwards it goes down from 7,999 to 4,000, again and again.
    let heard = with(&audio, &[&entry[..], &[BACKWARDS]].concat())
        .play(0.8)
        .sound;
    for (i, x) in heard.iter().enumerate() {
        let gone = i % 4000;
        assert!(gone >= 3760 || *x == part(7999 - gone), "backwards, at {i}");
    }
    // A note that's picked up partway is where it would have been.
    for turned in [0.0, 1.0] {
        let sampler = with(&audio, &[&entry[..], &[("backwards", turned)]].concat());
        let (whole, rest) = (
            sampler.play(1.5).sound,
            sampler.partway(1.0).play(0.5).sound,
        );
        assert!(whole[24_000..] == rest[..], "backwards {turned}");
    }
}

#[test]
fn backwards_is_the_recording_turned_round() {
    let part = |i: usize| (i as f32 * 12.9898).sin() * 0.9;
    let turned = |i: usize| part(1999 - i);
    let heard = with(&made(2000, None, part), &[BACKWARDS]).play(0.2);
    for i in 0..2000 {
        assert_eq!([heard.sound[i], heard.right[i]], [turned(i), -turned(i)]);
    }
    assert!(heard.will_finish && heard.finished.is_some());
    // At another pitch, and round its own loop, it's the same as having it turned round beforehand. That's also so in a loop
    // that's shorter than what's read at once.
    let loops = [None, Some((1000, 1700)), Some((900, 907)), Some((0, 2000))];
    for loops in loops {
        for tune in [0.0, -7.3, 4.1, 26.0] {
            let there = loops.map(|(from, to)| (2000 - to, 2000 - from));
            let tuned = ("tune", tune);
            let back = with(&made(2000, loops, part), &[BACKWARDS, tuned]).play(0.3);
            let beforehand = with(&made(2000, there, turned), &[tuned]).play(0.3);
            // Where it ends by itself, it fades from its last sample.
            let long = 1980.0 / 2f32.powf(tune / 12.0);
            let long = loops.map_or(long as usize, |_| back.sound.len());
            assert_eq!(back.finished.is_none(), loops.is_some());
            // It may begin a little differently between samples, because there's nothing before it.
            for i in 12..long.min(back.sound.len()) {
                let far = (back.sound[i] - beforehand.sound[i]).abs();
                assert!(far < 2e-3, "{loops:?}, tuned by {tune}: {far} apart at {i}");
            }
        }
    }
    // The usual test recording, at its own pitch.
    let usual = Try::node("sampler").no_entries().entry(&[BACKWARDS]);
    assert_near(usual.play(1.0).hz(0.0, 1.0) / 220.0, 1.0);
}

#[test]
fn it_stops_at_its_end_without_a_click_either_way() {
    let audio = made(10_000, None, low);
    // Between two marks, at 1,900 and 6,200, and backwards also at the recording's very beginning.
    for (entry, long) in [
        (vec![("start", 19.0), ("end", 62.0)], 4300),
        (vec![("start", 19.0), ("end", 62.0), BACKWARDS], 4300),
        (vec![BACKWARDS], 10_240),
    ] {
        let heard = with(&audio, &entry).play(0.6);
        assert!(
            bend(&heard.sound) < 0.01,
            "{entry:?}: {}",
            bend(&heard.sound)
        );
        assert!(heard.sound[long..].iter().all(|x| *x == 0.0), "{entry:?}");
        // Whole until 5 ms before that.
        assert!(
            heard.sound[long - 700..long - 240]
                .iter()
                .any(|x| x.abs() > 0.99)
        );
        assert_eq!(
            heard.finished,
            Some((long - 1) / BLOCK * BLOCK),
            "{entry:?}"
        );
        assert!(heard.will_finish);
    }
    // One that begins right where it stops is over at once.
    let sampler = with(&audio, &[BACKWARDS]).set("start", 100.0);
    for heard in [sampler.play(0.1), sampler.partway(0.002).play(0.1)] {
        assert!(heard.sound.iter().all(|x| *x == 0.0) && heard.finished == Some(0));
    }
    // With no room between the two there's nothing, and that's over at once.
    for turned in [0.0, 1.0] {
        for (start, end) in [(50.0, 50.0), (60.0, 20.0), (0.0, 0.0), (100.0, 100.0)] {
            for looping in [ON, OFF] {
                let entry = [
                    ("start", start),
                    ("end", end),
                    ("backwards", turned),
                    looping,
                ];
                let heard = with(&audio, &entry).play(0.1);
                assert!(heard.sound.iter().all(|x| *x == 0.0), "{entry:?}");
                assert_eq!(heard.finished, Some(0), "{entry:?}");
            }
        }
    }
}

#[test]
fn the_nodes_start_counts_from_the_entrys_start_to_its_end() {
    let audio = made(1000, None, |i| i as f32 / 1000.0);
    let marks = [("start", 20.0), ("end", 60.0)];
    let begins = |entry: &[_], start| with(&audio, entry).set("start", start).play(0.1).sound[0];
    assert_eq!([begins(&marks, 0.0), begins(&marks, 25.0)], [0.2, 0.3]);
    let back = [marks[0], marks[1], BACKWARDS];
    assert_eq!([begins(&back, 0.0), begins(&back, 25.0)], [0.599, 0.499]);
}

#[test]
fn a_recordings_own_loop_can_be_left_out() {
    let audio = made(1000, Some((200, 800)), low);
    let ends = |entry: &[_]| with(&audio, entry).play(0.2).finished.is_some();
    assert!(!ends(&[]) && !ends(&[("end", 80.0)]));
    assert!(ends(&[OFF]));
    // It would stop before the loop is over, and never gets to go back.
    assert!(ends(&[("end", 79.0)]) && ends(&[BACKWARDS, ("start", 21.0)]));
    assert!(ends(&[ON, ("loop_from", 100.0)]));
}

#[test]
fn each_recording_has_a_tune_and_a_pan_of_its_own() {
    let usual = Try::node("sampler").no_entries();
    let drum = usual
        .entry(&[("follow", 0.0), ("tune", 12.0)])
        .note(40.0, 4.0);
    assert_near(drum.play(0.5).hz(0.0, 0.5) / 440.0, 1.0);
    let middle = usual.entry(&[]).play(0.5);
    let left = usual.entry(&[("pan", -100.0)]).play(0.5);
    assert!(left.sound == middle.sound && left.right.iter().all(|x| *x == 0.0));
    let right = usual.entry(&[("pan", 50.0)]).play(0.5);
    assert_eq!(right.right, middle.right);
    assert_near(right.loud(0.0, 0.5) / middle.loud(0.0, 0.5), 0.707);
}

#[test]
fn it_shows_where_in_the_recording_it_is() {
    let audio = made(48_000, None, low);
    let shown = |entry: &[_], beats| with(&audio, entry).play(beats).shown[0];
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.2, "it shows {a}, not {b}");
    near(shown(&[], 0.5), 25.0);
    near(shown(&[BACKWARDS], 0.5), 75.0);
    // Half a second and then some in: 0.1 s past the end at 0.4 s, so back at 0.2 s and 0.1 s on from there.
    near(shown(&[ON, ("loop_from", 20.0), ("end", 40.0)], 1.0), 30.0);
}
