//! The first loops of a player, to measure what it gives before anybody hears it: which they are, what each is given, and what's
//! played once they've been run. Nothing here changes what plays.
use super::ahead::by_track;
use super::going::in_ticks;
use super::rounds::FOURS;
use super::tracks::called;
use super::{On, SetsTried, is_too_short};
use crate::Stage;
use players::{Ask, Gave};
use song::{Id, Kind, Records, Value};
use std::sync::Arc;
use time::Ticks;
use translator::{ByPlayer, Given, InLoop, InLoops, Note, Performed, Plays};

/// So many loops of a clip are measured.
const MOST_FIRST: i64 = 4;

/// See [`Stage::first_loops`] and [`Stage::first_loops_in`].
#[derive(Clone, Debug)]
pub struct FirstLoops {
    /// The clip it's on, and that one's track. Nothing for a player on the song or on a setting.
    pub on_clip: Option<(Id, Id)>,
    /// Where the clip or the bars begin, and where the last of these loops ends, or the bars.
    pub from: Ticks,
    pub to: Ticks,
    pub asks: Vec<Ask>,
    /// Where each loop begins, and how long it is. The first can begin before `from`.
    loops: Vec<(Ticks, Ticks)>,
}

impl Stage {
    /// The first loops of a player on a clip, counted from the clip's start, wherever the song is and whether or not it runs. A clip
    /// of the grid begins at the song's start. On the timeline it's as many whole loops as fit in the clip, or the one that's cut
    /// off. The other tracks have what's written on the timeline. Nothing if it isn't on a clip, or if the loop is too short.
    pub fn first_loops(&self, song: &Records, player: Id) -> Option<FirstLoops> {
        let Some(On::Clip(clip)) = On::of(song, player) else {
            return None;
        };
        let record = song.get(clip).filter(|_| !is_too_short(song, clip))?;
        let time = |field| record.get(field).and_then(Value::time);
        let long = time("loop")?;
        let into = time("from").map_or(0, |from| from.0.rem_euclid(long.0));
        let from = time("at").unwrap_or(Ticks(0));
        let first = from.0 - into;
        let whole = match time("for") {
            Some(lasts) => (lasts.0 + into) / long.0,
            None => MOST_FIRST,
        };
        let count = whole.clamp(1, MOST_FIRST);
        let end = first + count * long.0;
        let to = Ticks(time("for").map_or(end, |lasts| end.min(from.0 + lasts.0)));
        let loops = (0..count).map(|nth| (Ticks(first + nth * long.0), long));
        let on_clip = Some((clip, record.owner()?));
        Some(self.first(song, player, on_clip, (from, to), loops.collect()))
    }

    /// The same for a player on the song or on a setting, as if it was started at the first of these places: a loop for each of the
    /// song's fours of bars that they're in, up to the second. Nothing if it's on a clip.
    pub fn first_loops_in(
        &self,
        song: &Records,
        player: Id,
        (from, to): (Ticks, Ticks),
    ) -> Option<FirstLoops> {
        let (On::Song | On::Setting(_)) = On::of(song, player)? else {
            return None;
        };
        // Its own signatures count, also those that are only tried.
        let map = crate::time_map(song);
        let (mut loops, mut at) = (vec![], from);
        while at < to {
            let (begins, ends) = map.between(FOURS, at);
            loops.push((begins, Ticks(ends.0 - begins.0)));
            at = ends;
        }
        Some(self.first(song, player, None, (from, to), loops))
    }

    fn first(
        &self,
        song: &Records,
        player: Id,
        on_clip: Option<(Id, Id)>,
        (from, to): (Ticks, Ticks),
        loops: Vec<(Ticks, Ticks)>,
    ) -> FirstLoops {
        let map = crate::time_map(song);
        let asks = (1..).zip(&loops).map(|(n, &(begins, long))| {
            // In the grid it can have begun before the song.
            let at = begins.max(Ticks(0));
            let tracks = by_track(song, long, |_| Some((Plays::Timeline, at)));
            let ask = self.ask_in(song, player, n, ((at.0, at), long), tracks);
            Ask {
                bar: map.bar_beat(at).bar,
                ..ask
            }
        });
        FirstLoops {
            on_clip,
            from,
            to,
            asks: asks.collect(),
            loops,
        }
    }
}

impl FirstLoops {
    /// What plays with what these loops gave, in place of the song by itself. For a player on a clip that's only its track, and
    /// nothing before the clip. Otherwise all of the timeline plays, and what's written is heard until the player begins, and on each
    /// track in the loops that gave it no notes.
    pub fn performed(&self, song: &Records, gave: &[(Gave, SetsTried)]) -> Performed {
        let mut performed = Performed::default();
        let is_in_grid = |(clip, _)| song.value(clip, "row").is_some();
        let is_launched = self.on_clip.is_some_and(is_in_grid);
        if let Some((clip, track)) = self.on_clip {
            let tracks = song.of(Kind::Track);
            performed.tracks = tracks.map(|(id, _)| (id, Plays::Nothing)).collect();
            let plays = match is_launched {
                true => Plays::Clip {
                    clip,
                    since: Ticks(0),
                },
                false => Plays::Timeline,
            };
            performed.tracks.insert(track, plays);
            // So nothing before the clip rings into it.
            if self.from > Ticks(0) {
                let silence = Given {
                    clip: None,
                    from: Ticks(0),
                    begins: Ticks(0),
                    long: self.from,
                    notes: Arc::from([]),
                };
                gives(&mut performed, track, silence);
            }
        }
        let called = called(song);
        for (&(from, long), (gave, tried)) in self.loops.iter().zip(gave) {
            let its: Vec<(Id, Arc<[Note]>)> = match (self.on_clip, &gave.notes) {
                (Some((_, track)), Some(notes)) => vec![(track, in_ticks(notes, long).into())],
                (Some((clip, track)), None) => {
                    let written = translator::notes(song, clip);
                    vec![(track, written.unwrap_or_else(|| Arc::from([])))]
                }
                (None, _) => {
                    let all = gave.tracks.iter();
                    all.filter_map(|(name, notes)| {
                        Some((*called.get(name)?, in_ticks(notes, long).into()))
                    })
                    .collect()
                }
            };
            for (track, notes) in its {
                let given = Given {
                    clip: None,
                    from,
                    begins: from.max(self.from),
                    long,
                    notes,
                };
                gives(&mut performed, track, given);
            }
            for (node, setting, points) in &tried.sets {
                let its = performed.first_loops.entry(*node).or_default();
                // Until a loop gives it something it's the song's own.
                let its = its.entry(setting.clone()).or_insert_with(|| InLoops {
                    is_launched,
                    begins: from.max(self.from),
                    each: vec![],
                });
                let points = points.clone();
                its.each.push(InLoop { from, long, points });
            }
        }
        performed
    }
}

fn gives(performed: &mut Performed, track: Id, given: Given) {
    let its = performed.players.entry(track);
    let its = its.or_insert_with(|| ByPlayer {
        over: Ticks(0),
        given: vec![],
    });
    its.given.push(given);
}
