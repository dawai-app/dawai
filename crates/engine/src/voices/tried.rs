//! Notes that somebody tries, such as with a key at the side of the piano roll. They're in no plan. They play beside the song's
//! own: those lose no voice to them and aren't ended by them, and nothing the song does ends them.
use super::{Rules, Voice, Voices};
use kit::engine::mix;
use kit::notes::Play;

/// The `order` of every voice that plays one has this in it, with the note's number. So it's never the song's newest note.
const TRIED: u64 = 1 << 63;

/// How many a box plays at once. One more, and the oldest fades.
pub(crate) const MOST: usize = 8;

/// After so many seconds it ends by itself, or one that nobody lets go of would hang.
pub(crate) const LONGEST: f64 = 30.0;

/// A note that's tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tried {
    /// No two have the same, and a later one has a higher one.
    pub number: u64,
    pub key: u8,
    pub velocity: u8,
}

impl Tried {
    /// Where its random numbers come from. It sounds the same each time.
    pub fn seed(&self) -> u32 {
        [self.key as u32, 0, 0].into_iter().fold(0, mix)
    }
}

impl Voice {
    pub fn is_tried(&self) -> bool {
        self.order & TRIED != 0
    }
}

impl Voices {
    /// It begins with this block, at the song's beat `beat`. Says whether the box plays that key.
    pub fn begin_tried(&mut self, tried: &Tried, rules: &Rules, beat: f64) -> bool {
        let key = tried.key as f32;
        if key < rules.lowest || key > rules.highest {
            return false;
        }
        let starts = self.now;
        let most = match rules.play {
            Play::Poly => MOST,
            _ => 1,
        };
        fn sounds(v: &Voice) -> bool {
            v.on && v.is_tried() && !v.is_taken()
        }
        while self.all.iter().filter(|v| sounds(v)).count() >= most {
            let all = self.all.iter_mut().filter(|v| sounds(v));
            if let Some(oldest) = all.min_by_key(|v| v.order) {
                oldest.fade_from(starts);
            }
        }
        // What the song's last note left is still asked for once its voice is over.
        let newest = self.newest();
        let free = (0..self.all.len()).find(|i| !self.all[*i].on && Some(*i) != newest);
        let Some(free) = free.or_else(|| self.least_tried()) else {
            return true; // the song has every voice
        };
        let velocity = tried.velocity as f32 / 127.0;
        self.all[free] = Voice {
            on: true,
            starts,
            ends: i64::MAX,
            order: TRIED | tried.number,
            began: beat,
            key,
            pitch: super::Line::still(key),
            velocity,
            loud: super::Line::still(rules.loudness(velocity)),
            rings: rules.to_the_end,
            seed: tried.seed(),
            ..Voice::FREE
        };
        true
    }

    /// Lets go of the one with this number, or of all of them. `cut`: it also ends if it plays to the end of its sound.
    pub fn let_go_of_tried(&mut self, number: Option<u64>, cut: bool) {
        let at = self.now;
        let is_it =
            |v: &&mut Voice| v.is_tried() && number.is_none_or(|number| v.order == TRIED | number);
        for voice in self.all.iter_mut().filter(|v| v.on).filter(is_it) {
            voice.lets_go(at, cut);
        }
    }

    /// Those that have been held for too long end. `rate` is samples a second.
    pub fn end_long_tried(&mut self, rate: f64) {
        let (at, long) = (self.now, (LONGEST * rate) as i64);
        let all = self.all.iter_mut().filter(|v| v.on && v.is_tried());
        for voice in all.filter(|v| at - v.starts >= long) {
            voice.lets_go(at, true);
        }
    }

    /// The voice of the newest one, or that played it last.
    pub fn newest_tried(&self) -> Option<usize> {
        let tried = (0..self.all.len()).filter(|i| self.all[*i].is_tried());
        tried.max_by_key(|i| self.all[*i].order)
    }

    /// The one that will be missed least, when the song needs its voice.
    pub(super) fn least_tried(&self) -> Option<usize> {
        let tried = (0..self.all.len()).filter(|i| self.all[*i].on && self.all[*i].is_tried());
        tried.min_by(|a, b| self.all[*a].now.total_cmp(&self.all[*b].now))
    }
}

impl Voice {
    fn lets_go(&mut self, at: i64, cut: bool) {
        self.ends = self.ends.min(at.max(self.starts));
        if cut {
            (self.cut, self.rings) = (true, false);
        }
    }
}
