//! Reviewer's trial for #421. Not for main. The same session on a device that's heard and on a muted one, beside a model.
mod common;
use common::*;
use engine::*;
use mac::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use time::*;
const RATE: u32 = 48_000;
const OUT: Out = Out { db: -24.0, rises: Duration::ZERO, eases: Duration::from_secs(1), muted: false };
static RISES: AtomicU64 = AtomicU64::new(0);
static ENDED: AtomicU64 = AtomicU64::new(0);
static ASKED: AtomicU64 = AtomicU64::new(0);

fn dice(s: &mut u64, n: u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s >> 11) % n }

struct Real { device: Pretend, counts: Arc<Counts>, song: Song, heards: Vec<Heard> }
fn real(out: Out) -> Real {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let counts = Arc::new(Counts::default());
    let mut song = Song::new(device.clone(), make, Start::at(Ticks(0)), out, counts.clone());
    song.look_after();
    device.ask(12_000, 2);
    device.ask(12_000, 2);
    Real { device, counts, song, heards: vec![] }
}

struct V { sound: Vec<[f32; 2]>, at: usize, gain: f32, aloud: bool }
struct Model { now: Option<V>, fades: Vec<V>, waits: Vec<V>, level: f32, id: u32, known: Option<u32>, way: f64, tenths: [f32; 20], would: f32 }

impl Model {
    /// What an unmuted device should get. None if a rendered song has run out.
    fn ask(&mut self, much: usize) -> Option<Vec<[f32; 2]>> {
        while !self.waits.is_empty() {
            let must = self.now.as_ref().is_some_and(|v| v.at > 0 && v.gain > 0.0);
            if must && !self.fades.is_empty() { break; }
            let new = self.waits.remove(0);
            if let Some(old) = self.now.replace(new) && must { self.fades.push(old); }
        }
        let (step, most) = (1.0 / 240.0, 10f32.powf(-24.0 / 20.0));
        let mut all = vec![];
        for _ in 0..much {
            let mut sum = [0f32; 2];
            let Some(v) = &mut self.now else { all.push(sum); continue };
            v.gain = if v.aloud { (v.gain + step).min(1.0) } else { (v.gain - step).max(0.0) };
            let place = v.at;
            let x = *v.sound.get(v.at)?;
            for k in 0..2 { sum[k] += x[k] * v.gain; }
            v.at += 1;
            for v in &mut self.fades {
                v.gain = (v.gain - step).max(0.0);
                let x = *v.sound.get(v.at)?;
                for k in 0..2 { sum[k] += x[k] * v.gain; }
                v.at += 1;
            }
            self.level = (self.level + most * step).min(most);
            let whole = sum.map(|x| x.clamp(-1.0, 1.0));
            let mut rise = 1.0;
            if whole.iter().any(|x| x.abs() > 0.000_01) {
                if self.known != Some(self.id) { (self.known, self.way) = (Some(self.id), 0.0); RISES.fetch_add(1, Relaxed); }
                if self.way < 1.0 {
                    rise = 10f32.powf(self.way as f32 - 1.0);
                    self.way += 1.0 / 48_000.0;
                    if self.way >= 1.0 { ENDED.fetch_add(1, Relaxed); }
                }
            }
            let given = whole.map(|x| x * self.level * rise);
            if place == 0 { self.tenths = [0.0; 20]; }
            let loud = given[0].abs().max(given[1].abs());
            if let Some(t) = self.tenths.get_mut(place / 4_800) { *t = t.max(loud); }
            self.would = self.would.max(loud);
            all.push(given);
        }
        self.fades.retain(|v| v.gain > 0.0);
        Some(all)
    }
}

