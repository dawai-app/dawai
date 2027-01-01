//! Keep what was heard, and play that: every note has to be the one that the real engine played. The engine's own sound is the
//! judge here, and never the log, or a fault in the log would hide.
//!
//! Each track has one node that says which notes it has, as a level: the first on the left, the second on the right. A curve can
//! move that level a little, by less than from one note to the next.
use dawai::{Moves, OpenSong};
use players::Helper;
use song::random::Dice;
use song::{
    By, ClipAt, CurveOf, Fact, Id, Kind, NewClip, NewNote, Part, PutPoints, RowAt, Song, Step,
    Timed, Value, Who,
};
use stage::{
    Act, Ask, CantKeep, First, GoesRound, ItsPlayer, Keep, KeepPress, Long, Loops, NoNotes,
    NotKept, OnTrack, PlayerIs, ToKeep, When, WhichBars,
};
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;

const BAR: i64 = 3_840;
/// At 120 beats a minute and 48,000 samples a second.
const TICK: usize = 25;
/// So many ticks are played at once.
const STEP: i64 = 4;

/// How high and how loud the notes are that sound now, on one side, and a little of what a curve sets.
mod says {
    use kit::*;
    node! {
        id: "test_says", name: "Says", about: "Only for tests.", takes: [notes], gives: Sound,
        settings: {
            right: Switch = false, "On which side.";
            more: Percent(0.0..100.0) = 0.0, "A little more.";
        }
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let one = |i: usize| {
                let loud = io.note.velocity + 0.5;
                let level = (io.note.pitch.at(i) * loud + set.more.at(i) * 0.004) * 1e-6;
                match set.right.at(i) {
                    true => Stereo {
                        left: Wide::ZERO,
                        right: level,
                    },
                    false => Stereo {
                        left: level,
                        right: Wide::ZERO,
                    },
                }
            };
            // Tests aren't optimised, and with 32 sums a block this took most of their time. The pitch and the setting go in a
            // straight line and the switch changes once, so if both ends are the same, all of it is.
            let last = BLOCK - 1;
            let is_steady = io.note.pitch.at(0) == io.note.pitch.at(last)
                && set.more.at(0) == set.more.at(last)
                && set.right.at(0) == set.right.at(last);
            io.sound = if is_steady {
                [one(0); BLOCK]
            } else {
                std::array::from_fn(one)
            };
        }
    }
}

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn person() -> Ask {
    Ask::person(by())
}

fn an_agent() -> Ask {
    Ask::agent(By::new(&Who::new("a2"), 0, 2)).at(When::Now)
}

fn edit(song: &mut Song, steps: Vec<Step>) {
    song.edit(steps, by()).unwrap();
}

fn notes(notes: &[(i64, i64, i64)]) -> Vec<NewNote> {
    let notes = notes.iter().map(|(at, len, pitch)| NewNote {
        at: Ticks(*at),
        pitch: *pitch,
        len: Ticks(*len),
        vel: 40 + (at / 120 + pitch) % 80,
    });
    notes.collect()
}

fn put(song: &mut Song, to: ClipAt, (repeats, from): (i64, i64), inside: Vec<NewNote>) -> Id {
    let mut draft = song.draft();
    let clip = NewClip {
        name: "Idea".into(),
        repeats: Ticks(repeats),
        from: Ticks(from),
        notes: inside,
        curves: vec![],
        signature: None,
        to,
    };
    let put = draft.put_clip(clip).unwrap();
    let steps = draft.steps().to_vec();
    drop(draft);
    edit(song, steps);
    put.clip
}

/// How long a note of these tracks still fades once it's let go, and the ticks that takes.
const RELEASE_MS: f64 = 1.0;
const RELEASE: i64 = (RELEASE_MS as usize * 48).div_ceil(TICK) as i64;

/// Behind everything in here. A song stops at its end, and a jam goes on past its last clip.
const FAR: Ticks = Ticks(1_000 * BAR);

/// Two tracks that say what they play, and nothing else.
fn two_tracks() -> (Song, [Id; 2]) {
    let mut song = Song::new(translator::nodes());
    let tempo = song.records().of(Kind::Tempo).next().unwrap().0;
    let end = Step::set(Id::SONG, "end", FAR);
    edit(&mut song, vec![Step::set(tempo, "bpm", 120.0), end]);
    let tracks = [false, true].map(|right| {
        let (track, mut steps) = song.new_track(["One", "Two"][usize::from(right)], 1, 1.0);
        edit(&mut song, std::mem::take(&mut steps));
        let (all, says) = (song.new_id(Kind::Node), song.new_id(Kind::Node));
        for (id, holder, is) in [(all, track, "notes"), (says, all, "test_says")] {
            let fields: [(&str, Value); 4] = [
                ("in", holder.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            steps.push(Step::make(id, fields));
        }
        steps.push(Step::set(all, "set.attack", 0.1));
        steps.push(Step::set(all, "set.release", RELEASE_MS));
        steps.push(Step::set(says, "set.right", right));
        let mute = song.records().own_node(track, Part::Mute).unwrap();
        for (from, to, into) in [(says, all, "out"), (all, mute, "sound")] {
            let ends = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Cable), ends));
        }
        edit(&mut song, steps);
        track
    });
    (song, tracks)
}

/// A song that's played by the real engine, with what was heard on each running tick.
struct Jam {
    open: OpenSong,
    heard: BTreeMap<i64, [f32; 2]>,
    /// What played on each of those steps, for [`from_a_top`].
    seen: BTreeMap<i64, Seen>,
    /// Whether a keep brought a change along that waited on a clip it cut. Then that's heard right after the press.
    brought: bool,
}

/// Where the song was, and each clip that was launched: which, on which running tick, how long its loop is and how far in it began.
struct Seen {
    song: i64,
    round: Option<(Ticks, Ticks)>,
    clips: Vec<(Id, [i64; 3])>,
}

impl Seen {
    fn now(open: &OpenSong) -> Seen {
        let stage = open.stage();
        let clips = stage.tracks().into_iter().filter_map(|one| {
            let OnTrack::Clip { clip, since, .. } = one.plays else {
                return None;
            };
            let record = stage.sound().get(clip)?;
            let time = |field| record.get(field).and_then(Value::time).map(|at| at.0);
            Some((clip, [since.0, time("loop")?, time("from")?]))
        });
        Seen {
            song: stage.now().song.0,
            round: stage.course().goes_round(),
            clips: clips.collect(),
        }
    }
}

/// Where the last bars should begin, worked out from what was seen on the way and not from the log. `None` if nothing says so.
/// All bars of a jam are as long, and `end` is the last bar line.
fn from_a_top(jam: &Jam, keep: &Keep, end: i64, long: i64) -> Option<i64> {
    let (count, most) = (keep.bars as i64, keep.most as i64);
    let press = keep.moment.0;
    let now = jam.seen.range(..=press).next_back()?.1;
    let round = now.round;
    let mut all: Vec<(i64, i64, Option<Id>)> = vec![];
    all.extend(round.map(|(from, to)| (to.0 - from.0, i64::MIN, None)));
    all.extend(
        now.clips
            .iter()
            .map(|(id, [since, long, _])| (*long, *since, Some(*id))),
    );
    all.sort_by_key(|(long, since, id)| (-*long, *since, *id));
    let later = |at: i64| jam.seen.range(at + 1..=press).map(|(at, seen)| (*at, seen));
    let newest_has_place = has_place(jam, end - count * long, end, long);
    for (round_long, _, id) in all {
        for newer in 0..=most - count {
            let from = end - (newer + count) * long;
            if newer * long >= round_long || count * long < round_long {
                break;
            }
            let is_top = match id {
                None => {
                    let (a, b) = round.unwrap();
                    // It can be between two steps, and what's seen right on a jump is from before it.
                    let on = later(from).next();
                    let on = on.is_some_and(|(at, seen)| seen.song - (at - from) == a.0);
                    let songs = that_go_on(jam, from + 1..press + 1);
                    on && songs.iter().all(|(_, song)| (a.0..=b.0).contains(song))
                }
                Some(id) => {
                    let is = now.clips.iter().find(|(one, _)| *one == id).unwrap();
                    let [since, long, into] = is.1;
                    let stays = later(from).all(|(_, seen)| seen.clips.contains(is));
                    stays && from >= since && (from == since || (from - since + into) % long == 0)
                }
            };
            if is_top && (!newest_has_place || has_place(jam, from, from + count * long, long)) {
                return Some(from);
            }
        }
    }
    None
}

/// How much further the running clock was than the song, and where the song was, on each of these steps. What's seen right on a jump
/// can be from before it or after it, or from one that was called off just then. So a step that the next doesn't go on from says
/// nothing, and isn't in here.
fn that_go_on(jam: &Jam, steps: std::ops::Range<i64>) -> Vec<(i64, i64)> {
    let all = jam.seen.range(steps);
    let all: Vec<_> = all.map(|(at, seen)| (at - seen.song, seen.song)).collect();
    let on = all.windows(2).filter(|two| two[0].0 == two[1].0);
    on.map(|two| two[0]).collect()
}

/// Whether the song went straight on between these running ticks, from a bar line of its own. All its bars are this long.
fn has_place(jam: &Jam, from: i64, to: i64, long: i64) -> bool {
    let all = that_go_on(jam, from + 1..to);
    let (first, _) = all[0];
    (from - first) % long == 0 && all.iter().all(|(apart, _)| *apart == first)
}

/// Whether nothing began in these running ticks. What rang on into them is over by then.
fn is_silent(jam: &Jam, from: i64, to: i64) -> bool {
    let mut heard = jam.heard.range(from + 40..to);
    heard.all(|(_, sound)| *sound == [0.0, 0.0])
}

/// The press that this came from. Those of [`Keep::bars`] are the last ones before it.
fn press_for(keep: &Keep) -> KeepPress {
    KeepPress::New(ToKeep {
        bars: WhichBars::Last(keep.bars),
        moment: keep.moment,
        at: Some(keep.at),
    })
}

fn bar_of_the_song(bar: i64) -> WhichBars {
    WhichBars::OfTheSong {
        from: Ticks(bar * BAR),
        until: Ticks((bar + 1) * BAR),
    }
}

fn running(open: &OpenSong) -> i64 {
    link::Dawai::playback(open).running.0
}

impl Jam {
    fn new(song: Song) -> Jam {
        let helper = Helper {
            program: env!("CARGO_BIN_EXE_dawai").into(),
            words: vec!["run-players".into()],
        };
        Jam {
            open: OpenSong::new(song, Moves::Steps).runs_players_by(helper),
            heard: BTreeMap::new(),
            seen: BTreeMap::new(),
            brought: false,
        }
    }

    /// Plays on by so many ticks. Where the song doesn't go straight on, those few ticks aren't written down.
    fn goes(&mut self, ticks: i64) {
        for _ in 0..ticks / STEP {
            // At an end that's nearer than usual it has stopped. The jam goes on.
            if link::Dawai::playback(&self.open).has_ended {
                self.plays();
            }
            let before = running(&self.open);
            // The stage is a little ahead of what's heard. After a pause its clock can have gone back.
            let ahead = self.open.stage().now().running.0;
            self.seen.split_off(&ahead);
            self.seen.insert(ahead, Seen::now(&self.open));
            let mut sound = vec![];
            let much = STEP as usize * TICK;
            let open = &mut self.open;
            open.go_on(much, |piece| sound.extend_from_slice(piece))
                .unwrap();
            if running(open) - before == STEP {
                let each = sound.iter().skip(TICK / 2).step_by(TICK);
                self.heard.extend((before..).zip(each.copied()));
            }
        }
    }

    fn plays(&mut self) {
        link::Dawai::play(&mut self.open, true, by()).unwrap();
    }

    /// After a pause: three times in four from the play marker, somewhere else each time, with what's launched from its top.
    fn plays_on_or_anew(&mut self) {
        // Without the dice, so that the jams stay what they were in everything else.
        let n = running(&self.open) / STEP;
        if n % 4 == 0 {
            return self.plays();
        }
        let marker = Ticks(n % 40 * 480);
        link::Dawai::moves_the_play_marker(&mut self.open, marker).unwrap();
        let ends = self.open.stage().play_begins_at() != marker;
        link::Dawai::play(&mut self.open, false, by()).unwrap();
        // At the end or after it, the song begins at its start.
        let begins = if ends { Ticks(0) } else { marker };
        assert_eq!(self.open.stage().now().song, begins);
    }

    fn cue(&mut self, act: Act, when: When) {
        let _ = self.open.cue("it", vec![act], person().at(when));
    }

    fn would(&self, bars: usize, at: Option<i64>) -> Result<Keep, CantKeep> {
        self.open.stage().would_keep(&ToKeep {
            bars: WhichBars::Last(bars),
            moment: Ticks(running(&self.open)),
            at: at.map(Ticks),
        })
    }

    /// Presses Keep for what was asked before, as nothing has happened since: it has to do the same.
    fn keeps(&mut self, keep: &Keep) -> u64 {
        self.presses(&press_for(keep), keep)
    }

    fn presses(&mut self, press: &KeepPress, asked: &Keep) -> u64 {
        let (did, made) = self.open.keep(press, person()).unwrap();
        assert_eq!(did, *asked, "it did something else than it said");
        let landed = made.landed.expect("a person's lands at once");
        self.brought |= landed.edits != [made.number];
        made.number
    }

    fn song(&self) -> Song {
        self.open.stage().song().clone()
    }
}

/// The notes that a song plays from here on, for so many ticks.
fn plays_from(mut song: Song, at: Ticks, ticks: i64) -> BTreeMap<i64, [f32; 2]> {
    if song.records().set_end().is_none() {
        edit(&mut song, vec![Step::set(Id::SONG, "end", FAR)]);
    }
    let mut jam = Jam::new(song);
    link::Dawai::jump(&mut jam.open, at, by()).unwrap();
    jam.plays();
    jam.goes(ticks);
    jam.heard
}

/// Holds what was kept against what was heard, and says how many ticks were compared. `all` also those that weren't written,
/// because they were in the song already.
fn compares(jam: &Jam, keep: &Keep, tracks: [Id; 2], all: bool, what: &str) -> usize {
    let (from, to) = (keep.heard.0.0, keep.heard.1.0);
    // What's kept after a set end is only heard once that's taken away. Then the clips that were there before are heard too.
    let mut song = jam.song();
    // What only played the timeline isn't written, also if it was edited since. Another end is such an edit. So from the first end
    // there has been on, what isn't written may have been silent. Whatever was heard there has to be there, or Keep forgot it.
    let ends = song.since(0).flat_map(|change| &change.facts);
    let ends = ends.filter_map(|fact| match fact {
        Fact::Set {
            id: Id::SONG,
            field,
            was,
            now,
        } if field.to_string() == "end" => Some([was, now]),
        _ => None,
    });
    let ends = ends.flatten().flatten().filter_map(Value::time);
    let first_end = ends.min();
    if song.records().set_end().is_some() {
        edit(&mut song, vec![Step::clear(Id::SONG, "end")]);
    }
    let kept = plays_from(song, keep.at, to - from);
    let mut count = 0;
    for (side, track) in tracks.into_iter().enumerate() {
        let written = keep.writes_on(track);
        if keep.left_out.iter().any(|(on, ..)| *on == Some(track)) {
            continue; // it says itself that it can't sound the same
        }
        // What was let go right before these bars still fades in the first ticks, and what's played from a start fades in over
        // 5 ms, which is ten ticks.
        for tick in from + 12..to - 2 {
            let place = Ticks(tick - from + keep.at.0);
            let is_written = written.iter().any(|(a, b)| *a <= place && place < *b);
            if !all && !is_written {
                continue;
            }
            let Some(heard) = jam.heard.get(&tick) else {
                continue;
            };
            // A curve is less than this, and every note is more.
            let after_an_end = !is_written && first_end.is_some_and(|end| end <= place);
            if after_an_end && heard[side].abs() < 1e-6 {
                continue;
            }
            // Not while a note begins or fades, which is over in two ticks, nor while a setting slides to where a curve jumps. A
            // curve's line is slower than this.
            let is_steady = |at: i64| {
                let near = jam.heard.get(&at);
                near.is_some_and(|x| (x[side] - heard[side]).abs() < 1e-8)
            };
            if !(tick - 2..=tick + 2).all(is_steady) {
                continue;
            }
            let near = (tick - from - 2..=tick - from + 2).filter_map(|at| kept.get(&at));
            let near: Vec<f32> = near.map(|one| one[side]).collect();
            if near.is_empty() {
                continue;
            }
            // A jump that the engine sees coming is over by its moment, so a setting slides there for 5 ms before it. When it was
            // heard, nobody may have known of it yet. No slide is as much as from one note to the next.
            let (low, high) = near.iter().fold((f32::MAX, f32::MIN), |(low, high), one| {
                (low.min(*one), high.max(*one))
            });
            if (1e-8..4.5e-7).contains(&(high - low)) {
                continue;
            }
            // The same right before the end, towards a clip after these bars. It wasn't there when they were heard. Nor may what
            // comes after a written stretch have been: the song is as it's written there, and its end can have been another.
            let ends_soon = |(_, b): &(Ticks, Ticks)| (b.0 - 12..b.0).contains(&place.0);
            let is_at_an_end = tick >= to - 12 || written.iter().any(ends_soon);
            if is_at_an_end && high - low >= 1e-8 {
                continue;
            }
            // Before a written stretch the song can be another than was heard: somebody has edited it since, such as its end, and
            // that edit stays. What's let go there now still fades in what's written, for as long as the box's release.
            let fades_in = |(at, _): &(Ticks, Ticks)| {
                let into = place.0 - at.0;
                let before = tick - into - 3;
                let was = jam.heard.get(&before).zip(kept.get(&(before - from)));
                let is_other = was.is_some_and(|(was, is)| (was[side] - is[side]).abs() >= 3e-8);
                (0..RELEASE).contains(&into) && is_other
            };
            if written.iter().any(fades_in) {
                continue;
            }
            count += 1;
            // Automation stays where it is at an end, and goes on where that's taken away: up to a curve's part.
            let off = if after_an_end { 4.5e-7 } else { 3e-8 };
            let is_same = near.iter().any(|one| (one - heard[side]).abs() < off);
            assert!(
                is_same,
                "{what}: {track} on {tick}, {} after the start: {} was heard, and {near:?} kept\n{keep:?}",
                tick - from,
                heard[side]
            );
        }
    }
    count
}

/// What's written on a track's timeline: where from and until when, how long it goes round, how far in it begins, and its notes.
type Written = Vec<([i64; 4], Vec<String>)>;

fn timeline(song: &Song, track: Id) -> Written {
    let records = song.records();
    let clips = records.of(Kind::Clip);
    let clips = clips.filter(|(_, clip)| clip.owner() == Some(track));
    let all = clips.filter_map(|(id, clip)| {
        let time = |field| clip.get(field).and_then(Value::time).map(|at| at.0);
        let notes = records.of(Kind::Note);
        let notes = notes.filter(|(_, note)| note.owner() == Some(id));
        let notes = notes.map(|(_, note)| {
            let fields = ["at", "len", "pitch", "vel"].map(|field| note.get(field));
            format!("{fields:?}")
        });
        let mut notes: Vec<String> = notes.collect();
        notes.sort();
        let at = time("at")?;
        let place = [at, at + time("for")?, time("loop")?, time("from")?];
        Some((place, notes))
    });
    all.collect()
}

