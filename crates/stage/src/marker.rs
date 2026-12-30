//! The play marker: where Play begins, whoever presses it. There's one for everyone, it isn't in the song, and only a person moves
//! it. "The play marker" in plan/core.md has the rules.
//!
//! It's here and not with whoever plays the song, because it goes along when bars go in or out, in the moment that lands.
use crate::moved_bars::{BarsMoved, moved};
use crate::performing::OnTrack;
use crate::{Loops, Stage};
use song::{MovedBars, Who};
use std::sync::Arc;
use time::Ticks;

/// Where Play begins, and what edits did to that by moving bars.
#[derive(Clone, Debug, Default)]
pub(crate) struct Marker {
    pub at: Ticks,
    /// The newest last. In an `Arc`, because looking ahead copies it.
    moves: Arc<Vec<Went>>,
}

/// An edit has taken the marker along.
#[derive(Clone, Debug)]
struct Went {
    edit: u64,
    group: Option<u64>,
    bars: MovedBars,
    was: Ticks,
    became: Ticks,
}

impl Marker {
    /// A person puts it here. What moved it before is forgotten, or undoing that would take their place away.
    fn is_put(&mut self, at: Ticks) {
        *self = Marker {
            at,
            ..Marker::default()
        };
    }

    /// It goes along with the music at its place, as a loop's first bar does, and an undo takes it back to where it was. At the
    /// song's start it stays there: it's where the song begins, whatever is put in front.
    pub fn goes_along(&mut self, all: &[BarsMoved]) {
        for one in all {
            let (edit, group, bars) = (one.edit, one.group, one.bars());
            let takes_back = |went: &Went| {
                let its_own = went.edit == edit || group.is_some() && went.group == group;
                its_own && went.bars.back() == bars && went.became == self.at
            };
            let back = self.moves.iter().rposition(takes_back);
            let now = match back {
                Some(n) => self.moves[n].was,
                None if self.at == Ticks(0) => self.at,
                None => moved(self.at, &bars),
            };
            // Where bars go out from it on, it stays, but putting them back would push it on. So that's noted too.
            let comes_back = moved(now, &bars.back()) == self.at;
            if now == self.at && back.is_none() && comes_back {
                continue;
            }
            let was = std::mem::replace(&mut self.at, now);
            let moves = Arc::make_mut(&mut self.moves);
            if let Some(back) = back {
                moves.remove(back);
            }
            moves.push(Went {
                edit,
                group,
                bars,
                was,
                became: now,
            });
        }
    }
}

impl Stage {
    /// Where Play begins.
    pub fn play_marker(&self) -> Ticks {
        self.clock.marker.at
    }

    /// A person puts it here. The song stays where it is.
    pub fn moves_the_play_marker(&mut self, to: Ticks) {
        self.clock.marker.is_put(to);
    }

    /// Where the song would begin with Play now: at the marker, or at its start if it would stop at the marker right away.
    pub fn play_begins_at(&self) -> Ticks {
        let mut clock = self.clock.clone();
        clock.goes_to(clock.marker.at);
        let now = clock.now().running;
        match self.stops_on_by(&clock) {
            Some(at) if at <= now => Ticks(0),
            _ => clock.marker.at,
        }
    }

    /// Before a person's Play: the song goes to the marker, and what's launched begins at its top with it. Whether the song would
    /// stop there is asked once everything has landed that's due: see `ends`.
    pub fn goes_to_the_marker(&mut self, by: &Who) {
        self.jump(self.play_marker());
        self.launches_anew(by);
    }

    /// Every clip that's launched begins at its top right here, as if it were launched again. What it left as it was stays so,
    /// such as a setting that somebody has moved since.
    pub fn launches_anew(&mut self, by: &Who) {
        let tracks = self.begins_clips_anew(by);
        // What waits for `loop` goes by them.
        if !tracks.is_empty() {
            let same = self.clock.clone();
            self.work_out_again(&same, self.now().running);
        }
        self.afresh_by_hand(tracks);
        self.was_moved();
    }

    /// The same for a cue. Gives the tracks that begin afresh.
    pub(crate) fn begins_clips_anew(&mut self, by: &Who) -> Vec<song::Id> {
        let now = self.now();
        let mut all = vec![];
        for track in self.on_tracks.away() {
            let Some(clip) = self.on_tracks.of(track).clip() else {
                continue;
            };
            let plays = OnTrack::Clip {
                clip,
                since: now.running,
                by: by.clone(),
            };
            self.on_tracks.set(track, plays, now.song);
            all.push(track);
        }
        all
    }

    /// A person who chooses bars to go round wants to hear them, so Play begins at the first. An agent's leave the marker alone.
    pub(crate) fn marks_the_loop(&mut self, loops: Option<Loops>) {
        let chosen = loops.filter(|loops| matches!(loops, Loops::These { .. }));
        if let Some((first, _)) = chosen.and_then(|loops| self.band_of(loops)) {
            self.clock.marker.is_put(first);
        }
    }
}
