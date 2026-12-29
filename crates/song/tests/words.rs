//! What a person or an agent reads about each kind of change.
use song::*;
use time::Ticks;

mod common;

/// Builds on what's there. Things are named by a word and their fields written as text.
struct Told {
    song: Song,
    ids: Vec<(&'static str, Id)>,
}

/// `16q` is a time in quarter notes, `4` a whole number, `4.0` a number, and `@bass` something made
/// earlier.
impl Told {
    fn id(&self, name: &str) -> Id {
        let known = self.ids.iter().rev().find(|(known, _)| *known == name);
        known.map_or_else(|| name.parse().unwrap(), |(_, id)| *id)
    }

    fn value(&self, text: &str) -> Value {
        if let Some(quarters) = text.strip_suffix('q')
            && let Ok(quarters) = quarters.parse()
        {
            return Ticks::from_quarters(quarters).into();
        }
        if let Some(name) = text.strip_prefix('@') {
            return self.id(name).into();
        }
        let whole = text.parse().map(Value::Whole).ok();
        let number = || text.parse().map(Value::Number).ok();
        match text {
            "yes" => true.into(),
            "no" => false.into(),
            _ => whole
                .or_else(number)
                .unwrap_or(text.replace('_', " ").into()),
        }
    }

    /// `make bass track name=Bass`, `set bass name=Sub colour=3`, `clear bass colour`, `remove bass`.
    fn step(&mut self, line: &'static str) -> Vec<Step> {
        let words: Vec<&'static str> = line.split_whitespace().collect();
        let fields = |told: &Told, from: usize| -> Vec<(String, Value)> {
            let pairs = words[from..].iter().map(|w| w.split_once('=').unwrap());
            pairs.map(|(f, v)| (f.to_string(), told.value(v))).collect()
        };
        match words[0] {
            "make" => {
                let kind = KINDS.iter().find(|k| k.name == words[2]).unwrap().kind;
                let id = self.song.new_id(kind);
                self.ids.push((words[1], id));
                vec![Step::make(id, fields(self, 3))]
            }
            "set" => {
                let id = self.id(words[1]);
                let fields = fields(self, 2).into_iter();
                fields.map(|(f, v)| Step::set(id, f, v)).collect()
            }
            "clear" => vec![Step::clear(self.id(words[1]), words[2])],
            "remove" => vec![Step::Remove(self.id(words[1]))],
            other => panic!("{other} isn't a step"),
        }
    }

    fn edit(&mut self, steps: &'static str) -> u64 {
        let lines = steps.lines().map(str::trim).filter(|l| !l.is_empty());
        let steps = lines.flat_map(|line| self.step(line)).collect();
        self.song.edit(steps, by("anna")).unwrap().unwrap()
    }

    fn words(&self, number: u64) -> Vec<String> {
        let change = self.song.change(number).unwrap();
        plain(&Words {
            title: change.title.clone(),
            lines: change.lines.clone(),
        })
    }