/// Everywhere that Keep doesn't say it writes, the timeline is as it was: the same notes, as far into the same loop. So also where
/// it leaves a track that only played what's written, and what was heard there can't tell.
fn leaves_the_rest(before: &Song, jam: &Jam, keep: &Keep, tracks: [Id; 2], what: &str) {
    for track in tracks {
        let (was, is) = (timeline(before, track), timeline(&jam.song(), track));
        let end = was.iter().chain(&is).map(|(place, _)| place[1]).max();
        let writes = keep.writes_on(track);
        for place in (0..end.unwrap_or(0)).step_by(20) {
            if writes.iter().any(|(a, b)| (a.0..b.0).contains(&place)) {
                continue;
            }
            let [was, is] = [&was, &is].map(|all| {
                let on = all
                    .iter()
                    .find(|([at, until, ..], _)| (*at..*until).contains(&place));
                on.map(|([at, _, long, from], notes)| {
                    (long, (place - at + from).rem_euclid(*long), notes)
                })
            });
            assert_eq!(is, was, "{what}: {track} isn't as it was at {place}");
        }
    }
}

fn random_notes(dice: &mut Dice, repeats: i64) -> Vec<NewNote> {
    let mut all = vec![];
    for n in 0..dice.whole(1, 6) {
        let at = 120 * dice.whole(0, repeats / 120 - 1);
        // Each has a pitch of its own, so no two are the same note.
        all.push((at, 60 * dice.whole(1, 40), 40 + 7 * n));
    }
    let mut all = notes(&all);
    // As loud in every clip. Where one clip of the timeline follows another, a held note that both have goes on as loud as it
    // was, also if the second has it louder. That's the engine's rule, so what's kept can't differ.
    for note in &mut all {
        note.vel = 40 + note.pitch * 7 % 80;
    }
    all
}

/// Both tracks with clips on the timeline, and each with two in the grid.
fn random_song(dice: &mut Dice) -> (Song, [Id; 2], Vec<Id>) {
    let (mut song, tracks) = two_tracks();
    if dice.one_in(3) {
        let signature = song.records().of(Kind::Signature).next().unwrap().0;
        let fields = [("top", 7), ("bottom", 8)];
        let steps = fields.map(|(field, to)| Step::set(signature, field, to));
        edit(&mut song, steps.into());
    }
    let mut grid = vec![];
    for track in tracks {
        let mut at = 0;
        while at < 24 * BAR {
            at += 480 * dice.whole(0, 6);
            let (long, repeats) = (480 * dice.whole(2, 24), 480 * dice.whole(1, 9));
            let (inside, from) = (random_notes(dice, repeats), 120 * dice.whole(0, 3));
            let to = ClipAt::Song {
                track,
                at: Ticks(at),
                long: Some(Ticks(long)),
            };
            put(&mut song, to, (repeats, from), inside);
            at += long;
        }
        for _ in 0..2 {
            let repeats = 480 * dice.whole(1, 9);
            let (inside, from) = (random_notes(dice, repeats), 120 * dice.whole(0, 3));
            let to = ClipAt::Grid {
                track,
                row: RowAt::Free("Row".into()),
            };
            grid.push(put(&mut song, to, (repeats, from), inside));
        }
    }
    (song, tracks, grid)
}

/// What players in a jam play. As in a random clip, no two of a loop's notes have the same pitch, and a pitch is always as loud.
const PLAYERS: [&str; 4] = [
    // Another chord in every loop, held to its end. So it's often held over a bar line.
    "function loop({n}) { return [0, 4, 7].map(i => note(0, 41 + n % 9 + i, 99)) }",
    // Other notes each time.
    "function loop({random, beats}) {
        const at = () => Math.floor(random() * beats * 8) / 8
        return [0, 1, 2, 3, 4].map(i => note(at(), 45 + 6 * i, 0.25 + 2 * random()))
    }",
    // What's written, a little higher. The same in every loop.
    "function loop({notes}) { return notes.map(one => note(one.at, one.pitch + 12, one.length)) }",
    // Every third loop is late, and that leaves what's written.
    "function loop({n}) { while (n % 3 == 0); return [note(0.5, 90 + n % 5, 99)] }",
];
const NOTE: &str = "
    const note = (at, pitch, length) => ({at, pitch, length, velocity: 40 + pitch * 7 % 80})";

/// Puts players on some clips, on the timeline and in the grid.
fn with_players(song: &mut Song, dice: &mut Dice) -> Vec<Id> {
    let clips: Vec<Id> = song.records().of(Kind::Clip).map(|(id, _)| id).collect();
    let some = |_| {
        let player = song.new_id(Kind::Player);
        let code = PLAYERS[dice.whole(0, 3) as usize];
        let fields: [(&str, Value); 5] = [
            ("name", "Player".into()),
            ("on", dice.pick(clips.iter().copied()).unwrap().into()),
            ("code", format!("{code}{NOTE}").into()),
            ("seed", dice.whole(1, 1_000).into()),
            ("by", "Fern".into()),
        ];
        (player, Step::make(player, fields))
    };
    let (players, steps): (Vec<Id>, Vec<Step>) = (0..12).map(some).unzip();
    edit(song, steps);
    players
}

/// Players on the song. Each gives notes for one track or for both.
const ON_THE_SONG: [&str; 4] = [
    // Some are held over bar lines and over the edges of clips.
    "function loop({random}) {
        const at = () => Math.floor(random() * 128) / 8
        return {One: [0, 1, 2, 3, 4, 5].map(i => note(at(), 42 + 6 * i, 0.25 + 12 * random()))}
    }",
    // The same in every loop, and nothing on the other track.
    "function loop() { return {One: [], Two: [0, 5, 9].map(at => note(at + 0.5, 48 + at, 3))} }",
    // What's written, a little higher.
    "function loop({tracks}) {
        return {Two: tracks.Two.map(one => note(one.at, one.pitch + 12, one.length))}
    }",
    // Every third loop is late.
    "function loop({n}) {
        while (n % 3 == 0);
        return {One: [note(1, 60 + n % 5, 9)], Two: [note(3.5, 70 + n % 5, 99)]}
    }",
];

fn on_the_song(song: &mut Song, code: &str) -> Id {
    a_player(song, Id::SONG, code)
}

fn a_player(song: &mut Song, on: Id, code: &str) -> Id {
    let player = song.new_id(Kind::Player);
    let fields: [(&str, Value); 5] = [
        ("name", "Song".into()),
        ("on", on.into()),
        ("code", format!("{code}{NOTE}").into()),
        ("seed", 7i64.into()),
        ("by", "Fern".into()),
    ];
    edit(song, vec![Step::make(player, fields)]);
    player
}

/// Gives each clip a curve that moves what its track says, with lines, jumps, and points beyond its loop.
fn with_curves(song: &mut Song, dice: &mut Dice) {
    let clips: Vec<Id> = song.records().of(Kind::Clip).map(|(id, _)| id).collect();
    for clip in clips {
        let mut at = 120 * dice.whole(0, 4);
        let points = (0..dice.whole(1, 6)).map(|_| {
            let (now, value) = (at, 25.0 * dice.whole(0, 4) as f64);
            at += 240 * dice.whole(1, 6);
            (now, value, dice.one_in(2))
        });
        let points = points.collect();
        curve_in(song, clip, points);
    }
}

/// Each point is where it is, what it sets, and whether a line goes on from it.
fn curve_in(song: &mut Song, clip: Id, points: Vec<(i64, f64, bool)>) {
    let records = song.records();
    let track = records.get(clip).and_then(|clip| clip.owner());
    let says = records.of(Kind::Node).find(|(id, node)| {
        node.get("is") == Some(&"test_says".into()) && records.track_of(*id) == track
    });
    let says = says.unwrap().0;
    curve_of(song, says, Some(clip), points);
}

/// Without a clip it's the arrangement's.
fn curve_of(song: &mut Song, node: Id, clip: Option<Id>, points: Vec<(i64, f64, bool)>) {
    let of = CurveOf {
        node,
        setting: "more".into(),
        clip,
    };
    let points = points.into_iter().map(|(at, value, line)| Timed {
        at: Ticks(at),
        value: value.into(),
        line,
    });
    let points = points.collect();
    let mut draft = song.draft();
    let jump = false;
    draft.put_points(PutPoints { of, points, jump }).unwrap();
    let steps = draft.steps().to_vec();
    drop(draft);
    edit(song, steps);
}

/// Someone starts or stops a player, now or in the middle of a loop as likely as on a line.
fn starts_or_stops(jam: &mut Jam, dice: &mut Dice, players: &[Id]) {
    let when = [When::Now, When::Now, When::Beat, When::Bar][dice.whole(0, 3) as usize];
    // Best one whose clip plays.
    let plays = jam.open.stage().tracks().into_iter();
    let song = jam.open.stage().song().records();
    let here = jam.open.stage().now().song;
    let is_heard = |player: &&Id| {
        let clip = song.value(**player, "on").and_then(|on| on.id());
        let Some(clip) = clip else { return false };
        if clip == Id::SONG {
            return true;
        }
        let time = |field| song.value(clip, field)?.time();
        plays.clone().any(|one| match one.plays {
            stage::OnTrack::Clip { clip: on, .. } => on == clip,
            stage::OnTrack::Timeline => time("at").is_some_and(|at| {
                let track = song.get(clip).and_then(|clip| clip.owner());
                track == Some(one.track) && (at.0..at.0 + time("for").unwrap().0).contains(&here.0)
            }),
            _ => false,
        })
    };
    let heard: Vec<Id> = players.iter().filter(is_heard).copied().collect();
    let all = match heard.is_empty() || dice.one_in(4) {
        true => players.to_vec(),
        false => heard,
    };
    let player = dice.pick(all).unwrap();
    let act = match dice.one_in(4) {
        true => Act::EndPlayer { player },
        false => Act::StartPlayer { player },
    };
    jam.cue(act, when);
}

fn performs(jam: &mut Jam, dice: &mut Dice, tracks: [Id; 2], grid: &[Id], edits: bool) {
    let when = [When::Now, When::Beat, When::Bar][dice.whole(0, 2) as usize];
    let track = tracks[dice.whole(0, 1) as usize];
    match dice.whole(1, if edits { 13 } else { 9 }) {
        1..=4 => {
            let clip = dice.pick(grid.iter().copied()).unwrap();
            jam.cue(Act::Launch { clip }, when);
        }
        5 => jam.cue(Act::Silence { track }, when),
        6 => jam.cue(Act::Back { track: Some(track) }, when),
        7 => {
            let to = Ticks(480 * dice.whole(0, 80));
            link::Dawai::jump(&mut jam.open, to, by()).unwrap();
        }
        8 => {
            link::Dawai::pause(&mut jam.open, by()).unwrap();
            jam.goes(8 * dice.whole(1, 100));
            jam.plays_on_or_anew();
        }
        9 => {
            let from = Ticks(BAR * dice.whole(0, 6));
            let to = Ticks(from.0 + BAR * dice.whole(1, 3));
            let loops = match dice.one_in(2) {
                true => Loops::Off,
                false => Loops::These { from, to },
            };
            jam.cue(Act::Loop(loops), when);
        }
        10 | 11 => {
            let records = jam.open.stage().song().records();
            let note = dice.pick(records.of(Kind::Note).map(|(id, _)| id)).unwrap();
            let step = match dice.whole(1, 3) {
                1 => Step::set(note, "pitch", dice.whole(30, 90)),
                2 => Step::set(note, "len", Value::Time(Ticks(60 * dice.whole(1, 30)))),
                _ => Step::Remove(note),
            };
            let _ = jam.open.edit(vec![step], person().at(when));
        }
        12 => {
            let newest = jam.open.stage().song().since(0).next_back();
            let newest = newest.unwrap().number;
            let _ = jam.open.undo(newest, person().at(when));
        }
        _ => {
            let clip = dice.pick(grid.iter().copied()).unwrap();
            let long = Value::Time(Ticks(480 * dice.whole(1, 9)));
            let step = Step::set(clip, "loop", long);
            let _ = jam.open.edit(vec![step], person().at(when));
        }
    }
}

/// How many things happen in a jam, and how many steps apart. Each is played twice by the real engine, so the quick ones are short.
type Length = ([i64; 2], [i64; 2]);
const SHORT: Length = ([1, 3], [20, 500]);
const LONG: Length = ([4, 14], [20, 1_900]);

/// What an edit brings is over by then in the engine, and the next thing is on time.
const AFTER_AN_EDIT: i64 = 3 * STEP;

/// The same every time for a seed.
fn a_jam(seed: u64, (many, apart): Length) -> (Jam, [Id; 2], Dice) {
    let mut dice = Dice::new(seed.wrapping_mul(0x9e3779b97f4a7c15));
    let (mut song, tracks, grid) = random_song(&mut dice);
    let mut more = Dice::new(seed);
    let mut players = match has_players(seed) {
        true => with_players(&mut song, &mut more),
        false => vec![],
    };
    if has_players_on_the_song(seed) {
        players.extend(ON_THE_SONG.map(|code| on_the_song(&mut song, code)));
    }
    if has_curves(seed) {
        with_curves(&mut song, &mut more);
    }
    let mut ends = Dice::new(seed.rotate_left(32));
    if has_an_end(seed) {
        edit(&mut song, vec![another_end(&mut ends)]);
    }
    let mut jam = Jam::new(song);
    jam.plays();
    for _ in 0..dice.whole(many[0], many[1]) {
        jam.goes(STEP * dice.whole(apart[0], apart[1]));
        if has_an_end(seed) && ends.one_in(3) {
            let when = person().at([When::Now, When::Bar][ends.whole(0, 1) as usize]);
            let _ = jam.open.edit(vec![another_end(&mut ends)], when);
            // A launch right after it would begin late: #2092, and the test below.
            jam.goes(AFTER_AN_EDIT);
        }
        for _ in 0..if players.is_empty() {
            0
        } else {
            more.whole(1, 3)
        } {
            starts_or_stops(&mut jam, &mut more, &players);
            jam.goes(STEP * more.whole(0, 400));
        }
        performs(&mut jam, &mut dice, tracks, &grid, has_edits(seed));
    }
    jam.goes(STEP * dice.whole(960, 2_900));
    (jam, tracks, dice)
}

/// In one jam of five the song's end is where the jam gets to, and moves now and then.
fn has_an_end(seed: u64) -> bool {
    seed % 5 == 4
}

/// Somewhere that a jam comes to, or far behind it. Never none: then it would be where the last clip ends, and a keep after that
/// would move it, so the press would be heard.
fn another_end(dice: &mut Dice) -> Step {
    match dice.one_in(5) {
        true => Step::set(Id::SONG, "end", FAR),
        false => Step::set(Id::SONG, "end", Ticks(480 * dice.whole(2, 48))),
    }
}

/// In one jam of three, half of them with edits.
fn has_players(seed: u64) -> bool {
    seed.is_multiple_of(3)
}

/// In two of three of those.
fn has_players_on_the_song(seed: u64) -> bool {
    has_players(seed) && !seed.is_multiple_of(9)
}

/// In those with players and without edits, so that only the notes differ from one loop to the next.
fn has_curves(seed: u64) -> bool {
    has_players(seed) && !has_edits(seed)
}

fn has_edits(seed: u64) -> bool {
    seed.is_multiple_of(2)
}

/// Goes on for a bar and a half, or until the song comes to what was just kept, by a loop or because that lies ahead: there it's
/// to be heard. Gives a moment before that, which is now if the song is there already and a track plays the timeline.
fn goes_on_until_whats_kept(jam: &mut Jam, keep: &Keep) -> i64 {
    let song = |jam: &Jam| jam.open.stage().now().song;
    let is_kept = |place: Ticks| (keep.at..keep.until).contains(&place);
    let plays = jam.open.stage().tracks();
    let follows = |one: &stage::TrackPlays| matches!(one.plays, stage::OnTrack::Timeline);
    if is_kept(song(jam)) && plays.iter().any(follows) {
        return running(&jam.open);
    }
    let end = running(&jam.open) + BAR + BAR / 2;
    while running(&jam.open) < end {
        let (moment, place) = (running(&jam.open), song(jam));
        jam.goes(STEP * 8);
        if song(jam) < place || (is_kept(song(jam)) && !is_kept(place)) {
            return moment;
        }
    }
    end
}

/// Asks for the last bar up to the last 8, and compares where they begin with what was seen. How often that was at a top, and how
/// often newer bars were left out for it.
fn begin_at_tops(jam: &Jam, long: i64, far: Ticks, jam_is: &str) -> (usize, usize) {
    let (mut began, mut left) = (0, 0);
    for count in 1..=8 {
        let Ok(keep) = jam.would(count, Some(far.0)) else {
            continue;
        };
        let newer = keep.top.map_or(0, |top| top.newer as i64);
        let end = keep.heard.1.0 + newer * long;
        let what = format!("{jam_is}, the last {count} bars: {:?}", keep.top);
        let from = from_a_top(jam, &keep, end, long);
        // There's nothing to keep in bars without a sound, and then it's the newest.
        let much = keep.bars as i64 * long;
        let from = from.filter(|from| {
            let is_the_newest = keep.top.is_none() && *from != end - much;
            !(is_the_newest && is_silent(jam, *from, from + much))
        });
        assert_eq!(keep.top.map(|_| keep.heard.0.0), from, "{what}");
        // Where the newest could be kept without saying where they go, these can too.
        if has_place(jam, end - keep.bars as i64 * long, end, long) {
            let there = jam.would(count, None);
            let no = matches!(there, Err(CantKeep::NeedsAPlace { .. }));
            assert!(!no, "{what}");
        }
        began += usize::from(keep.top.is_some());
        left += usize::from(newer > 0);
    }
    (began, left)
}

/// Clips and bars that go round, mostly on bar lines, with everything that can move a top.
fn rounds(seeds: impl Iterator<Item = u64>) -> (usize, usize) {
    let mut all = (0, 0);
    for seed in seeds {
        let mut dice = Dice::new(seed);
        let (mut song, tracks) = two_tracks();
        let clips: [Id; 4] = std::array::from_fn(|n| {
            let track = tracks[n % 2];
            let row = RowAt::New(format!("Row {n}"));
            let long = BAR * dice.whole(1, 6);
            let from = if dice.one_in(3) { BAR } else { 0 };
            let inside = notes(&[(0, 400, 50 + n as i64)]);
            put(
                &mut song,
                ClipAt::Grid { track, row },
                (long, from % long),
                inside,
            )
        });
        let mut jam = Jam::new(song);
        jam.plays();
        for _ in 0..dice.whole(3, 9) {
            jam.goes(STEP * dice.whole(100, 4_000));
            let clip = dice.pick(clips.iter().copied()).unwrap();
            let when = if dice.one_in(6) {
                When::Beat
            } else {
                When::Bar
            };
            match dice.whole(1, 10) {
                1..=5 => jam.cue(Act::Launch { clip }, when),
                6 | 7 => {
                    let from = Ticks(BAR * dice.whole(0, 9));
                    let to = Ticks(from.0 + BAR * dice.whole(1, 6));
                    let loops = Loops::These { from, to };
                    let loops = if dice.one_in(3) { Loops::Off } else { loops };
                    jam.cue(Act::Loop(loops), when);
                }
                8 => {
                    let long = Value::Time(Ticks(BAR * dice.whole(1, 6)));
                    let step = Step::set(clip, "loop", long);
                    let _ = jam.open.edit(vec![step], person().at(when));
                }
                9 => {
                    let to = Ticks(BAR * dice.whole(0, 12));
                    link::Dawai::jump(&mut jam.open, to, by()).unwrap();
                }
                _ => {
                    link::Dawai::pause(&mut jam.open, by()).unwrap();
                    jam.plays_on_or_anew();
                }
            }
        }
        jam.goes(STEP * dice.whole(1_000, 9_000));
        let (began, left) = begin_at_tops(&jam, BAR, Ticks(60 * BAR), &format!("rounds {seed}"));
        all = (all.0 + began, all.1 + left);
    }
    println!(
        "{} times the last bars began at a top, {} times without the newest",
        all.0, all.1
    );
    all
}

