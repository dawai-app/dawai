
/// A throwaway try of #1354.
#[test]
fn slow_try() {
    for many in [40, 100] {
        let files = Files::new();
        let mut desk = Desk::default();
        let track = desk.track("Pad");
        for n in 0..many { files.make(&format!("{n}.wav")); }
        let (go, waits) = channel::<()>();
        let find = files.find();
        let slow: Find = Box::new(move |file| { let _ = waits.recv(); find(file) });
        let owner = open(desk.song, LOTS, slow);
        owner.ask(|song| { song.play().unwrap(); song.go_on(100, |_| {}).unwrap(); }).unwrap();
        let mut longest = Duration::ZERO;
        let mut all = Duration::ZERO;
        let mut edit = |step: Step| {
            let since = Instant::now();
            owner.ask(move |song| { song.edit(vec![step], Ask::person(by())).unwrap(); }).unwrap();
            longest = longest.max(since.elapsed());
            all += since.elapsed();
        };
        for n in 0..many {
            let [take, node] = owner.ask(|song| song.make_steps(|song| [Kind::Sample, Kind::Node].map(|k| song.new_id(k)))).unwrap();
            let file = format!("{n}.wav");
            edit(Step::make(take, vec![("name", "Take".into()), ("file", file.as_str().into()), ("rate", 48_000i64.into()), ("frames", 48_000i64.into()), ("channels", 2i64.into())]));
            edit(Step::make(node, vec![("in", track.into()), ("is", "grains".into()), ("name", "Grains".into()), ("on", true.into()), ("set.sample", take.into())]));
            edit(Step::set(node, "name", "Other"));
        }
        println!("=== {many} recordings: an edit took {longest:.1?} at most, {all:.1?} for all");
        let mut pause: Vec<Duration> = vec![];
        for _ in 0..20 {
            sleep(Duration::from_millis(20));
            // An edit just before it, so there's something to look for.
            let tempo = 90.0 + pause.len() as f64;
            let _ = owner.ask(move |song| song.edit(vec![Step::set(Id::new(Kind::Tempo, 1), "bpm", tempo)], Ask::person(by())).map(|_| ())).unwrap();
            let since = Instant::now();
            owner.ask(|song| song.pause().unwrap()).unwrap();
            pause.push(since.elapsed());
            owner.ask(|song| song.play().unwrap()).unwrap();
        }
        pause.sort();
        println!("=== {many}: a Pause just after an edit waited {:.1?} usually, {:.1?} at most", pause[10], pause[19]);
        let waits = owner.ask(|song| song.stage().waiting().len()).unwrap();
        for _ in 0..many { go.send(()).unwrap(); }
        let since = Instant::now();
        let mut most = Duration::ZERO;
        while !owner.ask(|song| song.has_everything_landed()).unwrap() {
            let asked = Instant::now();
            owner.ask(|song| song.pause().unwrap()).unwrap();
            most = most.max(asked.elapsed());
            owner.ask(|song| song.play().unwrap()).unwrap();
            assert!(since.elapsed() < Duration::from_secs(120), "it never lands");
            sleep(Duration::from_millis(1));
        }
        println!("=== {many}: {waits} waited, all landed {:.1?} after the disk went on, and a Pause waited {most:.1?} at most", since.elapsed());
    }
}
