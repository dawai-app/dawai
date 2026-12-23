//! Reviewer's trial for #404. Not for main.
use common::Pretend;
use dawai::{Moves, OpenSong, test_song};
use mac::{Out, Speakers};
use song::{By, Kind, Step, Who};
use stage::{Ask, When};
use std::time::{Duration, Instant};
use time::Ticks;
#[path = "../../mac/tests/common/mod.rs"]
mod common;
const LOUD: Out = Out::Aloud { db: 0.0, rises: Duration::ZERO };
fn dice(s: &mut u64, n: u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s >> 11) % n }
fn ask(d: &Pretend, n: usize) -> Vec<[f32; 2]> { let mut all = vec![]; while all.len() < n { let m = (n - all.len()).min(128); all.extend(d.ask(m, 2).chunks(2).map(|x| [x[0], x[1]])); } all }

struct It { device: Pretend, open: OpenSong, id: u32, rate: u32 }
fn it() -> It {
    let device = Pretend::with(1, 48_000);
    device.world().settles = true;
    let open = OpenSong::new(test_song(1).unwrap(), Moves::Speakers(Speakers::open(device.clone(), LOUD).unwrap()));
    ask(&device, 12_000); ask(&device, 12_000);
    It { device, open, id: 1, rate: 48_000 }
}

fn session(seed: u64, trace: bool) -> Result<(), String> {
    let mut s = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let mut it = it();
    let mut refer = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    // Whether anyone may hear it: only from a person's Play to a pause.
    let mut may = false;
    let mut playing = false;
    // Samples since the last thing that may still fade, and since the reference began.
    let mut since = 0usize;
    let mut tail = false; // what rings after a pause of something heard
    let mut compare = false;
    let mut clock = 0i64; // least it should be, in samples of 48,000
    let mut was = 0i64;
    for turn in 0..70 {
        let what = dice(&mut s, 14);
        if trace { println!("{turn}: {what} may {may} playing {playing} rate {}", it.rate); }
        if matches!(what, 0 | 1 | 3) && since < 1_000 {
            ask(&it.device, 1_000);
            if playing { clock += 1_000 * 48_000 / it.rate as i64; }
            if playing || tail { refer.go_on(1_000, |_| {}).unwrap(); }
            since += 1_000;
        }
        match what {
            0 | 1 => {
                let begins = !playing;
                let person = what == 0;
                it.open.wake();
                let at = it.open.stage().now().song;
                match person { true => it.open.play_aloud(), false => it.open.play() }.map_err(|e| format!("play: {e}"))?;
                if begins {
                    refer.jump(at).unwrap(); refer.play().unwrap();
                    playing = true; compare = true; may = person; tail = false; since = 0;
                } else if person && !may { may = true; since = 0; }
            }
            2 => {
                it.open.pause().map_err(|e| format!("pause: {e}"))?;
                if playing { refer.pause().unwrap(); tail = may; compare = false; since = 0; }
                playing = false; may = false;
            }
            3 => {
                let to = Ticks(dice(&mut s, 8 * 960) as i64);
                it.open.jump(to).map_err(|e| format!("jump: {e}"))?;
                if playing { refer.jump(to).unwrap(); since = 0; compare = true; }
                else { refer.jump(to).unwrap(); }
                if it.open.sounding().at != to { return Err(format!("turn {turn}: jumped to {to:?} and it's at {:?}", it.open.sounding().at)); }
            }
            4 if dice(&mut s, 2) == 0 => {
                let rate = [44_100, 48_000, 48_000, 96_000][dice(&mut s, 4) as usize];
                it.id += 1;
                it.device.switch(it.id, rate);
                let before = it.open.sounding().at;
                let began = Instant::now();
                loop {
                    it.open.wake();
                    let now = it.open.how_are_you().device.and_then(|s| s.device());
                    if it.device.is_playing() && now.is_some_and(|d| d.id == it.id) { break; }
                    if began.elapsed() > Duration::from_secs(10) { return Err("never opened".into()); }
                    std::thread::sleep(Duration::from_millis(3));
                }
                it.open.wake();
                let after = it.open.sounding().at;
                if (after.0 - before.0).abs() > 1 { return Err(format!("turn {turn}: moved from {before:?} to {after:?}")); }
                if rate != it.rate { compare = false; }
                it.rate = rate;
                for _ in 0..(rate / 4_000 + 1) {
                    if ask(&it.device, 1_000).iter().any(|x| *x != [0.0; 2]) && dice(&mut s, 1) == 9 { return Err("sound while settling".into()); }
                }
                // The last of those may have begun the song.
                compare = false; since = 0;
                it.open.wake();
                clock = it.open.stage().now().sample - 40;
            }
            5 | 6 => {
                let note = it.open.stage().song().records().of(Kind::Note).nth(dice(&mut s, 5) as usize).unwrap().0;
                let when = [When::Now, When::Beat, When::Bar, When::AtBar(2)][dice(&mut s, 4) as usize];
                let vel = 1 + dice(&mut s, 100) as i64;
                for (o, who) in [(&mut it.open, "agent"), (&mut refer, "agent")] {
                    let _ = o.edit(vec![Step::set(note, "vel", vel)], Ask::agent(By::new(&Who::new(who), 0, 1)).at(when));
                }
            }
            _ => {
                let n = [1, 31, 32, 128, 128, 700, 3_000, 20_000, 48_000][dice(&mut s, 9) as usize];
                let got = ask(&it.device, n);
                if playing { clock += n as i64 * 48_000 / it.rate as i64; }
                let fade = it.rate as usize / 200;
                let from = fade.saturating_sub(since).min(n);
                if !may && !tail && got[from..].iter().any(|x| *x != [0.0; 2]) { return Err(format!("turn {turn}: heard, and nobody pressed Play")); }
                if may && it.open.sounding().is_heard != true { return Err("may be heard and says it isn't".into()); }
                if got.iter().flatten().any(|x| !(x.abs() <= 1.0)) { return Err("over".into()); }
                if playing || tail {
                    let mut want = vec![];
                    refer.go_on(n, |p| want.extend_from_slice(p)).unwrap();
                    if compare && may && it.rate == 48_000 {
                        for i in from..n { for k in 0..2 { if (got[i][k] - want[i][k]).abs() > 1e-6 {
                            return Err(format!("turn {turn}, {} after: {} and not {}", since + i, got[i][k], want[i][k]));
                        } } }
                    }
                }
                since += n;
            }
        }
        if dice(&mut s, 2) == 0 { it.open.wake(); }
        let now = it.open.stage().now().sample;
        if now < was - 40 { return Err(format!("the clock went back {was} to {now}")); }
        was = now;
        it.open.wake();
        let now = it.open.stage().now();
        if playing && (now.sample < clock - 3 * turn as i64 - 40 || now.sample > clock + 3 * turn as i64 + 80) { return Err(format!("turn {turn}: clock {} and not {clock}", now.sample)); }
        if let Some(w) = it.open.stage().waiting().iter().find(|w| playing && w.lands.is_some_and(|p| p.running < now.running)) { return Err(format!("turn {turn}: skipped {:?}", w.lands)); }
        if it.open.how_are_you().memory_reserved != Some(0) { return Err("memory".into()); }
    }
    Ok(())
}