#[test]
fn the_last_bars_begin_at_tops_that_were_heard() {
    let (began, left) = rounds(1..=2);
    assert!(began > 2 && left > 0, "{began} and {left}");
}

#[test]
#[ignore = "./check full runs it"]
fn the_last_bars_begin_at_tops_that_were_heard_in_full() {
    let first = from_outside("KEEP_SEED", 100);
    let (began, left) = rounds(first..first + from_outside("KEEP_JAMS", 20));
    assert!(began > 20 && left > 5, "{began} and {left}");
}

/// How many were kept, how many ticks of them were compared, and how many ticks after the press.
fn jams(seeds: impl Iterator<Item = u64>, length: Length) -> (usize, usize, usize) {
    let (mut curves, mut left_out) = (0, 0);
    let (mut kept, mut many_bars, mut ticks, mut after) = (0, 0, 0, 0);
    let (mut rounds, mut tops) = (0, 0);
    for seed in seeds {
        let (mut jam, tracks, mut dice) = a_jam(seed, length);
        let bars = dice.whole(1, 8) as usize;
        // Bar 31 is past everything, and so is the end of the longest keep.
        let map = jam.open.stage().time_map();
        let far = map.next(time::Line::Bar, Ticks(BAR * 30)).0;
        let place = dice.one_in(3).then_some(far);
        let keep = match jam.would(bars, place) {
            Err(CantKeep::NeedsAPlace { .. }) => jam.would(bars, Some(0)),
            asked => asked,
        };
        let what = format!("jam {seed}, {bars} bars, at {place:?}: {keep:?}");
        let Ok(keep) = keep else { continue };
        let long = map.next(time::Line::Bar, Ticks(1)).0;
        let (began, left) = begin_at_tops(&jam, long, Ticks(far), &format!("jam {seed}"));
        (rounds, tops) = (rounds + began, tops + left);
        let before = jam.song();
        let number = jam.keeps(&keep);
        ticks += compares(&jam, &keep, tracks, !has_edits(seed), &what);
        leaves_the_rest(&before, &jam, &keep, tracks, &what);
        let many = |song: &Song| song.records().of(Kind::Curve).count();
        curves += many(&jam.song()).saturating_sub(many(&before));
        left_out += keep.left_out.len();
        kept += 1;
        many_bars += usize::from(keep.bars > 1);

        // The press itself is never heard: another that did the same until now sounds the same from here on.
        let (mut other, ..) = a_jam(seed, length);
        assert!(
            other.heard == jam.heard,
            "{what}: a jam isn't the same twice"
        );
        if !jam.brought {
            let until = [&mut jam, &mut other].map(|jam| goes_on_until_whats_kept(jam, &keep))[0];
            let pressed = jam.heard.range(keep.moment.0..until);
            after += pressed.count();
            let both = jam.heard.range(..until).zip(other.heard.range(..until));
            // Whatever changes a track's curves lets the engine slide anew, for 5 ms, to where the line is by then. So for 20 ms a
            // curve's part can be off a little, and never by as much as a note is. Then it's the very same again.
            let is_same = |at: i64, a: &[f32; 2], b: &[f32; 2]| {
                let may_slide = has_curves(seed) && at < keep.moment.0 + 40;
                let off = if may_slide { 4.5e-7 } else { 0.0 };
                a.iter().zip(b).all(|(a, b)| (a - b).abs() <= off)
            };
            let differs = both
                .into_iter()
                .find(|((at, a), (other, b))| at != other || !is_same(**at, a, b));
            assert_eq!(differs, None, "{what}: the press is heard");
        }

        jam.open.undo(number, person().at(When::Now)).unwrap();
        let is_as_before = jam.song().records() == before.records();
        assert!(is_as_before, "{what}: it isn't undone");
    }
    println!(
        "{kept} kept, {many_bars} of them more than a bar, {ticks} ticks compared, and {after} after the press. {curves} curves more than before, and {left_out} left out. {rounds} times the last bars began at a top, and {tops} times without the newest"
    );
    (kept, ticks, after)
}

#[test]
fn what_was_heard_is_what_is_kept() {
    let (kept, ticks, after) = jams(1..=3, SHORT);
    assert!(kept > 0 && ticks > 1_000 * kept && after > 1_000 * kept);
}

/// Some of it is from after the end, where only what was launched or played is heard, or from before the end was another.
#[test]
fn what_was_heard_round_an_end_that_is_set_is_what_is_kept() {
    let (kept, ticks, _) = jams([4, 9, 14, 19].into_iter(), SHORT);
    assert!(kept > 1 && ticks > 1_000 * kept);
}

/// How late a clip strikes that's launched so many ticks after another edit. `None` if its first note isn't whole within a bar.
fn strikes_after_an_edit(ticks: i64) -> Option<i64> {
    let (mut song, tracks) = two_tracks();
    let at = |track| ClipAt::Song {
        track,
        at: Ticks(0),
        long: Some(Ticks(4 * BAR)),
    };
    put(&mut song, at(tracks[0]), (BAR, 0), notes(&[(0, 480, 40)]));
    let grid = ClipAt::Grid {
        track: tracks[1],
        row: RowAt::Free("Row".into()),
    };
    let clip = put(&mut song, grid, (BAR, 0), notes(&[(0, 960, 47)]));
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR / 2);
    let end = Step::set(Id::SONG, "end", Ticks(2 * BAR));
    jam.open.edit(vec![end], person().at(When::Now)).unwrap();
    jam.goes(ticks);
    let launch = Act::Launch { clip };
    let asked = jam.open.cue("it", vec![launch], person().at(When::Now));
    let began = asked.unwrap().landed.unwrap().at.running.0;
    jam.goes(BAR);
    // The first that's as loud as the note is in its middle.
    let whole = jam.heard[&(began + 480)][1];
    assert!(whole > 0.0);
    let first = jam.heard.range(began..).find(|(_, x)| x[1] == whole);
    first.map(|(at, _)| at - began)
}

/// Where the jams leave room after an edit, this is why, and that it's enough.
#[test]
fn a_launch_a_little_after_an_edit_strikes_at_once() {
    assert_eq!(strikes_after_an_edit(AFTER_AN_EDIT), Some(0));
}

#[test]
#[ignore = "#2092: known and rare. It begins some 4 ms late, and its first note fades in"]
fn a_launch_right_after_an_edit_strikes_at_once() {
    assert_eq!(strikes_after_an_edit(0), Some(0));
}

/// Twelve long jams, two in each test, so that they're played side by side.
mod what_was_heard_is_what_is_kept_long {
    use super::*;

    fn two(first: u64) {
        let (kept, ticks, after) = jams(first..=first + 1, LONG);
        assert!(kept == 2 && ticks > 2_500 * kept && after > 2_500 * kept);
    }

    #[test]
    #[ignore = "./check full runs it"]
    fn jams_1_and_2_in_full() {
        two(1);
    }

    #[test]
    #[ignore = "./check full runs it"]
    fn jams_3_and_4_in_full() {
        two(3);
    }

    #[test]
    #[ignore = "./check full runs it"]
    fn jams_5_and_6_in_full() {
        two(5);
    }

    #[test]
    #[ignore = "./check full runs it"]
    fn jams_7_and_8_in_full() {
        two(7);
    }

    #[test]
    #[ignore = "./check full runs it"]
    fn jams_9_and_10_in_full() {
        two(9);
    }

    #[test]
    #[ignore = "./check full runs it"]
    fn jams_11_and_12_in_full() {
        two(11);
    }
}

#[test]
#[ignore = "checks/deep runs it"]
fn what_was_heard_is_what_is_kept_in_many_jams() {
    let first = from_outside("KEEP_SEED", 1);
    jams(first..first + from_outside("KEEP_JAMS", 300), LONG);
}

fn from_outside(name: &str, without: u64) -> u64 {
    let given = std::env::var(name).ok();
    given.map_or(without, |given| given.parse().expect("a whole number"))
}

/// One clip on the timeline that goes round, and a launch in bar 3 of one that's 3 beats long and begins one beat in.
fn with_a_launch() -> (Jam, [Id; 2], Id) {
    with_a_launch_after(|_| {})
}

/// The same, with something else done before it, right at the start.
fn with_a_launch_after(first: impl FnOnce(&mut Jam)) -> (Jam, [Id; 2], Id) {
    let (mut song, tracks) = two_tracks();
    let [track, _] = tracks;
    let to = ClipAt::Song {
        track,
        at: Ticks(0),
        long: Some(Ticks(16 * BAR)),
    };
    // One note is held over every bar line.
    put(
        &mut song,
        to,
        (2 * BAR, 0),
        notes(&[(0, 500, 50), (3_000, 2_000, 57)]),
    );
    let row = RowAt::New("Row".into());
    let inside = notes(&[(0, 400, 60), (900, 1_500, 64), (2_600, 280, 67)]);
    let clip = put(&mut song, ClipAt::Grid { track, row }, (2_880, 960), inside);
    let mut jam = Jam::new(song);
    first(&mut jam);
    jam.plays();
    jam.goes(2 * BAR - 200);
    jam.cue(Act::Launch { clip }, When::Bar);
    jam.goes(3 * BAR + 400);
    (jam, tracks, clip)
}

fn clips_of(song: &Song, track: Id) -> Vec<(String, [i64; 4])> {
    let records = song.records();
    let clips = records.naming_of(track, Kind::Clip);
    let clips = clips.filter(|clip| records.value(*clip, "at").is_some());
    let time = |clip, field| records.value(clip, field).unwrap().time().unwrap().0;
    let clips = clips.map(|clip| {
        let name = records.name(clip).unwrap().to_string();
        (name, ["at", "for", "loop", "from"].map(|f| time(clip, f)))
    });
    let mut clips: Vec<_> = clips.collect();
    clips.sort_by_key(|(_, [at, ..])| *at);
    clips
}

/// It begins partway through its loop, where that was.
#[test]
fn a_clip_that_repeated_stays_one_that_goes_round() {
    let (mut jam, tracks, _) = with_a_launch();
    // Of the 3 bars since the launch, the last 2.
    let keep = jam.would(2, None).unwrap();
    assert_eq!((keep.at, keep.until), (Ticks(3 * BAR), Ticks(5 * BAR)));
    assert_eq!(keep.replaces.len(), 1);
    assert!(!keep.replaces[0].is_whole);
    jam.keeps(&keep);
    compares(&jam, &keep, tracks, false, "two bars");
    let own = |at, long, from| ("Idea".to_string(), [at, long, 2 * BAR, from]);
    let into = (960 + BAR) % 2_880;
    let all = [
        own(0, 3 * BAR, 0),
        ("Idea".to_string(), [3 * BAR, 2 * BAR, 2_880, into]),
        own(5 * BAR, 11 * BAR, BAR),
    ];
    assert_eq!(clips_of(&jam.song(), tracks[0]), all);
}

/// The second track has no clip at all. Its notes differ in each of the player's loops.
#[test]
fn what_a_player_on_the_song_gave_where_no_clip_is_becomes_one_clip_with_the_tracks_name() {
    let (mut song, tracks) = two_tracks();
    let code = "function loop({n}) { return {Two: [note(n, 50 + n, 2), note(13, 60 + n, 9)]} }";
    let player = on_the_song(&mut song, code);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.goes(8 * BAR + 200);
    let keep = jam.would(8, None).unwrap();
    jam.keeps(&keep);
    let long = 8 * BAR;
    assert_eq!(
        clips_of(&jam.song(), tracks[1]),
        [("Two".to_string(), [0, long, long, 0])]
    );
    assert!(compares(&jam, &keep, tracks, true, "eight bars") > 10_000);
}

/// Both tracks have a clip that goes round every bar, the second with automation. The player silences the first and gives the
/// second notes.
#[test]
fn silence_is_kept_and_a_clips_automation_goes_on_under_a_player_on_the_song() {
    let (mut song, tracks) = two_tracks();
    for track in tracks {
        let to = ClipAt::Song {
            track,
            at: Ticks(0),
            long: Some(Ticks(8 * BAR)),
        };
        let clip = put(&mut song, to, (BAR, 0), notes(&[(0, 500, 50)]));
        if track == tracks[1] {
            curve_in(
                &mut song,
                clip,
                vec![(0, 0.0, false), (1_920, 100.0, false)],
            );
        }
    }
    let code = "function loop({n}) { return {One: [], Two: [note(n, 50 + n, 9)]} }";
    let player = on_the_song(&mut song, code);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.goes(8 * BAR + 200);
    let keep = jam.would(8, None).unwrap();
    assert_eq!(keep.left_out, []);
    jam.keeps(&keep);
    let song = jam.song();
    assert_eq!(clips_of(&song, tracks[0]), []);
    let long = 8 * BAR;
    assert_eq!(
        clips_of(&song, tracks[1]),
        [("Two".to_string(), [0, long, long, 0])]
    );
    assert_eq!(song.records().of(Kind::Curve).count(), 1);
    assert!(compares(&jam, &keep, tracks, true, "with automation") > 10_000);
}

/// The same loop twice, over a clip whose automation goes round every bar. Kept as one loop, the automation would be gone.
#[test]
fn the_same_loop_twice_keeps_the_automation_under_it() {
    let (mut song, tracks) = two_tracks();
    let to = ClipAt::Song {
        track: tracks[1],
        at: Ticks(0),
        long: Some(Ticks(8 * BAR)),
    };
    let clip = put(&mut song, to, (BAR, 0), notes(&[(0, 500, 50)]));
    curve_in(
        &mut song,
        clip,
        vec![(0, 0.0, false), (1_920, 100.0, false)],
    );
    let code = "function loop() { return {Two: [note(1, 52, 9)]} }";
    let player = on_the_song(&mut song, code);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.goes(8 * BAR + 200);
    let keep = jam.would(8, None).unwrap();
    assert_eq!(keep.left_out, []);
    jam.keeps(&keep);
    assert_eq!(jam.song().records().of(Kind::Curve).count(), 1);
    assert!(compares(&jam, &keep, tracks, true, "the same loop twice") > 10_000);
}

/// The first two bars are a clip's with a player of its own, so the long note of the song's player isn't heard there. It isn't
/// either where the next clip begins, though a clip's own note would play its rest there.
#[test]
fn a_clip_that_begins_under_a_player_on_the_song_starts_none_of_its_notes() {
    let (mut song, tracks) = two_tracks();
    let [with_player, _] = [0, 2].map(|bar| {
        let to = ClipAt::Song {
            track: tracks[0],
            at: Ticks(bar * BAR),
            long: Some(Ticks(2 * BAR)),
        };
        put(&mut song, to, (2 * BAR, 0), notes(&[(0, 500, 50)]))
    });
    let own = "function loop() { return [note(1, 70, 1)] }";
    let own = a_player(&mut song, with_player, own);
    let code = "function loop() { return {One: [note(0, 50, 16), note(13, 60, 1)]} }";
    let player = on_the_song(&mut song, code);
    let mut jam = Jam::new(song);
    for player in [own, player] {
        jam.cue(Act::StartPlayer { player }, When::Now);
    }
    jam.plays();
    jam.goes(4 * BAR + 200);
    let keep = jam.would(2, None).unwrap();
    jam.keeps(&keep);
    let song = jam.song();
    let kept = song.records().of(Kind::Note);
    let kept: Vec<i64> = kept
        .filter_map(|(_, note)| note.get("pitch")?.whole())
        .collect();
    assert_eq!(kept, [50, 60], "the first clip's own, and the short one");
    assert!(compares(&jam, &keep, tracks, true, "from the third bar") > 3_000);
}

/// A launched clip goes by the clock of what was played, and not by where the song is.
#[test]
fn a_launch_goes_by_its_own_clock_after_the_song_began_elsewhere() {
    let elsewhere = |jam: &mut Jam| link::Dawai::jump(&mut jam.open, Ticks(5 * BAR), by()).unwrap();
    let (mut jam, tracks, _) = with_a_launch_after(elsewhere);
    let keep = jam.would(2, None).unwrap();
    assert_eq!((keep.at, keep.until), (Ticks(8 * BAR), Ticks(10 * BAR)));
    jam.keeps(&keep);
    assert!(compares(&jam, &keep, tracks, false, "elsewhere") > BAR as usize);
}

/// It's kept as it was heard, and written out if it was changed in the middle.
#[test]
fn a_clip_thats_edited_since_is_kept_as_it_was() {
    for in_the_middle in [false, true] {
        let (mut jam, tracks, clip) = with_a_launch();
        let song = jam.song();
        let note = song.records().naming_of(clip, Kind::Note).next().unwrap();
        let heard = running(&jam.open);
        // Louder too: every jam has a pitch as loud in all its clips.
        let louder = Step::set(note, "vel", 127);
        let steps = vec![Step::set(note, "pitch", 80), louder];
        jam.open.edit(steps, person().at(When::Now)).unwrap();
        jam.goes(if in_the_middle { BAR } else { 0 });
        let wish = ToKeep {
            bars: WhichBars::Last(2),
            moment: Ticks(if in_the_middle {
                running(&jam.open)
            } else {
                heard
            }),
            at: None,
        };
        let keep = jam.open.stage().would_keep(&wish).unwrap();
        jam.keeps(&keep);
        assert!(compares(&jam, &keep, tracks, false, "edited") > 1_000);
        let kept = &clips_of(&jam.song(), tracks[0])[1].1;
        assert_eq!(kept[2] == 2_880, !in_the_middle, "{kept:?}");
    }
}

#[test]
fn it_says_when_theres_nothing_or_less_to_keep() {
    let (mut jam, ..) = with_a_launch();
    // Five bars were played.
    let keep = jam.would(8, None).unwrap();
    assert_eq!((keep.bars, keep.most, keep.at), (5, 5, Ticks(0)));
    jam.keeps(&keep);
    let nothing_new = |most| CantKeep::NothingNew {
        most,
        left_out: vec![],
    };
    assert_eq!(jam.would(8, None), Err(nothing_new(5)));
    assert!(matches!(jam.would(8, Some(7)), Err(CantKeep::NotOnABar)));
    // The first of these is on a bar line, but a song doesn't get that far.
    let far = song::LONGEST / BAR * BAR;
    for at in [far, i64::MAX - 1, i64::MAX, i64::MIN] {
        let no = jam.would(8, Some(at));
        assert_eq!(no, Err(CantKeep::NotOnABar), "{at}");
    }

    let (song, _) = two_tracks();
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR - 400);
    assert_eq!(jam.would(1, None), Err(CantKeep::NothingYet));
    link::Dawai::jump(&mut jam.open, Ticks(4 * BAR), by()).unwrap();
    jam.goes(2 * BAR + 400);
    let wish = |from, until| ToKeep {
        bars: WhichBars::OfTheSong {
            from: Ticks(from),
            until: Ticks(until),
        },
        moment: Ticks(i64::MAX),
        at: None,
    };
    let would = |from, until| jam.open.stage().would_keep(&wish(from, until));
    assert_eq!(would(0, BAR), Err(CantKeep::NotHeard));
    assert_eq!(would(4 * BAR, 6 * BAR), Err(nothing_new(2)));
}

