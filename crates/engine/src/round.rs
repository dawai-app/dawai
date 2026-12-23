//! What goes round a node that isn't playing: it's off, or it has failed.
use crate::kept::Kept;
use crate::out::Out;
use kit::describe::{Def, Gives, Input};
use kit::{BLOCK, Io, SampleRate, Sound, Stereo, Which, Wide};

/// How long a node that fails takes to fade out, so that it doesn't click.
const FADE_MS: f32 = 5.0;

pub(crate) struct Round<const V: usize> {
    /// The sound that came in, and how many samples late it goes out. Without it, nothing does.
    through: Option<(Kept<Stereo<V>>, usize)>,
    /// What's left of the node's own sound, right after it failed. It's brought down to nothing.
    fading: Stereo<V>,
    /// How many samples of that are left, of how many.
    left: usize,
    long: usize,
}

impl<const V: usize> Round<V> {
    pub fn new(is: &Def, rate: SampleRate) -> Self {
        let goes_through = is.gives == Gives::Sound && is.takes(Input::Sound);
        let late = rate.samples(is.delays);
        Round {
            through: goes_through.then(|| (Kept::new(late + 1, Stereo::SILENCE), late)),
            fading: Stereo::SILENCE,
            left: 0,
            long: rate.samples(FADE_MS),
        }
    }

    /// Before every block, on or off, so that what's late is there when it's needed. Voices that begin have heard nothing.
    pub fn keep(&mut self, sound: &Sound<V>, first: Which<V>) {
        if first.any() {
            let new = |x: Stereo<V>| x.each(|_, side| first.pick(0.0, side));
            self.fading = new(self.fading);
            if let Some((kept, _)) = &mut self.through {
                kept.change(new);
            }
        }
        if let Some((kept, _)) = &mut self.through {
            kept.push(sound);
        }
    }

    /// Fades out from the last sample the node gave.
    pub fn fade_from(&mut self, last: Stereo<V>) {
        // What would have gone round it at that same moment.
        let round = match &self.through {
            Some((kept, late)) => kept.ago(*late + 1, 0),
            None => Stereo::SILENCE,
        };
        // If it was already far too loud, that isn't worth fading from.
        let from = |last: Wide<V>, round: Wide<V>| (last - round).max(-1.0).min(1.0);
        self.fading = Stereo {
            left: from(last.left, round.left),
            right: from(last.right, round.right),
        };
        self.left = self.long;
    }

    /// What goes out instead of what the node would give.
    pub fn go(&mut self, io: &mut Io<V>) {
        (io.control, io.controls) = (Wide::ZERO, [Wide::ZERO; BLOCK]);
        for (i, sample) in io.sound.iter_mut().enumerate() {
            *sample = match &self.through {
                Some((kept, late)) => kept.ago(*late, i),
                None => Stereo::SILENCE,
            };
            if self.left > 0 {
                *sample = *sample + self.fading * (self.left as f32 / self.long as f32);
                self.left -= 1;
            }
        }
    }
}

/// Every number it gives is one, and none is over 120 dB: nothing means to be that loud, and added up it would soon be
/// endless. Only the voices that play count.
pub(crate) fn is_sound<const V: usize>(io: &Io<V>, out: &Out<V>, plays: Which<V>) -> bool {
    let mut wrong = Which::NONE;
    // Every sample is looked at whatever the first ones say, because that's quicker. No for what isn't a number, too.
    let mut look = |x: Wide<V>| {
        for v in 0..V {
            wrong.0[v] |= !(x.0[v].abs() <= 1e6);
        }
    };
    match out {
        Out::Sound { .. } => io.sound.iter().for_each(|x| {
            look(x.left);
            look(x.right);
        }),
        Out::Control(_) => look(io.control),
        Out::FastControl { .. } => io.controls.iter().for_each(|x| look(*x)),
    }
    !wrong.and(plays).any()
}
