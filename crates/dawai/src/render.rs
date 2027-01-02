//! Playing some of the song as fast as it goes, without a sound device. **It's the one render there is:** `dawai render`,
//! what agents hear and what's turned into a recording all go through it.
//!
//! [`OpenSong`](crate::OpenSong) hands over a [`Render`], and that's quick, because it's only a copy of what's written. All
//! the work is done elsewhere, usually by [`Renders`], so whoever has the song can go on answering.
use crate::Off;
use ends::Ends;
use engine::{NodeId, Note, Ready, Start};
use kit::describe::Setting;
use measure::{RangeMeter, Ranged};
use song::{Id, Kind, Part, Record, Records, Step, Value};
use sound_files::NewWav;
use stage::{PlayingNow, RUN_IN};
use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use time::{BarBeat, Seconds, Ticks, TimeMap};
use tools::Tail;
use translator::{
    ByPlayer, Given, Performed, Plays, Recordings, Translator, comes_from, node_id, shut_all_but,
    song_id,
};

mod ends;
mod now;
mod push;

/// How long what never goes quiet is listened to after some bars with their tail, and after a note.
const TAIL_RINGS: usize = 30; // seconds
const NOTE_RINGS: usize = 10; // seconds

/// Longer than anything rings after the last bar, and there's room to add to it.
const LONG_AFTER: Ticks = Ticks(1 << 40);

/// A render that hasn't begun. It has all it needs, so what's done to the song from now on isn't in it.
#[derive(Clone)]
pub struct Render {
    pub(crate) song: Records,
    pub(crate) recordings: Recordings,
    pub(crate) what: What,
    /// Samples a second. It's [`RATE`](crate::RATE) for all but a file that another is asked for.
    pub(crate) rate: u32,
    /// Each track that's handed over by itself is as it gets to its own level, and not after that.
    pub(crate) before_levels: bool,
}

/// What's played, and what's listened to beside the final mix.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// All of the timeline, from its start to exactly the song's end. What still sounds there fades out in the last 5 ms before it.
    Song,
    /// From one place on the timeline to before another, as when a person presses Play a little before it. That's what a
    /// render of the whole song has there too, except for what depends on where playing began: how far a Free LFO is in its
    /// round, which noise there is outside a Notes box, and an echo from longer ago than the run-in.
    Bars {
        from: Ticks,
        to: Ticks,
        /// Each of these is handed over by itself too, after its level.
        tracks: Vec<Id>,
        /// Only these are in the final mix. The others play too, so that a bass still ducks, but nobody hears them. It's
        /// refused if there are none.
        only_these: bool,
        /// Clips of the grid. If there are any, each plays as if launched at the song's start, `from` is 0, and no other
        /// track plays anything. If there are none, it's the timeline.
        launched: Vec<Id>,
        /// What's performed beside the song for all of this, such as the first loops of a player that nobody has started. It says
        /// what each track plays, so it doesn't go with `launched`.
        given: Option<Performed>,
    },
    /// The same stretch, with only these tracks heard. After each of them it also hands over what arrives at Master, before
    /// anything on it: what's recorded from there can go back into the song, and then passes Master once. `launched` as in `Bars`.
    Arriving {
        from: Ticks,
        to: Ticks,
        tracks: Vec<Id>,
        launched: Vec<Id>,
    },
    /// The same stretch, with everything heard. After the final mix comes what one node gives, before its track's level. It has to
    /// give sound, and not be in a Notes box.
    Leaving { from: Ticks, to: Ticks, node: Id },
    /// `Bars`, `Arriving` or `Leaving`, and on until what rings in the last of the places has died away, 30 seconds after them at
    /// most. Nothing new begins there on any track, and what's held ends. To be folded onto its start it begins from silence:
    /// what rang before it comes from the fold. The folding is done by whoever listens. See [`Rendering::rings`].
    Tailed { what: Box<What>, tail: Tail },
    /// What's playing now, for its next four bars, with all that's performed.
    Now {
        playing: Arc<PlayingNow>,
        /// Each of these is handed over by itself too, after its level.
        tracks: Vec<Id>,
        /// Only these are in the final mix, as with bars. If there are none, it's everything. Whether a track is soloed is for
        /// whoever asks to say here.
        only: Vec<Id>,
    },
    /// What each track that sends to Master sends there: after its level, its pan and the send's amount, and before
    /// anything on Master. Without `bars` it begins and ends as [`Song`](What::Song) does. See [`Rendering::run_stems`].
    Stems { bars: Option<(Ticks, Ticks)> },
    /// One note by itself through one track and the final mix, from the start of the note until it has rung out: 2 to 10
    /// seconds after it ends. Every setting is as it's set, because no automation belongs to it. The track is handed over by
    /// itself too, after its level.
    Note {
        track: Id,
        pitch: i64,
        velocity: i64,
        long: Ticks,
    },
}

