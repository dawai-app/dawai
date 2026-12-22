//! Runs one node on its own, for a test.
use crate::*;
use std::sync::Arc;
type Wave = Arc<dyn Fn(f64) -> f32 + Send + Sync>;

#[derive(Clone)]
pub struct Try { def: &'static Def, set: Vec<f32>, steps: Vec<(usize, f64, f32)>, waves: Vec<(usize, f32, Wave)>, entries: Vec<(u32, Vec<(f32, Option<&'static Audio>)>)>, sound: Wave, trigger: Option<Wave>, note: Option<(f32, f64)>, from: f64, bpm: f64 }
/// Everything that came out: one entry for each sample.
pub struct Heard { pub sound: Vec<f32>, pub control: Vec<f32>, pub shown: [f32; 8], pub finished: Option<usize>, start: f64, each: f64 }
pub fn assert_near(a: f32, b: f32) { assert!((a - b).abs() < 0.01, "{a} is not near {b}") }
/// One second of a 220 Hz tone that fades, called an A3.
pub fn test_sample() -> &'static Audio { static A: std::sync::OnceLock<Audio> = std::sync::OnceLock::new(); A.get_or_init(|| Audio { rate: 48000.0, root: 57.0, sound: (0..48000).map(|i| [(i as f32 / 48000.0 * 220.0 * TAU).sin() * (1.0 - i as f32 / 48000.0); 2]).collect() }) }

impl Try {
    /// Set up as its `test_with` says, with one entry in its list if it has one, and a held A3 if it takes notes.
    pub fn node(id: &str) -> Self {
        let def = NODES.iter().find(|n| n.id == id).expect("no such node");
        let mut t = Try { def, set: def.settings.iter().map(|s| (s.default)()).collect(), steps: vec![], waves: vec![], entries: vec![], sound: Arc::new(|_| 0.0), trigger: None, note: None, from: 0.0, bpm: 120.0 };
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
    pub fn jump_to(&self, beat: f64) -> Self { Try { from: beat, ..self.clone() } }
    pub fn bpm(&self, bpm: f64) -> Self { Try { bpm, ..self.clone() } }
    pub fn play(&self, beats: f64) -> Heard {
        const R: f64 = 48000.0; let each = self.bpm / 60.0 / R; let blocks = (beats / each / BLOCK as f64).ceil() as usize;
        let mut n = (self.def.eight)(SampleRate(R as f32)); let mut last: Option<Vec<f32>> = None;
        let mut h = Heard { sound: vec![], control: vec![], shown: [0.0; 8], finished: None, start: self.from, each };
        let entries: Vec<(u32, Vec<Given<1>>)> = self.entries.iter().map(|(id, r)| (*id, r.iter().map(|(x, s)| Given { sample: *s, ..Given::still(*x) }).collect())).collect();
        for b in 0..blocks {
            let t = |i: usize| (b * BLOCK + i) as f64 / R; let done = (b * BLOCK) as f64 * each; let start = self.from + done; let stereo = |f: &Wave| std::array::from_fn(|i| Stereo::both(Wide::all(f(t(i)))));
            let mut step = vec![0; self.set.len()]; let mut base = self.set.clone();
            for (i, beat, x) in &self.steps { let k = ((beat - start) / each).ceil(); if k < BLOCK as f64 { base[*i] = *x; if k > 0.0 { step[*i] = k as usize; } } }
            let real = |i: usize, sec: f64| { let s = &self.def.settings[i]; let u = s.unit; if u.moved() == Moved::Never { return base[i]; } let add: f32 = self.waves.iter().filter(|w| w.0 == i).map(|w| u.amount(w.1) * w.2(sec)).sum(); if add == 0.0 { base[i] } else { u.from_scale(u.to_scale(base[i]) + add).clamp(s.lo, s.hi) } };
            let gain = |i: usize, x: f32| { let s = &self.def.settings[i]; if s.unit == Unit::Level { if x <= s.lo { 0.0 } else { 10f32.powf(x / 20.0) } } else { x } };
            let now: Vec<f32> = (0..base.len()).map(|i| gain(i, real(i, t(BLOCK - 1)))).collect(); let was = last.replace(now.clone()).unwrap_or(now.clone());
            let each_sample: Vec<Option<[Wide<8>; BLOCK]>> = (0..base.len()).map(|i| (self.def.settings[i].fast && self.waves.iter().any(|w| w.0 == i)).then(|| std::array::from_fn(|k| Wide::all(gain(i, real(i, t(k))))))).collect();
            let given: Vec<Given<8>> = (0..now.len()).map(|i| Given { from: Wide::all(was[i]), to: Wide::all(now[i]), step: step[i], each: each_sample[i].as_ref(), sample: None }).collect();
            let trig = self.trigger.as_ref().map(stereo); let (pitch, held) = self.note.map_or((60.0, false), |(p, l)| (p, done < l));
            let clock = |beat: f64| Clock { beat: [beat; 8], each };
            let mut io = Io { sound: stereo(&self.sound), trigger: trig.as_ref(), control: Wide::ZERO, controls: [Wide::ZERO; BLOCK], note: Note { pitch: Given::still(pitch).value(), velocity: Wide::all(0.8), held: Which([held; 8]), luck: Wide::all(0.5) },
                started: Which([b == 0; 8]), beats: (each * BLOCK as f64) as f32, age: clock(if self.note.is_some() { done } else { start }), song: clock(start), finished: Which::NONE, seed: std::array::from_fn(|v| 77 + v as u32), drawn: (b * 256) as u32, shown: h.shown };
            n.go(&given, &entries, &mut io); h.shown = io.shown; if io.finished.0[0] && h.finished.is_none() { h.finished = Some(b * BLOCK); }
            for i in 0..BLOCK { h.sound.push(io.sound[i].left.0[0]); h.control.push(if self.def.fast { io.controls[i].0[0] } else { io.control.0[0] }); }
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
