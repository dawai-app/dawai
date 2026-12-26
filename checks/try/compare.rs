//! Throwaway: the new sampler against main's, sample for sample, with nothing new set.
use kit::*;
use nodes as _;
fn main() {
    let (mut dice, mut all) = (7u32, 0);
    let mut roll = |many: u32| { dice = kit::engine::mix(dice, 77); dice % many };
    for n in 0..1500 {
        let long = [40, 900, 5_000, 30_000][roll(4) as usize];
        let from = roll(long as u32) as usize;
        let loops = (roll(2) == 0).then(|| (from, from + 1 + roll((long - from) as u32) as usize));
        let audio = Audio { rate: [48_000.0, 44_100.0][roll(2) as usize], root: 57.0, beats: None, loops,
            sound: (0..long).map(|i| [(i as f32 * 12.9898).sin(), (i as f32 * 0.031).cos()]).collect() };
        let (tune, start) = ([0.0, -7.3, 19.4, 45.0][roll(4) as usize], [0.0, 0.0, 33.3, 97.0, 99.9][roll(5) as usize]);
        let entry = [("trim", [0.0, -7.7, 12.0][roll(3) as usize]), ("follow", roll(2) as f32), ("looping", roll(3) as f32), ("backwards", roll(2) as f32), ("start", [0.0, 22.2][roll(2) as usize]), ("end", [100.0, 71.3][roll(2) as usize]), ("loop_from", [0.0, 40.1][roll(2) as usize]), ("pan", [0.0, 60.0][roll(2) as usize])];
        let (key, partway) = (40.0 + roll(40) as f32, [0.0, 0.0, 0.37, 1.9][roll(4) as usize]);
        let level = [0.0, -13.0][roll(2) as usize];
        let [new, old] = ["sampler", "sampler_mid"].map(|id| {
            Try::node(id).no_entries().entry(&entry).recording(audio.clone()).set("tune", tune).set("start", start).set("level", level)
                .moves("tune", 5.0, |t| (t * 40.0).sin() as f32).note(key, 0.4).partway(partway).glides_from(50.0).play(0.7)
        });
        assert!(new.sound == old.sound && new.right == old.right && new.finished == old.finished && new.will_finish == old.will_finish,
            "{n}: {long} {loops:?} {tune} {start} {entry:?} {key} {partway}");
        all += new.sound.iter().filter(|x| **x != 0.0).count();
    }
    println!("MAIN AND NEW: 1500 set-ups the same to the last digit, {all} samples that weren't silent");
}