/// What each track plays. With clips of the grid, each goes round on its track as if launched at the song's start, and
/// the other tracks play nothing.
fn played(
    song: &Records,
    from: Ticks,
    launched: &[Id],
    given: Option<&Performed>,
) -> Result<Performed, String> {
    if let Some(given) = given {
        return match launched {
            [] => Ok(given.clone()),
            _ => Err("a player's loops are heard without other clips of the grid".into()),
        };
    }
    let mut performed = Performed::default();
    if launched.is_empty() {
        return Ok(performed);
    }
    if from != Ticks(0) {
        return Err("clips of the grid are heard from the start".into());
    }
    for &clip in launched {
        let record = song
            .get(clip)
            .filter(|record| clip.kind() == Kind::Clip && record.get("row").is_some());
        let Some(track) = record.and_then(|record| record.owner()) else {
            return Err("that isn't a clip in the grid".into());
        };
        let plays = Plays::Clip {
            clip,
            since: Ticks(0),
        };
        if performed.tracks.insert(track, plays).is_some() {
            return Err("a track plays one clip at a time".into());
        }
    }
    for (track, _) in song.of(Kind::Track) {
        performed.tracks.entry(track).or_insert(Plays::Nothing);
    }
    // No settings: what's heard is the song, never a knob that someone holds just then.
    Ok(performed)
}

/// Nothing new begins on any track from here on, and a note that's held ends.
fn nothing_from(performed: &mut Performed, song: &Records, to: Ticks) {
    for (track, _) in song.of(Kind::Track) {
        let its = performed.players.entry(track);
        let its = its.or_insert_with(|| ByPlayer {
            over: Ticks(0),
            given: vec![],
        });
        its.given.push(Given {
            clip: None,
            from: to,
            begins: to,
            long: LONG_AFTER,
            notes: Arc::from([]),
        });
    }
}

/// A render that's going on. It's asked for each next piece, so it can wait between two, or be dropped.
pub struct Rendering {
    song: Records,
    engine: engine::Render,
    notes: Vec<Vec<Note>>,
    /// Those of every track, if it's bars.
    everyone: Vec<(Id, Vec<Note>)>,
    ends: Ends,
    /// With a tail: how many samples the bars last.
    bars: Option<usize>,
    done: usize,
    off: Vec<Off>,
    rate: u32,
    /// For stems: after the final mix there's a piece for each cable to Master, and this is the track each comes from.
    stems: Vec<Id>,
    /// The numbers that are read on the way, each with its node and its id in `shows`.
    shown: Vec<(Id, &'static str, RangeMeter)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    pub samples: usize,
    pub off: Vec<Off>,
}

impl Render {
    /// The same at so many samples a second.
    pub fn at_rate(mut self, rate: u32) -> Render {
        self.rate = rate;
        self
    }

    /// Samples a second.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Works out all that's needed to play it. This takes a while: do it away from the song.
    pub fn begin(self) -> Result<Rendering, String> {
        self.begin_at(true)
    }

    /// The notes of each track that's handed over by itself, without playing the run-in, which takes most of what
    /// [`begin`](Self::begin) does.
    pub(crate) fn notes(self) -> Result<Vec<Vec<Note>>, String> {
        Ok(self.begin_at(false)?.notes)
    }