/// Clips that are launched on a bar line, one on each track: how many beats each is long, and in which bar it's launched, with
/// the song's first as 0. Then it plays to this beat.
fn with_rounds(rounds: &[(i64, i64)], until: i64) -> (Jam, Vec<Id>) {
    let (mut song, tracks) = two_tracks();
    let clip = |(n, (beats, _)): (usize, &(i64, i64))| {
        let row = RowAt::New(format!("Row {n}"));
        let to = ClipAt::Grid {
            track: tracks[n],
            row,
        };
        let inside = notes(&[(0, 400, 50 + n as i64)]);
        put(&mut song, to, (beats * BAR / 4, 0), inside)
    };
    let clips: Vec<Id> = rounds.iter().enumerate().map(clip).collect();
    let mut jam = Jam::new(song);
    jam.plays();
    let mut launches: Vec<(i64, Id)> = rounds.iter().map(|one| one.1).zip(clips.clone()).collect();
    launches.sort();
    for (bar, clip) in launches {
        jam.goes(bar * BAR - 400 - running(&jam.open));
        jam.cue(Act::Launch { clip }, When::Bar);
    }
    jam.goes(until * BAR / 4 - running(&jam.open));
    (jam, clips)
}

/// Which bars the last so many are, the first of the song as 0, how many newer ones were left out, and whose round it was.
fn last(jam: &Jam, bars: usize) -> (i64, i64, usize, Option<GoesRound>) {
    let keep = jam.would(bars, Some(60 * BAR)).unwrap();
    let (from, to) = keep.heard;
    let top = keep.top;
    let newer = top.map_or(0, |top| top.newer);
    (from.0 / BAR, to.0 / BAR, newer, top.map(|top| top.of))
}

#[test]
fn the_last_bars_begin_at_the_top_of_what_goes_round() {
    let clip = |id: Id| Some(GoesRound::Clip(id));
    // One of four bars, in the middle of its third time round.
    let (jam, on) = with_rounds(&[(16, 2)], 46);
    assert_eq!(last(&jam, 8), (2, 10, 1, clip(on[0])));
    assert_eq!(last(&jam, 4), (6, 10, 1, clip(on[0])));
    assert_eq!(last(&jam, 5), (6, 11, 0, clip(on[0])));
    assert_eq!(last(&jam, 6), (2, 8, 3, clip(on[0])));
    // Shorter than its round, and longer than it has played.
    assert_eq!(last(&jam, 2), (9, 11, 0, None));
    assert_eq!(last(&jam, 9), (2, 11, 0, clip(on[0])));
    assert_eq!(last(&jam, 10), (1, 11, 0, None));
    assert_eq!(last(&jam, 40), (0, 11, 0, None));

    // Of two, the longer one that fits.
    let (jam, on) = with_rounds(&[(16, 2), (32, 3)], 54);
    assert_eq!(last(&jam, 8), (3, 11, 2, clip(on[1])));
    assert_eq!(last(&jam, 4), (6, 10, 3, clip(on[0])));
    // The longer one was only just launched, so the other counts.
    let (jam, on) = with_rounds(&[(16, 2), (32, 10)], 50);
    assert_eq!(last(&jam, 8), (2, 10, 2, clip(on[0])));
    // Of two as long, the one that was launched first, unless that wasn't there yet.
    let (jam, on) = with_rounds(&[(16, 3), (16, 2)], 46);
    assert_eq!(last(&jam, 4), (6, 10, 1, clip(on[1])));

    // One of three beats comes round on a bar line only every three bars, and that's too long ago for its round.
    let (jam, on) = with_rounds(&[(3, 2)], 43);
    assert_eq!(last(&jam, 5), (5, 10, 0, clip(on[0])));
    assert_eq!(last(&jam, 4), (6, 10, 0, None));
    // One that was launched beside the bar line never does.
    let (mut jam, on) = with_rounds(&[(16, 2)], 9);
    jam.cue(Act::Launch { clip: on[0] }, When::Now);
    jam.goes(9 * BAR);
    assert_eq!(last(&jam, 4).3, None);
}

/// Keeps the last 8 bars, and two bars later the newest 8 instead, from the same press. Both have to sound as they were heard. Gives
/// which bars of what was heard each of them is.
fn the_last_and_then_the_newest(
    jam: &mut Jam,
    tracks: [Id; 2],
    at: Option<Ticks>,
) -> [[i64; 2]; 2] {
    let last = KeepPress::New(ToKeep {
        bars: WhichBars::Last(8),
        moment: Ticks(running(&jam.open)),
        at,
    });
    let mut keeps = |press: KeepPress, what: &str| {
        let keep = jam.open.would_press(&press).unwrap();
        let number = jam.presses(&press, &keep);
        let changeable = jam.open.stage().changeable();
        let changeable: Vec<_> = changeable.map(|(n, keep)| (n, keep.is_newest)).collect();
        assert_eq!(changeable, [(number, what == "the newest 8")]);
        assert!(compares(jam, &keep, tracks, true, what) > 10_000);
        jam.goes(2 * BAR);
        (number, [keep.heard.0.0 / BAR, keep.heard.1.0 / BAR])
    };
    let (of, usual) = keeps(last, "the last 8");
    let bars = WhichBars::Newest(8);
    let (_, newest) = keeps(KeepPress::Instead { of, bars, at }, "the newest 8");
    [usual, newest]
}

#[test]
fn the_newest_bars_go_up_to_the_last_bar_line_although_a_clip_goes_round() {
    // Of four bars, two bars into its third time round.
    let (mut jam, on) = with_rounds(&[(16, 2), (16, 2)], 50);
    let song = jam.song();
    let tracks = [on[0], on[1]].map(|clip| song.records().get(clip).unwrap().owner().unwrap());
    let both = the_last_and_then_the_newest(&mut jam, tracks, None);
    assert_eq!(both, [[2, 10], [4, 12]]);
}

#[test]
fn the_newest_bars_go_up_to_the_last_bar_line_although_bars_go_round() {
    let (mut song, tracks) = two_tracks();
    let to = ClipAt::Song {
        track: tracks[0],
        at: Ticks(0),
        long: Some(Ticks(16 * BAR)),
    };
    // Another note in each bar.
    let inside: Vec<_> = (0..16).map(|bar| (bar * BAR, 400, 50 + bar)).collect();
    put(&mut song, to, (16 * BAR, 0), notes(&inside));
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(5 * BAR);
    let (from, to) = (Ticks(4 * BAR), Ticks(8 * BAR));
    jam.cue(Act::Loop(Loops::These { from, to }), When::Now);
    // Two bars into the third time round.
    jam.goes(9 * BAR + BAR / 2);
    // They went back on the way, so it has to be said where they go.
    let both = the_last_and_then_the_newest(&mut jam, tracks, Some(Ticks(60 * BAR)));
    assert_eq!(both, [[4, 12], [6, 14]]);
}

/// Before its loop was made shorter, it didn't come round where it would have by the new length.
#[test]
fn a_top_from_before_the_loop_was_changed_doesnt_count_and_a_later_change_does_nothing() {
    let (mut jam, on) = with_rounds(&[(16, 2)], 30);
    let is = Some(GoesRound::Clip(on[0]));
    let long = |jam: &mut Jam, bars: i64| {
        let step = Step::set(on[0], "loop", Value::Time(Ticks(bars * BAR)));
        jam.open.edit(vec![step], person().at(When::Now)).unwrap();
    };
    long(&mut jam, 3);
    jam.goes(5 * BAR);
    assert_eq!(last(&jam, 3), (8, 11, 1, is));
    assert_eq!(last(&jam, 6), (6, 12, 0, None));
    // Change goes by the moment of the press, whatever came since.
    let keep = jam.would(6, Some(60 * BAR)).unwrap();
    let number = jam.keeps(&keep);
    long(&mut jam, 2);
    jam.goes(3 * BAR);
    let instead = KeepPress::Instead {
        of: number,
        bars: WhichBars::Last(3),
        at: Some(Ticks(60 * BAR)),
    };
    let other = jam.open.would_press(&instead).unwrap();
    assert_eq!(other.heard, (Ticks(8 * BAR), Ticks(11 * BAR)));
    assert_eq!(
        other.top.map(|top| (Some(top.of), top.newer)),
        Some((is, 1))
    );
}

/// The second change is the newest there is of the clip, but it's the first one that was heard.
#[test]
fn a_change_that_still_waits_doesnt_hide_the_one_that_was_heard() {
    let (mut jam, on) = with_rounds(&[(16, 2)], 30);
    let long = |jam: &mut Jam, bars: i64, when| {
        let step = Step::set(on[0], "loop", Value::Time(Ticks(bars * BAR)));
        jam.open.edit(vec![step], person().at(when)).unwrap();
    };
    long(&mut jam, 2, When::Now);
    jam.goes(2 * BAR);
    // By two bars it would have begun at bar 6, but it was four long then.
    assert_eq!(last(&jam, 2), (7, 9, 0, None));
    long(&mut jam, 3, When::Bar);
    assert_eq!(last(&jam, 2), (7, 9, 0, None));
}

/// The clip's top was a bar before the song jumped, and the newest four bars are those since then.
#[test]
fn a_top_from_before_a_jump_doesnt_take_the_newest_bars_place_away() {
    let (mut jam, _) = with_rounds(&[(16, 2)], 27);
    let to = Ticks(20 * BAR);
    jam.cue(Act::Play { from: Some(to) }, When::Bar);
    jam.goes(11 * BAR + 400 - running(&jam.open));
    let keep = jam.would(4, None).unwrap();
    assert_eq!((keep.heard.0.0, keep.at, keep.top), (7 * BAR, to, None));
    // Another place doesn't change which bars they are.
    assert_eq!(last(&jam, 4), (7, 11, 0, None));
    // The newest five have no place either, so there the top counts.
    assert!(last(&jam, 5).3.is_some());
}

/// The same in 7/8, by the test's own reckoning too: the song went on from a line that isn't one in 4/4.
#[test]
fn the_newest_bars_keep_their_place_in_another_signature() {
    let (mut song, [track, _]) = two_tracks();
    let long = 7 * 480;
    let signature = song.records().of(Kind::Signature).next().unwrap().0;
    let fields = [("top", 7), ("bottom", 8)];
    let steps = fields.map(|(field, to)| Step::set(signature, field, to));
    edit(&mut song, steps.into());
    let row = RowAt::New("Row".into());
    let inside = notes(&[(0, 400, 50)]);
    let clip = put(&mut song, ClipAt::Grid { track, row }, (BAR, 0), inside);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(2 * long - 400);
    jam.cue(Act::Launch { clip }, When::Bar);
    jam.goes(long);
    // A bar after the launch.
    let to = Ticks(20 * long);
    jam.cue(Act::Play { from: Some(to) }, When::Bar);
    jam.goes(4 * long + 800);
    let keep = jam.would(4, None).unwrap();
    assert_eq!((keep.heard.0.0, keep.at, keep.top), (3 * long, to, None));
    begin_at_tops(&jam, long, Ticks(60 * long), "7/8");
}

/// Two bars go round, and then only the second. What was heard since that one began is that bar again and again.
#[test]
fn a_bar_that_goes_on_going_round_by_itself_has_its_top_where_it_first_began() {
    let (mut song, [track, _]) = two_tracks();
    let to = ClipAt::Song {
        track,
        at: Ticks(0),
        long: Some(Ticks(4 * BAR)),
    };
    put(&mut song, to, (BAR, 0), notes(&[(0, 500, 50)]));
    let mut jam = Jam::new(song);
    let bars = |from: i64| Loops::These {
        from: Ticks(from * BAR),
        to: Ticks(2 * BAR),
    };
    jam.cue(Act::Loop(bars(0)), When::Now);
    jam.plays();
    jam.goes(400);
    link::Dawai::jump(&mut jam.open, Ticks(0), by()).unwrap();
    let now = jam.open.stage().now();
    let began = now.running.0 - now.song.0;
    jam.goes(2 * BAR - 400);
    jam.cue(Act::Loop(bars(1)), When::Bar);
    jam.goes(2 * BAR + 800);
    // The test looked right on the line, and saw the first bar there, which nobody heard.
    assert_eq!(jam.seen[&(began + 2 * BAR)].song, 0);
    let round = GoesRound::Bars {
        from: Ticks(BAR),
        until: Ticks(2 * BAR),
    };
    let keep = jam.would(3, Some(60 * BAR)).unwrap();
    assert_eq!(keep.heard.0.0, began + BAR);
    assert_eq!(keep.top.map(|top| (top.of, top.newer)), Some((round, 0)));
    begin_at_tops(&jam, BAR, Ticks(60 * BAR), "only the second");
}

/// A clip with too many notes ended right after the top.
#[test]
fn if_only_the_newest_bars_arent_too_much_its_those() {
    let (mut song, [track, other]) = two_tracks();
    let mut grid = |track, row: &str, bars: i64, inside: &[(i64, i64, i64)]| {
        let row = RowAt::New(row.into());
        let to = ClipAt::Grid { track, row };
        put(&mut song, to, (bars * BAR, 0), notes(inside))
    };
    let round = grid(track, "Round", 4, &[(0, 400, 50)]);
    let many: Vec<_> = (0..2_600).map(|n| (n, 1, 60)).collect();
    let full = grid(other, "Full", 1, &many);
    let small = grid(other, "Small", 1, &[(0, 400, 60)]);
    let mut jam = Jam::new(song);
    jam.plays();
    for (bar, clip) in [(2, round), (6, full), (7, small)] {
        jam.goes(bar * BAR - 400 - running(&jam.open));
        jam.cue(Act::Launch { clip }, When::Bar);
    }
    jam.goes(11 * BAR + 400 - running(&jam.open));
    assert_eq!(last(&jam, 4), (7, 11, 0, None));
    // They weren't asked for as the newest.
    assert!(!jam.would(4, None).unwrap().is_newest);
    // With the full one in both, it's refused as before.
    let no = jam.would(5, None);
    assert!(matches!(no, Err(CantKeep::TooMuch { .. })), "{no:?}");
}

/// Four bars go round. Asked in the middle, the last four went back on the way and had no place. From their top they do.
#[test]
fn bars_that_loop_are_kept_from_their_top_where_they_were_heard() {
    let (mut song, [track, _]) = two_tracks();
    let to = ClipAt::Song {
        track,
        at: Ticks(0),
        long: Some(Ticks(16 * BAR)),
    };
    let line = put(&mut song, to, (BAR, 0), notes(&[(0, 500, 50)]));
    let row = RowAt::New("Row".into());
    let inside = notes(&[(0, 400, 60)]);
    let clip = put(&mut song, ClipAt::Grid { track, row }, (BAR, 0), inside);
    let mut jam = Jam::new(song);
    let (from, to) = (Ticks(4 * BAR), Ticks(8 * BAR));
    jam.plays();
    jam.goes(400);
    jam.cue(Act::Launch { clip }, When::Bar);
    jam.goes(4 * BAR);
    jam.cue(Act::Loop(Loops::These { from, to }), When::Now);
    let round = Some(GoesRound::Bars { from, until: to });
    // In the second time round, and in the third.
    for first in [4, 8] {
        jam.goes((first + 5) * BAR + 1_920 - running(&jam.open));
        let keep = jam.would(4, None).unwrap();
        assert_eq!(keep.heard, (Ticks(first * BAR), Ticks((first + 4) * BAR)));
        assert_eq!(
            keep.top.map(|top| (Some(top.of), top.newer)),
            Some((round, 1))
        );
        assert_eq!((keep.at, keep.until), (from, to));
        assert_eq!(keep.replaces[0].clip, line);
        // The same bars come by again, so nobody is told to ask for the newest by name.
        assert_eq!(keep.top.unwrap().newest, None);
    }
    let more = jam.would(8, None);
    assert!(
        matches!(more, Err(CantKeep::NeedsAPlace { .. })),
        "{more:?}"
    );
    // Its own round is what counts for fewer.
    assert_eq!(last(&jam, 2), (11, 13, 0, Some(GoesRound::Clip(clip))));
    let keep = jam.would(4, None).unwrap();
    jam.keeps(&keep);
    assert_eq!(clips_of(&jam.song(), track).len(), 3);
}

/// The song played bars 5-8, went on, and was then taken back to go round them. The first time wasn't a round.
#[test]
fn a_top_doesnt_count_if_the_song_has_left_the_bars_since() {
    let (mut song, [track, _]) = two_tracks();
    let row = RowAt::New("Row".into());
    let inside: Vec<_> = (0..32).map(|bar| (bar * BAR, 400, 60)).collect();
    // Longer than all that's kept, so its own round never counts.
    let to = ClipAt::Grid { track, row };
    let clip = put(&mut song, to, (32 * BAR, 0), notes(&inside));
    let mut jam = Jam::new(song);
    jam.cue(Act::Launch { clip }, When::Now);
    jam.plays();
    jam.goes(10 * BAR - 400);
    let (from, to) = (Ticks(4 * BAR), Ticks(8 * BAR));
    jam.cue(Act::Loop(Loops::These { from, to }), When::Bar);
    jam.goes(4 * BAR);
    // From bar 5 on it would be bars 5-12 of what was heard.
    assert_eq!(last(&jam, 8), (5, 13, 0, None));
    let round = Some(GoesRound::Bars { from, until: to });
    jam.goes(8 * BAR);
    assert_eq!(last(&jam, 8), (10, 18, 3, round));
}

/// Eight bars go round. From their top all eight are in one place, but too much. The last five to two went back on the way and have
/// no place, so what's said is the one that has.
#[test]
fn it_looks_for_fewer_last_bars_that_really_go() {
    let (mut song, [track, _]) = two_tracks();
    let many: Vec<_> = (0..400).map(|n| (n * 9, 9, 60)).collect();
    let row = RowAt::New("Row".into());
    let to = ClipAt::Grid { track, row };
    let clip = put(&mut song, to, (BAR, 0), notes(&many));
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(400);
    let (from, to) = (Ticks(4 * BAR), Ticks(12 * BAR));
    // Launched again on every bar line, it's another clip in each.
    for bar in 1..=13 {
        jam.goes(bar * BAR - 400 - running(&jam.open));
        jam.cue(Act::Launch { clip }, When::Bar);
        if bar == 4 {
            jam.goes(800);
            jam.cue(Act::Loop(Loops::These { from, to }), When::Now);
        }
    }
    jam.goes(1_000);
    let too_much = jam.would(8, None);
    assert_eq!(too_much, Err(CantKeep::TooMuch { bars: 1 }));
    for bars in 2..=5 {
        let no = jam.would(bars, None);
        assert!(matches!(no, Err(CantKeep::NeedsAPlace { .. })), "{no:?}");
    }
    assert!(jam.would(1, None).is_ok());
}

/// With fewer bars, another round can count, and so other bars.
#[test]
fn if_it_says_that_so_many_last_bars_fit_they_do() {
    let (mut song, [track, other]) = two_tracks();
    // Bars with more and more notes, that are copied to another place.
    for bar in 0..16 {
        let to = ClipAt::Song {
            track,
            at: Ticks(bar * BAR),
            long: Some(Ticks(BAR)),
        };
        let many: Vec<_> = (0..200 + 40 * bar).map(|n| (n * 3, 3, 50)).collect();
        put(&mut song, to, (BAR, 0), notes(&many));
    }
    let row = RowAt::New("Row".into());
    let to = ClipAt::Grid { track: other, row };
    let clip = put(&mut song, to, (4 * BAR, 0), notes(&[(0, 400, 60)]));
    let mut jam = Jam::new(song);
    jam.cue(Act::Launch { clip }, When::Now);
    jam.plays();
    jam.goes(15 * BAR + 400);
    let mut said = 0;
    for bars in 1..=15 {
        if let Err(CantKeep::TooMuch { bars: fit }) = jam.would(bars, Some(60 * BAR)) {
            assert!(fit > 0 && fit < bars, "{fit} of {bars}");
            let keep = jam.would(fit, Some(60 * BAR));
            assert!(keep.is_ok(), "{fit} of {bars}: {keep:?}");
            said += 1;
        }
    }
    assert!(said > 5, "{said}");
}

