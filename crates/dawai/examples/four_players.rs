//! Throwaway: the trial of #21. Does one kind of player fit all four of its jobs? It never goes into main.
//!
//! - `cargo run --release -p dawai --example four_players` plays the four jobs through the real runner and the real song.
//! - `... -- try <wish> <file>` tries a player's code as `edit` will, and prints what an agent would be told. Whether it
//!   does what was wished goes into `<file>.judged`, which the agent isn't told about.
//! - `... -- late <minutes> <busy threads> [stuck]` runs ten players against the clock, each asked half a second ahead.
//!
//! - `... -- jump` is something else, for the chief architect: a launched clip has to sound the same whether the song jumps
//!   under it or not.
//!
//! dawai can't play players yet (#140). Here a loop's notes come in as an edit that lands where the loop begins, asked for
//! half a second before. So the runner, the landing, the plans and the engine are the real ones, and what starts and stops
//! players isn't there.
use dawai::{Moves, OpenSong, RATE, first_song};
use players::{Answer, Ask, Gave, Helper, Note, Runner, Stopped, To, help, in_words};
use song::{By, ClipAt, Id, Kind, NewClip, NewNote, Records, Song, Step, Value, Who};
use stage::{Act, When};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use time::Ticks;

const LONG: Duration = Duration::from_secs(20);
const AHEAD: f64 = 0.5; // seconds
const BARS: usize = 32;
const KEY: &str = "A minor";
type No = Box<dyn std::error::Error>;
type Sound = Vec<[f32; 2]>;

// The players I wrote. An agent's own is the fourth.

/// One bar long, so a new variation has to stay for four loops. `random()` is new in each, so this makes its own luck.
const HATS: &str = "function loop({n, notes}) {
  const part = Math.floor((n - 1) / 4);
  const luck = i => { const x = Math.sin((part * 31 + i + 1) * 12.9898) * 43758.5453; return x - Math.floor(x); };
  return notes.filter((x, i) => x.pitch == 39 || luck(i) > 0.35);
}";
/// The same wish on the whole song, where a loop is four bars and `random()` is enough.
const HATS_ON_SONG: &str = "function loop({random, tracks}) {
  const out = Array.from({length: 16}, () => random() < 0.35);
  return {Drums: tracks.Drums.filter(x => x.pitch == 39 || !out[Math.floor((x.at % 4) * 4)])};
}";
const REPEATS: &str = "function loop({n, notes}) {
  return n % 4 == 0 ? notes.map(x => ({...x, pitch: x.pitch + 12})) : notes;
}";
const PLAN: &str = "function loop({n}) {
  const part = Math.floor((n - 1) / 2) % 4;
  return [{Bass: [], Chord: [], Echo: []}, {Chord: [], Echo: []}, {}, {Drums: [], Bass: []}][part];
}";
/// Stands in for an agent's own until there is one.
const MELODY: &str = "function loop({random, beats, pitch}) {
  const scale = [0, 3, 5, 7, 10], notes = [];
  let step = 2;
  for (let at = 0; at < beats; at += 0.5) {
    if (random() < 0.4) continue;
    step = Math.max(0, Math.min(9, step + Math.floor(random() * 3) - 1));
    notes.push({at, pitch: pitch('A3') + 12 * Math.floor(step / 5) + scale[step % 5], length: 0.45, velocity: 70 + random() * 30});
  }
  return {Pad: notes};
}";

fn main() -> Result<(), No> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        [] => jobs(None),
        ["job", number] => jobs(Some(number.parse()?)),
        ["helper"] => help(),
        ["jump"] => jump(),
        ["try", wish, file] => try_it(wish, file),
        ["late", minutes, busy] => late(minutes.parse()?, busy.parse()?, false),
        ["late", minutes, busy, "stuck"] => late(minutes.parse()?, busy.parse()?, true),
        _ => Err("see the top of this file".into()),
    }
}

fn runner(patience: Duration) -> Result<Runner, No> {
    let words = vec!["helper".into()];
    let program = std::env::current_exe()?;
    Ok(Runner::new(Helper { program, words }, patience))
}

// The song: the first song's sounds, with one clip on each track that goes round through all 32 bars.

struct Trial {
    song: Song,
    /// Each track's name and its clip on the timeline.
    clips: Vec<(String, Id)>,
}

fn by() -> By {
    By::new(&Who::new("a1"), 0, 1)
}

fn beats(x: f64) -> Ticks {
    Ticks::from_quarters(x)
}

