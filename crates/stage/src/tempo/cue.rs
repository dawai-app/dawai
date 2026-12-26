//! What a cue does to the tempo: a ramp, the end of one, or the way back to the song's own.
use super::{Goes, TempoBy};
use crate::{Act, Long, Stage, Told};
use song::Who;

/// What the cues of one moment do to the tempo. It's done once everything else of that moment is, so a ramp together with a jump
/// begins where the song goes.
#[derive(Default)]
pub(crate) struct Asked(Option<One>);

struct One {
    cue: u64,
    who: Who,
    does: Does,
}

enum Does {
    Ramp { to: f64, over: Long },
    Ends,
    Back,
}

impl Asked {
    /// The cues come in the order they were asked for, and the last one counts. Within one cue a ramp counts before a way back,
    /// and that before an end, however they're written: a ramp takes over from where the tempo is, so the others are nothing any
    /// more. An end after another cue's ramp has that never begin, and leaves another's way back alone.
    pub fn asked(&mut self, cue: u64, who: &Who, act: &Act) {
        let does = match act {
            Act::RampTempo { to, over } => Does::Ramp {
                to: *to,
                over: *over,
            },
            Act::EndTempoRamp => Does::Ends,
            Act::GiveTempoBack => Does::Back,
            _ => return,
        };
        let stays = self.0.as_ref().is_some_and(|one| {
            let is_same = one.cue == cue;
            match (&one.does, &does) {
                (_, Does::Ramp { .. }) => false,
                (Does::Ramp { .. }, _) => is_same,
                (Does::Back, Does::Ends) => true,
                _ => false,
            }
        });
        if !stays {
            let who = who.clone();
            self.0 = Some(One { cue, who, does });
        }
    }
}

impl Stage {
    /// Everything else of this moment is done.
    pub(crate) fn does_to_the_tempo(&mut self, asked: Asked) {
        let Some(One { cue, who, does }) = asked.0 else {
            return;
        };
        // A hand takes out what waits, so this is only for one that was on it already and that has got to someone else since.
        if self.is_under_anothers_hand(&who) {
            let hand = self.tempo_taken().map(|taken| taken.who.clone());
            if let Some(by) = hand {
                self.tell(&who, cue, Told::TempoTaken { by });
            }
            return;
        }
        match does {
            Does::Ramp { to, over } => {
                self.begins_a_tempo_ramp(to, over, &who, Some(cue));
            }
            Does::Ends => self.ends_the_tempo_ramp(),
            Does::Back => {
                self.gives_the_tempo_back(&who);
            }
        }
    }

    /// A ramp that's still on its way ends right where it is, and stays whoever's it was.
    pub(crate) fn ends_the_tempo_ramp(&mut self) {
        let (now, is) = (self.now().running, self.tempo());
        if let Some(taken) = &mut self.clock.tempo.has
            && let TempoBy::Ramp { from, to, .. } = &mut taken.by
            && now < to.0
        {
            (*from, *to) = ((now, is), (now, is));
            self.clock.sends_the_tempo(Goes::By(is));
            self.notes_the_tempo();
        }
    }

    /// Nothing that waits does anything to the tempo any more, or it would be pulled away from the hand later. Whoever asked for
    /// it is told, and whoever had a ramp on its way how far that got.
    pub(super) fn a_hand_took_the_tempo(&mut self, who: &Who) {
        let mut told = vec![];
        self.queue.retain(|number, item| {
            let Some(cue) = &mut item.cue else {
                return true;
            };
            let before = cue.acts.len();
            cue.acts.retain(|act| {
                !matches!(
                    act,
                    Act::RampTempo { .. } | Act::EndTempoRamp | Act::GiveTempoBack
                )
            });
            if cue.acts.len() < before && item.who != *who {
                told.push((
                    item.who.clone(),
                    *number,
                    Told::TempoTaken { by: who.clone() },
                ));
            }
            !cue.acts.is_empty()
        });
        self.ends_a_ramp_of_anothers(who);
        for (asked, number, what) in told {
            self.tell(&asked, number, what);
        }
    }

    /// This one takes the tempo now. Whoever had a ramp on its way is told how far that got.
    pub(super) fn ends_a_ramp_of_anothers(&mut self, who: &Who) {
        if let Some(taken) = self.tempo_taken()
            && let TempoBy::Ramp {
                cue: Some(cue), to, ..
            } = taken.by
            && self.now().running < to.0
            && taken.who != *who
        {
            let ended = Told::TempoRampTaken {
                by: who.clone(),
                here: self.tempo(),
                there: to.1,
            };
            let asked = taken.who.clone();
            self.tell(&asked, cue, ended);
        }
    }
}