fn session(seed: u64) -> Result<(), String> {
    let mut s = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let mut heard = real(OUT);
    let mut muted = real(Out { muted: true, ..OUT });
    let most = 10f32.powf(-24.0 / 20.0);
    let mut m = Model { now: None, fades: vec![], waits: vec![], level: most, id: 1, known: None, way: 0.0, tenths: [0.0; 20], would: 0.0 };
    for turn in 0..40 {
        let mut much = [1, 31, 64, 128, 128, 512, 700, 3_000, 9_000, 20_000][dice(&mut s, 10) as usize];
        match dice(&mut s, 10) {
            0..=3 => {
                let beat = dice(&mut s, 500) as i64;
                let fault = if dice(&mut s, 5) == 0 { TOO_LOUD } else { 0.0 };
                let silent = dice(&mut s, 5) == 0;
                let aloud = dice(&mut s, 3) > 0;
                let start = Start::at(Ticks(beat * TICKS_PER_QUARTER));
                let ready = || { let mut plan = common::song(fault); if silent { plan.tracks[0].nodes[0].on = false; } Ready::new(plan, RATE).unwrap() };
                let mut sound = vec![];
                render(ready(), start, 70_000, |p| sound.extend_from_slice(p)).unwrap();
                for r in [&mut heard, &mut muted] {
                    let (player, _) = Player::new(ready(), start).unwrap();
                    r.heards.push(r.song.hands.play(player, RATE, aloud).unwrap());
                }
                m.waits.push(V { sound, at: 0, gain: aloud as u8 as f32, aloud });
            }
            4 => for r in [&heard, &muted] { if let Some(h) = r.heards.last() {
                h.let_it_be_heard();
                if let Some(v) = m.waits.last_mut().or(m.now.as_mut()) { v.aloud = true; }
            } },
            5 => {
                // Another one, or the same one again, as after it was closed.
                let id = if dice(&mut s, 2) == 0 { m.id + 1 } else { m.id };
                for r in [&mut heard, &mut muted] {
                    r.device.world().device = None;
                    r.song.look_after();
                    r.device.switch(id, RATE);
                    r.song.look_after();
                    for _ in 0..12 { if r.device.ask(1_000, 2).iter().any(|x| *x != 0.0) { return Err(format!("turn {turn}: sound while it settles")); } }
                }
                m.id = id;
                m.fades.clear();
                let new = !m.waits.is_empty();
                while !m.waits.is_empty() { m.now = Some(m.waits.remove(0)); }
                let goes_on = !new && m.now.as_ref().is_some_and(|v| v.at > 0);
                m.level = if goes_on { 0.0 } else { most };
                much = 240;
            }
            _ => {}
        }
        let Some(want) = m.ask(much) else { return Ok(()) };
        ASKED.fetch_add(much as u64, Relaxed);
        let got = heard.device.ask(much, 2);
        for (i, w) in want.iter().enumerate() { for k in 0..2 {
            let x = got[2 * i + k];
            if !(x.abs() <= most) { return Err(format!("turn {turn}: {x} is over the level")); }
            if (x - w[k]).abs() > 0.001 { return Err(format!("turn {turn}, sample {i} of {much}, side {k}: {x}, should be {}, way {}", w[k], m.way)); }
        } }
        if muted.device.ask(much, 2).iter().any(|x| x.to_bits() != 0) { return Err(format!("turn {turn}: the muted device got something")); }
        let (h, q) = (heard.counts.numbers(), muted.counts.numbers());
        if (h.would, h.after_play, h.song) != (q.would, q.after_play, q.song) { return Err(format!("turn {turn}: measured differently when muted")); }
        if h.would != h.out || q.out != 0.0 { return Err(format!("turn {turn}: would {}, out {}, muted out {}", h.would, h.out, q.out)); }
        if (h.would - m.would).abs() > 0.001 { return Err(format!("turn {turn}: loudest {} and not {}", h.would, m.would)); }
        for i in 0..20 { if (h.after_play[i] - m.tenths[i]).abs() > 0.001 { return Err(format!("turn {turn}: tenth {i} is {} and not {}", h.after_play[i], m.tenths[i])); } }
        if h.memory != Some(0) || q.memory != Some(0) { return Err("memory".into()); }
        for r in [&mut heard, &mut muted] { r.song.hands.tidy(); }
    }
    Ok(())
}

#[test]
fn the_rise() {
    let n: u64 = std::env::var("N").ok().and_then(|n| n.parse().ok()).unwrap_or(400);
    let mut bad: Vec<(u64, String)> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..2u64).map(|k| scope.spawn(move || (1..=n).filter(|x| x % 2 == k)
            .filter_map(|seed| session(seed).err().map(|why| (seed, why))).collect::<Vec<_>>())).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    bad.sort();
    println!("{} of {n} went wrong. {ASKED:?} samples, {RISES:?} rises begun, {ENDED:?} ended", bad.len());
    for (seed, why) in bad.iter().take(8) { println!("  {seed}: {why}"); }
}