/// The song is in the second part, so the player goes on there.
#[test]
fn a_player_goes_with_the_part_that_plays() {
    for goes_back in [false, true] {
        let (mut jam, [track, _], _) = with_a_launch();
        let song = jam.song();
        let line = song.records().naming_of(track, Kind::Clip).next().unwrap();
        let player = jam.open.make_steps(|song| song.new_id(Kind::Player));
        let fields: [(&str, Value); 5] = [
            ("name", "Echoes".into()),
            ("on", line.into()),
            ("code", "x".into()),
            ("seed", 1.into()),
            ("by", "Fern".into()),
        ];
        jam.open
            .edit(vec![Step::make(player, fields)], person())
            .unwrap();
        if goes_back {
            jam.cue(Act::Back { track: Some(track) }, When::Now);
            jam.goes(100);
        }
        let keep = jam.would(2, None).unwrap();
        let its = ItsPlayer {
            player,
            is_kept: false,
        };
        assert_eq!(keep.replaces[0].players, [its]);
        let number = jam.keeps(&keep);
        let on = |jam: &Jam| jam.song().records().value(player, "on").unwrap().id();
        assert_eq!(on(&jam), Some(line));
        let at = jam.song().records().value(line, "at").unwrap().time();
        assert_eq!(at, Some(Ticks(if goes_back { 5 * BAR } else { 0 })));
        jam.open.undo(number, person()).unwrap();
        assert_eq!(on(&jam), Some(line));
    }
}

/// Three players on one clip: one gives a note, one gives silence, and one never runs. What the first gives doesn't stay if other bars
/// go where its clip is.
#[test]
fn whether_the_notes_of_a_player_stay_when_it_goes_is_said() {
    let (mut song, tracks) = two_tracks();
    let mut clip = |bar: i64| {
        let to = ClipAt::Song {
            track: tracks[0],
            at: Ticks(bar * BAR),
            long: Some(Ticks(2 * BAR)),
        };
        put(&mut song, to, (BAR, 0), notes(&[(0, 500, 50 + bar)]))
    };
    let (line, _) = (clip(0), clip(2));
    let gives = "function loop() { return [note(1, 60, 1)] }";
    let silent = "function loop() { return [] }";
    let [gives, silent, never] = [gives, silent, gives].map(|code| a_player(&mut song, line, code));
    for (runs, bars, at, kept) in [
        (gives, 2, None, vec![gives]),
        (silent, 2, None, vec![]),
        // What was heard after it goes where its clip is.
        (gives, 4, Some(0), vec![]),
    ] {
        let mut jam = Jam::new(song.clone());
        jam.cue(Act::StartPlayer { player: runs }, When::Now);
        jam.plays();
        jam.goes(bars * BAR + 200);
        let keep = jam.would(2, at).unwrap();
        let gone = &keep.replaces[0];
        assert!(gone.clip == line && gone.is_whole, "{gone:?}");
        let its = |player| ItsPlayer {
            player,
            is_kept: kept.contains(&player),
        };
        assert_eq!(gone.players, [gives, silent, never].map(its));
        jam.keeps(&keep);
        assert!(jam.song().records().get(runs).is_none());
        let stays = written_on(&jam.song(), tracks[0]);
        assert_eq!(stays.iter().any(|one| one.2 == 60), !kept.is_empty());
    }
}

/// The chord began in the bar before, and what's written there is silent by then. The player goes on after the keep as if nothing had
/// been cut, and before it what's written plays.
#[test]
fn a_players_chord_thats_held_into_the_kept_bar_is_kept_and_the_player_goes_on() {
    let play = || {
        let (mut song, tracks) = two_tracks();
        let to = ClipAt::Song {
            track: tracks[0],
            at: Ticks(0),
            long: Some(Ticks(16 * BAR)),
        };
        let line = put(&mut song, to, (2 * BAR, 0), notes(&[(0, 500, 50)]));
        let player = song.new_id(Kind::Player);
        let fields: [(&str, Value); 5] = [
            ("name", "Chords".into()),
            ("on", line.into()),
            ("code", format!("{}{NOTE}", PLAYERS[0]).into()),
            ("seed", 1.into()),
            ("by", "Fern".into()),
        ];
        edit(&mut song, vec![Step::make(player, fields)]);
        let mut jam = Jam::new(song);
        jam.cue(Act::StartPlayer { player }, When::Now);
        jam.plays();
        jam.goes(4 * BAR + 200);
        (jam, tracks, line, player)
    };
    let ((mut jam, tracks, line, player), (mut other, ..)) = (play(), play());
    let keep = jam.would(1, None).unwrap();
    assert_eq!(keep.heard, (Ticks(3 * BAR), Ticks(4 * BAR)));
    jam.keeps(&keep);
    assert!(jam.heard[&(3 * BAR + 100)][0] > 0.0);
    assert!(compares(&jam, &keep, tracks, true, "the chord") > 3_000);
    for jam in [&mut jam, &mut other] {
        jam.goes(5 * BAR);
    }
    assert!(jam.heard == other.heard, "the press is heard");
    let song = jam.song();
    let value = |id, field| song.records().value(id, field);
    assert_eq!(value(player, "on"), Some(line.into()));
    assert_eq!(value(line, "at"), Some(Value::Time(Ticks(4 * BAR))));
    // Back before the cut.
    link::Dawai::jump(&mut jam.open, Ticks(0), by()).unwrap();
    let from = running(&jam.open);
    jam.goes(BAR);
    let written = plays_from(song, Ticks(0), BAR);
    for tick in [100, 400, 600, 3_000] {
        assert_eq!(jam.heard[&(from + tick)], written[&tick], "{tick}");
    }
}

/// Every note on a track's timeline: where it's written, how long it is, and its pitch.
fn written_on(song: &Song, track: Id) -> Vec<(i64, i64, i64)> {
    let records = song.records();
    let ticks = |id, field| records.value(id, field).unwrap().time().unwrap().0;
    let mut all = vec![];
    for clip in records.naming_of(track, Kind::Clip) {
        if records.value(clip, "at").is_none() {
            continue; // it's in the grid
        }
        let zero = ticks(clip, "at") - ticks(clip, "from");
        for note in records.naming_of(clip, Kind::Note) {
            let pitch = records.value(note, "pitch").unwrap().whole().unwrap();
            all.push((zero + ticks(note, "at"), ticks(note, "len"), pitch));
        }
    }
    all.sort_unstable();
    all
}

/// The player gives one of the notes that the next clip holds over the edge, begun on the same tick, and the other is only written.
/// Its own is let go there, so both play their rest. If what's written played, they'd go on.
#[test]
fn whats_held_into_the_clip_after_a_players_is_kept_as_it_was_heard() {
    let (mut song, tracks) = two_tracks();
    let held = [(BAR - 480, 1_440, 50), (BAR - 480, 1_440, 57)];
    let mut place = |at: i64, repeats, from| {
        let to = ClipAt::Song {
            track: tracks[0],
            at: Ticks(at),
            long: Some(Ticks(BAR)),
        };
        put(&mut song, to, (repeats, from), notes(&held))
    };
    let line = place(0, BAR, 0);
    place(BAR, 2 * BAR, BAR);
    let player = song.new_id(Kind::Player);
    let code = "function loop({notes}) { return notes.filter(note => note.pitch == 50) }";
    let fields: [(&str, Value); 5] = [
        ("name", "Line".into()),
        ("on", line.into()),
        ("code", code.into()),
        ("seed", 1.into()),
        ("by", "Fern".into()),
    ];
    edit(&mut song, vec![Step::make(player, fields)]);
    let mut jam = Jam::new(song);
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.plays();
    jam.goes(2 * BAR + 200);
    let keep = jam.would(2, None).unwrap();
    assert_eq!(keep.heard, (Ticks(0), Ticks(2 * BAR)));
    // One note before the edge, and two after it.
    let is = |tick: i64| jam.heard[&tick][0];
    assert!(is(BAR - 100) > 0.0 && is(BAR + 100) > is(BAR - 100));
    jam.keeps(&keep);
    assert!(compares(&jam, &keep, tracks, true, "the edge") > 3_000);
    // One that goes on is as loud as one that's hit again, so that shows only in what's written.
    let kept = written_on(&jam.song(), tracks[0]);
    let [first, second] = [479, 1_440].map(|len| (BAR - 480, len, 50));
    assert_eq!(kept, [first, second, (BAR - 480, 1_440, 57)]);
}

/// Two bars go round, and that's turned off right where the song would have gone back. So it goes straight on, and the note that both
/// clips hold over that line isn't hit again.
#[test]
fn a_note_goes_on_where_going_back_was_called_off() {
    let (mut song, tracks) = two_tracks();
    for (at, from) in [(0, 0), (2 * BAR, 2 * BAR)] {
        let to = ClipAt::Song {
            track: tracks[0],
            at: Ticks(at),
            long: Some(Ticks(2 * BAR)),
        };
        let held = notes(&[(2 * BAR - 480, 1_440, 50)]);
        put(&mut song, to, (4 * BAR, from), held);
    }
    let mut jam = Jam::new(song);
    let (from, to) = (Ticks(0), Ticks(2 * BAR));
    jam.cue(Act::Loop(Loops::These { from, to }), When::Now);
    jam.plays();
    jam.goes(4 * BAR - 400);
    jam.cue(Act::Loop(Loops::Off), When::Bar);
    jam.goes(BAR + 800);
    let keep = jam.would(2, Some(20 * BAR)).unwrap();
    assert_eq!(keep.heard, (Ticks(3 * BAR), Ticks(5 * BAR)));
    jam.keeps(&keep);
    assert!(compares(&jam, &keep, tracks, true, "called off") > 3_000);
    let kept = written_on(&jam.song(), tracks[0]);
    assert!(kept.contains(&(21 * BAR - 480, 1_440, 50)), "{kept:?}");
}

/// The clip begins a beat in and is launched again after one time round, while its note is held. That's let go there, and its rest
/// played.
#[test]
fn a_note_thats_hit_again_by_the_same_launch_is_two_notes() {
    let (mut song, tracks) = two_tracks();
    let [track, _] = tracks;
    let to = ClipAt::Grid {
        track,
        row: RowAt::New("Row".into()),
    };
    let clip = put(&mut song, to, (BAR, 960), notes(&[(0, 1_500, 50)]));
    let mut jam = Jam::new(song);
    jam.plays();
    for ticks in [BAR, BAR, BAR + 200] {
        jam.goes(ticks - 200);
        jam.cue(Act::Launch { clip }, When::Bar);
        jam.goes(200);
    }
    let keep = jam.would(2, None).unwrap();
    assert_eq!(keep.heard, (Ticks(BAR), Ticks(3 * BAR)));
    jam.keeps(&keep);
    assert!(compares(&jam, &keep, tracks, true, "the launches") > 3_000);
    let [first, second] = [BAR, 2 * BAR].map(|at| at - 960);
    let wants = [(first, 1_500, 50), (second, 959, 50), (second, 1_500, 50)];
    assert_eq!(written_on(&jam.song(), track), wants);
}

/// Two bars are kept one at a time, so the second keep has the first one's clip beside it. The note held over the line between them
/// is hit again there or goes on, and what's written says which.
#[test]
fn a_note_at_the_edge_of_the_kept_bars_is_hit_again_only_if_it_was() {
    let before_line = 2 * BAR - 960;
    let first = (BAR - 960, 1_500, 50);
    let later = (before_line, 1_500, 50);
    // The clip that stays has the later one, so the kept one ends a tick sooner.
    let ends_sooner = vec![first, (before_line, 959, 50), later];
    // It has the earlier one, so the kept one is written a tick sooner. It still sounds from the line.
    let is_another = vec![
        first,
        (before_line - 1, 1_501, 50),
        (3 * BAR - 960, 960, 50),
    ];
    let one = vec![first, later];
    for (again, bars, wants) in [
        (true, [2, 1], ends_sooner),
        (true, [1, 2], is_another),
        (false, [2, 1], one.clone()),
        (false, [1, 2], one),
    ] {
        let what = format!("again: {again}, bars {bars:?}");
        let (mut song, tracks) = two_tracks();
        let [track, _] = tracks;
        let row = RowAt::New("Row".into());
        let held = notes(&[(0, 1_500, 50)]);
        let clip = put(&mut song, ClipAt::Grid { track, row }, (BAR, 960), held);
        let mut jam = Jam::new(song);
        jam.plays();
        jam.goes(BAR - 200);
        jam.cue(Act::Launch { clip }, When::Bar);
        jam.goes(BAR);
        if again {
            jam.cue(Act::Launch { clip }, When::Bar);
        }
        jam.goes(BAR + 400);
        for bar in bars {
            let wish = ToKeep {
                bars: bar_of_the_song(bar),
                moment: Ticks(running(&jam.open)),
                at: None,
            };
            let keep = jam.open.stage().would_keep(&wish).unwrap();
            jam.presses(&KeepPress::New(wish), &keep);
            assert!(compares(&jam, &keep, tracks, true, &what) > 3_000);
            let again = jam.open.stage().would_keep(&wish);
            assert!(
                matches!(again, Err(CantKeep::NothingNew { .. })),
                "{what}: {again:?}"
            );
        }
        assert_eq!(written_on(&jam.song(), track), wants, "{what}");
    }
}

/// A note of two bars and more is hit again on a line. The bar before that line is kept first, then the second after it, and last the
/// one between, where the note begins anew and goes on at the end. Both clips beside it have the note on the same tick, so its own
/// can't do both. It's hit right at the start, and once too often at the end: "Keep" in plan/tools.md has it.
#[test]
fn a_note_between_two_clips_that_have_it_is_hit_once_too_often_at_the_end() {
    let (mut song, tracks) = two_tracks();
    let [track, _] = tracks;
    let row = RowAt::New("Row".into());
    let long = notes(&[(0, 2 * BAR + 1_500, 50)]);
    let clip = put(&mut song, ClipAt::Grid { track, row }, (3 * BAR, 960), long);
    let mut jam = Jam::new(song);
    jam.plays();
    for bars in [1, 3] {
        jam.goes(bars * BAR - 200);
        jam.cue(Act::Launch { clip }, When::Bar);
        jam.goes(200);
    }
    jam.goes(2 * BAR + 400);
    for bar in [3, 5, 4] {
        let wish = ToKeep {
            bars: bar_of_the_song(bar),
            moment: Ticks(running(&jam.open)),
            at: None,
        };
        let keep = jam.open.stage().would_keep(&wish).unwrap();
        jam.presses(&KeepPress::New(wish), &keep);
        assert!(compares(&jam, &keep, tracks, true, "each bar") > 3_000);
    }
    let kept = plays_from(jam.song(), Ticks(3 * BAR), 3 * BAR);
    // Four ticks after a line it's still rising if it was hit there.
    let is_hit =
        |sound: &BTreeMap<i64, [f32; 2]>, at: i64| sound[&(at + 4)][0] < sound[&(at - 4)][0] * 0.9;
    let heard = [4, 5].map(|bar| is_hit(&jam.heard, bar * BAR));
    let kept = [1, 2].map(|bar| is_hit(&kept, bar * BAR));
    assert_eq!((heard, kept), ([true, false], [true, true]));
    let first = (BAR - 960, 2 * BAR + 1_500, 50);
    let second = (4 * BAR - 960, 2 * BAR + 1_500, 50);
    let between = (4 * BAR - 961, BAR + 961, 50);
    assert_eq!(written_on(&jam.song(), track), [first, between, second]);
}

/// A player on the song keeps the track silent for four bars, and then its next loop is late. The clip has the track again, but none
/// of the long note it holds there is started partway. So that bar is silent too.
#[test]
fn a_held_note_that_wasnt_heard_while_a_player_was_late_isnt_kept() {
    let (mut song, tracks) = two_tracks();
    let to = ClipAt::Song {
        track: tracks[0],
        at: Ticks(0),
        long: Some(Ticks(8 * BAR)),
    };
    let held = notes(&[(0, 7 * BAR, 50)]);
    put(&mut song, to, (8 * BAR, 0), held);
    let code = "function loop({n}) { while (n > 1); return {One: []} }";
    let player = on_the_song(&mut song, code);
    let mut jam = Jam::new(song);
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.plays();
    jam.goes(5 * BAR + 400);
    assert!(is_silent(&jam, 4 * BAR, 5 * BAR));
    let wish = ToKeep {
        bars: bar_of_the_song(4),
        moment: Ticks(running(&jam.open)),
        at: None,
    };
    let keep = jam.open.stage().would_keep(&wish).unwrap();
    jam.presses(&KeepPress::New(wish), &keep);
    assert!(compares(&jam, &keep, tracks, true, "after the player") > 3_000);
}

/// A clip's loop gets longer right where it comes round, and a note ends with it there. That note is over, though it's longer from
/// then on.
#[test]
fn a_note_that_was_over_as_its_loop_got_longer_isnt_kept_longer() {
    let (mut song, tracks) = two_tracks();
    let to = ClipAt::Song {
        track: tracks[0],
        at: Ticks(0),
        long: Some(Ticks(4 * BAR)),
    };
    let clip = put(&mut song, to, (960, 0), notes(&[(840, 600, 50)]));
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(2_880 - 200);
    let longer = Step::set(clip, "loop", Value::Time(Ticks(1_920)));
    let made = jam.open.edit(vec![longer], person().at(When::Beat));
    made.unwrap();
    jam.goes(2 * BAR);
    assert!(is_silent(&jam, 2_880, 2_880 + 1_800));
    let keep = jam.would(2, Some(20 * BAR)).unwrap();
    assert_eq!(keep.heard, (Ticks(0), Ticks(2 * BAR)));
    jam.keeps(&keep);
    assert!(compares(&jam, &keep, tracks, true, "over") > 3_000);
}

/// A loop of two beats whose curve goes up, jumps, and goes on towards a point beyond its end. A player gives other notes in each,
/// so the clip is written out, and its curve with it: what's heard is the same, and the points count.
#[test]
fn a_clips_curve_is_written_out_when_only_its_notes_differ() {
    let (mut song, tracks) = two_tracks();
    let to = ClipAt::Song {
        track: tracks[0],
        at: Ticks(0),
        long: Some(Ticks(16 * BAR)),
    };
    let line = put(&mut song, to, (1_920, 0), notes(&[(0, 1_900, 50)]));
    let points = vec![
        (0, 0.0, true),
        (720, 75.0, false),
        (960, 25.0, true),
        (2_880, 100.0, false),
    ];
    curve_in(&mut song, line, points);
    let player = song.new_id(Kind::Player);
    let fields: [(&str, Value); 5] = [
        ("name", "Chords".into()),
        ("on", line.into()),
        ("code", format!("{}{NOTE}", PLAYERS[0]).into()),
        ("seed", 1.into()),
        ("by", "Fern".into()),
    ];
    edit(&mut song, vec![Step::make(player, fields)]);
    let mut jam = Jam::new(song);
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.plays();
    jam.goes(4 * BAR + 200);
    let keep = jam.would(2, None).unwrap();
    assert_eq!(keep.left_out, []);
    jam.keeps(&keep);
    assert!(compares(&jam, &keep, tracks, true, "the curve") > BAR as usize);
    let song = jam.song();
    let records = song.records();
    // The clip was cut in two, and each part has the curve as it was.
    let curves = records.of(Kind::Curve);
    let curves = curves.map(|(id, _)| records.naming_of(id, Kind::Point).collect::<Vec<Id>>());
    let points = curves.max_by_key(Vec::len).unwrap().into_iter();
    let mut points: Vec<i64> = points
        .map(|point| records.value(point, "at").unwrap().time().unwrap().0)
        .collect();
    points.sort_unstable();
    // Four loops, each with its first three points and one where the last line is cut.
    assert_eq!(points[..6], [0, 720, 960, 1_919, 1_920, 2_640]);
    assert_eq!(points.len(), 16);
    let again = jam.would(2, None);
    assert!(
        matches!(again, Err(CantKeep::NothingNew { .. })),
        "{again:?}"
    );
}