    fn begin_at(mut self, its_start: bool) -> Result<Rendering, String> {
        let part = match self.before_levels {
            true => Part::Mute,
            false => Part::Out,
        };
        if let What::Now {
            playing,
            tracks,
            only,
        } = self.what
        {
            return now::begin(
                self.song,
                &self.recordings,
                self.rate,
                &playing,
                &tracks,
                &only,
                (part, its_start),
            );
        }
        if let What::Note {
            track,
            pitch,
            velocity,
            long,
        } = self.what
        {
            self.song = with_only(self.song, track, [pitch, velocity], long)?;
        }
        let mut tail = None;
        if let What::Tailed { what, tail: its } = self.what {
            if !matches!(
                *what,
                What::Bars { .. } | What::Arriving { .. } | What::Leaving { .. }
            ) {
                return Err("only bars have a last one that something rings after".into());
            }
            self.what = *what;
            tail = Some(its);
        }
        let mut stems = vec![];
        if let What::Stems { bars } = self.what {
            stems = to_master(&self.song)?;
            self.what = match bars {
                None => What::Song,
                Some((from, to)) => What::Bars {
                    from,
                    to,
                    tracks: vec![],
                    only_these: false,
                    launched: vec![],
                    given: None,
                },
            };
        }
        let mut also = None;
        if let What::Arriving {
            from,
            to,
            tracks,
            launched,
        } = self.what
        {
            let arrives = self.song.own_node(Id::MAIN, Part::In);
            also = Some(arrives.ok_or("nothing can arrive at Master in this song")?);
            self.what = What::Bars {
                from,
                to,
                tracks,
                only_these: true,
                launched,
                given: None,
            };
        }
        if let What::Leaving { from, to, node } = self.what {
            also = Some(node);
            self.what = What::Bars {
                from,
                to,
                tracks: vec![],
                only_these: false,
                launched: vec![],
                given: None,
            };
        }
        let rate = self.rate;
        let mut performed = match self.what {
            What::Bars {
                from,
                ref launched,
                ref given,
                ..
            } => played(&self.song, from, launched, given.as_ref())?,
            _ => Performed::default(),
        };
        if let (Some(_), &What::Bars { to, .. }) = (tail, &self.what) {
            nothing_from(&mut performed, &self.song, to);
        }
        let plan = Translator::default().plan(&self.song, &performed, &self.recordings)?;
        let time = plan.time.clone();
        let sample = |at: Ticks| time.seconds(at).nearest_sample(rate.into());
        let (begins, from, ends, tracks, only) = match self.what {
            What::Song => {
                let end = sample(self.song.ends_at().unwrap_or_default()) as usize;
                (Ticks(0), Ticks(0), Ends::faded(end, rate), vec![], &[][..])
            }
            What::Bars {
                from,
                to,
                ref tracks,
                only_these,
                ..
            } => {
                if only_these && tracks.is_empty() {
                    return Err("it isn't said which tracks to hear".into());
                }
                if from < Ticks(0) || to <= from {
                    return Err("there's nothing between those two places".into());
                }
                let long = (sample(to) - sample(from)) as usize;
                let ends = match tail {
                    None => Ends::at_once(long),
                    Some(_) => Ends::once_rung_out(long, TAIL_RINGS * rate as usize, rate),
                };
                let places = tracks.iter().map(|&track| place(&self.song, track, part));
                let places: Vec<_> = places.collect::<Result<_, _>>()?;
                let only = if only_these { &tracks[..] } else { &[] };
                let begins = match tail {
                    Some(Tail::Wrap) => from,
                    _ => run_in(from, &time),
                };
                (begins, from, ends, places, only)
            }
            What::Arriving { .. }
            | What::Leaving { .. }
            | What::Tailed { .. }
            | What::Stems { .. }
            | What::Now { .. } => {
                unreachable!("it was made into bars above, or has begun already")
            }
            What::Note {
                ref track, long, ..
            } => {
                let ends =
                    Ends::once_quiet(sample(long) as usize, NOTE_RINGS * rate as usize, rate);
                let places = vec![place(&self.song, *track, part)?];
                (
                    Ticks(0),
                    Ticks(0),
                    ends,
                    places,
                    std::slice::from_ref(track),
                )
            }
        };
        let to = match self.what {
            What::Song
            | What::Note { .. }
            | What::Arriving { .. }
            | What::Leaving { .. }
            | What::Tailed { .. }
            | What::Stems { .. }
            | What::Now { .. } => Ticks(i64::MAX),
            What::Bars { to, .. } => to,
        };
        let shut = shut_all_but(&self.song, only);
        let ready = Ready::new(plan, rate)?;
        let notes = tracks
            .iter()
            .map(|(track, _)| ready.notes(*track, from, to));
        let notes = notes.collect();
        let everyone = match self.what {
            What::Bars { from, to, .. } => {
                let tracks = self.song.of(Kind::Track).map(|(id, _)| id);
                let each = tracks.filter_map(|id| {
                    let (track, _) = place(&self.song, id, part).ok()?;
                    Some((id, ready.notes(track, from, to)))
                });
                each.collect()
            }
            What::Song
            | What::Note { .. }
            | What::Arriving { .. }
            | What::Leaving { .. }
            | What::Tailed { .. }
            | What::Stems { .. }
            | What::Now { .. } => vec![],
        };
        let places = tracks.iter().map(|(_, out)| *out).chain(also);
        let mut places: Vec<_> = places.map(node_id).collect();
        places.extend(stems.iter().map(|&(_, from)| from));
        let mut engine = engine::Render::new(ready, Start::at(begins), &places, &shut)?;
        if its_start {
            engine.skip((sample(from) - sample(begins)) as usize);
        }
        let bars = match self.what {
            What::Bars { from, to, .. } if tail.is_some() => {
                Some((sample(to) - sample(from)) as usize)
            }
            _ => None,
        };
        Ok(Rendering {
            song: self.song,
            engine,
            notes,
            everyone,
            bars,
            ends,
            done: 0,
            off: vec![],
            rate,
            stems: stems.into_iter().map(|(track, _)| track).collect(),
            shown: vec![],
        })
    }

