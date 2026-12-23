//! Runs one node on its own, for a test.
use crate::*;
use std::sync::Arc;
type Wave = Arc<dyn Fn(f64) -> f32 + Send + Sync>;

#[derive(Clone)]
pub struct Try { def: &'static Def, set: Vec<f32>, steps: Vec<(usize, f64, f32)>, waves: Vec<(usize, f32, Wave)>, entries: Vec<(u32, Vec<(f32, Option<&'static Audio>)>)>, sound: Wave, trigger: Option<Wave>, note: Option<(f32, f64)>, glide_from: Option<f32>, without: Vec<usize>, others: Option<f64>, reused: bool, from: f64, bpm: f64 }
/// Everything that came out: one entry for each sample.
pub struct Heard { pub sound: Vec<f32>, pub control: Vec<f32>, pub shown: [f32; 8], pub finished: Option<usize>, start: f64, each: f64 }
pub fn assert_near(a: f32, b: f32) { assert!((a - b).abs() < 0.01, "{a} is not near {b}") }
/// One second of a 220 Hz tone that fades, called an A3.
pub fn test_sample() -> &'static Audio { static A: std::sync::OnceLock<Audio> = std::sync::OnceLock::new(); A.get_or_init(|| Audio { rate: 48000.0, root: 57.0, sound: (0..48000).map(|i| [(i as f32 / 48000.0 * 220.0 * TAU).sin() * (1.0 - i as f32 / 48000.0); 2]).collect() }) }

