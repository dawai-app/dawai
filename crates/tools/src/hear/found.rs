//! What some bars measure, as data: nothing here has words, or is only for agents. `say` and [`Words`](super::Words) put it
//! in words.
use super::NotLoaded;
use super::in_time::{Among, Broken, Cut, Heard};
use super::kick::Kick;
use super::silence::{Silence, Why};
use super::{Round, ToHear, reaches};
use crate::look::values::Reading;
use crate::names::Names;
use measure::{Clash, Numbers};
use song::{Id, Records};
use std::collections::HashSet;
use time::{TICKS_PER_QUARTER, Ticks};

/// All that's needed of the song to measure some bars of it.
pub struct Measuring {
    pub to_hear: ToHear,
    pub cut: Cut,
    pub among: Among,
    pub known: Known,
}

/// What's known of the bars before they're heard, once the song has been let go.
pub struct Known {
    pub tracks: Vec<Track>,
    kick: Kick,
    /// The tracks that are compared for clashes, as places in the list.
    compared: Vec<usize>,
    /// Those that are left out of that, because others go into them.
    pub fed: Vec<usize>,
    from: Ticks,
    to: Ticks,
}

pub struct Track {
    id: Id,
    pub why: Why,
    pub goes_nowhere: bool,
    /// Other tracks go into it.
    pub is_fed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The final mix, as it leaves Master.
    pub mix: Numbers,
    /// Each by itself, after its level.
    pub tracks: Vec<OfTrack>,
    /// The worst first. Their tracks are places in `tracks`, and [`Known::at`] says where their beats are. Nothing if there
    /// aren't two tracks to compare that can be heard.
    pub clashes: Option<Vec<Clash>>,
    pub broken: Vec<Broken>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfTrack {
    pub id: Id,
    pub numbers: Numbers,
    /// Why, if nothing at all is heard of it.
    pub silent: Option<Silence>,
    /// How many it plays, the lowest and the highest. Nothing for one that plays none.
    pub notes: Option<(usize, i64, i64)>,
    /// How many of those begin with a kick's note. Nothing if the song has no kick, or all it plays is the kick.
    pub on_kick: Option<usize>,
}

impl Measuring {
    /// `ends`: where each stretch of the final mix ends, if each is to be measured by itself too.
    pub fn new(
        names: &Names,
        tracks: Vec<Id>,
        only_these: bool,
        (from, to): (Ticks, Ticks),
        round: Option<&Round>,
        ends: Vec<Ticks>,
    ) -> Measuring {
        let records = names.records;
        let reading = Reading::of(records);
        let each = tracks.iter().map(|&id| Track {
            id,
            why: why_silent(names, id, (from, to), round),
            goes_nowhere: records.goes_nowhere(id),
            is_fed: reading.arrives(id),
        });
        let each: Vec<Track> = each.collect();
        let (compared, fed) = compared(records, &reading, &tracks);
        let among = Among {
            ends,
            all: tracks.clone(),
            tracks: compared.clone(),
            map: stage::time_map(records),
            from,
            to,
            only: match each[..] {
                [Track { id, is_fed, .. }] if !is_fed => Some(id),
                _ => None,
            },
        };
        Measuring {
            to_hear: ToHear::Bars {
                from,
                to,
                tracks,
                only_these,
                launched: round.map_or_else(Vec::new, |round| round.launched.clone()),
                given: round.and_then(|round| round.given.clone()),
            },
            cut: Cut {
                start: from != Ticks(0),
                end: true,
            },
            among,
            known: Known {
                tracks: each,
                kick: Kick::of(names),
                compared,
                fed,
                from,
                to,
            },
        }
    }
}

impl Known {
    /// These recordings can't be heard, which can be why a track is silent.
    pub fn lacks(&mut self, not_loaded: &[NotLoaded]) {
        for track in &mut self.tracks {
            track.why.lacks(not_loaded);
        }
    }

    /// Nothing if nothing was rendered.
    pub fn found(&self, heard: &Heard) -> Option<Found> {
        let [mix, each @ ..] = &heard.numbers[..] else {
            return None;
        };
        let on_kick = self.kick.counts(&heard.starts);
        let tracks = self.tracks.iter().zip(each).zip(&heard.pitches);
        let tracks = tracks.map(|((track, numbers), pitches)| {
            // A better reason for silence than any that's in the song.
            let mut broken = heard.broken.iter();
            let broke = broken.find(|one| one.track == Some(track.id));
            let why = || match broke {
                Some(one) => Silence::Broke(one.node),
                None => track.why.is(pitches),
            };
            let range = pitches.iter().min().zip(pitches.iter().max());
            OfTrack {
                id: track.id,
                numbers: *numbers,
                silent: numbers.peak.is_none().then(why),
                notes: range.map(|(low, high)| (pitches.len(), *low, *high)),
                on_kick: on_kick.get(&track.id).copied(),
            }
        });
        Some(Found {
            mix: *mix,
            tracks: tracks.collect(),
            clashes: self.clashes(heard),
            broken: heard.broken.clone(),
        })
    }

    fn clashes(&self, heard: &Heard) -> Option<Vec<Clash>> {
        let found = heard.clashes.as_ref()?;
        let is_heard = |place: &&usize| heard.numbers.get(**place + 1).is_some_and(|it| !it.silent);
        if self.compared.iter().filter(is_heard).count() < 2 {
            return None;
        }
        let worst = found.worst.iter().map(|clash| Clash {
            tracks: clash.tracks.map(|at| self.compared[at]),
            ..clash.clone()
        });
        Some(worst.collect())
    }

    /// Where a beat of a clash is in the song. They're counted as `measure` counts them: 1 is where the bars begin, and each is
    /// a quarter note, or what's left of one at the end.
    pub fn at(&self, beat: f64) -> Ticks {
        let beat = beat - 1.0;
        let quarter = |n: f64| (self.from.0 + n as i64 * TICKS_PER_QUARTER).min(self.to.0);
        let (one, next) = (quarter(beat.floor()), quarter(beat.floor() + 1.0));
        Ticks(one + (beat.fract() * (next - one) as f64).round() as i64)
    }
}

fn why_silent(names: &Names, track: Id, bars: (Ticks, Ticks), round: Option<&Round>) -> Why {
    let is_grid = round.is_some_and(|round| !round.launched.is_empty());
    let why = Why::new(names, track, (!is_grid).then_some(bars));
    match round.and_then(|round| round.no_notes.as_ref()) {
        Some((of, says)) if *of == track => why.with_no_notes(says),
        _ => why,
    }
}

/// Which of these tracks are compared for clashes, as places in the list. One that another of them goes into, by itself or
/// through others, has that one's sound in it: a group, or a shared reverb. One that goes nowhere isn't heard.
/// The second list is those that are left out because another goes into them.
fn compared(records: &Records, reading: &Reading, tracks: &[Id]) -> (Vec<usize>, Vec<usize>) {
    let mut fed = HashSet::new();
    for &track in tracks {
        fed.extend(reaches(records, reading, track));
    }
    let heard = tracks.iter().enumerate();
    let heard = heard.filter(|(_, track)| !records.goes_nowhere(**track));
    let (others, compared): (Vec<_>, Vec<_>) = heard.partition(|(_, track)| fed.contains(*track));
    let places = |all: Vec<(usize, &Id)>| all.into_iter().map(|(place, _)| place).collect();
    (places(compared), places(others))
}
