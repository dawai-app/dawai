exec(open('/work/edit.py').read().split("m='crates/mac/'")[0])
m='crates/mac/'
sub(m+'src/callback.rs',[
("""use engine::Player;
""","""use engine::Player;
use kit::BLOCK;
"""),
("""/// On the Mac, a device that's just been opened can miss some sound in its first half second (#318). So""","""/// On the Mac, a device that's just been opened can miss some sound in its first half second, as memory is touched for
/// the first time on the audio thread, some of it the Mac's own (#318). So"""),
("""    settling: Option<Settling>,
}
""","""    settling: Option<Settling>,
    /// The song's first block, and how much of it hasn't been handed over. It's played during the silence, so whatever
    /// playing touches for the first time is touched then, on this thread, and not on the first beat.
    first: [[f32; 2]; BLOCK],
    kept: usize,
}
"""),
("""            settling: Some(settling),
""","""            settling: Some(settling),
            first: [[0.0; 2]; BLOCK],
            kept: 0,
"""),
("""        let song_plays = self.settling.is_none();
""","""        let song_plays = self.settling.is_none();
        if !song_plays && self.kept == 0 {
            self.player.fill(&mut self.first);
            self.kept = BLOCK;
        }
"""),
("""            self.player.fill(sound);
""","""            let kept = self.kept.min(sound.len());
            let (now, later) = sound.split_at_mut(kept);
            now.copy_from_slice(&self.first[BLOCK - self.kept..][..kept]);
            self.kept -= kept;
            self.player.fill(later);
"""),
])
sub(m+'src/keeper.rs',[
("""        self.start = remote.place();
""","""        // While it waited, only the first block was played, and nobody heard it.
        if !self.counts.is_waiting() {
            self.start = remote.place();
        }
"""),
])
sub(m+'tests/settles.rs',[
("""#[test]
fn each_fault_makes""","""/// However the first block, which was played during the silence, is cut up.
#[test]
fn the_song_is_exact_after_the_silence() {
    let mut song = vec![];
    let ready = make(48_000).unwrap();
    render(ready, Start::at(Ticks(960)), 20_000, |piece| song.extend_from_slice(piece)).unwrap();
    for samples in [1, 7, 31, 32, 33, 100, 513] {
        let it = opened(LOUD, 48_000);
        it.device.ask(12_000, 2);
        let mut heard = vec![];
        while heard.len() < 2_000 {
            heard.extend(it.device.ask(samples, 2).chunks(2).map(|x| [x[0], x[1]]));
        }
        // By then it's at its full level. Before that, the two sides still say where it is.
        assert!(heard[300..] == song[300..heard.len()], "{samples} at a time");
        for (i, (heard, song)) in heard.iter().zip(&song).enumerate().take(300) {
            let apart = (heard[0] * song[1] - heard[1] * song[0]).abs();
            assert!(apart < 1e-7, "{samples} at a time, sample {i}");
        }
    }
}

#[test]
fn its_nodes_have_run_before_the_song_begins() {
    let device = Pretend::with(1, 48_000);
    device.world().settles = true;
    let make: Make = Box::new(|rate| Ready::new(song(STOPS), rate));
    let counts = Arc::new(Counts::default());
    let mut keeper = Keeper::new(device.clone(), make, Start::at(Ticks(0)), LOUD, counts);
    keeper.look();
    assert!(device.ask(128, 2).iter().all(|x| *x == 0.0));
    assert_eq!(keeper.look(), State::Starting(A));
    assert_eq!(keeper.failed().len(), 1);
}

#[test]
fn each_fault_makes"""),
])
sub('plan/core.md',[("""The song then begins whole. Faults""","""Its first block is played during the silence and kept, so that what playing touches for the first time isn't touched on the first beat. The song then begins whole. Faults""")])