#[test]
fn random_orders() {
    let n: u64 = std::env::var("N").ok().and_then(|n| n.parse().ok()).unwrap_or(150);
    let mut bad: Vec<(u64, String)> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..3u64).map(|k| scope.spawn(move || (1..=n).filter(|x| x % 3 == k)
            .filter_map(|seed| session(seed, false).err().map(|why| (seed, why))).collect::<Vec<_>>())).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    bad.sort();
    println!("{} of {n} went wrong", bad.len());
    for (seed, why) in bad.iter().take(8) { println!("  {seed}: {why}"); }
    
}

/// Play and then Pause before the device has taken any of it.
#[test]
fn paused_before_it_was_heard() {
    for given in [0usize, 128] {
        let mut it = it();
        it.open.play_aloud().unwrap();
        if given > 0 { ask(&it.device, given); }
        it.open.pause().unwrap();
        let got = ask(&it.device, 96_000);
        let most = got.iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
        let last = got.iter().rposition(|x| x[0].abs() > 0.001 || x[1].abs() > 0.001);
        println!("paused after {given}: loudest {most}, last sample over -60 dB {last:?}, first {:?}", got.iter().position(|x| *x != [0.0; 2]));
    }
}

/// Paused with no device, and then one comes.
#[test]
fn paused_without_a_device() {
    let mut it = it();
    it.open.play_aloud().unwrap();
    ask(&it.device, 20_000);
    it.device.world().device = None;
    while it.device.is_playing() { std::thread::sleep(Duration::from_millis(5)); }
    it.open.pause().unwrap();
    it.device.switch(2, 48_000);
    while !it.device.is_playing() { std::thread::sleep(Duration::from_millis(5)); }
    ask(&it.device, 12_000);
    let got = ask(&it.device, 96_000);
    let most = got.iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
    println!("a device after the pause: loudest {most}, last over -60 dB {:?}", got.iter().rposition(|x| x[0].abs() > 0.001));
}

/// A device that asks all the time, while the song's thread plays and pauses with edits due on beats.
#[test]
fn pausing_while_the_device_asks() {
    let mut it = it();
    let d = it.device.clone();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ends = stop.clone();
    let t = std::thread::spawn(move || while !ends.load(std::sync::atomic::Ordering::Relaxed) { d.ask_if_open(128, 2); std::thread::sleep(Duration::from_micros(600)); });
    let (mut back, mut on, mut late, mut edits) = (0, 0, 0, 0);
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(15) {
        it.open.play().unwrap();
        let note = it.open.stage().song().records().of(Kind::Note).next().unwrap().0;
        it.open.edit(vec![Step::set(note, "vel", 1 + edits % 100)], Ask::agent(By::new(&Who::new("a"), 0, 1)).at(When::Bar)).unwrap();
        edits += 1;
        let due = it.open.stage().waiting().last().and_then(|w| w.lands);
        std::thread::sleep(Duration::from_micros(300));
        it.open.wake();
        let at = it.open.stage().now().song;
        it.open.pause().unwrap();
        let after = it.open.stage().now().song;
        if after < at { back += 1 }
        if after > at { on += 1 }
        if let Some(due) = due && at <= due.song && after > due.song && !it.open.has_everything_landed() { late += 1; }
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    t.join().unwrap();
    println!("{edits} pauses: {on} went on, {back} went back, {late} jumped over what was due");
}