/// With short clips each is as long as it was written. Otherwise all are four bars.
fn trial(short: bool) -> Result<Trial, No> {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, "Four players")?;
    let there: Vec<(Id, bool)> = (song.records().of(Kind::Clip))
        .map(|(id, clip)| (id, clip.get("at").is_some()))
        .collect();
    let mut steps: Vec<Step> = (there.iter().filter(|x| x.1))
        .map(|x| Step::Remove(x.0))
        .collect();
    steps.push(Step::set(Id::SONG, "key", KEY));
    let grid: Vec<Id> = there.iter().filter(|x| !x.1).map(|x| x.0).collect();
    song.edit(steps, by()).map_err(|no| no.to_string())?;
    let mut clips = vec![];
    for name in ["Kick", "Drums", "Bass", "Chord", "Echo", "Pad"] {
        let track = named(song.records(), Kind::Track, name).ok_or("no such track")?;
        let from = grid
            .iter()
            .find(|clip| owner(song.records(), **clip) == Some(track));
        let from = *from.ok_or("nothing to launch on it")?;
        let round = round_of(song.records(), from);
        // The pad has nothing written, as a track for a melody of one's own.
        let own = match name {
            "Pad" => vec![],
            _ => written(song.records(), from),
        };
        let long = if short { round } else { 16.0 };
        let notes = (0..(long / round) as i32).flat_map(|i| {
            let later = f64::from(i) * round;
            own.iter().map(move |x| Note {
                at: x.at + later,
                ..*x
            })
        });
        let clip = NewClip {
            name: name.into(),
            repeats: beats(long),
            from: Ticks(0),
            notes: notes.map(new_note).collect(),
            curves: vec![],
            signature: None,
            to: ClipAt::Song {
                track,
                at: Ticks(0),
                long: Some(beats(BARS as f64 * 4.0)),
            },
        };
        clips.push((name.to_string(), put(&mut song, clip)?));
    }
    Ok(Trial { song, clips })
}

fn put(song: &mut Song, clip: NewClip) -> Result<Id, No> {
    let mut draft = song.draft();
    let put = draft.put_clip(clip).map_err(|no| no.to_string())?;
    let steps = draft.steps().to_vec();
    drop(draft);
    song.edit(steps, by()).map_err(|no| no.to_string())?;
    Ok(put.clip)
}

fn named(records: &Records, kind: Kind, name: &str) -> Option<Id> {
    let mut all = records.of(kind).map(|(id, _)| id);
    all.find(|id| records.name(*id) == Some(name))
}

fn owner(records: &Records, id: Id) -> Option<Id> {
    records.get(id)?.owner()
}

/// After how many beats a clip comes round.
fn round_of(records: &Records, clip: Id) -> f64 {
    let round = records.value(clip, "loop").and_then(|x| x.time());
    round.expect("a clip has a loop").quarters()
}

fn new_note(x: Note) -> NewNote {
    NewNote {
        at: beats(x.at),
        len: beats(x.length).max(Ticks(1)),
        pitch: x.pitch as i64,
        vel: x.velocity as i64,
    }
}

/// A clip's notes as a player gets them.
fn written(records: &Records, clip: Id) -> Vec<Note> {
    let read = |id: Id| {
        let time = |field| Some(records.value(id, field)?.time()?.quarters());
        let whole = |field| Some(records.value(id, field)?.whole()? as f64);
        Some(Note {
            at: time("at")?,
            length: time("len")?,
            pitch: whole("pitch")?,
            velocity: whole("vel")?,
        })
    };
    let all = records.naming_of(clip, Kind::Note);
    let mut notes: Vec<Note> = all.filter_map(read).collect();
    let place = |x: &Note| (x.at, x.pitch);
    notes.sort_by(|a, b| place(a).partial_cmp(&place(b)).expect("numbers"));
    notes
}

// A player, and what it plays in each loop.

struct Player<'a> {
    /// The track whose clip it's on. None is the whole song.
    on: Option<&'a str>,
    code: &'a str,
}

impl Trial {
    fn clip(&self, track: &str) -> Id {
        let found = self.clips.iter().find(|(name, _)| name == track);
        found.expect("one of the trial's tracks").1
    }

    /// How many beats a player's loop is.
    fn round(&self, player: &Player) -> f64 {
        player.on.map_or(16.0, |track| {
            round_of(self.song.records(), self.clip(track))
        })
    }

    fn how_many(&self, player: &Player) -> u64 {
        (BARS as f64 * 4.0 / self.round(player)) as u64
    }

    fn ask(&self, player: &Player, n: u64) -> Ask {
        let long = self.round(player);
        let records = self.song.records();
        let start = (n - 1) as f64 * long;
        let mut tracks = vec![];
        for (name, clip) in &self.clips {
            let (round, notes) = (round_of(records, *clip), written(records, *clip));
            let mut here = vec![];
            for i in 0..(BARS as f64 * 4.0 / round) as i32 {
                let later = f64::from(i) * round - start;
                here.extend(notes.iter().map(|x| Note {
                    at: x.at + later,
                    ..*x
                }));
            }
            here.retain(|x| (0.0..long).contains(&x.at));
            tracks.push((name.clone(), here));
        }
        let to = match player.on {
            Some(track) => To::Clip(written(records, self.clip(track))),
            None => To::Song,
        };
        Ask {
            to,
            code: player.code.into(),
            seed: 21,
            n,
            beats: long,
            key: KEY.into(),
            tracks,
        }
    }