/// What's written out is in the bars it's in, so a keep of too many says how many fit.
#[test]
fn points_that_are_written_out_count_towards_the_most() {
    let (mut song, [track, _]) = two_tracks();
    let row = RowAt::New("Row".into());
    let clip = put(
        &mut song,
        ClipAt::Grid { track, row },
        (BAR, 0),
        notes(&[(0, 100, 60)]),
    );
    // So many that two bars fit and three don't.
    let points = (0..1_200).map(|n| (n * 3, (n % 100) as f64, false));
    curve_in(&mut song, clip, points.collect());
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR - 200);
    jam.cue(Act::Launch { clip }, When::Bar);
    jam.goes(2 * BAR);
    let song = jam.song();
    let note = song.records().naming_of(clip, Kind::Note).next().unwrap();
    let step = Step::set(note, "pitch", 70);
    jam.open.edit(vec![step], person().at(When::Now)).unwrap();
    jam.goes(BAR + 400);
    assert_eq!(jam.would(3, None), Err(CantKeep::TooMuch { bars: 2 }));
    let keep = jam.would(2, None).unwrap();
    assert_eq!(keep.left_out, []);
}

/// One undo then gives back the song from before either, and what plays goes on as it was.
#[test]
fn a_keep_can_be_swapped_for_another() {
    let (mut jam, tracks, _) = with_a_launch();
    let before = jam.song().records().clone();
    let keep = jam.would(2, None).unwrap();
    let first = jam.keeps(&keep);
    // Later, but it's still the bars before the press.
    jam.goes(2 * BAR);
    let kept = jam.song();
    let instead = |of, bars, at: i64| KeepPress::Instead {
        of,
        bars: WhichBars::Last(bars),
        at: Some(Ticks(at)),
    };
    let change = |jam: &mut Jam, first, bars, at| jam.open.would_press(&instead(first, bars, at));
    let other = change(&mut jam, first, 1, 8 * BAR).unwrap();
    assert!(
        kept.records() == jam.song().records(),
        "asking changes nothing"
    );
    assert_eq!(other.first, Some(First::Goes(first)));
    assert_eq!(other.heard, (Ticks(4 * BAR), Ticks(5 * BAR)));
    // The same again would be nothing new.
    let same = change(&mut jam, first, 2, 3 * BAR);
    assert!(matches!(same, Err(CantKeep::NothingNew { .. })), "{same:?}");
    let second = jam.presses(&instead(first, 1, 8 * BAR), &other);
    let names = |jam: &Jam| clips_of(&jam.song(), tracks[0]);
    let places: Vec<i64> = names(&jam).iter().map(|(_, [at, ..])| at / BAR).collect();
    assert_eq!(places, [0, 8, 9], "the first place is whole again");
    compares(&jam, &other, tracks, true, "the other");
    assert_eq!(change(&mut jam, first, 1, 0), Err(CantKeep::CantChange));
    let me = by().who;
    assert_eq!(jam.song().next_undo(&me).0, Some(second));
    jam.open.undo(second, person()).unwrap();
    assert!(before == *jam.song().records());
}

/// The undo of the first says that it's an undo, or it would look as if there were two keeps.
#[test]
fn only_the_new_keep_gets_the_title_when_one_is_swapped() {
    let (mut jam, ..) = with_a_launch();
    let keep = jam.would(2, None).unwrap();
    let first = jam.keeps(&keep);
    let instead = KeepPress::Instead {
        of: first,
        bars: WhichBars::Last(1),
        at: Some(Ticks(8 * BAR)),
    };
    let mut ask = person();
    ask.by.title = Some("kept the last bar".into());
    let (_, made) = jam.open.keep(&instead, ask).unwrap();
    let song = jam.song();
    let changes: Vec<_> = song.since(first).collect();
    let [undo, second] = changes[..] else {
        panic!("{changes:?}");
    };
    assert_eq!(undo.undoes, [first]);
    assert_eq!(undo.by.title, None);
    assert_eq!(second.number, made.number);
    assert_eq!(second.shown_title(), "kept the last bar");
}

/// The same bars can still go somewhere else, and then both are there.
#[test]
fn a_keep_that_someone_changed_stays() {
    let (mut jam, tracks, _) = with_a_launch();
    let keep = jam.would(2, None).unwrap();
    let first = jam.keeps(&keep);
    let song = jam.song();
    let records = song.records();
    let mut clips = records.naming_of(tracks[0], Kind::Clip);
    let kept = clips.find(|clip| {
        let at = records.value(*clip, "at").and_then(|at| at.time());
        at == Some(Ticks(3 * BAR))
    });
    let fern = Ask::agent(By::new(&Who::new("Fern"), 0, 1)).at(When::Now);
    let rename = Step::set(kept.unwrap(), "name", "Mine");
    jam.open.edit(vec![rename], fern).unwrap();
    // The last bar, a bar earlier than it was heard.
    let instead = |at: i64| KeepPress::Instead {
        of: first,
        bars: WhichBars::Last(1),
        at: Some(Ticks(at)),
    };
    let no = jam.open.would_press(&instead(3 * BAR));
    let Err(CantKeep::InTheWay(stays)) = no else {
        panic!("{no:?}");
    };
    assert_eq!(stays.who, Some(Who::new("Fern")));
    assert_eq!((stays.at, stays.until), (Ticks(3 * BAR), Ticks(5 * BAR)));
    let there = instead(20 * BAR);
    let other = jam.open.would_press(&there).unwrap();
    assert_eq!(other.first, Some(First::Stays(stays)));
    let before = jam.song().records().clone();
    let second = jam.presses(&there, &other);
    compares(&jam, &other, tracks, true, "both");
    jam.open.undo(second, person()).unwrap();
    assert!(before == *jam.song().records());
}

/// The song may have changed since it was asked. The press goes by how it is now, and says what it did.
#[test]
fn a_press_goes_by_the_song_as_it_is_then() {
    let (mut jam, [track, _], _) = with_a_launch();
    let asked = jam.would(2, None).unwrap();
    let line = asked.replaces[0].clip;
    let away = vec![Step::Remove(line)];
    jam.open.edit(away, person().at(When::Now)).unwrap();
    let to = ClipAt::Song {
        track,
        at: Ticks(3 * BAR),
        long: Some(Ticks(BAR)),
    };
    let new = jam.open.make_steps(|own| {
        let mut draft = own.draft();
        let clip = NewClip {
            name: "New".into(),
            repeats: Ticks(BAR),
            from: Ticks(0),
            notes: vec![],
            curves: vec![],
            signature: None,
            to,
        };
        let clip = draft.put_clip(clip).unwrap().clip;
        (draft.steps().to_vec(), clip)
    });
    jam.open.edit(new.0, person().at(When::Now)).unwrap();
    let (did, _) = jam.open.keep(&press_for(&asked), person()).unwrap();
    let gone: Vec<Id> = did.replaces.iter().map(|one| one.clip).collect();
    assert_eq!(gone, [new.1], "and not {line}");
    // Pressed twice, the second finds nothing new, and does nothing.
    let song = jam.song();
    let again = jam.open.keep(&press_for(&asked), person());
    let nothing = matches!(again, Err(NotKept::Cant(CantKeep::NothingNew { .. })));
    assert!(nothing, "{again:?}");
    assert!(song.records() == jam.song().records());
}

/// Bars from before a jump that wasn't on a bar line.
#[test]
fn bars_from_before_a_jump_are_counted() {
    let (song, _) = two_tracks();
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(2 * BAR + BAR / 2);
    link::Dawai::jump(&mut jam.open, Ticks(8 * BAR), by()).unwrap();
    jam.goes(BAR + 400);
    let wish = ToKeep {
        bars: WhichBars::OfTheSong {
            from: Ticks(0),
            until: Ticks(2 * BAR),
        },
        moment: Ticks(running(&jam.open)),
        at: Some(Ticks(32 * BAR)),
    };
    // Nothing plays in this song, so a clip is put where they go: silence was heard, and takes its place.
    let track = jam.song().records().of(Kind::Track).nth(1).unwrap().0;
    let steps = jam.open.make_steps(|song| {
        let mut draft = song.draft();
        let clip = NewClip {
            name: "There".into(),
            repeats: Ticks(BAR),
            from: Ticks(0),
            notes: notes(&[(0, 400, 60)]),
            curves: vec![],
            signature: None,
            to: ClipAt::Song {
                track,
                at: Ticks(32 * BAR),
                long: Some(Ticks(4 * BAR)),
            },
        };
        draft.put_clip(clip).unwrap();
        draft.steps().to_vec()
    });
    jam.open.edit(steps, person().at(When::Now)).unwrap();
    let keep = jam.open.stage().would_keep(&wish).unwrap();
    assert_eq!((keep.bars, keep.most), (2, 1));
    assert_eq!((keep.at, keep.until), (Ticks(32 * BAR), Ticks(34 * BAR)));
}

/// The part that plays stays the clip, so a change that waits for it is heard at its own moment, and not at the press.
#[test]
fn a_change_that_waits_for_the_clip_keeps_its_moment() {
    let plays = |has_change: bool, presses: bool| {
        let (mut jam, [track, _], _) = with_a_launch();
        jam.cue(Act::Back { track: Some(track) }, When::Now);
        jam.goes(100);
        let song = jam.song();
        let records = song.records();
        let line = records.naming_of(track, Kind::Clip).next().unwrap();
        let mut lands = i64::MAX;
        if has_change {
            let notes = records.naming_of(line, Kind::Note);
            let up = notes.map(|note| Step::set(note, "pitch", 80)).collect();
            let asked = jam.open.edit(up, person().at(When::FourBars)).unwrap();
            assert!(asked.unwrap().landed.is_none(), "it waits");
            lands = 8 * BAR;
        }
        if presses {
            let keep = jam.would(2, None).unwrap();
            assert!(!keep.replaces[0].is_whole);
            jam.keeps(&keep);
        }
        let pressed = running(&jam.open);
        jam.goes(5 * BAR);
        (jam.heard, pressed, lands)
    };
    let (with, pressed, lands) = plays(true, true);
    assert!(pressed < lands - BAR);
    let (without, ..) = plays(true, false);
    let differs = with.iter().zip(&without).find(|(a, b)| a != b);
    assert_eq!(differs, None, "the press is heard");
    let (never, ..) = plays(false, false);
    let first = with.iter().zip(&never).find(|(a, b)| a != b);
    let first = *first.expect("the change is heard").0.0;
    assert!((lands..lands + BAR).contains(&first), "{first}");
}

/// A keep that would hold up the song for long is refused, and says how many bars fit.
#[test]
fn a_keep_that_writes_too_much_is_refused() {
    let (mut song, [track, _]) = two_tracks();
    // More than half of what fits, twice a bar.
    let many: Vec<_> = (0..1_300).map(|n| (n * 2, 1, 60)).collect();
    let row = RowAt::New("Row".into());
    let clip = put(
        &mut song,
        ClipAt::Grid { track, row },
        (BAR, 0),
        notes(&many),
    );
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR - 200);
    // Launched again, it's another clip from there on.
    for _ in 0..2 {
        jam.cue(Act::Launch { clip }, When::Bar);
        jam.goes(BAR);
    }
    jam.goes(400);
    assert!(2 * 1_301 > stage::MOST_WRITTEN);
    assert_eq!(jam.would(2, None), Err(CantKeep::TooMuch { bars: 1 }));
    let before = jam.song();
    let press = KeepPress::New(ToKeep {
        bars: WhichBars::Last(2),
        moment: Ticks(running(&jam.open)),
        at: None,
    });
    let no = jam.open.keep(&press, person());
    let too_much = NotKept::Cant(CantKeep::TooMuch { bars: 1 });
    assert_eq!(no.err(), Some(too_much));
    assert!(before.records() == jam.song().records());
    let newest = ToKeep {
        bars: WhichBars::Newest(2),
        moment: Ticks(running(&jam.open)),
        at: None,
    };
    let no = jam.open.stage().would_keep(&newest);
    assert_eq!(no, Err(CantKeep::TooMuch { bars: 1 }));
    let keep = jam.would(1, None).unwrap();
    assert_eq!((keep.at, keep.until), (Ticks(2 * BAR), Ticks(3 * BAR)));
    jam.keeps(&keep);
}

/// Fewer bars can write more. A clip that was edited after it was launched is written out with the few notes that were heard, but
/// kept from the next bar on it's one that only went round, so it's written whole. So the number that's said was tried first.
#[test]
fn it_never_says_a_number_of_bars_that_doesnt_go() {
    let (mut song, [track, _]) = two_tracks();
    let mut clip = |repeats: i64, inside: &[(i64, i64, i64)]| {
        let row = RowAt::Free("Row".into());
        let to = ClipAt::Grid { track, row };
        put(&mut song, to, (repeats, 0), notes(inside))
    };
    let full: Vec<_> = (0..2_600).map(|n| (n, 1, 60)).collect();
    let full = clip(BAR, &full);
    // Two notes that are heard, and then many that aren't reached.
    let mut few = vec![(0, 100, 50), (2 * BAR, 100, 50)];
    few.extend((0..3_000).map(|n| (5 * BAR + n * 2, 1, 60)));
    let few = clip(8 * BAR, &few);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR - 200);
    jam.cue(Act::Launch { clip: full }, When::Bar);
    jam.goes(BAR / 2);
    jam.cue(Act::Launch { clip: few }, When::Now);
    jam.goes(200);
    let song = jam.song();
    let mut inside = song.records().naming_of(few, Kind::Note);
    let second = Value::Time(Ticks(2 * BAR));
    let is_second = |note: &Id| song.records().value(*note, "at").as_ref() == Some(&second);
    let step = Step::set(inside.find(is_second).unwrap(), "pitch", 70);
    jam.open.edit(vec![step], person().at(When::Now)).unwrap();
    jam.goes(4 * BAR - BAR / 2 + 400);
    // Without its first bar there's less to hear, but more to write.
    for bars in [3, 4] {
        let no = jam.would(bars, None);
        assert_eq!(no, Err(CantKeep::TooMuch { bars: 0 }), "{bars}");
    }
}

/// A new signature in the middle of a bar leaves a line of the old one inside the bar that's heard. That's still one bar, and it
/// can't be split there: with too much in it, the answer once never came.
#[test]
fn a_bar_with_an_older_line_in_it_is_one_bar() {
    let last_bar = |many: i64| {
        let (mut song, [track, _]) = two_tracks();
        let mut clip = |many: i64| {
            let row = RowAt::Free("Row".into());
            let all: Vec<_> = (0..many).map(|n| (n, 1, 60)).collect();
            let to = ClipAt::Grid { track, row };
            put(&mut song, to, (BAR, 0), notes(&all))
        };
        let (first, second) = (clip(many), clip(3));
        let mut jam = Jam::new(song);
        jam.plays();
        jam.goes(10_200);
        jam.cue(Act::Launch { clip: first }, When::Now);
        jam.goes(3 * BAR - 40 - 10_200);
        jam.cue(Act::Launch { clip: second }, When::Now);
        jam.goes(540);
        let song = jam.song();
        let signature = song.records().of(Kind::Signature).next().unwrap().0;
        let seven = [("top", 7), ("bottom", 8)].map(|(field, to)| Step::set(signature, field, to));
        jam.open.edit(seven.into(), person().at(When::Now)).unwrap();
        // The bar from 10,080 to 13,440. The old line is on 11,520, and all of the first clip is before it.
        jam.goes(4 * 3_360 + 400 - 12_020);
        jam.would(1, None)
    };
    let keep = last_bar(3).unwrap();
    assert_eq!(keep.heard, (Ticks(10_080), Ticks(13_440)));
    assert_eq!(keep.bars, 1);
    assert_eq!(last_bar(2_600), Err(CantKeep::TooMuch { bars: 0 }));
}

/// Two bars of the line are kept in a later place on it, so the part after them is a new clip, still to come. A change waits on
/// the line. If that came with the new clip alone, it would be heard there before its moment.
fn a_keep_ahead_in_a_clip_that_waits(
    change: impl FnOnce(&mut Song, Id) -> Vec<Step>,
) -> (Jam, u64) {
    let (mut jam, [track, _], _) = with_a_launch();
    jam.cue(Act::Back { track: Some(track) }, When::Now);
    jam.goes(100);
    let song = jam.song();
    let line = song.records().naming_of(track, Kind::Clip).next().unwrap();
    let note = song.records().naming_of(line, Kind::Note).next().unwrap();
    let mut steps = jam.open.make_steps(|song| change(song, track));
    steps.push(Step::set(note, "pitch", 80));
    let fern = Ask::agent(By::new(&Who::new("Fern"), 0, 1)).at(When::FourBars);
    let asked = jam.open.edit(steps, fern).unwrap().unwrap();
    assert!(asked.landed.is_none(), "it waits");
    (jam, asked.number)
}

#[test]
fn a_persons_keep_brings_the_change_along_that_waits_on_a_clip_it_cuts() {
    let (mut jam, waits) = a_keep_ahead_in_a_clip_that_waits(|_, _| vec![]);
    let keep = jam.would(2, Some(10 * BAR)).unwrap();
    let (did, made) = jam.open.keep(&press_for(&keep), person()).unwrap();
    assert_eq!(did, keep);
    assert_eq!(made.landed.unwrap().edits, [waits, made.number]);
    assert!(jam.open.stage().waiting().is_empty());
    assert!(jam.open.stage().sound() == jam.song().records());
}

/// Bars go round over the part before the cut, and it still lands at once: bringing the change along would only let it be heard
/// sooner. An agent's waits (`behind_the_song_it_waits_if_the_song_can_go_back_before_the_cut`).
#[test]
fn a_persons_keep_behind_the_song_brings_nothing_along() {
    let (mut jam, waits) = a_keep_ahead_in_a_clip_that_waits(|_, _| vec![]);
    let (from, to) = (Ticks(0), Ticks(16 * BAR));
    jam.cue(Act::Loop(Loops::These { from, to }), When::Now);
    assert!(jam.open.stage().course().goes_round().is_some());
    let keep = jam.would(1, Some(BAR)).unwrap();
    let (_, made) = jam.open.keep(&press_for(&keep), person()).unwrap();
    assert_eq!(made.landed.unwrap().edits, [made.number]);
    let waiting = jam.open.stage().waiting();
    assert!(waiting.iter().any(|one| one.number == waits));
}

