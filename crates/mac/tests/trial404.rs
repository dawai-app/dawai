//! Reviewer's trial for #404. Not for main.
mod common;
use common::*;
use engine::*;
use mac::*;
use std::sync::Arc;
use time::*;
const RATE: u32 = 48_000;
const LOUD: Out = Out::Aloud { db: 0.0, rises: std::time::Duration::ZERO };

static TURNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
struct V { sound: Vec<[f32; 2]>, at: usize, gain: f32, aloud: bool, }
fn dice(s: &mut u64, n: u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s >> 11) % n }

fn session(seed: u64, quick: bool, trace: bool) -> Result<(), String> {
    let mut s = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let counts = Arc::new(Counts::default());
    let mut song = Song::new(device.clone(), make, Start::at(Ticks(0)), LOUD, counts.clone());
    song.look_after();
    device.ask(12_000, 2);
    device.ask(12_000, 2);
    let mut now: Option<V> = None;
    let mut fades: Vec<V> = vec![];
    let mut waits: Vec<V> = vec![];
    let mut heards: Vec<Heard> = vec![];
    let mut level = 1.0f32;
    let mut id = 1;
    let step = 1.0 / 240.0;
    let mut begun = 0usize;
    for turn in 0..60 {
        TURNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        match dice(&mut s, 10) {
            0..=3 => {
                let many = if quick { 1 + dice(&mut s, 3) } else { 1 };
                for _ in 0..many {
                    let beat = dice(&mut s, 500) as i64;
                    let fault = if dice(&mut s, 4) == 0 { TOO_LOUD } else { 0.0 };
                    let aloud = dice(&mut s, 3) > 0;
                    let start = Start::at(Ticks(beat * TICKS_PER_QUARTER));
                    let mut sound = vec![];
                    render(Ready::new(common::song(fault), RATE).unwrap(), start, 60_000, |p| sound.extend_from_slice(p)).unwrap();
                    let (player, _) = Player::new(Ready::new(common::song(fault), RATE).unwrap(), start).unwrap();
                    heards.push(song.hands.play(player, RATE, aloud).unwrap());
                    if trace { println!("  {turn}: play {beat} aloud {aloud} fault {fault}"); }
                    waits.push(V { sound, at: 0, gain: aloud as u8 as f32, aloud });
                }
            }
            4 => if let Some(h) = heards.last() {
                h.let_it_be_heard();
                if trace { println!("{turn}: let be heard"); }
                if let Some(v) = waits.last_mut().or(now.as_mut()) { v.aloud = true; }
            },
            5 if dice(&mut s, 3) == 0 => {
                id += 1;
                device.switch(id, RATE);
                song.look_after();
                if trace { println!("{turn}: device {id}"); }
                // While it settles, something can be handed over between callbacks.
                level = 0.0;
                fades.clear();
                for _ in 0..12 {
                    if device.ask(1_000, 2).iter().any(|x| *x != 0.0) { return Err(format!("sound while settling, turn {turn}")); }
                }
                // The callback that ends the settling is one of its own, and fades in.
                let got = device.ask(240, 2);
                if let Some(v) = &mut now { v.at += 240; begun += 240; v.gain = if v.aloud { 1.0 } else { v.gain }; if !v.aloud && got.iter().any(|x| *x != 0.0) { return Err("muted one heard on a new device".into()); } }
                level = 1.0;
                continue;
            }
            _ => {}
        }
        // What the device asks for.
        let much = [1, 7, 31, 32, 64, 128, 128, 200, 512, 700, 1_500][dice(&mut s, 11) as usize];
        if let Some(new) = waits.pop() {
            waits.clear();
            if let Some(old) = now.take().filter(|v| v.at > 0 && v.gain > 0.0) { fades.push(old); }
            now = Some(new);
            if fades.len() > 1 { return Ok(()); }
            begun = 0;
            if level == 0.0 { level = 1.0; fades.clear(); }
        }
        if trace { println!("{turn}: ask {much}, level {level}, fades {}, now gain {:?}", fades.len(), now.as_ref().map(|v| (v.gain, v.aloud))); }
        let got = device.ask(much, 2);
        for i in 0..much {
            let mut want = [0.0f32; 2];
            if let Some(v) = &mut now {
                if v.at >= v.sound.len() { return Ok(()); }
                v.gain = if v.aloud { (v.gain + step).min(1.0) } else { (v.gain - step).max(0.0) };
                for k in 0..2 { want[k] += v.sound[v.at][k] * v.gain; }
                v.at += 1;
                level = (level + step).min(1.0);
            }
            for v in &mut fades {
                if v.at >= v.sound.len() { return Ok(()); }
                v.gain = (v.gain - step).max(0.0);
                for k in 0..2 { want[k] += v.sound[v.at][k] * v.gain; }
                v.at += 1;
            }
            for k in 0..2 {
                let x = got[2 * i + k];
                let w = want[k].clamp(-1.0, 1.0) * level;
                if !(x.abs() <= 1.0) { return Err(format!("over full scale: {x}")); }
                // Near nothing, a thousand times a rounding shows.
                if (x - w).abs() > 0.01 {
                    return Err(format!("turn {turn}, sample {i} of {much}, side {k}: {x}, should be {w}, {} fade", fades.len()));
                }
            }
        }
        fades.retain(|v| v.gain > 0.0);
        begun += if now.is_some() { much } else { 0 };
        if let (Some(h), Some(_)) = (heards.last(), &now) && h.samples() != begun as i64 {
            return Err(format!("turn {turn}: heard {} and not {begun}", h.samples()));
        }
        if counts.numbers().memory != Some(0) { return Err("memory".into()); }
        if dice(&mut s, 3) == 0 { song.hands.tidy(); }
    }
    Ok(())
}

fn many(quick: bool) {
    let n: u64 = std::env::var("N").ok().and_then(|n| n.parse().ok()).unwrap_or(1_500);
    let mut bad = vec![];
    for seed in 1..=n { if let Err(why) = session(seed, quick, false) { bad.push((seed, why)); } }
    println!("{} of {n} went wrong", bad.len());
 println!("{TURNS:?} turns");
    println!("  of those, {} with more than one fading", bad.iter().filter(|b| !b.1.ends_with(" 0 fade") && !b.1.ends_with(" 1 fade")).count());
    bad.sort_by_key(|b| !(b.1.ends_with(" 0 fade") || b.1.ends_with(" 1 fade")));
    for (seed, why) in bad.iter().take(5) { println!("  {seed}: {why}"); }
    if let Some((seed, _)) = bad.first() { let _ = session(*seed, quick, true); }
}
#[test]
fn one_at_a_time() { many(false) }
#[test]
fn several_at_once() { many(true) }