    /// Runs all the loops of 32 bars.
    fn loops(&self, runner: &Runner, player: &Player) -> Result<Vec<Gave>, Stopped> {
        let mut all = vec![];
        for n in 1..=self.how_many(player) {
            all.push(ran(runner, self.ask(player, n))?);
        }
        Ok(all)
    }
}

fn ran(runner: &Runner, ask: Ask) -> Result<Gave, Stopped> {
    runner.play(ask.n, ask);
    runner.wait(LONG).expect("an answer").went
}

/// The notes for each track that it doesn't leave as written.
fn by_track(player: &Player, gave: &Gave) -> Vec<(String, Vec<Note>)> {
    let own = |track: &str| {
        gave.notes
            .iter()
            .map(|x| (track.into(), x.clone()))
            .collect()
    };
    player.on.map_or_else(|| gave.tracks.clone(), own)
}

// Playing it.

struct Desk {
    open: OpenSong,
    sound: Sound,
}

impl Desk {
    fn new(song: Song) -> Desk {
        Desk {
            open: OpenSong::new(song, Moves::Steps),
            sound: vec![],
        }
    }

    fn play_to(&mut self, at: Ticks, early: f64) -> Result<(), No> {
        let map = stage::time_map(self.open.stage().sound());
        let at = map.seconds(at).nearest_sample(RATE.into()) as i64;
        let left = at - (early * f64::from(RATE)) as i64 - self.sound.len() as i64;
        let sound = &mut self.sound;
        let take = |piece: &[[f32; 2]]| sound.extend_from_slice(piece);
        self.open.go_on(left.max(0) as usize, take)?;
        Ok(())
    }

    fn cue(&mut self, acts: Vec<Act>, when: When) -> Result<(), No> {
        let ask = stage::Ask::agent(by()).at(when);
        let asked = self.open.cue("the plan", acts, ask);
        asked.map(drop).map_err(|no| no.to_string().into())
    }

    fn end(mut self) -> Result<Sound, No> {
        self.play_to(beats(BARS as f64 * 4.0), 0.0)?;
        Ok(self.sound)
    }
}