/// What gives a track a sampler with a recording that isn't there, so the change can't come yet.
fn loads(song: &mut Song, track: Id) -> Vec<Step> {
    let has = |id: &Id| song.records().value(*id, "is") == Some("notes".into());
    let around = song
        .records()
        .naming_of(track, Kind::Node)
        .find(has)
        .unwrap();
    let [sample, node, entry] =
        [Kind::Sample, Kind::Node, Kind::Entry].map(|kind| song.new_id(kind));
    let file: [(&str, Value); 5] = [
        ("name", "Break".into()),
        ("file", "break.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 48_000i64.into()),
        ("channels", 1i64.into()),
    ];
    let sampler: [(&str, Value); 4] = [
        ("in", around.into()),
        ("is", "sampler".into()),
        ("name", "Sampler".into()),
        ("on", true.into()),
    ];
    let line: [(&str, Value); 6] = [
        ("in", node.into()),
        ("list", "samples".into()),
        ("order", 0.0.into()),
        ("set.sample", sample.into()),
        ("set.lowest", 0i64.into()),
        ("set.highest", 127i64.into()),
    ];
    vec![
        Step::make(sample, file),
        Step::make(node, sampler),
        Step::make(entry, line),
    ]
}

/// If it's instead of a first keep, neither is done while the change can't come.
#[test]
fn a_keep_isnt_swapped_for_one_that_would_have_to_wait() {
    for can_come in [true, false] {
        let (mut jam, waits) = match can_come {
            true => a_keep_ahead_in_a_clip_that_waits(|_, _| vec![]),
            false => a_keep_ahead_in_a_clip_that_waits(loads),
        };
        // Past the end of the line, so it cuts nothing.
        let first = jam.would(2, Some(20 * BAR)).unwrap();
        let first = jam.keeps(&first);
        let lines = |jam: &Jam| format!("{:?}", jam.open.stage().waiting());
        let before = (jam.song(), jam.open.stage().sound().clone(), lines(&jam));
        let instead = KeepPress::Instead {
            of: first,
            bars: WhichBars::Last(2),
            at: Some(Ticks(10 * BAR)),
        };
        let did = jam.open.keep(&instead, person());
        if can_come {
            let landed = did.unwrap().1.landed.unwrap().edits;
            assert!(landed.contains(&waits), "{landed:?}");
            continue;
        }
        assert!(matches!(did, Err(NotKept::Refused(_))), "{did:?}");
        assert!(before.0.records() == jam.song().records());
        assert!(before.1 == *jam.open.stage().sound());
        assert_eq!(before.2, lines(&jam));
        let newest = |song: &Song| song.since(0).next_back().unwrap().number;
        assert_eq!(newest(&before.0), newest(&jam.song()));
        assert!(jam.open.stage().can_change(first).is_some());
    }
}

/// The same if it cuts nothing, but shortens a clip that the change makes. In another place nothing is in its way.
#[test]
fn a_keep_isnt_swapped_for_one_where_a_clip_is_still_to_come() {
    let makes = |song: &mut Song, track: Id| {
        let mut steps = loads(song, track);
        let clip = song.new_id(Kind::Clip);
        let fields: [(&str, Value); 6] = [
            ("in", track.into()),
            ("name", "New".into()),
            ("at", Value::Time(Ticks(31 * BAR))),
            ("from", Value::Time(Ticks(0))),
            ("for", Value::Time(Ticks(2 * BAR))),
            ("loop", Value::Time(Ticks(2 * BAR))),
        ];
        steps.push(Step::make(clip, fields));
        steps
    };
    let (mut jam, waits) = a_keep_ahead_in_a_clip_that_waits(makes);
    let first = jam.would(2, Some(20 * BAR)).unwrap();
    let first = jam.keeps(&first);
    let instead = |of, at| KeepPress::Instead {
        of,
        bars: WhichBars::Last(2),
        at: Some(Ticks(at)),
    };
    let before = (jam.song(), jam.open.stage().sound().clone());
    let did = jam.open.keep(&instead(first, 30 * BAR), person());
    assert!(matches!(did, Err(NotKept::Refused(_))), "{did:?}");
    assert!(before.0.records() == jam.song().records());
    assert!(before.1 == *jam.open.stage().sound());
    let changeable = |jam: &Jam| -> Vec<(u64, Keep)> {
        let all = jam.open.stage().changeable();
        all.map(|(number, keep)| (number, keep.clone())).collect()
    };
    let one = changeable(&jam);
    assert!(one.len() == 1 && one[0].0 == first, "{one:?}");

    let (did, made) = jam.open.keep(&instead(first, 40 * BAR), person()).unwrap();
    // The first is undone by that.
    assert_eq!(changeable(&jam), [(made.number, did)]);
    assert_eq!(made.landed.unwrap().edits, [made.number]);
    let waiting = jam.open.stage().waiting();
    let waiting: Vec<u64> = waiting.iter().map(|one| one.number).collect();
    assert_eq!(waiting, [waits]);
}

/// A setting that says what it's at, of the first or the second track.
fn says_of(song: &Song, track: Id) -> Id {
    let records = song.records();
    let says = records.of(Kind::Node).find(|(id, node)| {
        node.get("is") == Some(&"test_says".into()) && records.track_of(*id) == Some(track)
    });
    says.unwrap().0
}

/// A long note on each track, so that the settings can be heard, and a clip in the grid of the second that moves its setting itself.
/// Something that goes up and down moves the first one's too.
fn that_can_be_heard() -> (Song, [Id; 2], [Id; 2], Id) {
    let (mut song, tracks) = two_tracks();
    for track in tracks {
        let to = ClipAt::Song {
            track,
            at: Ticks(0),
            long: Some(Ticks(32 * BAR)),
        };
        put(&mut song, to, (32 * BAR, 0), notes(&[(0, 32 * BAR, 50)]));
    }
    let says = tracks.map(|track| says_of(&song, track));
    let row = RowAt::New("Row".into());
    let to = ClipAt::Grid {
        track: tracks[1],
        row,
    };
    let clip = put(&mut song, to, (BAR, 0), notes(&[(0, BAR, 60)]));
    curve_in(&mut song, clip, vec![(0, 10.0, true), (1_920, 60.0, false)]);
    let holder = song.records().get(says[0]).unwrap().owner().unwrap();
    let (lfo, cable) = (song.new_id(Kind::Node), song.new_id(Kind::Cable));
    let of_lfo: [(&str, Value); 4] = [
        ("in", holder.into()),
        ("is", "lfo".into()),
        ("name", "lfo".into()),
        ("on", true.into()),
    ];
    let of_cable: [(&str, Value); 4] = [
        ("from", lfo.into()),
        ("to", says[0].into()),
        ("into", "more".into()),
        ("amount", 10.0.into()),
    ];
    edit(
        &mut song,
        vec![Step::make(lfo, of_lfo), Step::make(cable, of_cable)],
    );
    (song, tracks, says, clip)
}

/// Holds all of the kept bars against what was heard, on both tracks. A setting that jumps slides there, a little sooner or later.
fn sounds_the_same(jam: &Jam, keep: &Keep) {
    let (from, to) = (keep.heard.0.0, keep.heard.1.0);
    let kept = plays_from(jam.song(), keep.at, to - from);
    for tick in from + 16..to - 16 {
        let Some(heard) = jam.heard.get(&tick) else {
            continue;
        };
        for (side, heard) in heard.iter().enumerate() {
            let near = kept.range(tick - from - 14..=tick - from + 14);
            let near = near.map(|(_, one)| one[side]);
            let (low, high) = near.fold((f32::MAX, f32::MIN), |(low, high), one| {
                (low.min(one), high.max(one))
            });
            // Half a percent of the setting, of the 400 that all of it is.
            let is_near = (low - 2e-9..=high + 2e-9).contains(heard);
            assert!(
                is_near,
                "side {side}, {} after the start: {heard} was heard, and {low} to {high} kept",
                tick - from
            );
        }
    }
}

fn hand(jam: &mut Jam, node: Id, values: impl IntoIterator<Item = f64>) {
    let mut last = 0.0;
    for value in values {
        last = value;
        let to = Step::set(node, "set.more", value);
        link::Dawai::turns(&mut jam.open, vec![to], person()).unwrap();
        jam.goes(32);
    }
    let to = Step::set(node, "set.more", last);
    link::Dawai::lets_go(&mut jam.open, vec![to], person()).unwrap();
}

fn is_at(jam: &Jam, node: Id) -> f32 {
    jam.open.stage().is_at(node, "more").unwrap()
}

/// A ramp on one that the arrangement gets, and a hand on one that the clip moves itself.
#[test]
fn settings_that_were_moved_are_kept_as_automation() {
    let (song, tracks, says, clip) = that_can_be_heard();
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR - 200);
    jam.cue(Act::Launch { clip }, When::Bar);
    let ramp = Act::Ramp {
        node: says[0],
        setting: "more".into(),
        to: 80.0.into(),
        over: Long::Bars(1),
    };
    jam.cue(ramp, When::Bar);
    jam.goes(BAR + 1_000);
    // It turns up and rests, and then turns on and stays.
    hand(&mut jam, says[1], (0..30).map(|n| 50.0 + f64::from(n)));
    jam.goes(400);
    hand(
        &mut jam,
        says[1],
        (0..20).map(|n| 79.0 - f64::from(n) * 3.0),
    );
    jam.goes(BAR);

    let keep = jam.would(2, None).unwrap();
    let both = says.map(|node| (node, "more".to_string()));
    let mut want = both.to_vec();
    want.sort();
    assert_eq!(keep.stay().cloned().collect::<Vec<_>>(), want);
    let before = says.map(|node| is_at(&jam, node));
    let number = jam.keeps(&keep);
    assert_eq!(says.map(|node| is_at(&jam, node)), before);
    sounds_the_same(&jam, &keep);

    // Few points, and only the first one's are the arrangement's.
    let song = jam.song();
    let records = song.records();
    let curves = records.of(Kind::Curve).map(|(id, curve)| {
        let is_the_songs = curve.owner().is_none();
        let node = curve.get("node").and_then(Value::id).unwrap();
        let points = records.naming_of(id, Kind::Point).count();
        assert!(points < 40, "{points}");
        (is_the_songs, node)
    });
    let songs: Vec<Id> = curves
        .filter(|(songs, _)| *songs)
        .map(|one| one.1)
        .collect();
    assert_eq!(songs, [says[0]]);
    assert!(keep.writes_on(tracks[0]).is_empty());

    let again = jam.would(2, None);
    let is_nothing = matches!(again, Err(CantKeep::NothingNew { .. }));
    assert!(is_nothing, "{again:?}");
    // Somewhere else the song's own automation goes along, and so does the clip's.
    let away = jam.would(2, Some(16 * BAR)).unwrap();
    let second = jam.keeps(&away);
    sounds_the_same(&jam, &away);

    jam.open.undo(second, person()).unwrap();
    jam.open.undo(number, person()).unwrap();
    assert_eq!(says.map(|node| is_at(&jam, node)), before);
}

/// Pressing Keep must not let it jump back when the song comes there again.
#[test]
fn a_knob_without_automation_is_held_by_a_keep_as_long_as_that_stands() {
    let (song, _, [node, _], _) = that_can_be_heard();
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR + 960);
    hand(&mut jam, node, [20.0, 30.0, 40.0]);
    jam.goes(BAR);
    assert_eq!(is_at(&jam, node), 40.0);
    let keep = jam.would(2, None).unwrap();
    assert_eq!(keep.stay().count(), 1);
    let number = jam.keeps(&keep);
    // Back in the kept bars, where it was at 0.
    let back = |jam: &mut Jam, at: i64| {
        link::Dawai::jump(&mut jam.open, Ticks(at), by()).unwrap();
        jam.goes(480);
        is_at(jam, node)
    };
    assert_eq!(back(&mut jam, 0), 40.0, "it's held");

    // Without the hold: as it was heard, and outside those bars as it's stored.
    let mut fresh = Jam::new(jam.song());
    fresh.plays();
    let there = [0, BAR + 1_920, 2 * BAR, 10 * BAR].map(|at| back(&mut fresh, at));
    assert_eq!(there, [0.0, 40.0, 40.0, 40.0]);

    jam.open.undo(number, person()).unwrap();
    assert_eq!(back(&mut jam, 0), 40.0);
    assert!(jam.open.stage().settings().is_empty(), "the hold is over");
    let agents = Step::set(node, "set.more", 70);
    jam.open.edit(vec![agents], an_agent()).unwrap();
    jam.goes(480);
    assert_eq!(is_at(&jam, node), 70.0);

    // Given back before the keep, it isn't held.
    hand(&mut jam, node, [10.0]);
    jam.cue(Act::AutomationOn { track: None }, When::Now);
    jam.goes(2 * BAR);
    let keep = jam.would(2, None).unwrap();
    assert_eq!((keep.moved.len(), keep.stay().count()), (1, 0));
}

/// Of two clips side by side only the first has automation for the knob. Keep writes a clip from the launch on and leaves those two
/// alone, and the second has to play with the knob where it was before the turn.
#[test]
fn a_clip_without_automation_before_a_launch_and_a_turn_is_kept_as_it_was_heard() {
    let (mut song, [track, _]) = two_tracks();
    let says = says_of(&song, track);
    let one_note = || notes(&[(0, BAR, 50)]);
    let [first, _] = [0, BAR].map(|at| {
        let to = ClipAt::Song {
            track,
            at: Ticks(at),
            long: Some(Ticks(BAR)),
        };
        put(&mut song, to, (BAR, 0), one_note())
    });
    curve_in(&mut song, first, vec![(0, 60.0, false)]);
    let row = RowAt::New("Row".into());
    let clip = put(&mut song, ClipAt::Grid { track, row }, (BAR, 0), one_note());
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR + BAR / 2);
    jam.cue(Act::Launch { clip }, When::Bar);
    jam.goes(2 * BAR);
    hand(&mut jam, says, (1..=35).map(|n| 2.0 * f64::from(n)));
    jam.goes(BAR);

    let before = jam.song();
    let keep = jam.would(4, None).unwrap();
    assert_eq!((keep.at, keep.until), (Ticks(0), Ticks(4 * BAR)));
    assert_eq!(keep.writes_on(track), [(Ticks(2 * BAR), Ticks(4 * BAR))]);
    let number = jam.keeps(&keep);
    let mut fresh = Jam::new(jam.song());
    fresh.plays();
    let there = [960, BAR + 960, 2 * BAR + 960, 3 * BAR + 2_880].map(|at| {
        link::Dawai::jump(&mut fresh.open, Ticks(at), by()).unwrap();
        fresh.goes(480);
        is_at(&fresh, says)
    });
    assert_eq!(there, [60.0, 0.0, 0.0, 70.0]);
    sounds_the_same(&jam, &keep);

    jam.open.undo(number, person()).unwrap();
    assert!(jam.song().records() == before.records(), "it isn't undone");
}

#[test]
fn what_a_player_set_is_kept() {
    let (mut song, tracks, says, clip) = that_can_be_heard();
    let code =
        "function loop({n, notes}) { return {notes, set: {'Two/test_says.more': 20 + 15 * n}} }";
    let player = a_player(&mut song, clip, code);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(200);
    jam.cue(Act::Launch { clip }, When::Bar);
    jam.cue(Act::StartPlayer { player }, When::Bar);
    jam.goes(4 * BAR);
    let keep = jam.would(2, None).unwrap();
    assert_eq!(keep.left_out, []);
    assert!(keep.moved.contains_key(&(says[1], "more".into())));
    assert_eq!(keep.tracks().collect::<Vec<_>>(), [tracks[1]]);
    jam.keeps(&keep);
    sounds_the_same(&jam, &keep);
}

/// Two clips side by side: the first moves two settings and the other none. A hand takes one of the two.
#[test]
fn a_clips_other_automation_stays_when_one_of_its_settings_was_moved() {
    let (mut song, [track, _]) = two_tracks();
    let says = says_of(&song, track);
    let [first, _] = [0, 2 * BAR].map(|at| {
        let to = ClipAt::Song {
            track,
            at: Ticks(at),
            long: Some(Ticks(2 * BAR)),
        };
        put(&mut song, to, (2 * BAR, 0), notes(&[(0, 2 * BAR, 50)]))
    });
    let records = song.records();
    let holder = records.get(says).unwrap().owner().unwrap();
    // The other setting is the box's own.
    for (node, setting, points) in [
        (says, "more", [(0, 10.0), (BAR, 40.0)]),
        (holder, "glide", [(0, 5.0), (BAR, 90.0)]),
    ] {
        let of = CurveOf {
            node,
            setting: setting.into(),
            clip: Some(first),
        };
        let points = points.map(|(at, value)| Timed {
            at: Ticks(at),
            value: value.into(),
            line: false,
        });
        let points = points.to_vec();
        let mut draft = song.draft();
        let jump = false;
        draft.put_points(PutPoints { of, points, jump }).unwrap();
        let steps = draft.steps().to_vec();
        drop(draft);
        edit(&mut song, steps);
    }
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR / 2);
    hand(&mut jam, says, [70.0, 72.0]);
    jam.goes(4 * BAR);
    let keep = jam.would(4, None).unwrap();
    assert_eq!((keep.at, keep.left_out.len()), (Ticks(0), 0));
    assert_eq!(keep.moved.len(), 1, "only one was moved");
    jam.keeps(&keep);
    sounds_the_same(&jam, &keep);
    let mut fresh = Jam::new(jam.song());
    fresh.plays();
    let there = [BAR / 2, BAR + 960, 3 * BAR].map(|at| {
        link::Dawai::jump(&mut fresh.open, Ticks(at), by()).unwrap();
        fresh.goes(480);
        fresh.open.stage().is_at(holder, "glide").unwrap()
    });
    assert_eq!(
        there,
        [5.0, 90.0, 0.1],
        "where the next clip has none, it's as stored"
    );
}

/// A player on the song goes on over three clips, so they become one. The first two move the same setting, each in its own way, and the
/// third leaves it to the arrangement. Nobody touched it.
#[test]
fn clips_with_other_automation_that_become_one_keep_all_of_it() {
    let (mut song, [track, _]) = two_tracks();
    let says = says_of(&song, track);
    for (at, long, value) in [
        (0, BAR, Some(60.0)),
        (BAR, BAR, Some(20.0)),
        (2 * BAR, 6 * BAR, None),
    ] {
        let to = ClipAt::Song {
            track,
            at: Ticks(at),
            long: Some(Ticks(long)),
        };
        let clip = put(&mut song, to, (BAR, 0), notes(&[(0, 500, 50)]));
        if let Some(value) = value {
            curve_in(&mut song, clip, vec![(0, value, false)]);
        }
    }
    curve_of(&mut song, says, None, vec![(0, 90.0, false)]);
    let code = "function loop({n}) { return {One: [note(0, 50 + n, 9), note(7, 53, 2)]} }";
    let player = on_the_song(&mut song, code);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.goes(4 * BAR + 200);
    let keep = jam.would(4, None).unwrap();
    assert_eq!((keep.at, keep.left_out.len()), (Ticks(0), 0));
    assert!(keep.moved.is_empty(), "nobody moved it");
    let before = jam.song();
    let number = jam.keeps(&keep);
    assert!(
        matches!(jam.would(4, None), Err(CantKeep::NothingNew { .. })),
        "it's all in the song"
    );
    let mut fresh = Jam::new(jam.song());
    fresh.plays();
    let there = [0, 1, 2, 3].map(|bar| {
        link::Dawai::jump(&mut fresh.open, Ticks(bar * BAR + 960), by()).unwrap();
        fresh.goes(480);
        is_at(&fresh, says)
    });
    assert_eq!(there, [60.0, 20.0, 90.0, 90.0]);
    jam.open.undo(number, person()).unwrap();
    assert!(jam.song().records() == before.records(), "it isn't undone");
}

/// The keep goes where the song is just then, over the clip of a player that moves a knob. Undone in the same time round, at once or a
/// little later, the player is still in the same loop.
#[test]
fn a_player_is_still_in_the_same_loop_once_a_keep_over_its_clip_is_undone() {
    let (mut song, [track, _]) = two_tracks();
    let says = says_of(&song, track);
    let to = ClipAt::Song {
        track,
        at: Ticks(0),
        long: Some(Ticks(32 * BAR)),
    };
    let clip = put(&mut song, to, (BAR, 0), notes(&[(0, BAR, 50)]));
    // Other notes than what's written, or the keep would leave its clip alone.
    let code = "function loop({n}) {
        return {notes: [note(0, 50 + n, 4)], set: {'One/test_says.more': 10 * n}}
    }";
    let player = a_player(&mut song, clip, code);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.goes(2 * BAR + 960);
    for later in [0, 480] {
        let before = is_at(&jam, says);
        let here = jam.open.stage().now().song.0;
        let keep = jam.would(1, Some(here / BAR * BAR)).unwrap();
        assert_eq!(keep.tracks().collect::<Vec<_>>(), [track]);
        let number = jam.keeps(&keep);
        assert_eq!(is_at(&jam, says), before, "the press");
        jam.goes(later);
        jam.open.undo(number, person()).unwrap();
        assert_eq!(is_at(&jam, says), before, "the undo, {later} later");
        jam.goes(BAR);
        assert_eq!(is_at(&jam, says), before + 10.0, "the next loop");
    }
}