    /// Plays all of it and hands over the final mix in pieces.
    pub fn run(self, mut take: impl FnMut(&[[f32; 2]])) -> Result<Rendered, String> {
        let rendered = self.run_while(|piece, _| {
            take(piece);
            ControlFlow::Continue(())
        })?;
        Ok(rendered.expect("nothing stopped it"))
    }

    /// The same, but it can be stopped after any piece, and then this gives nothing. With each piece comes
    /// [how far](Rendering::how_far) it is.
    pub fn run_while(
        self,
        mut take: impl FnMut(&[[f32; 2]], (usize, usize)) -> ControlFlow<()>,
    ) -> Result<Option<Rendered>, String> {
        let mut rendering = self.begin()?;
        while let Some([mix, ..]) = rendering.next() {
            let mix = mix.clone();
            if take(&mix, rendering.how_far()).is_break() {
                return Ok(None);
            }
        }
        Ok(Some(rendering.finish()))
    }

    /// The same, as a WAV. It refuses a file that's already there. `to` must be known to be ours: see
    /// [`song::folders::ours`].
    pub fn write(self, to: &Path) -> Result<Rendered, String> {
        let couldnt = |e| format!("it couldn't write {}: {e}", to.display());
        let mut wav = NewWav::create(to, self.rate).map_err(couldnt)?;
        let mut added = Ok(());
        let rendered = self.run(|piece| {
            if added.is_ok() {
                added = wav.add(piece);
            }
        })?;
        added.and_then(|()| wav.finish()).map_err(couldnt)?;
        Ok(rendered)
    }
}

impl Rendering {
    /// Samples a second.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The next piece: the final mix, and then each track that was asked for, in that order. They're all from the same
    /// moment and equally long. Nothing once it's over. It fades nothing, except the last
    /// moment of the whole song and of what's [`still_sounding`](Self::still_sounding): whoever measures a piece cut out of a song
    /// does that.
    #[allow(clippy::should_implement_trait)] // what it gives is lent
    pub fn next(&mut self) -> Option<&[Vec<[f32; 2]>]> {
        let left = self.ends.plays_to() - self.done;
        if left == 0 {
            return None;
        }
        let (pieces, read) = self.engine.next_read(left);
        for &(which, span) in read {
            self.shown[which].2.add(span);
        }
        // The final mix can have other tracks in it, and those may ring for longer.
        let first = match self.bars {
            Some(_) => pieces.len() - 1,
            None => 0,
        };
        self.ends.hears(self.done, &mut pieces[first..]);
        self.done += pieces.first().map_or(0, Vec::len);
        Some(pieces)
    }

    /// From the next piece on, keeps what these nodes show, such as how far a compressor turns the sound down. What was read before
    /// is forgotten. Nobody else pays for it, and the sound stays the same.
    pub fn read(&mut self, nodes: &[Id]) {
        let nodes: Vec<NodeId> = nodes.iter().copied().map(node_id).collect();
        // Each has a place of its own here, because the engine counts by that.
        let meter = |(node, of): (NodeId, &'static Setting)| {
            let node = song_id(node).expect("it was asked for by an id of the song");
            (node, of.id, RangeMeter::new(of.lowest, of.highest))
        };
        self.shown = self.engine.read(&nodes).into_iter().map(meter).collect();
    }

    /// For each number that is read: its node, its id in `shows`, and what it did up to now while sound went through the node.
    /// Nothing for one through which none did. A node that isn't played, because it's off, has none either.
    pub fn shown(&self) -> impl Iterator<Item = (Id, &'static str, Option<Ranged>)> {
        let each = self.shown.iter();
        each.map(|(node, id, meter)| (*node, *id, meter.finish()))
    }