/// Live: each loop is asked for half a second ahead, and lands where it begins.
fn live(trial: &Trial, runner: &Runner, player: &Player) -> Result<Sound, No> {
    let mut desk = Desk::new(trial.song.clone());
    let long = trial.round(player);
    let own = |x: &(String, Id)| (x.0.clone(), written(trial.song.records(), x.1));
    let first: BTreeMap<String, Vec<Note>> = trial.clips.iter().map(own).collect();
    // What each track has now, so that only what changes is changed.
    let mut now = first.clone();
    for n in 1..=trial.how_many(player) {
        let start = (n - 1) as f64 * long;
        if n > 1 {
            desk.play_to(beats(start), AHEAD)?;
        }
        let went = ran(runner, trial.ask(player, n));
        let given = by_track(player, &went.map_err(|no| format!("loop {n}: {no:?}"))?);
        let mut steps = vec![];
        for (name, clip) in &trial.clips {
            let next = given.iter().find(|(track, _)| track == name);
            let next = next.map_or(&first[name], |x| &x.1);
            if now[name] == *next {
                continue;
            }
            let records = desk.open.stage().song().records();
            steps.extend(records.naming_of(*clip, Kind::Note).map(Step::Remove));
            desk.open.make_steps(|song| {
                for x in next.iter().map(|x| new_note(*x)) {
                    let fields: [(&'static str, Value); 5] = [
                        ("in", (*clip).into()),
                        ("at", x.at.into()),
                        ("len", x.len.into()),
                        ("pitch", x.pitch.into()),
                        ("vel", x.vel.into()),
                    ];
                    steps.push(Step::make(song.new_id(Kind::Note), fields));
                }
            });
            now.insert(name.clone(), next.clone());
        }
        if !steps.is_empty() {
            let when = match n {
                1 => When::Now,
                _ => When::AtBar((start / 4.0) as i64 + 1),
            };
            let asked = desk.open.edit(steps, stage::Ask::agent(by()).at(when));
            asked.map_err(|no| no.to_string())?;
        }
        if n == 1 {
            desk.open.play()?;
        }
    }
    desk.end()
}

/// Live again, and no note is ever deleted: each loop comes as a clip of its own, half a second before its place. In `live` the
/// notes of the loop before are taken out, and the engine fades the tail of a note that's deleted.
fn live_added(trial: &Trial, runner: &Runner, player: &Player) -> Result<Sound, No> {
    let mut song = trial.song.clone();
    let long = trial.round(player);
    let own = |x: &(String, Id)| {
        let records = trial.song.records();
        let track = owner(records, x.1).expect("a clip is on a track");
        (
            x.0.clone(),
            track,
            written(records, x.1),
            round_of(records, x.1),
        )
    };
    let own: Vec<_> = trial.clips.iter().map(own).collect();
    let gone = trial.clips.iter().map(|x| Step::Remove(x.1)).collect();
    song.edit(gone, by()).map_err(|no| no.to_string())?;
    let mut desk = Desk::new(song);
    for n in 1..=trial.how_many(player) {
        let at = beats((n - 1) as f64 * long);
        if n > 1 {
            desk.play_to(at, AHEAD)?;
        }
        let went = ran(runner, trial.ask(player, n));
        let given = by_track(player, &went.map_err(|no| format!("loop {n}: {no:?}"))?);
        let mut steps = vec![];
        for (name, track, notes, round) in &own {
            let given = given.iter().find(|(track, _)| track == name);
            let (notes, round) = given.map_or((notes, *round), |x| (&x.1, long));
            let clip = NewClip {
                name: name.clone(),
                repeats: beats(round),
                from: Ticks(at.0.rem_euclid(beats(round).0)),
                notes: notes.iter().map(|x| new_note(*x)).collect(),
                curves: vec![],
                signature: None,
                to: ClipAt::Song {
                    track: *track,
                    at,
                    long: Some(beats(long)),
                },
            };
            steps.extend(desk.open.make_steps(|song| {
                let mut draft = song.draft();
                draft.put_clip(clip).map_err(|no| no.to_string())?;
                Ok::<_, String>(draft.steps().to_vec())
            })?);
        }
        let ask = stage::Ask::agent(by()).at(When::Now);
        let asked = desk.open.edit(steps, ask);
        asked.map_err(|no| no.to_string())?;
        if n == 1 {
            desk.open.play()?;
        }
    }
    desk.end()
}

/// The same loops written down beforehand: a clip for each loop, and nothing lands while it plays.
fn as_written(trial: &Trial, player: &Player, loops: &[Gave]) -> Result<Sound, No> {
    let mut song = trial.song.clone();
    let long = trial.round(player);
    for (name, clip) in &trial.clips {
        let track = owner(song.records(), *clip).ok_or("a clip is on a track")?;
        let own = written(song.records(), *clip);
        let round = beats(round_of(song.records(), *clip));
        let gone = song.edit(vec![Step::Remove(*clip)], by());
        gone.map_err(|no| no.to_string())?;
        for (i, gave) in loops.iter().enumerate() {
            let at = beats(i as f64 * long);
            let given = by_track(player, gave);
            let given = given.into_iter().find(|(track, _)| track == name);
            let (notes, repeats) = given.map_or((own.clone(), round), |x| (x.1, beats(long)));
            let clip = NewClip {
                name: name.clone(),
                repeats,
                from: Ticks(at.0.rem_euclid(repeats.0)),
                notes: notes.into_iter().map(new_note).collect(),
                curves: vec![],
                signature: None,
                to: ClipAt::Song {
                    track,
                    at,
                    long: Some(beats(long)),
                },
            };
            put(&mut song, clip)?;
        }
    }
    let mut desk = Desk::new(song);
    desk.open.play()?;
    desk.end()
}

/// The 32-bar plan as cues, all made before bar 2. They launch clips and stop tracks.
fn as_cues(trial: &Trial) -> Result<Sound, No> {
    let mut desk = Desk::new(trial.song.clone());
    let records = trial.song.records();
    let launch = |name| launches(records, name);
    let silence = |name| silences(records, name);
    let starts = vec![silence("Bass"), silence("Chord"), silence("Echo")];
    desk.cue(starts, When::Now)?;
    desk.open.play()?;
    desk.cue(vec![launch("Bass")], When::AtBar(9))?;
    desk.cue(vec![launch("Chord"), launch("Echo")], When::AtBar(17))?;
    desk.cue(vec![silence("Drums"), silence("Bass")], When::AtBar(25))?;
    let waiting = desk.open.stage().waiting().len();
    println!("  {waiting} cues wait in the list, and each can be cancelled by itself");
    desk.end()
}

fn silences(records: &Records, name: &str) -> Act {
    let track = named(records, Kind::Track, name);
    Act::Silence {
        track: track.expect("a track"),
    }
}

/// The track's clip in the grid.
fn launches(records: &Records, name: &str) -> Act {
    let track = named(records, Kind::Track, name);
    let fits = |id: &Id| {
        let clip = records.get(*id).expect("it's there");
        clip.owner() == track && clip.get("at").is_none()
    };
    let clip = records.of(Kind::Clip).map(|(id, _)| id).find(fits);
    Act::Launch {
        clip: clip.expect("a clip in the grid"),
    }
}

/// Some tracks are launched, and nothing else plays: straight on, and with a jump on the way to a place that's another distance
/// into every loop.
///
/// A note's luck goes by where in the song it begins, so notes with saws or noise in them that begin after a jump aren't the same
/// samples. The kick has no luck, so it is. For the others it says when the first difference is, which may only be where a new
/// note begins, and how much louder or quieter each fiftieth of a second is at most.
fn jump() -> Result<(), No> {
    let trial = trial(false)?;
    let records = trial.song.records();
    for plays in [&["Kick"][..], &["Pad"], &["Bass", "Chord", "Pad"]] {
        println!("\n{} launched, and nothing else", plays.join(", "));
        let mut all = vec![];
        for how in ["no jump", "a cue's jump", "a jump by hand"] {
            let mut desk = Desk::new(trial.song.clone());
            let others = ["Kick", "Drums", "Bass", "Chord", "Echo", "Pad"].into_iter();
            let others = others.map(|name| match plays.contains(&name) {
                true => launches(records, name),
                false => silences(records, name),
            });
            desk.cue(others.collect(), When::Now)?;
            desk.open.play()?;
            desk.play_to(beats(18.3), 0.0)?;
            let from = beats(20.0 * 4.0 + 1.5);
            match how {
                "a cue's jump" => desk.cue(vec![Act::Play { from: Some(from) }], When::Beat)?,
                "a jump by hand" => desk.open.jump(from)?,
                _ => {}
            }
            let left = 14 * RATE as usize - desk.sound.len();
            let sound = &mut desk.sound;
            (desk.open).go_on(left, |piece| sound.extend_from_slice(piece))?;
            println!(
                "  With {how} the song ends up at beat {:.1}",
                desk.open.stage().now().song.quarters()
            );
            all.push((how, desk.sound));
        }
        for (how, sound) in &all[1..] {
            compare(&format!("With {how}, against none"), sound, &all[0].1);
            let loud = |x: &[[f32; 2]]| {
                let sum: f32 = x.as_flattened().iter().map(|x| x * x).sum();
                10.0 * (sum / x.len() as f32 + 1e-6).log10()
            };
            let pieces = |x: &Sound| x.chunks(RATE as usize / 50).map(loud).collect::<Vec<_>>();
            let each = pieces(sound).into_iter().zip(pieces(&all[0].1));
            let apart = each.map(|(a, b)| a - b);
            let (least, most) = apart.fold((0f32, 0f32), |(l, m), x| (l.min(x), m.max(x)));
            if plays == ["Kick"] {
                shifts(sound, &all[0].1);
            }
            println!(
                "    A fiftieth of a second is at most {most:.1} dB louder and {:.1} dB quieter",
                -least
            );
        }
    }
    Ok(())
}

/// How many samples later or earlier each kick is, found by where the two fit best, and how well they fit then.
fn shifts(a: &Sound, b: &Sound) {
    let beat = f64::from(RATE) * 60.0 / 126.0;
    let mut all = vec![];
    for hit in 16..28 {
        let from = (f64::from(hit) * beat) as usize - 2_000;
        let off = |by: i64| {
            let there = (from as i64 + by) as usize;
            let pair = a[there..there + 12_000].iter().zip(&b[from..from + 12_000]);
            pair.fold(0f32, |most, (a, b)| most.max((a[0] - b[0]).abs()))
        };
        let best = (-400..400).min_by(|x, y| off(*x).total_cmp(&off(*y)));
        let by = best.expect("some fit best");
        all.push(format!(
            "{hit}: {by} ({:.0} dB)",
            20.0 * (off(by) + 1e-9).log10()
        ));
    }
    println!(
        "    Samples later, for the kick on each beat: {}",
        all.join(", ")
    );
}

fn compare(what: &str, a: &Sound, b: &Sound) {
    let loudest = b
        .as_flattened()
        .iter()
        .fold(0.0f32, |most, x| most.max(x.abs()));
    if a.len() != b.len() || loudest == 0.0 {
        println!(
            "  {what}: NOTHING TO COMPARE, {} and {} samples, loudest {loudest}",
            a.len(),
            b.len()
        );
        return;
    }
    let Some(at) = a.iter().zip(b).position(|(a, b)| a != b) else {
        println!(
            "  {what}: the same, sample for sample ({} samples)",
            a.len()
        );
        return;
    };
    let both = a.as_flattened().iter().zip(b.as_flattened());
    let most = both.fold(0.0f32, |most, (a, b)| most.max((a - b).abs()));
    let bar = 1.0 + at as f64 / f64::from(RATE) * 126.0 / 240.0;
    let beat = (bar - 1.0) * 4.0;
    let db = |x: f32| 20.0 * x.log10();
    println!(
        "  {what}: DIFFERENT from bar {bar:.3} (beat {beat:.2} from the start), at most {:.1} dB (the loudest is {:.1} dB)",
        db(most),
        db(loudest)
    );
}

fn jobs(only: Option<usize>) -> Result<(), No> {
    let runner = runner(LONG)?;
    let (short, long) = (trial(true)?, trial(false)?);
    let all = [
        (
            "1a. Hats that vary every four bars, on the one-bar clip",
            &short,
            Some("Drums"),
            HATS,
            "hats",
        ),
        (
            "1b. The same wish, on the whole song",
            &long,
            None,
            HATS_ON_SONG,
            "hats",
        ),
        (
            "2. A clip that repeats, every fourth time an octave up",
            &short,
            Some("Bass"),
            REPEATS,
            "repeats",
        ),
        (
            "3. A 32-bar plan, on the whole song",
            &long,
            None,
            PLAN,
            "plan",
        ),
        ("4. A melody of its own", &long, None, MELODY, "melody"),
    ];
    for (number, (title, trial, on, code, wish)) in (1..).zip(all) {
        if only.is_some_and(|only| only != number) {
            continue;
        }
        println!("\n{title}");
        let player = Player { on, code };
        let loops = trial.loops(&runner, &player);
        let loops = loops.map_err(|no| format!("{no:?}"))?;
        println!("  As wished: {}", judge(wish, trial, &player, &loops));
        let count = |gave| by_track(&player, gave).iter().map(|x| x.1.len()).sum();
        let notes: Vec<usize> = loops.iter().map(count).collect();
        println!("  Notes it gave in each loop: {notes:?}");
        let played = live(trial, &runner, &player)?;
        let same = as_written(trial, &player, &loops)?;
        compare("Live, against the same written down", &played, &same);
        let added = live_added(trial, &runner, &player)?;
        compare(
            "Live, with nothing deleted, against the same written down",
            &added,
            &same,
        );
        if wish == "plan" {
            let cues = as_cues(trial)?;
            compare(
                "Live, with nothing deleted, against the same plan as cues",
                &added,
                &cues,
            );
        }
    }
    if only.is_some_and(|only| only != 6) {
        return Ok(());
    }
    println!("\nA player that gives back what it's given");
    let player = Player {
        on: Some("Drums"),
        code: "function loop({notes}) { return notes }",
    };
    let mut desk = Desk::new(short.song.clone());
    desk.open.play()?;
    compare(
        "Live, against no player",
        &live(&short, &runner, &player)?,
        &desk.end()?,
    );
    Ok(())
}

// Whether a player does what was wished. It looks at what each track plays in each bar.

/// Each note's place, pitch, length and velocity.
type Bar = Vec<(i64, i64, i64, i64)>;

fn bars(trial: &Trial, player: &Player, loops: &[Gave], track: &str) -> Vec<Bar> {
    let (long, bar) = (trial.round(player), beats(4.0).0);
    let mut bars = vec![vec![]; BARS];
    for (i, gave) in loops.iter().enumerate() {
        let is_it = |x: &(String, Vec<Note>)| x.0 == track;
        let given = by_track(player, gave).into_iter().find(is_it);
        let as_written = || {
            trial
                .ask(player, i as u64 + 1)
                .tracks
                .into_iter()
                .find(is_it)
        };
        let notes = given.or_else(as_written).map_or(vec![], |x| x.1);
        for x in notes {
            let at = beats(x.at + i as f64 * long).0;
            if let Some(there) = bars.get_mut((at / bar) as usize) {
                let length = beats(x.length).0;
                there.push((at % bar, x.pitch as i64, length, x.velocity as i64));
            }
        }
    }
    bars.iter_mut().for_each(|bar| bar.sort());
    bars
}

fn judge(wish: &str, trial: &Trial, player: &Player, loops: &[Gave]) -> String {
    let nobody = Player { on: None, code: "" };
    let nothing = vec![Gave::default(); BARS / 4];
    let of = |track: &str| bars(trial, player, loops, track);
    let before = |track: &str| bars(trial, &nobody, &nothing, track);
    let others_stay = |but: &[&str]| {
        let mut others = trial.clips.iter().map(|x| x.0.as_str());
        others.all(|name| but.contains(&name) || of(name) == before(name))
    };
    let mut wrong = vec![];
    let mut must = |is: bool, what: &str| {
        if !is {
            wrong.push(what.to_string());
        }
    };
    match wish {
        "hats" => {
            let split = |bars: Vec<Bar>, clap: bool| -> Vec<Bar> {
                let some = |bar: Bar| bar.into_iter().filter(|x| (x.1 == 39) == clap).collect();
                bars.into_iter().map(some).collect()
            };
            let hats = split(of("Drums"), false);
            let mut fours = hats.chunks(4);
            let same = fours.all(|four| four.iter().all(|bar| *bar == four[0]));
            must(same, "a variation doesn't stay the same for its four bars");
            let starts = (4..BARS).step_by(4);
            let new = starts.filter(|i| hats[*i] != hats[i - 4]).count();
            must(
                new >= 6,
                &format!("only {new} of 7 times there's a new one"),
            );
            let all = hats.iter().all(|bar| !bar.is_empty());
            must(all, "there are bars with no hats");
            let claps = split(of("Drums"), true) == split(before("Drums"), true);
            must(claps, "the claps changed");
            must(others_stay(&["Drums"]), "another track changed");
        }
        "repeats" => {
            let mut want = before("Bass");
            for (i, bar) in want.iter_mut().enumerate() {
                let up = if (i / 2) % 4 == 3 { 12 } else { 0 };
                bar.iter_mut().for_each(|x| x.1 += up);
            }
            let is = of("Bass") == want;
            must(is, "it isn't three times as written and then an octave up");
            must(others_stay(&["Bass"]), "another track changed");
        }
        "plan" => {
            for (track, plays) in [
                ("Drums", [true, true, true, false]),
                ("Bass", [false, true, true, false]),
                ("Chord", [false, false, true, true]),
                ("Echo", [false, false, true, true]),
            ] {
                let mut want = before(track);
                for (i, bar) in want.iter_mut().enumerate() {
                    if !plays[i / 8] {
                        bar.clear();
                    }
                }
                let what = format!("{track} isn't there just when it should be");
                must(of(track) == want, &what);
            }
            let stay = others_stay(&["Drums", "Bass", "Chord", "Echo"]);
            must(stay, "another track changed");
        }
        "melody" => {
            let pad = of("Pad");
            let count: usize = pad.iter().map(Vec::len).sum();
            must(count >= BARS, &format!("only {count} notes in {BARS} bars"));
            let in_key = |x: &&(i64, i64, i64, i64)| [9, 11, 0, 2, 4, 5, 7].contains(&(x.1 % 12));
            let outside = count - pad.iter().flatten().filter(in_key).count();
            let what = format!("{outside} of {count} notes aren't in {KEY}");
            must(outside == 0, &what);
            let fours: Vec<&[Bar]> = pad.chunks(4).collect();
            let again = (1..fours.len()).filter(|i| fours[..*i].contains(&fours[*i]));
            must(again.count() == 0, "the same four bars come again");
            must(others_stay(&["Pad"]), "another track changed");
        }
        _ => must(false, "there's no such wish"),
    }
    let mut set: Vec<&str> = (loops.iter().flat_map(|x| &x.set))
        .map(|x| x.0.as_str())
        .collect();
    set.sort();
    set.dedup();
    let moves = match set[..] {
        [] => String::new(),
        _ => format!(". It also moves {}", set.join(", ")),
    };
    match wrong[..] {
        [] => format!("yes{moves}"),
        _ => format!("NO: {}{moves}", wrong.join("; ")),
    }
}

// What an agent is told when it adds a player.

/// The file's first line is `song` or a track, whose clip it's on then. The rest is the code.
fn try_it(wish: &str, file: &str) -> Result<(), No> {
    let text = std::fs::read_to_string(file)?;
    let (to, code) = text
        .split_once('\n')
        .ok_or("the first line says what it's on, and the code comes after it")?;
    let to = to.trim();
    let on_song = to.eq_ignore_ascii_case("song");
    let trial = trial(!on_song)?;
    let mut names = trial.clips.iter().map(|x| x.0.as_str());
    let on = names.find(|name| name.eq_ignore_ascii_case(to));
    let (player, runner) = (Player { on, code }, runner(LONG)?);
    let (told, judged) = if on.is_none() && !on_song {
        let why = format!(
            "there's no track called {to}. There are: Kick, Drums, Bass, Chord, Echo, Pad."
        );
        (format!("Refused: {why}"), format!("NO: {why}"))
    } else {
        let two = ran(&runner, trial.ask(&player, 1)).map_err(|no| (1, no));
        let two = two.and_then(|one| {
            let two = ran(&runner, trial.ask(&player, 2));
            two.map(|two| (one, two)).map_err(|no| (2, no))
        });
        match two {
            Ok((one, two)) => {
                let judged = match trial.loops(&runner, &player) {
                    Ok(loops) => judge(wish, &trial, &player, &loops),
                    Err(no) => format!("NO: it stops later: {no:?}"),
                };
                (told(&trial, &player, &one, &two), judged)
            }
            Err((n, no)) => {
                let why = match no {
                    Stopped::Failed {
                        message,
                        line: Some(line),
                    } => format!("{message} (line {line})"),
                    Stopped::Failed { message, .. } | Stopped::Late(message) => message,
                };
                let told = format!("Refused, so nothing was added. Loop {n}: {why}");
                (told, format!("NO: refused in loop {n}: {why}"))
            }
        }
    };
    println!("{told}");
    // One heading for each go, with its code after it, so the number of goes can be counted.
    let judged_in = format!("{file}.judged");
    let mut all = std::fs::read_to_string(&judged_in).unwrap_or_default();
    let go = all.matches("== Go ").count() + 1;
    write!(all, "== Go {go}: {judged}\n{text}\n")?;
    std::fs::write(judged_in, all)?;
    Ok(())
}

fn told(trial: &Trial, player: &Player, one: &Gave, two: &Gave) -> String {
    let count = |gave: &Gave| {
        let notes = by_track(player, gave).into_iter();
        let notes = notes.map(|(name, x)| format!("{name} {} notes", x.len()));
        let set = gave.set.iter().map(|(name, _)| format!("moves {name}"));
        let all: Vec<String> = notes.chain(set).collect();
        match all[..] {
            [] => "nothing, so all plays as written".into(),
            _ => all.join(", "),
        }
    };
    let mut told = format!(
        "Added the player, stopped. Tried for 2 loops: {}, then {}.",
        count(one),
        count(two)
    );
    if one == two {
        told += " Both came out the same.";
    }
    let given = trial.ask(player, 1).tracks;
    for (name, notes) in by_track(player, one) {
        let had = given.iter().any(|x| x.0 == name && !x.1.is_empty());
        if had && notes.is_empty() {
            told += &format!(" {name} has notes and got none.");
        }
    }
    for (change, notes) in &one.changed {
        told += &format!(" In loop 1, {}.", in_words(*change, *notes));
    }
    told
}

// Whether half a second is enough, by the clock.

/// Ten at once: five on short clips, five on the whole song, all from the same bar line. No sound.
fn late(minutes: f64, busy: usize, stuck: bool) -> Result<(), No> {
    let on = AtomicBool::new(true);
    std::thread::scope(|scope| {
        for _ in 0..busy {
            scope.spawn(|| {
                while on.load(Ordering::Relaxed) {
                    std::hint::spin_loop();
                }
            });
        }
        let with = if stuck {
            ", and a stuck player every four bars"
        } else {
            ""
        };
        println!("Ten players for {minutes} minutes, with {busy} busy threads{with}:");
        let went = late_for(minutes, stuck);
        on.store(false, Ordering::Relaxed);
        went
    })
}

/// One loop to ask for: when, by whom (nobody is the stuck one), and which.
type Due = (f64, Option<usize>, u64);

fn late_for(minutes: f64, stuck: bool) -> Result<(), No> {
    let runner = runner(Duration::from_secs(1))?;
    let (short, long) = (trial(true)?, trial(false)?);
    let on = |track, code| {
        (
            &short,
            Player {
                on: Some(track),
                code,
            },
        )
    };
    let on_song = |code| (&long, Player { on: None, code });
    let all = [
        on("Drums", HATS),
        on("Bass", REPEATS),
        on("Drums", HATS),
        on("Bass", REPEATS),
        on("Drums", HATS),
        on_song(HATS_ON_SONG),
        on_song(PLAN),
        on_song(MELODY),
        on_song(HATS_ON_SONG),
        on_song(MELODY),
    ];
    let beat = 60.0 / 126.0; // seconds
    let mut plan: Vec<Due> = vec![];
    let mut every = |seconds: f64, who: Option<usize>| {
        let times = (minutes * 60.0 / seconds) as u64;
        plan.extend((0..times).map(|i| (i as f64 * seconds, who, i + 1)));
    };
    if stuck {
        every(16.0 * beat, None);
    }
    for (who, (trial, player)) in all.iter().enumerate() {
        every(trial.round(player) * beat, Some(who));
    }
    // Nobody comes before all others, so at the same moment the stuck one is first in line.
    plan.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));

    // A helper that's running already, as it is while music plays.
    ran(&runner, all[0].0.ask(&all[0].1, 1)).map_err(|no| format!("{no:?}"))?;
    let mut waits: BTreeMap<u64, Instant> = BTreeMap::new();
    let (mut took, mut failed, mut ends) = (vec![], 0, vec![]);
    let mut hear = |answer: Answer, waits: &mut BTreeMap<u64, Instant>| {
        let Some(since) = waits.remove(&answer.id) else {
            ends.push(answer.went.is_err()); // a stuck one
            return;
        };
        took.push(since.elapsed().as_secs_f64() * 1000.0);
        failed += u32::from(answer.went.is_err());
    };
    let begins = Instant::now() + Duration::from_millis(100);
    for (id, (due, who, n)) in (1..).zip(&plan) {
        // It's made before its moment, so that only the runner is timed.
        let ask = match who {
            Some(who) => {
                let (trial, player) = &all[*who];
                trial.ask(player, 1 + (n - 1) % trial.how_many(player))
            }
            None => {
                let code = "function loop() { [].reverse.call({length: 2**53-1}) }";
                long.ask(&Player { on: None, code }, 1)
            }
        };
        let due = begins + Duration::from_secs_f64(*due);
        loop {
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            if let Some(answer) = runner.wait(left) {
                hear(answer, &mut waits);
            }
        }
        if who.is_some() {
            waits.insert(id, Instant::now());
        }
        runner.play(id, ask);
    }
    while let Some(answer) = runner.wait(Duration::from_secs(3)) {
        hear(answer, &mut waits);
    }
    took.sort_by(f64::total_cmp);
    if took.is_empty() {
        return Err("no loop was answered".into());
    }
    let late = took.iter().filter(|x| **x > AHEAD * 1000.0).count();
    let at = |part: f64| took[((took.len() - 1) as f64 * part) as usize];
    println!(
        "  {} loops: {late} late, {failed} failed, {} never answered. {} stuck ones, all stopped: {}",
        took.len(),
        waits.len(),
        ends.len(),
        ends.iter().all(|stopped| *stopped)
    );
    println!(
        "  From asking to the answer: {:.1} ms in the middle, {:.1} ms for 99 of 100, {:.1} ms at most",
        at(0.5),
        at(0.99),
        at(1.0)
    );
    Ok(())
}
