def rep(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:70])
        s=s.replace(a,b)
    open(p,'w').write(s)
s=open('app/link/dawai.test.ts').read()
i=s.index('test("another song is opened'); j=s.index('});\n\n',i)+5
s=s[:i]+'''test("another song is opened: it's shown, what was asked for in the last one is gone, and dawai hasn't restarted", async () => {
  const { pretend, time, dawai, shown, state } = await start({ holding: true, started: "run 1" }), old = dawai.edit(set(50));
  pretend.restart(SONG);
  await time.pass(300);
  const { songs, restarted } = dawai.known();
  assert.deepEqual([await outcome(old), state(), shown(), songs, restarted], ["gone", "on", [44], 1, 0]);
});

'''+s[j:]
open('app/link/dawai.test.ts','w').write(s)
rep('crates/dawai/tests/together.rs',[('mod agent;\n','mod agent;\n#[path = "together/songs.rs"]\nmod songs;\n')])
# link
rep('crates/link/tests/common/mod.rs',[
('    pub levels: Vec<(Id, [f32; 2])>,\n}','    pub levels: Vec<(Id, [f32; 2])>,\n    pub run: u64,\n}'),
('                levels: vec![],\n','                levels: vec![],\n                run: 0,\n'),
('''        &self.stage
    }
    fn new_id''','''        &self.stage
    }
    fn run(&self) -> u64 {
        self.run
    }
    fn new_id'''),
])
s=open('crates/link/tests/windows.rs').read()
s+='''
/// Whatever a window asked for was about the last one, also if it only gets here now.
#[test]
fn another_song_sends_every_window_away_and_the_next_has_all_of_it() {
    let desk = Desk::new();
    let mut one = desk.window();
    let (hello, _) = one.greet(SECRET, None);
    let ask = one.asks(adds(16));
    one.until(ask);
    // It asks for something just as another song is opened.
    desk.does(|program| {
        program.stage = Stage::new(Song::new(common::song_tests::nodes()), 48_000.0);
        program.run = 1;
    });
    one.asks(adds(32));
    while one.hear().is_some() {}

    let back = json!({"run": hello["run"], "window": hello["window"], "answered": 1});
    let (again, whole) = desk.window().greet(SECRET, Some(back));
    assert_eq!(again["started"], hello["started"]);
    assert_ne!(again["run"], hello["run"]);
    assert_eq!((again.get("back"), &whole["number"]), (None, &json!(0)));
    assert_eq!(whole["answers"], json!([]));
    let tempos = whole["song"].as_array().unwrap().iter();
    assert_eq!(tempos.filter(|one| one.get("bpm").is_some()).count(), 1);
}
'''
open('crates/link/tests/windows.rs','w').write(s)
# tools/mcp
rep('crates/tools/src/mcp/tests.rs',[
('''    holds: Arc<AtomicUsize>,
}

type''','''    holds: Arc<AtomicUsize>,
    run: u64,
    other: Option<crate::OtherSong>,
}

type'''),
('''        holds: Arc::default(),
    }));''','''        holds: Arc::default(),
        run: 0,
        other: None,
    }));'''),
('''    fn keep_seen(&mut self, who: &Who, seen: Seen) {
        self.seen.insert(who.clone(), seen);
    }
''','''    fn keep_seen(&mut self, who: &Who, seen: Seen) {
        self.seen.insert(who.clone(), seen);
    }

    fn run(&self) -> u64 {
        self.run
    }

    fn other_song(&mut self, _: &Who) -> Option<crate::OtherSong> {
        self.other.take()
    }
'''),
('''        rings.rings(newest.map_or(0, |change| change.number));''','''        rings.rings(song.run << 40 | newest.map_or(0, |change| change.number));'''),
])
s=open('crates/tools/src/mcp/tests.rs').read()
s+='''
impl Stand {
    /// Someone opens another song, which is empty.
    fn opens_another(&mut self) {
        self.stage = Stage::new(Song::new(Arc::new(Nodes::default())), 48_000.0);
        self.seen.clear();
        self.run += 1;
        self.other = Some(crate::OtherSong {
            by: "Fern".into(),
            before: "Rain".into(),
            now: "Snow".into(),
        });
    }
}

const OPENED: &str = "Fern has opened another song, \\"Snow\\". Your edits are all in \\"Rain\\", but a cue of yours that was still waiting there is gone. ";

/// Once, and before it can change anything there.
#[test]
fn an_agent_is_told_that_another_song_is_open() {
    let (desk, stand) = desk();
    let me = |more: Value| {
        let mut fields = json!({"me": "Juniper"});
        fields.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        fields
    };
    look(&desk, me(json!({})));
    stand.lock().unwrap().opens_another();
    let steps = json!({"steps": [{"set": {"song.tempo": 124}}]});
    let (text, is_error) = call(&desk, "edit", me(steps));
    assert!(is_error && text.starts_with(OPENED), "{text}");
    assert_eq!(stand.lock().unwrap().stage.song().since(0).count(), 0);
    let (text, _) = look(&desk, me(json!({})));
    assert!(!text.contains("another song"), "{text}");

    stand.lock().unwrap().opens_another();
    let (text, is_error) = look(&desk, me(json!({})));
    assert!(!is_error && text.contains(OPENED), "{text}");
}

#[test]
fn a_look_that_waits_ends_when_another_song_is_opened() {
    let (desk, stand) = desk();
    look(&desk, json!({"me": "Juniper"}));
    let began = Instant::now();
    let (text, is_error) = thread::scope(|scope| {
        let waits = scope.spawn(|| look(&desk, json!({"me": "Juniper", "wait": 50})));
        thread::sleep(Duration::from_millis(200));
        stand.lock().unwrap().opens_another();
        (desk.ask)(Box::new(|_| {})).unwrap(); // which rings
        waits.join().unwrap()
    });
    assert!(began.elapsed() < Duration::from_secs(20));
    // It may only have begun to wait after that. Then it's told before what it looks at.
    assert!(text.contains(OPENED), "{is_error}: {text}");
}
'''
open('crates/tools/src/mcp/tests.rs','w').write(s)
s=open('crates/tools/src/mcp/tests/slow.rs').read()
s+='''
#[test]
fn an_edit_that_was_slow_never_lands_in_another_song() {
    let held = Held::new();
    let cut = json!([{"set": {"break.slices": "hits"}}]);
    let (text, is_error, _) = held.meanwhile(cut, None, |held| {
        held.stand.lock().unwrap().opens_another();
    });
    assert!(is_error && text.starts_with(OPENED), "{text}");
    let stand = held.stand.lock().unwrap();
    assert_eq!(stand.stage.song().since(0).count(), 0);
}
'''
open('crates/tools/src/mcp/tests/slow.rs','w').write(s)
s=open('crates/song/tests/saving/real.rs').read()
s+='''
/// Whatever the folder it came from has in it, only recordings are copied, and it's whole before it has its name.
#[test]
fn a_copy_has_the_song_and_its_recordings_and_no_history() {
    let place = Place::new();
    let mut opened = make(&place.song(), all_nodes()).unwrap();
    let mut add = |name: &str, text: &str| {
        let file = opened.samples.add(text.as_bytes(), Ending::Wav).unwrap();
        let id = opened.song.new_id(Kind::Sample);
        let fields = [
            ("name", name.into()),
            ("file", file.as_str().into()),
            ("rate", 48_000i64.into()),
            ("frames", 480i64.into()),
            ("channels", 1i64.into()),
        ];
        let made = opened.song.edit(vec![Step::make(id, fields)], by("person"));
        made.unwrap();
        file
    };
    let (kick, gone) = (add("Kick", "a kick"), add("Gone", "a snare"));
    let samples = place.song().join("samples");
    fs::remove_file(samples.join(&gone)).unwrap();
    make_pipe(&samples.join(&gone));
    // Nobody may write in it, and the copy is on the disk all the same.
    fs::set_permissions(samples.join(&kick), fs::Permissions::from_mode(0o400)).unwrap();

    let to = place.0.join("Evening.dawai");
    let song = opened.song.clone();
    let copied = song::saving::copy(&to, song, &opened.samples, || true).unwrap();
    assert_eq!(copied.notes.len(), 1, "{:?}", copied.notes);
    assert!(copied.notes[0].contains("Gone"), "{:?}", copied.notes);
    assert_eq!(fs::read(to.join("samples").join(&kick)).unwrap(), b"a kick");
    assert_eq!(names(&to.join("samples")), [kick]);
    assert_eq!(copied.song.since(0).count(), 0);
    assert_eq!(opened.song.since(0).count(), 2);
    assert_eq!(copied.song.records().len(), opened.song.records().len());
    drop(copied);

    // One that's called off leaves nothing, and what's there is never written over.
    let song = || opened.song.clone();
    let late = place.0.join("Late.dawai");
    assert!(song::saving::copy(&late, song(), &opened.samples, || false).is_err());
    assert!(song::saving::copy(&to, song(), &opened.samples, || true).is_err());
    assert_eq!(place.names(), ["Evening.dawai", "Morning.dawai"]);
}
'''
open('crates/song/tests/saving/real.rs','w').write(s)