    /// For [`What::Stems`]: plays all of it and hands over what each track sends to Master. They come all at once, a piece
    /// at a time, always in the same order, so they begin together and are equally long. A track with two cables there has
    /// both, added up. It can be stopped as [`run_while`](Render::run_while) can, and then this gives nothing.
    pub fn run_stems(
        mut self,
        mut take: impl FnMut(&[(Id, &[[f32; 2]])], (usize, usize)) -> ControlFlow<()>,
    ) -> Option<Rendered> {
        let cables = std::mem::take(&mut self.stems);
        let tracks: BTreeSet<Id> = cables.iter().copied().collect();
        while let Some([_mix, pieces @ ..]) = self.next() {
            let sum = |track: &Id| {
                let its = cables.iter().zip(pieces).filter(|(of, _)| *of == track);
                let mut its = its.map(|(_, piece)| piece);
                let mut sum = its.next().cloned().unwrap_or_default();
                for more in its {
                    for (sum, more) in sum.iter_mut().zip(more) {
                        *sum = [sum[0] + more[0], sum[1] + more[1]];
                    }
                }
                sum
            };
            let sums: Vec<Vec<[f32; 2]>> = tracks.iter().map(sum).collect();
            let each = tracks.iter().zip(&sums);
            let each: Vec<_> = each.map(|(track, sum)| (*track, &sum[..])).collect();
            if take(&each, self.how_far()).is_break() {
                return None;
            }
        }
        Some(self.finish())
    }

    /// Only for [`What::Tailed`]: how many samples the bars last, and where what rings after them has died away, as far as is
    /// known now. More is given than that, in case a slow echo comes.
    pub fn rings(&self) -> Option<(usize, usize)> {
        self.bars.map(|bars| (bars, self.ends.rung_out()))
    }

    /// How many samples it has given, and how many there are. That can become more while a note or a tail rings out.
    pub fn how_far(&self) -> (usize, usize) {
        (self.done, self.ends.plays_to())
    }

    /// How many samples it can be at the very most, if it never goes quiet.
    pub(crate) fn at_most(&self) -> usize {
        self.ends.at_most()
    }

    /// For a note or a tail: whether something was still heard within the last 2 seconds, and it's stopped all the same.
    pub fn still_sounding(&self) -> bool {
        self.ends.is_cut()
    }

    /// The notes that each of those tracks plays in there. One that's held from before begins right at the start.
    pub fn notes(&self) -> &[Vec<Note>] {
        &self.notes
    }

    /// The same for every track there is, asked for or not. Only for bars.
    pub fn everyones_notes(&self) -> &[(Id, Vec<Note>)] {
        &self.everyone
    }

    /// The song as it's played here.
    pub fn song(&self) -> &Records {
        &self.song
    }

    /// The nodes that were switched off on the way, because they went wrong.
    pub fn off(&mut self) -> &[Off] {
        let new = std::iter::from_fn(|| self.engine.failed());
        self.off.extend(new.filter_map(Off::of_the_song));
        &self.off
    }