/// The hand's turn is still in the song then, but nobody holds the knob any more.
#[test]
fn a_player_can_have_a_knob_after_a_keep_that_held_it_is_undone() {
    let (mut song, tracks, [node, _], _) = that_can_be_heard();
    let on = timeline_clip(&song, tracks[0]);
    let code = "function loop({notes}) { return {notes, set: {'One/test_says.more': 90}} }";
    let player = a_player(&mut song, on, code);
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR + 960);
    hand(&mut jam, node, [20.0, 40.0]);
    jam.goes(BAR);
    let keep = jam.would(2, None).unwrap();
    let number = jam.keeps(&keep);
    jam.open.undo(number, person()).unwrap();
    jam.cue(Act::StartPlayer { player }, When::Now);
    jam.goes(2 * BAR);
    assert_eq!(is_at(&jam, node), 90.0);
}

/// Keep is pressed while the hand is still on it. Undoing that ends the hold too, so an edit is heard.
#[test]
fn a_keep_under_a_hand_leaves_no_hold_once_its_undone() {
    let (song, _, [node, _], _) = that_can_be_heard();
    let mut jam = Jam::new(song);
    jam.plays();
    jam.goes(BAR + 960);
    let to = Step::set(node, "set.more", 30.0);
    link::Dawai::turns(&mut jam.open, vec![to.clone()], person()).unwrap();
    jam.goes(BAR);
    let keep = jam.would(2, None).unwrap();
    let number = jam.keeps(&keep);
    link::Dawai::lets_go(&mut jam.open, vec![to], person()).unwrap();
    jam.goes(480);
    assert_eq!(is_at(&jam, node), 30.0);
    assert_eq!(jam.open.stage().settings().len(), 1, "it's held");
    jam.open.undo(number, person()).unwrap();
    assert_eq!(is_at(&jam, node), 30.0);
    let agents = Step::set(node, "set.more", 70);
    jam.open.edit(vec![agents], an_agent()).unwrap();
    jam.goes(480);
    assert_eq!(is_at(&jam, node), 70.0);
}

fn timeline_clip(song: &Song, track: Id) -> Id {
    let records = song.records();
    let mut clips = records.naming_of(track, Kind::Clip);
    clips
        .find(|clip| records.value(*clip, "at").is_some())
        .unwrap()
}

/// Each is taken, turned and let go of with so many samples in between. With few, or on a slow computer, the song's clock hasn't
/// moved on a tick by then.
#[test]
fn a_knob_that_a_hand_turned_in_no_time_is_kept_too() {
    for (samples, apart) in [(0, 0), (0, 700), (25, 0), (50, 700), (3_000, 0)] {
        let (song, _, says, _) = that_can_be_heard();
        let mut jam = Jam::new(song);
        jam.plays();
        jam.goes(BAR + 960);
        for (node, to) in says.iter().zip([40.0, 60.0]) {
            for value in [10.0, 25.0, to] {
                let step = Step::set(*node, "set.more", value);
                link::Dawai::turns(&mut jam.open, vec![step], person()).unwrap();
                jam.open.go_on(samples, |_| ()).unwrap();
            }
            let step = Step::set(*node, "set.more", to);
            link::Dawai::lets_go(&mut jam.open, vec![step], person()).unwrap();
            jam.open.go_on(apart, |_| ()).unwrap();
        }
        jam.goes(BAR);
        let keep = jam.would(2, None).unwrap();
        let has = |node| keep.moved.get(&(node, "more".to_string())).is_some();
        assert_eq!(says.map(has), [true; 2], "{samples}, {apart}");
        assert_eq!(keep.stay().count(), 2, "{samples}, {apart}");
        jam.keeps(&keep);
        sounds_the_same(&jam, &keep);
        // Both begin where they were, and not where they were left.
        let mut fresh = Jam::new(jam.song());
        fresh.plays();
        let [first, last] = [480, BAR + 1_920].map(|at| {
            link::Dawai::jump(&mut fresh.open, Ticks(at), by()).unwrap();
            fresh.goes(480);
            says.map(|node| is_at(&fresh, node))
        });
        assert_eq!((first, last), ([0.0; 2], [40.0, 60.0]));
    }
}

/// Random jams in which settings move: by hand, by ramps and by players, over curves of clips and of the arrangement. Every clip has
/// one long note and all notes are the same, so what's heard is where each setting is.
mod moved_settings {
    use super::*;

    /// What was tried, so that a jam that tries nothing is noticed.
    type Tried = BTreeMap<&'static str, usize>;

    /// They give what's written, and move a setting: a new place in every loop, a line in each, and only in some loops.
    const SETS: [&str; 3] = [
        "function loop({n, notes}) { return {notes, set: {'IT/test_says.more': 7 + 31 * n % 90}} }",
        "function loop({n, notes}) {
            const to = {at: 1, value: 90 - 11 * (n % 5), then: 'line'}
            return {notes, set: {'IT/test_says.more': [{at: 0, value: 10 + n % 9, then: 'line'}, to]}}
        }",
        "function loop({n, notes}) { return n % 2 ? {notes} : {notes, set: {'IT/test_says.more': 64}} }",
    ];

    fn one_note(repeats: i64) -> Vec<NewNote> {
        notes(&[(0, repeats, 50)])
    }

    /// Both tracks with clips side by side on the timeline, and two in the grid each. On each track the setting has a curve in about
    /// half of the clips, or in none, and in the arrangement or not.
    fn a_song(dice: &mut Dice) -> (Song, [Id; 2], Vec<Id>, Vec<Id>) {
        let (mut song, tracks) = two_tracks();
        let (mut grid, mut players) = (vec![], vec![]);
        for (track, name) in tracks.into_iter().zip(["One", "Two"]) {
            let has_curves = !dice.one_in(3);
            let mut clips = vec![];
            let mut at = 0;
            while at < 24 * BAR {
                let (long, repeats) = (960 * dice.whole(2, 16), 960 * dice.whole(1, 8));
                let to = ClipAt::Song {
                    track,
                    at: Ticks(at),
                    long: Some(Ticks(long)),
                };
                clips.push(put(&mut song, to, (repeats, 0), one_note(repeats)));
                at += long;
            }
            for _ in 0..2 {
                let repeats = 960 * dice.whole(1, 8);
                let row = RowAt::Free("Row".into());
                let to = ClipAt::Grid { track, row };
                let clip = put(&mut song, to, (repeats, 0), one_note(repeats));
                clips.push(clip);
                grid.push(clip);
            }
            for clip in &clips {
                if has_curves && dice.one_in(2) {
                    let points = points(dice, 6, 6);
                    curve_in(&mut song, *clip, points);
                }
            }
            if dice.one_in(2) {
                let points = points(dice, 14, 24);
                let says = says_of(&song, track);
                curve_of(&mut song, says, None, points);
            }
            for _ in 0..3 {
                let on = dice.pick(clips.iter().copied()).unwrap();
                let code = SETS[dice.whole(0, 2) as usize].replace("IT", name);
                players.push(a_player(&mut song, on, &code));
            }
        }
        (song, tracks, grid, players)
    }

    fn points(dice: &mut Dice, many: i64, apart: i64) -> Vec<(i64, f64, bool)> {
        let mut at = 120 * dice.whole(0, 4);
        let all = (0..dice.whole(1, many)).map(|_| {
            let point = (at, dice.whole(0, 100) as f64, dice.one_in(2));
            at += 240 * dice.whole(1, apart);
            point
        });
        all.collect()
    }

    /// A setting that a hand turned: from which running tick to which, and the number the song had for it before.
    struct Turned {
        node: Id,
        during: std::ops::Range<i64>,
        before: Value,
    }

    fn number_of(song: &Song, node: Id) -> Value {
        song.records().value(node, "set.more").unwrap()
    }

    /// Someone does something to a setting, and it's given back now and then. It tells what a hand turned.
    fn moves(
        jam: &mut Jam,
        dice: &mut Dice,
        says: [Id; 2],
        players: &[Id],
        tried: &mut Tried,
    ) -> Option<Turned> {
        let mut turned = None;
        let node = says[dice.whole(0, 1) as usize];
        let setting = "more".to_string();
        let when = [When::Now, When::Beat, When::Bar][dice.whole(0, 2) as usize];
        let what = match dice.whole(1, 10) {
            1..=3 => {
                let (mut at, step) = (dice.whole(0, 100), dice.whole(-3, 3));
                let turns = (0..dice.whole(1, 24)).map(|_| {
                    at = (at + step).clamp(0, 100);
                    at as f64
                });
                let turns: Vec<f64> = turns.collect();
                let (from, before) = (running(&jam.open), number_of(&jam.song(), node));
                hand(jam, node, turns);
                turned = Some(Turned {
                    node,
                    during: from..running(&jam.open),
                    before,
                });
                "a hand"
            }
            4 | 5 => {
                let over = match dice.one_in(2) {
                    true => Long::Bars(dice.whole(1, 3) as u32),
                    false => Long::Ticks(Ticks(120 * dice.whole(0, 20))),
                };
                let to = (dice.whole(0, 100) as f64).into();
                let ramp = Act::Ramp {
                    node,
                    setting,
                    to,
                    over,
                };
                jam.cue(ramp, when);
                "a ramp"
            }
            6..=8 => {
                starts_or_stops(jam, dice, players);
                "a player"
            }
            9 => {
                jam.cue(Act::GiveBack { node, setting }, when);
                "one is given back"
            }
            _ => {
                jam.cue(Act::AutomationOn { track: None }, when);
                "all are given back"
            }
        };
        *tried.entry(what).or_default() += 1;
        turned
    }

    fn a_jam(
        seed: u64,
        (many, apart): Length,
        tried: &mut Tried,
    ) -> (Jam, [Id; 2], Vec<Turned>, Dice) {
        // The seed as it is: times what the dice step by, one seed would throw what the one before it throws, a throw later.
        let mut dice = Dice::new(seed);
        let (song, tracks, grid, players) = a_song(&mut dice);
        let says = tracks.map(|track| says_of(&song, track));
        let mut jam = Jam::new(song);
        let mut turned = vec![];
        jam.plays();
        for _ in 0..dice.whole(many[0], many[1]) {
            jam.goes(STEP * dice.whole(apart[0], apart[1]));
            turned.extend(moves(&mut jam, &mut dice, says, &players, tried));
            if dice.one_in(2) {
                jam.goes(STEP * dice.whole(0, 400));
                performs(&mut jam, &mut dice, tracks, &grid, false);
            }
        }
        jam.goes(STEP * dice.whole(960, 2_000));
        (jam, says, turned, dice)
    }

    /// The song now, with the numbers it had when the kept bars ended. A hand that turns a setting without automation edits its
    /// number, and one that's edited after those bars isn't written: it counts as it is now.
    fn as_it_was(jam: &Jam, turned: &[Turned], end: i64) -> Song {
        let mut song = jam.song();
        for node in turned.iter().map(|one| one.node).collect::<BTreeSet<_>>() {
            let mut its = turned.iter().filter(|one| one.node == node);
            // A hand that was still on it at the end had it in the bars, so that's written.
            let first = its.find(|one| one.during.end > end);
            let Some(first) = first.filter(|one| one.during.start >= end) else {
                continue;
            };
            if number_of(&song, node) != first.before {
                edit(
                    &mut song,
                    vec![Step::set(node, "set.more", first.before.clone())],
                );
            }
        }
        song
    }

    /// What the one note sounds like, with the setting anywhere from 0 to 100.
    const NOTE_SOUNDS: std::ops::Range<f32> = 3.034e-5..3.061e-5;

    /// As [`sounds_the_same`], but only while the note sounds: the jams above are about the notes. How many ticks were compared.
    fn settings_are_the_same(jam: &Jam, keep: &Keep, turned: &[Turned], what: &str) -> usize {
        let (from, to) = (keep.heard.0.0, keep.heard.1.0);
        let kept = plays_from(as_it_was(jam, turned, to), keep.at, to - from);
        let mut count = 0;
        for tick in from + 16..to - 16 {
            for side in 0..2 {
                let there = kept.range(tick - from - 14..=tick - from + 14);
                let there: Vec<f32> = there.map(|(_, one)| one[side]).collect();
                let here = jam.heard.range(tick - 14..=tick + 14);
                let mut here = here.map(|(_, one)| one[side]);
                let is_note = |x: f32| NOTE_SOUNDS.contains(&x);
                let Some(heard) = jam.heard.get(&tick).map(|one| one[side]) else {
                    continue;
                };
                if there.is_empty() || !here.all(is_note) || !there.iter().copied().all(is_note) {
                    continue;
                }
                let low = there.iter().copied().fold(f32::MAX, f32::min);
                let high = there.iter().copied().fold(f32::MIN, f32::max);
                // About a percent of the setting.
                assert!(
                    (low - 2e-9..=high + 2e-9).contains(&heard),
                    "side {side}, {} after the start: {heard} was heard, and {low} to {high} kept\n{what}",
                    tick - from
                );
                count += 1;
            }
        }
        count
    }

    /// How many were kept, how many settings those wrote, and how many ticks were compared.
    fn jams(seeds: impl Iterator<Item = u64>, length: Length) -> (usize, usize, usize, Tried) {
        let (mut kept, mut moved, mut left_out, mut tried) = (0, 0, 0, Tried::new());
        let mut compared = 0;
        for seed in seeds {
            let (mut jam, says, turned, mut dice) = a_jam(seed, length, &mut tried);
            let bars = dice.whole(1, 4) as usize;
            let place = dice.one_in(3).then_some(30 * BAR);
            let keep = match jam.would(bars, place) {
                Err(CantKeep::NeedsAPlace { .. }) => jam.would(bars, Some(0)),
                asked => asked,
            };
            let what = format!("KEEP_SEED={seed} KEEP_JAMS=1, {bars} bars, at {place:?}: {keep:?}");
            println!("{what}");
            let Ok(keep) = keep else { continue };
            let all_at = |jam: &Jam| says.map(|node| is_at(jam, node));
            let before = all_at(&jam);
            let taken = jam.open.stage().settings();
            let number = jam.keeps(&keep);
            // Where the song is inside the kept bars, what was kept is heard at once, as with notes there. That's also so for a
            // setting that nobody has and Keep wrote nothing for: a clip that was kept can move it itself, or what's stored is right
            // already. One that somebody has stays, and so does one of which something couldn't be kept.
            let here = jam.open.stage().now().song;
            let is_here = (keep.at..keep.until).contains(&here);
            let is_heard = |node| {
                is_here
                    && !taken.iter().any(|one| one.node == node)
                    && keep.moved.get(&(node, "more".into())) != Some(&true)
                    && !keep.left_out.iter().any(|(_, on, _)| *on == node)
            };
            for ((node, now), before) in says.into_iter().zip(all_at(&jam)).zip(before) {
                // A line that's cut at the end of the bars gets a point there, and the song keeps six digits of it.
                assert!(
                    (now - before).abs() < 0.001 || is_heard(node),
                    "the press moves {node} from {before} to {now}\n{what}"
                );
            }
            if keep.left_out.is_empty() {
                compared += settings_are_the_same(&jam, &keep, &turned, &what);
            }
            jam.open.undo(number, person()).unwrap();
            assert_eq!(all_at(&jam), before, "undoing it moves something");
            kept += 1;
            moved += keep.moved.len();
            left_out += keep.left_out.len();
        }
        println!(
            "{kept} kept, {moved} settings written, {left_out} left out, {compared} ticks compared, and {tried:?}"
        );
        (kept, moved, compared, tried)
    }

    #[test]
    fn where_settings_were_is_what_is_kept() {
        let (kept, moved, compared, _) = jams(1..=1, ([2, 3], [20, 300]));
        assert!(kept == 1 && moved > 0 && compared > 0);
    }

    #[test]
    #[ignore = "./check full runs it"]
    fn where_settings_were_is_what_is_kept_in_full() {
        let (kept, moved, compared, tried) = jams(1..=3, LONG);
        assert!(
            kept == 3 && moved > 3 && compared > 0 && tried.len() == 5,
            "{tried:?}"
        );
    }

    #[test]
    #[ignore = "checks/deep runs it"]
    fn where_settings_were_is_what_is_kept_in_many_jams() {
        let first = from_outside("KEEP_SEED", 1);
        jams(first..first + from_outside("KEEP_JAMS", 300), LONG);
    }
}

/// "Keep as notes": a clip's player gives another note in every loop, and one that it holds past the loop's end. Its last full loop
/// is what the clip plays from then on.
#[test]
fn what_a_clips_player_gave_is_kept_as_notes_and_sounds_the_same() {
    let (mut song, tracks) = two_tracks();
    let to = ClipAt::Song {
        track: tracks[0],
        at: Ticks(0),
        long: Some(Ticks(16 * BAR)),
    };
    let clip = put(&mut song, to, (BAR, 0), notes(&[(0, 500, 50)]));
    let code = "function loop({n}) { return [note(n / 8, 50 + n, 1), note(3, 70 + n, 9)] }";
    let player = a_player(&mut song, clip, code);
    let written = |jam: &Jam| translator::notes(jam.song().records(), clip).unwrap();
    let mut jam = Jam::new(song);
    let before = written(&jam);
    jam.plays();
    jam.cue(Act::StartPlayer { player }, When::Bar);
    jam.goes(BAR / 2);
    assert_eq!(
        jam.open.stage().notes_to_keep(player).err(),
        Some(NoNotes::NotYet)
    );
    // The fourth bar is over, and the fifth has begun.
    jam.goes(3 * BAR + BAR / 2 + 200);
    let kept = jam.open.stage().notes_to_keep(player).unwrap();
    assert_eq!(kept.clip, clip);
    let steps = jam.open.make_steps(|song| {
        let mut draft = song.draft();
        draft.replace_notes(kept.clone()).unwrap();
        draft.done().0
    });
    let made = jam
        .open
        .edit(steps, person().ending(player))
        .unwrap()
        .unwrap();
    // Both at once, so nothing else is ever heard.
    let landed = made.landed.unwrap();
    assert_eq!(
        (landed.edits, landed.loops),
        (vec![made.number], vec![tracks[0]])
    );
    assert!(matches!(
        jam.open.stage().player(player),
        PlayerIs::Ended { .. }
    ));
    jam.goes(2 * BAR);
    let mut count = 0;
    // The first ticks are how the bar before lets go.
    for at in 12..BAR {
        let (gave, kept) = (
            jam.heard.get(&(3 * BAR + at)),
            jam.heard.get(&(5 * BAR + at)),
        );
        if let (Some(gave), Some(kept)) = (gave, kept) {
            assert!(
                (gave[0] - kept[0]).abs() < 3e-8,
                "{at}: {gave:?} and {kept:?}"
            );
            count += usize::from(gave[0] != 0.0);
        }
    }
    assert!(count > 300, "{count}");
    // Undo takes back only the notes.
    jam.open.undo(made.number, person()).unwrap();
    assert_eq!(written(&jam), before);
    assert!(matches!(
        jam.open.stage().player(player),
        PlayerIs::Ended { .. }
    ));
}
