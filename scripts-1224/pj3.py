def rep(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:70])
        s=s.replace(a,b)
    open(p,'w').write(s)
rep('crates/link/src/lib.rs',[('''    fn run(&self) -> u64 {
        0
    }
''','''    fn run(&self) -> u64 {
        0
    }
    /// The name of whoever opened this one in place of the one before.
    fn opened_by(&self) -> Option<&str> {
        None
    }
''')])
rep('crates/link/src/windows.rs',[
('''        takes: &[&str],
    ) -> (usize, u64) {''','''        takes: &[&str],
        opened_by: Option<&str>,
    ) -> (usize, u64) {'''),
('messages::hello((&run, &self.started), &it.name, self.you.id(), takes, until)','messages::hello(\n            (&run, &self.started, opened_by),\n            &it.name,\n            self.you.id(),\n            takes,\n            until,\n        )'),
('self.hello(line, &to, hello, &takes)','self.hello(line, &to, hello, &takes, dawai.opened_by())'),
('self.hello(line, &to, &hello, &TAKES)','self.hello(line, &to, &hello, &TAKES, None)'),
])
rep('crates/link/src/messages.rs',[
("and `started` for each time dawai starts.","and `started` for each time dawai starts. `opened_by`: who opened\n/// this song in place of another."),
('(run, started): (&str, &str)','(run, started, opened_by): (&str, &str, Option<&str>)'),
('''    if let Some(until) = until {
        hello["back"]''','''    if let Some(name) = opened_by {
        hello["opened_by"] = name.into();
    }
    if let Some(until) = until {
        hello["back"]'''),
])
rep('crates/link/messages/dawai-hello.json',[('"started": "7c1f9e",','"started": "7c1f9e",\n  "opened_by": "Moss",')])
rep('crates/dawai/src/open_song.rs',[('''    fn run(&self) -> u64 {
        self.run
    }
''','''    fn run(&self) -> u64 {
        self.run
    }

    fn opened_by(&self) -> Option<&str> {
        self.news.as_ref().map(|news| &*news.by)
    }
''')])
rep('crates/link/tests/common/mod.rs',[('''    fn run(&self) -> u64 {
        self.run
    }
''','''    fn run(&self) -> u64 {
        self.run
    }
    fn opened_by(&self) -> Option<&str> {
        (self.run > 0).then_some("Moss")
    }
''')])
rep('crates/link/tests/windows.rs',[('    assert_ne!(again["run"], hello["run"]);\n','    assert_ne!(again["run"], hello["run"]);\n    let by = |hello: &Value| hello.get("opened_by").cloned();\n    assert_eq!((by(&hello), by(&again)), (None, Some(json!("Moss"))));\n')])
rep('app/link/messages.ts',[('started: string; window','started: string; opened_by?: string; window'),
("only there for what the window says. `window`","only there for what the window says. `opened_by`: who opened this song in place of another. `window`")])
rep('app/link/dawai.ts',[
("while this window was here\n","while this window was here\n  openedBy?: string; // who opened the one that's here now, if anyone but dawai did\n"),
("songs: this.#known.songs + Number(this.#moved) }","songs: this.#known.songs + Number(this.#moved), openedBy: this.#hello?.opened_by }"),
])
rep('app/link/pretend.ts',[('  started: string | undefined;\n','  started: string | undefined;\n  openedBy: string | undefined;\n'),
("started: this.started ?? this.run, window","started: this.started ?? this.run, ...(this.openedBy && { opened_by: this.openedBy }), window")])
rep('app/link/dawai.test.ts',[
('started: "run 1" })','started: "run 1", openedBy: "Moss" })'),
("const { songs, restarted } = dawai.known();","const { songs, openedBy, restarted } = dawai.known();"),
('songs, restarted], ["gone", "on", [44], 1, 0]','songs, openedBy, restarted], ["gone", "on", [44], 1, "Moss", 0]')])
s=open('app/link/live.tsx').read()
i=s.index('  useEffect(() => { if (known.songs) say'); j=s.index("\n",i)+1
s=s[:i]+s[j:]
a="  useHeardLater(known, who, say, unsay);\n"
assert s.count(a)==1
s=s.replace(a,'''  // Another song: a notice or a refusal about the last one has numbers and ids that can be something else in this one. So they
  // go before anyone can press them, and before what's below says anything new.
  useLayoutEffect(() => {
    if (!known.songs) return;
    setSaid([]);
    setRefused(new Map());
    const called = music?.name;
    say({ id: "another song", text: `${known.openedBy ? `${known.openedBy} opened “${called}”` : `“${called}” is open now`}. The song before it is saved.` });
  }, [known.songs]);
'''+a)
s=s.replace("useEffect, useMemo, useRef","useEffect, useLayoutEffect, useMemo, useRef",1)
assert s.count("return <Window none")==1
s=s.replace("  return <Window none","  // By `key`: it keeps what's selected and open by ids, so it begins afresh with another song.\n  return <Window key={known.songs} none")
a="known.current = new Set(people.map((p) => p.id));"
assert s.count(a)==1
s=s.replace(a,"known.current = new Set([...known.current ?? [], ...people.map((p) => p.id)]); // in another song they come again, and are no news")
open('app/link/live.tsx','w').write(s)
p='plan/look.md'
s=open(p).read()
a='- **Notices** are at the bottom'
assert s.count(a)==1
i=s.index("\n",s.index(a))
s=s[:i]+"\n- **Another song was opened:** the window begins afresh in Song, paused, and a notice says who opened it and that the song before it is saved. Notices about the song before go."+s[i:]
open(p,'w').write(s)