    /// How it went, up to where it is.
    pub fn finish(mut self) -> Rendered {
        Rendered {
            off: self.off().to_vec(),
            samples: self.done,
        }
    }
}

/// The song with nothing to play but this note, at its very start. Its automation goes too: at bar 1 it could hold a setting
/// where nobody who asks for a note expects it. So does an end that's set for the song, which would cut the note short.
fn with_only(
    song: Records,
    track: Id,
    [pitch, velocity]: [i64; 2],
    long: Ticks,
) -> Result<Records, String> {
    let of = |kind| song.of(kind);
    let clips = of(Kind::Clip).map(|(id, _)| id);
    // What's automated in a clip goes with the clip.
    let curves = of(Kind::Curve).filter(|(_, curve)| curve.get("in").is_none());
    let gone = clips.chain(curves.map(|(id, _)| id));
    let mut steps: Vec<Step> = gone.map(Step::Remove).collect();
    if song.set_end().is_some() {
        steps.push(Step::clear(Id::SONG, "end"));
    }
    let newest = song.iter().map(|(id, _)| id.number()).max();
    let newest = newest.unwrap_or_default();
    let clip = Id::new(Kind::Clip, newest + 1);
    let fields: [(&str, Value); 6] = [
        ("in", track.into()),
        ("name", "Note".into()),
        ("at", Ticks(0).into()),
        ("for", long.into()),
        ("loop", long.into()),
        ("from", Ticks(0).into()),
    ];
    steps.push(Step::make(clip, fields));
    let note: [(&str, Value); 5] = [
        ("in", clip.into()),
        ("at", Ticks(0).into()),
        ("len", long.into()),
        ("pitch", pitch.into()),
        ("vel", velocity.into()),
    ];
    steps.push(Step::make(Id::new(Kind::Note, newest + 2), note));
    let song = song.with(steps).map_err(|no| no.to_string())?;
    song.check().map_err(|no| no.to_string())?;
    Ok(song)
}

/// For each cable into Master: the track it comes from, and the engine's node its sound comes from.
fn to_master(song: &Records) -> Result<Vec<(Id, NodeId)>, String> {
    let ends = |cable: &Record, end| cable.get(end).and_then(Value::id);
    let mut found = vec![];
    for (id, cable) in song.of(Kind::Cable) {
        if ends(cable, "to") != Some(Id::MAIN) {
            continue;
        }
        let track = ends(cable, "from").and_then(|from| song.track_of(from));
        let track = track.ok_or_else(|| format!("{id} comes from no track"))?;
        // Nothing on Master is a stem.
        if track == Id::MAIN {
            continue;
        }
        found.push((track, comes_from(song, id)?));
    }
    Ok(found)
}

/// Which of the plan's tracks this is, and this one of its own nodes: its sound leaves it at [`Part::Out`].
fn place(song: &Records, track: Id, part: Part) -> Result<(usize, Id), String> {
    let gone = || format!("{track} isn't a track in this song");
    let mut tracks = song.of(Kind::Track).map(|(id, _)| id);
    // The first is what's in the song itself.
    let at = 1 + tracks.position(|id| id == track).ok_or_else(gone)?;
    Ok((at, song.own_node(track, part).ok_or_else(gone)?))
}

/// The last bar line that's early enough, or the start of the song.
fn run_in(from: Ticks, time: &TimeMap) -> Ticks {
    let early = Seconds(time.seconds(from).0 - RUN_IN);
    let early = Ticks(time.ticks_at_seconds(early).0.floor() as i64);
    if early <= Ticks(0) {
        return Ticks(0);
    }
    let bar = time.bar_beat(early).bar;
    let line = time.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
    line.unwrap_or_default()
}

type Job = Box<dyn FnOnce() + Send>;

/// A thread for slow work: one thing at a time, in the order they were asked for. It gives way to the sound. One of these
/// renders, and another does what an edit waits for, such as finding hits. A clone asks the same one.
#[derive(Clone)]
pub struct Renders {
    ask: Sender<Job>,
    left: Arc<Left>,
}

/// How many jobs were asked for and aren't done, and a bell for when that's none.
#[derive(Default)]
struct Left {
    jobs: Mutex<usize>,
    none: Condvar,
}

impl Left {
    fn jobs(&self) -> MutexGuard<'_, usize> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn one_less(&self) {
        let mut jobs = self.jobs();
        *jobs -= 1;
        if *jobs == 0 {
            self.none.notify_all();
        }
    }
}

impl Renders {
    /// With what it does as its name.
    pub fn start(name: &str) -> Result<Renders, String> {
        let (ask, asked) = channel::<Job>();
        let left = Arc::new(Left::default());
        let counts = left.clone();
        let work = move || {
            let _ = system::gives_way(); // if it's refused it only gives way less
            for job in asked {
                // A fault in one is told to whoever asked for it, by nothing coming, and the next one goes on.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                counts.one_less();
            }
        };
        let started = thread::Builder::new().name(name.into()).spawn(work);
        started.map_err(|e| format!("it couldn't start the thread for {name}: {e}"))?;
        Ok(Renders { ask, left })
    }

    /// Does this once everything asked before is done. It doesn't wait for it.
    pub fn ask(&self, job: impl FnOnce() + Send + 'static) {
        *self.left.jobs() += 1;
        // The thread only ends with the last of these, so this never fails. If it did, nothing would be left to wait for.
        if self.ask.send(Box::new(job)).is_err() {
            self.left.one_less();
        }
    }

    /// Waits until everything asked is done. It looks at `goes_on` four times a second, and once that's false it stops
    /// waiting and gives false.
    pub fn when_free(&self, goes_on: impl Fn() -> bool) -> bool {
        let mut jobs = self.left.jobs();
        while *jobs > 0 {
            if !goes_on() {
                return false;
            }
            let look = Duration::from_millis(250);
            let waited = self.left.none.wait_timeout(jobs, look);
            jobs = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }
}