    fn told(&mut self, steps: &'static str) -> Vec<String> {
        let number = self.edit(steps);
        self.words(number)
    }
}

/// The title and then the lines, with plain spaces so they can be read here.
fn plain(words: &Words) -> Vec<String> {
    let all = [&words.title].into_iter().chain(&words.lines);
    all.map(|text| text.replace('\u{a0}', " ")).collect()
}

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

fn song() -> Told {
    let mut told = Told {
        song: Song::new(common::nodes()),
        ids: vec![],
    };
    told.edit(
        "make bass track name=Bass colour=4 order=1.0
         make wob node in=@bass is=wobbler name=Filter on=yes
         make bassout cable from=@bass tap=after to=@main
         make answer clip in=@bass name=Answer loop=16q from=0q at=0q for=16q
         make n1 note in=@answer at=0q pitch=36 len=1q vel=96
         make n2 note in=@answer at=2.5q pitch=44 len=0.5q vel=96
         make hats track name=Hats colour=5 order=2.0
         make hatsout cable from=@hats tap=after to=@main
         make voice track name=Voice colour=6 order=3.0
         make chop clip in=@voice name=Chop loop=8q from=0q at=96q for=8q
         make n3 note in=@chop at=0q pitch=60 len=1q vel=96
         make energy node in=@song is=knob name=Energy on=yes",
    );
    told
}

/// Each is done after the ones before it, and gives a title and then a line for each thing.
#[rustfmt::skip]
const EXAMPLES: &[(&str, &str)] = &[
    (
        r#"set wob set.speed=900.0"#,
        r#"changed Bass Speed from 800 Hz to 900 Hz
         Bass Speed: 800 Hz → 900 Hz"#,
    ),
    (
        r#"clear wob set.speed"#,
        r#"changed Bass Speed from 900 Hz to 800 Hz
         Bass Speed: 900 Hz → 800 Hz"#,
    ),
    (
        r#"set wob set.hold=yes"#,
        r#"turned Bass Hold on
         Bass Hold: off → on"#,
    ),
    (
        r#"set wob set.shape=square"#,
        r#"changed Bass Shape from round to square
         Bass Shape: round → square"#,
    ),
    (
        r#"set energy set.turned_up=60.0"#,
        r#"changed Energy from 35 % to 60 %
         Energy: 35 % → 60 %"#,
    ),
    (
        r#"set wob set.speed=100.0 set.depth=3.0 set.count=4 set.hold=no"#,
        r#"changed 4 settings on Bass Filter
         Bass Count: 3 → 4
         Bass Depth: 20 → 3
         Bass Hold: on → off
         Bass Speed: 800 Hz → 100 Hz"#,
    ),
    (
        r#"make lfo node in=@bass is=wobbler name=LFO on=yes"#,
        r#"added LFO to Bass
         added LFO to Bass"#,
    ),
    (
        r#"set wob set.speed=200.0"#,
        r#"changed Bass Filter Speed from 100 Hz to 200 Hz
         Bass Filter Speed: 100 Hz → 200 Hz"#,
    ),
    (
        r#"make mod cable from=@energy to=@wob into=speed amount=7.0"#,
        r#"connected Energy to Bass Filter Speed
         connected Energy to Bass Filter Speed, by +7 st"#,
    ),
    (
        r#"set mod amount=12.0"#,
        r#"changed how far Energy moves Bass Filter Speed from +7 st to +12 st
         Energy to Bass Filter Speed: +7 st → +12 st"#,
    ),
    (
        r#"set mod into=depth amount=3.0"#,
        r#"connected Energy to Bass Filter Depth instead of Bass Filter Speed
         connected Energy to Bass Filter Depth instead of Bass Filter Speed, by +3 %"#,
    ),
    (
        r#"remove mod"#,
        r#"disconnected Energy from Bass Filter Depth
         disconnected Energy from Bass Filter Depth, by +3 %"#,
    ),
    (
        r#"set n1 vel=50"#,
        r#"changed 1 note in "Answer" on Bass
         Bass/Answer, C2 at bar 1: velocity 96 → 50"#,
    ),
    (
        r#"set n1 pitch=38 at=1q"#,
        r#"changed 1 note in "Answer" on Bass
         Bass/Answer, C2 at bar 1: start bar 1 → bar 1, beat 2, pitch C2 → D2"#,
    ),
    (
        r#"set n1 vel=51
         set n2 vel=52"#,
        r#"changed 2 notes in "Answer" on Bass
         Bass/Answer: 2 notes changed"#,
    ),
    (
        r#"make n4 note in=@answer at=4q pitch=36 len=1q vel=96
         make n5 note in=@answer at=5q pitch=36 len=1q vel=96"#,
        r#"added 2 notes in "Answer" on Bass
         Bass/Answer: 2 notes → 4"#,
    ),
    (
        r#"remove n4"#,
        r#"removed 1 note in "Answer" on Bass
         Bass/Answer: 4 notes → 3"#,
    ),
    (
        r#"remove n5
         make n6 note in=@answer at=6q pitch=36 len=1q vel=96"#,
        r#"changed 1 note in "Answer" on Bass
         Bass/Answer: 1 note replaced"#,
    ),
    (
        r#"make offbeat clip in=@hats name=Offbeat loop=4q from=0q at=0q for=16q
         make o1 note in=@offbeat at=0.5q pitch=42 len=0.5q vel=96"#,
        r#"added the clip "Offbeat" to Hats
         added the clip "Offbeat" to Hats, with 1 note"#,
    ),
    (
        r#"set chop at=112q"#,
        r#"moved "Chop" on Voice from bar 25 to bar 29
         moved "Chop" on Voice from bar 25 to bar 29"#,
    ),
    (
        r#"set chop at=113.5q"#,
        r#"moved "Chop" on Voice from bar 29 to bar 29, beat 2.5
         moved "Chop" on Voice from bar 29 to bar 29, beat 2.5"#,
    ),
    (
        r#"set chop in=@hats at=32q"#,
        r#"moved "Chop" from bar 29, beat 2.5 on Voice to bar 9 on Hats
         moved "Chop" from bar 29, beat 2.5 on Voice to bar 9 on Hats"#,
    ),
    (
        r#"set chop in=@voice at=96q"#,
        r#"moved "Chop" from bar 9 on Hats to bar 25 on Voice
         moved "Chop" from bar 9 on Hats to bar 25 on Voice"#,
    ),
    (
        r#"make chop2 clip in=@voice name=Chop loop=8q from=0q at=112q for=8q
         make c1 note in=@chop2 at=0q pitch=60 len=1q vel=96"#,
        r#"copied "Chop" on Voice to bar 29
         copied "Chop" on Voice to bar 29, with 1 note"#,
    ),
    (
        r#"make verse row name=Verse order=1.0"#,
        r#"added the scene Verse
         added the scene Verse"#,
    ),
    (
        r#"make second row name=Scene_2 order=2.0
         make third row name=Row_3 order=3.0"#,
        r#"added 2 scenes
         added Scene 2
         added Scene 3"#,
    ),
    (
        r#"set second order=0.5"#,
        r#"changed the order of the scenes
         Scene 2: moved in the order"#,
    ),
    (
        r#"clear chop2 at
         clear chop2 for
         set chop2 row=@verse"#,
        r#"moved "Chop" on Voice from bar 29 to scene Verse
         moved "Chop" on Voice from bar 29 to scene Verse"#,
    ),
    (
        r#"set chop loop=6q"#,
        r#"changed the loop of "Chop" on Voice from 2 bars to 6 beats
         Voice/Chop loop: 2 bars → 6 beats"#,
    ),
    (
        r#"set chop name=Chops"#,
        r#"renamed "Chop" on Voice to "Chops"
         renamed "Chop" on Voice to "Chops""#,
    ),
    (
        r#"make dust track name=Dust colour=1 order=5.0
         make dustout cable from=@dust tap=after to=@main
         make grit node in=@dust is=tape name=Grit on=yes"#,
        r#"added the track Dust
         added the track Dust, with 1 device, 1 cable"#,
    ),
    (
        r#"set dust name=Rain"#,
        r#"renamed Dust to Rain
         renamed Dust to Rain"#,
    ),
    (
        r#"set dust colour=7"#,
        r#"changed the colour of Rain
         Rain colour: 1 → 7"#,
    ),
    (
        r#"make send node in=@voice is=sender name=Hall on=yes
         make s1 cable from=@voice tap=after to=@send into=sound
         make s2 cable from=@send to=@dust"#,
        r#"added a send from Voice to Rain
         added a send from Voice to Rain, with 2 cables"#,
    ),
    (
        r#"remove dust"#,
        r#"removed the track Rain
         removed the track Rain, with 2 devices, 3 cables
         Voice now goes nowhere"#,
    ),
    (
        r#"make sig signature at=32q top=7 bottom=8"#,
        r#"added the signature 7/8 at bar 9
         added the signature 7/8 at bar 9"#,
    ),
    (
        r#"set chop at=95q"#,
        r#"moved "Chops" on Voice from bar 27, beat 3 to bar 27
         moved "Chops" on Voice from bar 27, beat 3 to bar 27"#,
    ),
    (
        r#"make auto curve node=@wob setting=depth
         make p1 point in=@auto at=32q value=1.0 then=line
         make p2 point in=@auto at=60q value=9.0 then=hold"#,
        r#"added automation to Bass Filter Depth in bars 9–16
         Bass Filter Depth automation: 0 points → 2"#,
    ),
    (
        r#"set p1 value=5.0"#,
        r#"changed the automation of Bass Filter Depth in bar 9
         Bass Filter Depth automation, bar 9: value 1 → 5"#,
    ),
    (
        r#"make inclip curve in=@answer node=@wob setting=speed
         make p3 point in=@inclip at=0q value=100.0 then=hold"#,
        r#"added automation to Bass Filter Speed in bar 1 of "Answer" on Bass
         Bass Filter Speed automation in Bass/Answer: 0 points → 1"#,
    ),
    (
        r#"remove auto"#,
        r#"removed the automation of Bass Filter Depth in bars 9–16
         Bass Filter Depth automation: 2 points → 0"#,
    ),
    (
        r#"make tempo tempo at=16q bpm=90.0 then=hold"#,
        r#"added a tempo of 90 bpm at bar 5
         added a tempo of 90 bpm at bar 5"#,
    ),
    (
        r#"set tempo bpm=95.5"#,
        r#"changed the tempo at bar 5 from 90 bpm to 95.5 bpm
         Tempo at bar 5: 90 bpm → 95.5 bpm"#,
    ),
    (
        r#"set tempo at=20q"#,
        r#"moved the tempo of 95.5 bpm from bar 5 to bar 6
         moved the tempo of 95.5 bpm from bar 5 to bar 6"#,
    ),
    (
        r#"set b1 then=line"#,
        r#"made the tempo glide from bar 1 to bar 6
         made the tempo glide from bar 1 to bar 6"#,
    ),
    (
        r#"set b1 then=hold"#,
        r#"made the tempo jump at bar 6
         made the tempo jump at bar 6"#,
    ),
    (
        r#"set tempo then=line"#,
        r#"changed how the tempo moves after bar 6
         changed how the tempo moves after bar 6"#,
    ),
    (
        r#"make auto2 curve node=@wob setting=count
         make auto3 curve node=@wob setting=hold"#,
        r#"added automation to 2 settings on Bass Filter
         Bass Filter Count automation: added
         Bass Filter Hold automation: added"#,
    ),
    (
        r#"remove auto2
         remove auto3"#,
        r#"removed the automation of 2 settings on Bass Filter
         Bass Filter Count automation: removed
         Bass Filter Hold automation: removed"#,
    ),
    (
        r#"set sig top=5"#,
        r#"changed the signature at bar 9 from 7/8 to 5/8
         Signature at bar 9: 7/8 → 5/8"#,
    ),
    (
        r#"make intro section at=0q name=Intro"#,
        r#"added the section Intro at bar 1
         added the section Intro at bar 1"#,
    ),
    (
        r#"set intro at=16q"#,
        r#"moved the section Intro from bar 1 to bar 5
         moved the section Intro from bar 1 to bar 5"#,
    ),
    (
        r#"make kit node in=@hats is=crate name=Kit on=yes
         make r1 entry in=@kit list=rows order=1.0 set.name=Kick"#,
        r#"added Kit to Hats
         added Kit to Hats, with 1 entry"#,
    ),
    (
        r#"make r2 entry in=@kit list=rows order=2.0 set.name=Snare
         make r3 entry in=@kit list=rows order=3.0 set.name=Hat"#,
        r#"changed the rows of Hats Kit
         Hats Kit rows: 1 line → 3"#,
    ),
    (
        r#"set r2 set.note=38"#,
        r#"changed the rows of Hats Kit
         Hats Kit rows: note 36 → 38"#,
    ),
    (
        r#"set wob on=no"#,
        r#"switched off Filter on Bass
         Bass Filter: on → off"#,
    ),
    (
        r#"set wob x=10.0 y=20.0"#,
        r#"moved Bass Filter in the patch
         moved Bass Filter in the patch"#,
    ),
    (
        r#"set bass order=9.0
         set hats order=8.0"#,
        r#"changed the order of the tracks
         Bass: moved in the order
         Hats: moved in the order"#,
    ),
    (
        r#"set song key=F_minor"#,
        r#"set the key of the song to F minor
         Song key: nothing → F minor"#,
    ),
    (
        r#"set song name=Night"#,
        r#"renamed the song to Night
         renamed the song to Night"#,
    ),
    (
        r#"set song aim=-14.0"#,
        r#"set the loudness target of the song to -14 LUFS
         Song loudness target: nothing → -14 LUFS"#,
    ),
    (
        r#"set song about=A_quiet_one"#,
        r#"wrote the text about this song
         wrote the text about this song"#,
    ),
    (
        r#"set song about=A_loud_one"#,
        r#"changed the text about this song
         changed the text about this song"#,
    ),
    (
        r#"clear song about"#,
        r#"took away the text about this song
         took away the text about this song"#,
    ),
    (
        r#"set wob set.speed=300.0
         set bass colour=1
         set hats colour=1
         set answer name=Call"#,
        r#"changed 2 tracks: Bass and Hats
         Bass Filter Speed: 200 Hz → 300 Hz
         Bass colour: 4 → 1
         Hats colour: 5 → 1
         renamed "Answer" on Bass to "Call""#,
    ),
    (
        r#"make mid node in=@bass is=wobbler name=Phaser on=yes
         make m1 cable from=@wob to=@mid into=sound
         make m2 cable from=@mid to=@lfo into=sound"#,
        r#"added Phaser to Bass
         added Phaser to Bass, with 2 cables"#,
    ),
    (
        r#"set lfo name=Echo
         make dub node in=@bass is=wobbler name=Dub on=yes
         make d1 cable from=@mid to=@dub into=sound
         make d2 cable from=@dub to=@lfo into=sound
         remove m2"#,
        r#"changed 2 things on Bass
         renamed Bass LFO to Echo
         added Dub to Bass, with 2 cables"#,
    ),
    (
        r#"remove dub
         make d3 cable from=@mid to=@lfo into=sound"#,
        r#"removed Dub from Bass
         removed Dub from Bass, with 2 cables"#,
    ),
    (
        r#"make rain sample name=Rain file=ab.wav rate=44100 frames=1000 channels=2
         make deck node in=@hats is=tape name=Deck on=yes"#,
        r#"added 2 things in the song
         added the sample Rain
         added Deck to Hats"#,
    ),
    (
        r#"set deck set.reel=@rain"#,
        r#"set Hats Reel to Rain
         Hats Reel: nothing → Rain"#,
    ),
    (
        r#"set deck set.turned_down=yes"#,
        r#"turned Hats Turned down on
         Hats Turned down: off → on"#,
    ),
    (
        r#"clear deck set.reel"#,
        r#"cleared Hats Reel
         Hats Reel: Rain → nothing"#,
    ),
    (
        r#"remove bassout"#,
        r#"disconnected Bass from Master
         disconnected Bass from Master
         Bass now goes nowhere"#,
    ),
    (
        r#"remove lfo
         remove wob
         set mid set.speed=5.0"#,
        r#"changed 3 things on Bass
         removed Echo from Bass, with 1 cable
         removed Filter from Bass, with 1 cable, 1 curve, 1 point
         Bass Speed: 800 Hz → 5 Hz"#,
    ),
    (
        r#"make a track name=A colour=1 order=11.0
         make b track name=B colour=1 order=12.0
         make c track name=C colour=1 order=13.0"#,
        r#"added 3 tracks: A, B and C
         added the track A
         added the track B
         added the track C"#,
    ),
    (
        r#"set a name=
         set b colour=2
         set c colour=2
         set bass colour=9
         set energy set.turned_up=1.0"#,
        r#"changed 5 settings
         renamed A to Untitled
         B colour: 1 → 2
         C colour: 1 → 2
         Bass colour: 1 → 9
         Energy: 60 % → 1 %"#,
    ),
    (
        r#"remove a
         remove b
         remove c
         remove answer"#,
        r#"changed 4 tracks
         removed the track Untitled
         removed the track B
         removed the track C
         removed the clip "Call" from Bass, with 3 notes"#,
    ),
];

#[test]
fn every_change_says_what_it_did() {
    let mut told = song();
    for (steps, words) in EXAMPLES {
        let expected: Vec<_> = words.lines().map(str::trim).collect();
        assert_eq!(told.told(steps), expected, "{steps}");
    }
}

/// At the start of the examples it's 4/4.
#[test]
fn a_change_of_the_songs_end_says_where_it_is() {
    let mut told = song();
    for (steps, title, line) in [
        (
            "set song end=256q",
            "set the song's end to bar 65",
            "Song end: nothing → bar 65",
        ),
        (
            "set song end=288q",
            "moved the song's end from bar 65 to bar 73",
            "Song end: bar 65 → bar 73",
        ),
        (
            "set song end=290q",
            "moved the song's end from bar 73 to bar 73, beat 3",
            "Song end: bar 73 → bar 73, beat 3",
        ),
        (
            "clear song end",
            "removed the song's end",
            "Song end: bar 73, beat 3 → nothing",
        ),
    ] {
        assert_eq!(told.told(steps), [title, line]);
    }
}

#[test]
fn an_undo_says_what_it_undid_and_what_is_back() {
    let mut told = song();
    let turned = told.edit("set wob set.speed=900.0");
    let undo = told.song.undo(turned, by("bob")).unwrap();
    let title = "changed Bass Speed from 800 Hz to 900 Hz";
    let was = "Bass Speed: 900 Hz → 800 Hz";
    let is = "Bass Speed: 800 Hz → 900 Hz";
    assert_eq!(told.words(undo), [&format!("undid: {title}"), was]);
    let redo = told.song.undo(undo, by("bob")).unwrap();
    assert_eq!(told.words(redo), [&format!("brought back: {title}"), is]);
    let again = told.song.undo(redo, by("bob")).unwrap();
    assert_eq!(told.words(again), [&format!("undid: {title}"), was]);

    // What comes back isn't a copy, even with another just like it.
    let copy = told.edit(
        "make chop2 clip in=@voice name=Chop loop=8q from=0q at=112q for=8q
         make c1 note in=@chop2 at=0q pitch=60 len=1q vel=96",
    );
    assert_eq!(told.words(copy)[0], r#"copied "Chop" on Voice to bar 29"#);
    let gone = told.edit("remove chop2");
    let back = told.song.undo(gone, by("anna")).unwrap();
    let line = r#"added the clip "Chop" to Voice, with 1 note"#;
    assert_eq!(told.words(back)[1], line);

    // What a deletion took is named from the change itself, long after it's gone.
    let gone = told.edit("remove answer");
    told.edit("remove bass");
    let title = r#"removed the clip "Answer" from Bass"#;
    assert_eq!(told.words(gone), [title, &format!("{title}, with 2 notes")]);
}

#[test]
fn a_group_is_undone_in_one_sentence() {
    let mut told = song();
    let mut last = 0;
    for steps in ["set wob set.speed=900.0", "set wob set.depth=30.0"] {
        let steps = told.step(steps);
        let made = told.song.edit_group("fills", steps, by("anna"));
        last = made.unwrap().unwrap();
    }
    let undo = told.song.undo(last, by("anna")).unwrap();
    let title = "undid 2 changes, the last: changed Bass Depth from 20 to 30";
    let lines = ["Bass Depth: 30 → 20", "Bass Speed: 900 Hz → 800 Hz"];
    assert_eq!(told.words(undo), [title, lines[0], lines[1]]);
    // Whoever wants the numbers gets them as data.
    let undid = told.song.undid(told.song.change(undo).unwrap()).unwrap();
    assert_eq!(
        (undid.is_back, undid.changes),
        (false, vec![last - 1, last])
    );
    assert_eq!(undid.words, "changed Bass Depth from 20 to 30");
}

#[test]
fn a_track_is_muted_and_not_turned_on() {
    let mut song = Song::new(common::all_nodes());
    let (track, steps) = song.new_track("Bass", 1, 1.0);
    song.edit(steps, by("anna")).unwrap();
    let mute = song.records().own_node(track, Part::Mute).unwrap();
    let mut told = |step| {
        let change = song.edit(vec![step], by("anna")).unwrap().unwrap();
        song.change(change).unwrap().title.clone()
    };
    assert_eq!(told(Step::set(mute, "set.mute", true)), "muted Bass");
    assert_eq!(told(Step::set(mute, "set.mute", false)), "unmuted Bass");
    // A second one there isn't the track's own, so switching that doesn't mute the track, whatever it's called.
    let second = song.new_id(Kind::Node);
    let fields = format!("in={track} is=hush name=Mute on=yes");
    song.edit(vec![common::make(second, &fields)], by("anna"))
        .unwrap();
    let step = Step::set(second, "set.mute", true);
    let change = song.edit(vec![step], by("anna")).unwrap().unwrap();
    let title = &song.change(change).unwrap().title;
    assert!(!title.contains("muted Bass"), "{title}");
}

/// A drag is many changes, and one move to whoever made it.
#[test]
fn a_drag_is_undone_as_one_move() {
    let mut told = song();
    let wob = told.id("wob");
    let to = |speed: f64| vec![Step::set(wob, "set.speed", speed)];
    let drag = |told: &mut Told, name: &str, all: &[f64]| {
        let each = all.iter().map(|speed| {
            let made = told.song.edit_group(name, to(*speed), by("anna"));
            made.unwrap().unwrap()
        });
        each.collect::<Vec<u64>>()
    };
    // A number and its unit have a space between them that doesn't break.
    let spaced = |words: String| words.replace('\u{a0}', " ");
    let together = |told: &Told, number: u64| {
        let change = told.song.change(number).unwrap();
        told.song.group_in_words(change).map(spaced)
    };
    let undid = |told: &Told, number: u64| {
        let undid = told.song.undid(told.song.change(number).unwrap());
        undid.map(|undid| (undid.is_back, undid.changes, spaced(undid.words)))
    };

    let all = drag(&mut told, "one", &[900.0, 1000.0, 700.0, 1200.0]);
    let words = "changed Bass Speed from 800 Hz to 1200 Hz";
    // Each has the words for its own step, and the last one also those for all of it.
    let step = "changed Bass Speed from 700 Hz to 1200 Hz";
    assert_eq!(told.words(all[3])[0], step);
    assert_eq!(together(&told, all[3]).as_deref(), Some(words));
    // The song has gone on since that one.
    assert_eq!(together(&told, all[2]), None);
    let mut last = told.song.undo(all[1], by("anna")).unwrap();
    let mut is_back = false;
    for did in ["undid", "brought back", "undid", "brought back"] {
        assert_eq!(told.words(last)[0], format!("{did}: {words}"));
        let expected = (is_back, all.clone(), words.to_string());
        assert_eq!(undid(&told, last), Some(expected));
        last = told.song.undo(last, by("anna")).unwrap();
        is_back = !is_back;
    }

    // One that ends where it began moved nothing in the end, so it says how many there were. Nobody had set it before: it was
    // where it starts.
    let there_and_back = drag(&mut told, "two", &[900.0, 800.0]);
    assert_eq!(together(&told, there_and_back[1]), None);
    let undo = told.song.undo(there_and_back[0], by("anna")).unwrap();
    let title = "undid 2 changes, the last: changed Bass Speed from 900 Hz to 800 Hz";
    assert_eq!(told.words(undo)[0], title);

    // Neither is one move if whoever made it gave a part a title of its own.
    let mut last = 0;
    for (speed, title) in [(900.0, None), (1000.0, Some("opened it up".to_string()))] {
        let titled = By {
            title,
            ..by("anna")
        };
        let made = told.song.edit_group("three", to(speed), titled);
        last = made.unwrap().unwrap();
    }
    let undo = told.song.undo(last, by("anna")).unwrap();
    let title = "undid 2 changes, the last: opened it up";
    assert_eq!(told.words(undo)[0], title);
    assert_eq!(undid(&told, last), None);

    // Someone else sets it between two steps. Then only the step after that says where the drag is.
    let first = drag(&mut told, "four", &[900.0, 1000.0]);
    let theirs = told.song.edit(to(300.0), by("bob")).unwrap().unwrap();
    assert_eq!(together(&told, first[1]), None, "it would say Bob's");
    assert_eq!(together(&told, theirs), None, "that's in no group");
    let last = drag(&mut told, "four", &[1100.0])[0];
    let words = "changed Bass Speed from 800 Hz to 1100 Hz";
    assert_eq!(together(&told, last).as_deref(), Some(words));
}

/// The first turn of an unused send's knob makes the send, and the rest of the drag sets its level.
#[test]
fn what_a_drag_made_and_then_set_was_added() {
    let mut told = song();
    let group = |told: &mut Told, name: &str, all: &[&'static str]| {
        let each = all.iter().map(|steps| {
            let steps = steps.lines().flat_map(|line| told.step(line)).collect();
            let made = told.song.edit_group(name, steps, by("anna"));
            made.unwrap().unwrap()
        });
        each.collect::<Vec<u64>>()
    };
    let spaced = |words: Option<String>| words.map(|words| words.replace('\u{a0}', " "));
    let now = |told: &Told, n: u64| spaced(told.song.group_in_words(told.song.change(n).unwrap()));
    let then =
        |told: &Told, n: u64| spaced(told.song.group_in_words_then(told.song.change(n).unwrap()));

    let send = "make send node in=@bass is=sender name=Voice on=yes set.level=-27.0
         make arrives cable from=@bass tap=after to=@send into=sound
         make leaves cable from=@send to=@voice";
    let turns = ["set send set.level=-20.0", "set send set.level=-12.0"];
    let all = group(&mut told, "send", &[send, turns[0], turns[1]]);
    let added = "added a send from Bass to Voice";
    assert_eq!(told.words(all[0])[0], added);
    let step = "changed Bass Voice from -20 to -12";
    assert_eq!(told.words(all[2])[0], step, "each step has its own words");
    assert_eq!(now(&told, all[2]).as_deref(), Some(added));
    let mut last = told.song.undo(all[2], by("anna")).unwrap();
    for did in ["undid", "brought back", "undid"] {
        assert_eq!(told.words(last)[0], format!("{did}: {added}"));
        // Whoever opens the song now is told the same, also while the send is gone.
        assert_eq!(then(&told, all[2]).as_deref(), Some(added), "{did}");
        last = told.song.undo(last, by("anna")).unwrap();
    }

    // Anything else reads so too, as it was left.
    let clip = "make new clip in=@voice name=New loop=4q from=0q at=16q for=4q";
    let all = group(&mut told, "clip", &[clip, "set new name=Newer"]);
    let added = r#"added the clip "Newer" to Voice"#;
    assert_eq!(now(&told, all[1]).as_deref(), Some(added));

    // Not if it also set something else, or made two things.
    let node = "make tape node in=@hats is=tape name=Tape on=yes";
    let other = "set wob set.speed=900.0";
    let two = "make one row name=One order=1.0
         make two row name=Two order=2.0";
    let set = "set tape set.level=-3.0";
    for (name, steps) in [
        ("other", &[node, set, other][..]),
        ("two", &[two, "set one name=Uno"][..]),
        (
            "not made here",
            &["set wob set.speed=700.0", "set wob set.depth=30.0"][..],
        ),
    ] {
        let last = *group(&mut told, name, steps).last().unwrap();
        assert_eq!(now(&told, last), None, "{name}");
        assert_eq!(then(&told, last), None, "{name}");
        let words = told.words(last).swap_remove(0);
        let undo = told.song.undo(last, by("anna")).unwrap();
        let title = format!("undid {} changes, the last: {words}", steps.len());
        assert_eq!(told.words(undo)[0], title);
    }
}

#[test]
fn an_agents_own_title_is_the_one_shown_and_dawais_is_kept() {
    let mut told = song();
    let steps = told.step("set wob set.speed=900.0");
    let agent = By {
        title: Some("made the bass brighter".into()),
        ..by("agent")
    };
    let number = told.song.edit(steps, agent).unwrap().unwrap();
    let change = told.song.change(number).unwrap();
    assert_eq!(change.shown_title(), "made the bass brighter");
    assert_eq!(
        told.words(number)[0],
        "changed Bass Speed from 800 Hz to 900 Hz"
    );
    let undo = told.song.undo(number, by("anna")).unwrap();
    assert_eq!(told.words(undo)[0], "undid: made the bass brighter");
    // Without one of its own, dawai's is shown.
    let undo = told.song.change(undo).unwrap();
    assert_eq!(undo.shown_title(), undo.title);
}

#[test]
fn several_changes_joined_are_told_as_one() {
    let mut told = song();
    let first = told.edit("set wob set.speed=900.0") - 1;
    told.edit(
        "set wob set.speed=1000.0
         set bass name=Sub",
    );
    told.edit(
        "make pads track name=Pads colour=1 order=5.0
         make riff clip in=@pads name=Riff loop=4q from=0q at=0q for=4q",
    );
    told.edit("set pads name=Strings");
    told.edit("remove chop");
    let joined = |told: &Told, from| {
        let facts: Vec<Fact> = told
            .song
            .since(from)
            .flat_map(|c| c.facts.clone())
            .collect();
        plain(&what_changed(told.song.records(), &facts))
    };
    let all = joined(&told, first);
    let expected = [
        "changed 3 tracks: Sub, Strings and Voice",
        "Sub Speed: 800 Hz → 1000 Hz",
        "renamed Bass to Sub",
        "added the track Strings, with 1 clip",
        r#"removed the clip "Chop" from Voice, with 1 note"#,
    ];
    assert_eq!(all, expected);

    // Automation with no points in it yet.
    let empty = told.told("make empty curve node=@wob setting=depth");
    assert_eq!(empty[1], "Sub Depth automation: added");

    // Made and deleted again, or there and back.
    let from = told.edit("make brief row name=Brief order=1.0") - 1;
    told.edit("remove brief");
    let nothing = ["changed nothing in the end", "Everything is as it was"];
    assert_eq!(joined(&told, from), nothing);
}

/// A longer loop often needs a longer clip. Both are in the title, whichever way round they're given.
#[test]
fn a_loop_and_the_length_that_goes_with_it_are_both_named() {
    let mut told = song();
    let longer = told.told("set chop loop=16q for=16q");
    let expected = [
        r#"changed the loop of "Chop" on Voice from 2 bars to 4 bars, and its length from 2 bars to 4 bars"#,
        "Voice/Chop length: 2 bars → 4 bars",
        "Voice/Chop loop: 2 bars → 4 bars",
    ];
    assert_eq!(longer, expected);
    let shorter = told.told("set chop for=6q loop=3q");
    let title = r#"changed the loop of "Chop" on Voice from 4 bars to 3 beats, and its length from 4 bars to 6 beats"#;
    assert_eq!(shorter[0], title);
    // With a third thing, or on two clips, they're counted as ever.
    let three = told.told("set chop for=8q loop=8q from=1q");
    assert_eq!(three[0], r#"changed 3 settings in "Chop" on Voice"#);
    let two = told.told("set chop loop=4q\n set answer for=8q");
    assert_eq!(two[0], "changed 2 tracks: Voice and Bass");
}

#[test]
fn a_long_change_stays_short() {
    let mut told = song();
    let tracks = (0..40).map(|n| {
        let fields = [
            ("name", Value::from("Long ".repeat(40))),
            ("colour", Value::Whole(1)),
            ("order", Value::Number(f64::from(n))),
        ];
        Step::make(told.song.new_id(Kind::Track), fields)
    });
    let tracks: Vec<_> = tracks.collect();
    let made = told.song.edit(tracks, by("anna")).unwrap().unwrap();
    let words = told.words(made);
    assert_eq!(words[0], "added 40 tracks");
    assert_eq!((words.len(), &*words[11]), (12, "and 30 more"));
}

/// The usual song and four nodes on the bass, A to D, with A into B and C into D.
fn wired() -> Told {
    let mut told = song();
    told.edit(
        "make a node in=@bass is=wobbler name=A on=yes
         make b node in=@bass is=wobbler name=B on=yes
         make c node in=@bass is=wobbler name=C on=yes
         make d node in=@bass is=wobbler name=D on=yes
         make ab cable from=@a to=@b into=sound
         make cd cable from=@c to=@d into=sound",
    );
    told
}

const P_BETWEEN: &str = "make p node in=@bass is=wobbler name=P on=yes
     make ap cable from=@a to=@p into=sound
     make pb cable from=@p to=@b into=sound
     ";

#[test]
fn only_the_cable_a_node_replaced_goes_without_saying() {
    let told = |steps: &str| wired().told(format!("{P_BETWEEN}{steps}").leak());
    let added = "added P to Bass, with 2 cables";
    assert_eq!(told("remove ab"), ["added P to Bass", added]);
    // One that's new as well replaces nothing.
    let direct = told("remove ab\nmake other cable from=@a to=@b into=sound");
    let line = "connected Bass A to Bass B Sound";
    assert_eq!(direct, ["added 2 things to Bass", added, line]);
    // Nor does one between two places that no single way joins.
    let across = told(
        "remove ab
         remove cd
         make q node in=@bass is=wobbler name=Q on=yes
         make cq cable from=@c to=@q into=sound
         make qd cable from=@q to=@d into=sound
         make ad cable from=@a to=@d into=sound",
    );
    let (q, line) = (
        "added Q to Bass, with 2 cables",
        "connected Bass A to Bass D Sound",
    );
    assert_eq!(across, ["added 3 things to Bass", added, q, line]);
}

#[test]
fn a_cable_into_another_input_is_told() {
    for (into, line) in [
        ("trigger", "disconnected Bass A from Bass B Trigger"),
        (
            "depth amount=7.0",
            "disconnected Bass A from Bass B Depth, by +7 %",
        ),
    ] {
        let mut told = wired();
        told.edit(format!("make other cable from=@a to=@b into={into}").leak());
        let words = told.told(format!("{P_BETWEEN}remove ab\nremove other").leak());
        let added = "added P to Bass, with 2 cables";
        assert_eq!(words, ["changed 2 things on Bass", added, line]);
    }
}

#[test]
fn a_cable_that_also_leaves_its_track_elsewhere_says_both() {
    let mut told = song();
    let words = told.told("set hatsout to=@bass tap=raw");
    let expected = [
        "changed 2 things on Bass",
        "connected Hats to Bass instead of Master",
        "Connection from Hats to Bass tap: after → raw",
    ];
    assert_eq!(words, expected);
}

#[test]
fn several_nodes_in_a_row_go_in_and_come_out() {
    let mut told = wired();
    let put_in = told.told(
        "remove ab
         make p node in=@bass is=wobbler name=P on=yes
         make q node in=@bass is=wobbler name=Q on=yes
         make ap cable from=@a to=@p into=sound
         make pq cable from=@p to=@q into=sound
         make qb cable from=@q to=@b into=sound",
    );
    assert_eq!((&*put_in[0], put_in.len()), ("added 2 devices to Bass", 3));
    let taken_out = told.told(
        "remove p
         remove q
         make ab cable from=@a to=@b into=sound",
    );
    let title = "removed 2 devices from Bass";
    assert_eq!((&*taken_out[0], taken_out.len()), (title, 3));
}

#[test]
fn a_track_that_went_doesnt_hide_a_cable() {
    let mut told = song();
    told.edit(
        "make hall track name=Hall colour=1 order=9.0
         make hallout cable from=@hall tap=after to=@main
         make voiceout cable from=@voice tap=after to=@main
         make tohall cable from=@voice tap=after to=@hall",
    );
    let words = told.told(
        "remove hall
         remove voiceout",
    );
    let expected = [
        "changed 2 tracks: Hall and Voice",
        "removed the track Hall, with 2 cables",
        "disconnected Voice from Master",
        "Voice now goes nowhere",
    ];
    assert_eq!(words, expected);
    // Sound that went through a track and now goes past it is told too.
    let mut told = song();
    told.edit(
        "make hall track name=Hall colour=1 order=9.0
         make hallout cable from=@hall tap=after to=@main
         make tohall cable from=@voice tap=after to=@hall",
    );
    let words = told.told(
        "remove hall
         make voiceout cable from=@voice tap=after to=@main",
    );
    assert_eq!(words[2], "connected Voice to Master");
}

#[test]
fn a_track_only_goes_nowhere_now_if_it_went_somewhere() {
    let mut told = song();
    // Voice has no way out yet.
    let from = told.edit("make out cable from=@voice tap=after to=@main") - 1;
    told.edit("remove out");
    let facts = told.song.since(from).flat_map(|c| c.facts.clone());
    let words = what_changed(told.song.records(), &facts.collect::<Vec<_>>());
    let nothing = ["changed nothing in the end", "Everything is as it was"];
    assert_eq!(plain(&words), nothing);
    // It did, through a node that's now on another track.
    told.edit(
        "make away node in=@voice is=wobbler name=Away on=yes
         make in cable from=@voice tap=after to=@away into=sound
         make out cable from=@away to=@main",
    );
    let words = told.told(
        "set away in=@hats
         remove in",
    );
    assert_eq!(words.last().unwrap(), "Voice now goes nowhere");
}

#[test]
fn a_tracks_own_level_is_called_that() {
    let mut told = song();
    told.edit("make level node in=@bass is=tape name=Level on=yes");
    let mut title = |steps| told.told(steps).swap_remove(0);
    assert_eq!(
        title("set level set.level=-3.0"),
        "changed Bass Level from 0 to -3"
    );
    // A send has only a level, and goes by its own name.
    title("make send node in=@bass is=sender name=Hall on=yes");
    assert_eq!(
        title("set level set.level=-6.0"),
        "changed Bass Level from -3 to -6"
    );
    assert_eq!(
        title("set send set.level=-9.0"),
        "changed Bass Hall from 0 to -9"
    );
    title("make second node in=@bass is=tape name=Level_2 on=yes");
    assert_eq!(
        title("set level set.level=-3.0"),
        "changed Bass Level from -6 to -3"
    );
    let second = title("set second set.level=-3.0");
    assert_eq!(second, "changed Bass Level 2 Level from 0 to -3");
    // Next to a send, a node with any other name still isn't needed.
    title(
        "make deck node in=@hats is=tape name=Deck on=yes
         make send2 node in=@hats is=sender name=Hall on=yes",
    );
    assert_eq!(
        title("set deck set.level=-3.0"),
        "changed Hats Level from 0 to -3"
    );
}

#[test]
fn a_long_title_is_cut() {
    let mut told = song();
    told.edit(
        "make one row name=One order=1.0
         make two row name=Two order=2.0
         clear chop at
         clear chop for
         set chop row=@one",
    );
    let long = |told: &Told, name| {
        Step::set(
            told.id(name),
            "name",
            format!("{name} {}", "long ".repeat(20)),
        )
    };
    let names = ["bass", "voice", "chop", "one", "two"].map(|name| long(&told, name));
    told.song.edit(names.to_vec(), by("anna")).unwrap();
    let title = &told.told("set chop in=@bass row=@two")[0];
    assert_eq!(title.chars().count(), 200, "{title}");
    assert!(
        title.starts_with("moved \"chop long") && title.ends_with('…'),
        "{title}"
    );
}

#[test]
fn where_something_was_is_counted_in_the_bars_of_then() {
    let mut told = song();
    // Beat 97 starts bar 25 in 4/4. With 2/4 from the start, the same place is bar 49.
    let words = told.told(
        "set g2 top=2
         set chop at=100q",
    );
    let moved = r#"moved "Chop" on Voice from bar 25 to bar 51"#;
    assert_eq!(words[1..], ["Signature: 4/4 → 2/4", moved]);
}

#[test]
fn a_value_never_leaves_its_unit() {
    let mut told = song();
    let number = told.edit("set wob set.speed=900.0");
    let change = told.song.change(number).unwrap();
    let title = "changed Bass Speed from 800\u{a0}Hz to 900\u{a0}Hz";
    assert_eq!(change.title, title);
}

#[test]
fn a_macro_is_connected_to_the_tempo() {
    let mut song = Song::new(common::nodes_with_a_macro());
    let id = song.new_id(Kind::Node);
    let fields = [
        ("in", Value::Id(Id::SONG)),
        ("is", "hand".into()),
        ("name", "Energy".into()),
        ("on", true.into()),
    ];
    song.edit(vec![Step::make(id, fields)], by("anna")).unwrap();
    let mut told = |step| {
        let change = song.edit(vec![step], by("anna")).unwrap().unwrap();
        let change = song.change(change).unwrap();
        plain(&Words {
            title: change.title.clone(),
            lines: change.lines.clone(),
        })
    };
    assert_eq!(
        told(Step::set(id, "tempo", -20.0)),
        [
            "connected Energy to the tempo",
            "Energy moves the tempo by -20 bpm"
        ]
    );
    assert_eq!(
        told(Step::set(id, "tempo", 7.5)),
        [
            "changed how far Energy moves the tempo from -20 bpm to +7.5 bpm",
            "Energy to the tempo: -20 bpm → +7.5 bpm"
        ]
    );
    assert_eq!(
        told(Step::clear(id, "tempo")),
        ["disconnected Energy from the tempo"; 2]
    );
}

/// What a person moves in one drag. Up to three are named, by the track, the send or the macro.
#[test]
fn several_numbers_of_one_sort_are_told_as_that() {
    let mut song = Song::new(common::nodes_with_a_macro());
    let mut draft = song.draft();
    let mut track = |name: &str| {
        let name = name.into();
        let add = AddTrack {
            name,
            ..AddTrack::default()
        };
        draft.add_track(add).unwrap()
    };
    let tracks = ["Bass", "Drums", "Keys", "Hall"].map(&mut track);
    let mut node = |place, is: &str, name: &str| {
        let add = AddNode {
            place,
            is: is.into(),
            name: name.into(),
            box_name: String::new(),
            set: vec![],
        };
        draft.add_node(add).unwrap().node
    };
    let macros = ["Energy", "Dark"].map(|name| node(Place::In(Id::SONG), "hand", name));
    let devices = [0, 1].map(|i| node(Place::In(tracks[i]), "wobbler", "It"));
    let sends = [0, 1, 2].map(|i| {
        let send = AddSend {
            from: tracks[i],
            to: tracks[3],
            name: "Echo".into(),
            level: Some(-12.0),
            tap: None,
        };
        draft.send(send).unwrap().unwrap()
    });
    let steps = draft.done().0;
    song.edit(steps, by("anna")).unwrap();
    let levels = tracks.map(|track| song.records().own_node(track, Part::Level).unwrap());
    let master = song.records().own_node(Id::MAIN, Part::Level).unwrap();
    let mut says = |all: &[(Id, &'static str, f64)]| {
        let steps = all
            .iter()
            .map(|(id, field, to)| Step::set(*id, *field, *to));
        let number = song.edit(steps.collect(), by("anna")).unwrap().unwrap();
        song.change(number).unwrap().title.clone()
    };
    let level = "set.level";
    let title = says(&[
        (levels[0], level, -3.0),
        (levels[2], level, -4.0),
        (master, level, -1.0),
    ]);
    assert_eq!(title, "changed 3 levels: Bass, Keys and Master");
    let four = levels.map(|id| (id, level, -9.0));
    assert_eq!(says(&four), "changed 4 levels");
    let title = says(&macros.map(|id| (id, "set.value", 20.0)));
    assert_eq!(title, "changed 2 macros: Energy and Dark");
    let title = says(&[(sends[0], level, -6.0), (sends[1], level, -7.0)]);
    assert_eq!(title, "changed 2 sends: Bass Echo and Drums Echo");
    let title = says(&sends.map(|id| (id, level, -8.0)));
    let three = "changed 3 sends: Bass Echo, Drums Echo and Keys Echo";
    assert_eq!(title, three);
    let title = says(&devices.map(|id| (id, "set.depth", 50.0)));
    assert_eq!(title, "changed 2 settings on Bass and Drums");
    let title = says(&[(devices[0], "set.depth", 60.0), (levels[0], level, -5.0)]);
    assert_eq!(title, "changed 2 settings on Bass");
    let title = says(&[
        (devices[0], "set.depth", 70.0),
        (macros[0], "set.value", 30.0),
    ]);
    assert_eq!(title, "changed 2 settings");
}

/// What a person takes out of the window's Pinned in one go.
#[test]
fn macros_removed_and_knobs_unpinned_are_both_told() {
    let mut song = Song::new(common::nodes_with_a_macro());
    let mut draft = song.draft();
    let add = AddTrack {
        name: "Bass".into(),
        ..AddTrack::default()
    };
    let bass = draft.add_track(add).unwrap();
    let mut node = |place, is: &str, name: &str| {
        let add = AddNode {
            place,
            is: is.into(),
            name: name.into(),
            box_name: String::new(),
            set: vec![],
        };
        draft.add_node(add).unwrap().node
    };
    let device = node(Place::In(bass), "wobbler", "It");
    let macros = ["Energy", "Dark", "Air", "Heat", "Mist", "Rain"];
    let all = macros.map(|name| node(Place::In(Id::SONG), "hand", name));
    for id in all {
        let cable = draft.new_id(Kind::Cable);
        let fields = [
            ("from", Value::Id(id)),
            ("to", device.into()),
            ("into", "speed".into()),
            ("amount", 5.0.into()),
        ];
        draft.step(Step::make(cable, fields)).unwrap();
    }
    let rack = draft.group(&[device], "Growl").unwrap();
    let knobs = ["Dirt", "Bite", "Grit"].map(|name| {
        let knob = draft.add_macro(rack, name).unwrap();
        draft.step(Step::set(knob, "pinned", true)).unwrap();
        knob
    });
    let steps = draft.done().0;
    song.edit(steps, by("anna")).unwrap();
    let [energy, dark, air, heat, mist, rain] = all;
    let [dirt, bite, grit] = knobs;

    // The knobs are pinned again after each.
    let mut says = |removed: &[Id], unpinned: &[Id]| {
        let unpin = unpinned.iter().map(|id| Step::clear(*id, "pinned"));
        let steps = removed.iter().map(|id| Step::Remove(*id)).chain(unpin);
        let number = song.edit(steps.collect(), by("anna")).unwrap().unwrap();
        let title = song.change(number).unwrap().title.clone();
        let pin = unpinned.iter().map(|id| Step::set(*id, "pinned", true));
        if !unpinned.is_empty() {
            song.edit(pin.collect(), by("anna")).unwrap();
        }
        title
    };
    assert_eq!(says(&[energy], &[dirt]), "removed Energy, unpinned Dirt");
    assert_eq!(says(&[], &knobs), "unpinned 3 knobs");
    let title = says(&[dark], &[bite, grit]);
    assert_eq!(title, "removed Dark, unpinned 2 knobs");
    assert_eq!(says(&[air, heat], &[]), "removed 2 macros");
    let title = says(&[mist, rain], &knobs);
    assert_eq!(title, "removed 2 macros, unpinned 3 knobs");
}