impl Try {
    /// Set up as its `test_with` says, with one entry in its list if it has one, and a held A3 if it takes notes.
    pub fn node(id: &str) -> Self {
        let def = NODES.iter().find(|n| n.id == id).expect("no such node");
        let mut t = Try { def, set: def.settings.iter().map(|s| (s.default)()).collect(), steps: vec![], waves: vec![], entries: vec![], sound: Arc::new(|_| 0.0), trigger: None, note: None, glide_from: None, without: vec![], others: None, reused: false, from: 0.0, bpm: 120.0 };
        if def.takes.contains(&"notes") { t.note = Some((57.0, f64::MAX)); }
        if !def.lists.is_empty() { t = t.entry(&[]); }
        for (k, v) in def.test_with { t = t.set(k, v()); }
        t
    }
    fn at(&self, id: &str) -> usize { self.def.settings.iter().position(|s| s.id == id).expect("no such setting") }
    pub fn set(&self, id: &str, x: f32) -> Self { let mut t = self.clone(); let i = t.at(id); t.set[i] = x; t }
    /// From this beat on.
    pub fn then(&self, beat: f64, id: &str, x: f32) -> Self { let mut t = self.clone(); let i = t.at(id); t.steps.push((i, beat, x)); t }
    /// A control or a sound connected to a setting. The amount is as it's written in the song: 7 semitones, or 2 for "x2".
    pub fn moves(&self, id: &str, amount: f32, f: impl Fn(f64) -> f32 + Send + Sync + 'static) -> Self { let mut t = self.clone(); let i = t.at(id); assert!(t.def.settings[i].unit.moved() != Moved::Never, "{id} can only be set"); t.waves.push((i, amount, Arc::new(f))); t }
    pub fn entry(&self, with: &[(&str, f32)]) -> Self {
        let mut t = self.clone(); let l = &t.def.lists[0]; if with.is_empty() { t.entries.clear(); }
        let row = l.each.iter().map(|s| (with.iter().find(|w| w.0 == s.id).map_or((s.default)(), |w| w.1), (s.unit == Unit::Sample).then(test_sample))).collect();
        t.entries.push((t.entries.len() as u32 + 1, row)); t
    }
    pub fn no_entries(&self) -> Self { let mut t = self.clone(); t.entries.clear(); t }
    pub fn sound(&self, x: f32) -> Self { self.wave(move |_| x) }
    /// The time is in seconds.
    pub fn wave(&self, f: impl Fn(f64) -> f32 + Send + Sync + 'static) -> Self { Try { sound: Arc::new(f), ..self.clone() } }
    pub fn trigger(&self, x: f32) -> Self { Try { trigger: Some(Arc::new(move |_| x)), ..self.clone() } }
    /// Holds a note for this many beats.
    pub fn note(&self, pitch: f32, beats: f64) -> Self { Try { note: Some((pitch, beats)), ..self.clone() } }
    /// The note slides from this one over its first 100 ms.
    pub fn glide_from(&self, pitch: f32) -> Self { Try { glide_from: Some(pitch), ..self.clone() } }
    /// Every recording a node takes is a test one, unless you take it away.
    pub fn no_sample(&self, id: &str) -> Self { let mut t = self.clone(); let i = t.at(id); t.without.push(i); t }
    /// Seven more notes start at this beat. Only the first one is heard.
    pub fn others_start(&self, beat: f64) -> Self { Try { others: Some(beat), ..self.clone() } }
    /// The voice has just played another note, with other settings.
    pub fn reused(&self) -> Self { Try { reused: true, ..self.clone() } }
    pub fn jump_to(&self, beat: f64) -> Self { Try { from: beat, ..self.clone() } }
    pub fn bpm(&self, bpm: f64) -> Self { Try { bpm, ..self.clone() } }
    pub fn play(&self, beats: f64) -> Heard {
        let mut n = (self.def.eight)(SampleRate(48000.0));
        if self.reused { let p = self.note.map_or(57.0, |n| n.0 + 19.0); let mut other = Try { note: Some((p, 0.4)), reused: false, ..self.clone() };
            for s in self.def.settings.iter().filter(|s| s.unit.moved() != Moved::Never) { other = other.then(0.2, s.id, (s.lo + s.hi) / 2.0); }
            other.run(&mut *n, 0.5); n.wipe(Which::ALL); }
        self.run(&mut *n, beats)
    }
    fn run(&self, n: &mut dyn Runner<8>, beats: f64) -> Heard {
        const R: f64 = 48000.0; let each = self.bpm / 60.0 / R; let blocks = (beats / each / BLOCK as f64).ceil() as usize; let mut last: Option<Vec<f32>> = None;
        let mut h = Heard { sound: vec![], control: vec![], shown: [0.0; 8], finished: None, start: self.from, each };
        let entries: Vec<(u32, Vec<Given<1>>)> = self.entries.iter().map(|(id, r)| (*id, r.iter().map(|(x, s)| Given { sample: *s, ..Given::still(*x) }).collect())).collect();
        // With `others`, the last voice plays from the start and the rest wait for theirs. It's the last that notices what the others use up.
        let me = if self.others.is_some() { 7 } else { 0 };
        let joins = |b: usize, v: usize| match self.others { Some(o) if v != me => (o / each / BLOCK as f64) as usize == b, _ => b == 0 };
        let since = |v: usize| match self.others { Some(o) if v != me => (o / each / BLOCK as f64).floor() * BLOCK as f64 * each, _ => 0.0 };
        let own = |v: usize| if self.others.is_some() { (7 - v) as f32 } else { 0.0 };
        for b in 0..blocks {
            let t = |i: usize| (b * BLOCK + i) as f64 / R; let done = (b * BLOCK) as f64 * each; let start = self.from + done; let stereo = |f: &Wave| std::array::from_fn(|i| Stereo::both(Wide::all(f(t(i)))));
            let mut step = vec![0; self.set.len()]; let mut base = self.set.clone();
            for (i, beat, x) in &self.steps { let k = ((beat - start) / each).ceil(); if k < BLOCK as f64 { base[*i] = *x; if k > 0.0 { step[*i] = k as usize; } } }
            let real = |i: usize, sec: f64| { let s = &self.def.settings[i]; let u = s.unit; if u.moved() == Moved::Never { return base[i]; } let add: f32 = self.waves.iter().filter(|w| w.0 == i).map(|w| u.amount(w.1) * w.2(sec)).sum(); if add == 0.0 { base[i] } else { u.from_scale(u.to_scale(base[i]) + add).clamp(s.lo, s.hi) } };
            let gain = |i: usize, x: f32| { let s = &self.def.settings[i]; if s.unit == Unit::Level { if x <= s.lo { 0.0 } else { 10f32.powf(x / 20.0) } } else { x } };
            let now: Vec<f32> = (0..base.len()).map(|i| gain(i, real(i, t(BLOCK - 1)))).collect(); let was = last.replace(now.clone()).unwrap_or(now.clone());
            let each_sample: Vec<Option<[Wide<8>; BLOCK]>> = (0..base.len()).map(|i| (self.def.settings[i].fast && self.waves.iter().any(|w| w.0 == i)).then(|| std::array::from_fn(|k| Wide::all(gain(i, real(i, t(k))))))).collect();
            let given: Vec<Given<8>> = (0..now.len()).map(|i| Given { from: Wide::all(was[i]), to: Wide::all(now[i]), step: step[i], each: each_sample[i].as_ref(), sample: (self.def.settings[i].unit == Unit::Sample && !self.without.contains(&i)).then(test_sample) }).collect();
            let trig = self.trigger.as_ref().map(stereo); let (pitch, long) = self.note.unwrap_or((60.0, 0.0)); let every = |f: &dyn Fn(usize) -> f32| Wide(std::array::from_fn(f));
            let slid = |b: usize| self.glide_from.map_or(0.0, |g| (g - pitch) * (1.0 - b as f32 / 150.0).max(0.0));
            let clock = |own: bool| Clock { beat: std::array::from_fn(|v| if own { done - since(v) } else { start }), each };
            let age = clock(self.note.is_some());
            let mut io = Io { sound: stereo(&self.sound), trigger: trig.as_ref(), control: Wide::ZERO, controls: [Wide::ZERO; BLOCK],
                note: Note { number: every(&|v| pitch + own(v)), pitch: Given { from: every(&|v| pitch + own(v) + slid(b)), to: every(&|v| pitch + own(v) + slid(b + 1)), ..Given::still(0.0) }.value(), velocity: Wide::all(0.8), held: Which(std::array::from_fn(|v| done >= since(v) && done - since(v) < long)), luck: every(&|v| if v == me { 0.5 } else { v as f32 / 9.0 }) },
                started: Which(std::array::from_fn(|v| self.note.is_some() && joins(b, v))), jumped: b == 0 && !self.reused, beats: (each * BLOCK as f64) as f32, age, song: clock(false), finished: Which::NONE,
                seed: std::array::from_fn(|v| mix(77 + v as u32, b as u32)), drawn: [0; 8], shown: h.shown };
            if self.others.is_some() { n.wipe(io.started); }
            n.go(&given, &entries, &mut io); h.shown = io.shown; if io.finished.0[me] && h.finished.is_none() { h.finished = Some(b * BLOCK); }
            for i in 0..BLOCK { h.sound.push(io.sound[i].left.0[me]); h.control.push(if self.def.fast { io.controls[i].0[me] } else { io.control.0[me] }); }
        }
        h
    }
    pub fn control_at_beat(&self, beat: f64) -> f32 { *self.play((beat - self.from).max(0.001)).control.last().unwrap() }
    pub fn level(&self) -> f32 { self.play(4.0).sound.last().unwrap().abs() }
}
impl Heard {
    fn part(&self, a: f64, b: f64) -> &[f32] { let i = |x: f64| (((x - self.start) / self.each) as usize).min(self.sound.len()); &self.sound[i(a)..i(b)] }
    /// How loud it is between two beats.
    pub fn loud(&self, a: f64, b: f64) -> f32 { let p = self.part(a, b); (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32).sqrt() }
    /// The pitch between two beats, from how often it crosses zero going up.
    pub fn hz(&self, a: f64, b: f64) -> f32 { let p = self.part(a, b); let up: Vec<usize> = (1..p.len()).filter(|i| p[i - 1] < 0.0 && p[*i] >= 0.0).collect(); 48000.0 * (up.len() - 1) as f32 / (up[up.len() - 1] - up[0]) as f32 }
}
