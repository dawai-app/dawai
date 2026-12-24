def sub(p,*ab):
    s=open(p).read()
    for a,b in ab:
        assert s.count(a)==1,(p,a,s.count(a)); s=s.replace(a,b)
    open(p,'w').write(s)
sub('crates/mac/src/keeper.rs',("self.counts.quiet() >= RESTS","self.counts.quiet() >= self.rests"),
("    rest: Arc<Rest>,\n    /// It was closed","    rest: Arc<Rest>,\n    /// A minute, unless a test says otherwise.\n    pub rests: Duration,\n    /// It was closed"),
("            rest,\n            resting: false,","            rest,\n            rests: RESTS,\n            resting: false,"))
sub('crates/mac/src/speakers.rs',("""    pub fn open<D: Devices + Send + 'static>(devices: D, out: Out) -> Result<Speakers, String> {
""","""    pub fn open<D: Devices + Send + 'static>(devices: D, out: Out) -> Result<Speakers, String> {
        Speakers::open_until(devices, out, None)
    }

    /// The same, and for a test it's closed this long after the last sound of a paused song, and not after a minute.
    pub fn open_until<D: Devices + Send + 'static>(
        devices: D,
        out: Out,
        rests: Option<Duration>,
    ) -> Result<Speakers, String> {
"""),
("            let _ = gives.send(hands);\n","            keeper.rests = rests.unwrap_or(keeper.rests);\n            let _ = gives.send(hands);\n"))
sub('crates/mac/tests/common/mod.rs',("    keeper: Keeper<Pretend>,","    pub keeper: Keeper<Pretend>,"))
sub('crates/mac/tests/instant.rs',
("""    // While a song is on it stays open, however long.
    assert!(seconds(&mut it, 100));
    // This one goes on sounding after it's paused, so it's never closed.
    it.song.hands.rest();
    assert!(seconds(&mut it, 100));""","""    // While a song is on it stays open, however long.
    it.song.keeper.rests = SOON;
    assert!(seconds(&mut it, 5));
    // This one goes on sounding after it's paused, so it's never closed.
    it.song.hands.rest();
    assert!(seconds(&mut it, 5));"""),
("fn a_silent_song_keeps_it_open_until_a_minute_after_its_paused() {\n    let mut it = open(LOUD);\n","fn a_silent_song_keeps_it_open_until_a_while_after_its_paused() {\n    let mut it = open(LOUD);\n    it.song.keeper.rests = SOON;\n"),
("for second in 0..200 {","for second in 0..5 {"),
("    for second in 0..59 {\n        it.ask(RATE as usize);\n        it.song.look_after();\n        assert!(it.device.is_playing(), \"{second} s after pausing\");\n    }\n","    it.ask(RATE as usize);\n    it.song.look_after();\n    assert!(it.device.is_playing(), \"a second after pausing\");\n"),
("    it.ask(61 * RATE as usize);\n","    it.song.keeper.rests = SOON;\n    it.ask(3 * RATE as usize);\n"),
("struct Open {","/// Closing after a minute of a song would be a minute's work, so most tests close after this.\nconst SOON: std::time::Duration = std::time::Duration::from_secs(2);\n\nstruct Open {"))
p='crates/dawai/tests/speakers.rs'
s=open(p).read()
i=s.index("/// The device would otherwise be kept awake"); j=s.index("#[test]",s.index("fn a_minute_after_a_pause"))
j=s.rfind("}\n",0,j)+2
s=s[:i]+'''/// How much silence the device is given before it's closed. It's only looked at now and then, so that can be more than it was
/// left open for, and never less.
fn until_its_closed(device: &Pretend) -> usize {
    let (began, mut silence) = (Instant::now(), 0);
    while let Some(sound) = device.ask_if_open(4_800, 2) {
        assert!(began.elapsed() < Duration::from_secs(20), "it's never closed");
        silence += sound.len() / 2;
    }
    silence
}

/// The device would otherwise be kept awake for as long as dawai is open.
#[test]
fn a_minute_after_the_last_sound_the_device_is_closed() {
    let (device, mut open) = open(LOUD);
    // Half a second has gone by already.
    let silence = until_its_closed(&device);
    assert!(silence > 59 * RATE as usize, "after {silence} samples");
    until("it says so", || {
        matches!(open.how_are_you().device, Some(State::Resting(_)))
    });
}

/// With two seconds here, because a minute of a song takes a while to work out.
#[test]
fn some_time_after_a_pause_the_device_is_closed_and_play_opens_it_again() {
    let song = rendered();
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let two = Some(Duration::from_secs(2));
    let moves = Speakers::open_until(device.clone(), LOUD, two).unwrap();
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Speakers(moves));
    open.play_aloud().unwrap();
    ask(&device, 17_000);
    open.pause().unwrap();
    let silence = until_its_closed(&device);
    assert!(silence >= 2 * RATE as usize, "after {silence} samples");
    open.jump(Ticks(0)).unwrap();
    open.play_aloud().unwrap();
    until("it's open again", || device.is_playing());
    assert!(silent(&ask(&device, 12_000)), "until it runs evenly");
    assert!(ask(&device, 5_000)[..] == song[..5_000]);
}
'''+s[j:]
open(p,'w').write(s)
